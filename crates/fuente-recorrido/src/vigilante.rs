//! Vigila una carpeta con los avisos del sistema (`ReadDirectoryChangesW` en
//! Windows, inotify en Linux). Cada aviso trae rutas: se mira cómo quedó
//! cada una en el disco y eso se entrega.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use flashfind_dominio::{Cambio, Corte, ErrorFuente, VigilanteCambios};
use notify::event::{Event, EventKind, ModifyKind};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::entrada::{clave_de, entrada_de};
use crate::recorrido::escanear;

pub struct VigilanteRecorrido {
    raiz: PathBuf,
    // Se guarda para que siga vigilando: al soltarlo se apaga.
    _vigia: RecommendedWatcher,
    avisos: Receiver<Llega>,
    /// Para que el corte pueda despertar a `esperar`.
    emisor: Sender<Llega>,
    sin_acceso: Arc<AtomicUsize>,
}

impl VigilanteRecorrido {
    /// Empieza a escuchar de inmediato; los avisos esperan en cola hasta `esperar`.
    pub(crate) fn iniciar(raiz: &Path, sin_acceso: Arc<AtomicUsize>) -> Result<Self, ErrorFuente> {
        let (emisor, avisos) = channel();
        let error =
            |e: notify::Error| ErrorFuente::io(format!("no se pudo vigilar {}", raiz.display()), io::Error::other(e));
        let del_sistema = emisor.clone();
        let mut vigia = notify::recommended_watcher(move |aviso| {
            let _ = del_sistema.send(Llega::Aviso(aviso));
        })
        .map_err(error)?;
        vigia.watch(raiz, RecursiveMode::Recursive).map_err(error)?;
        Ok(Self { raiz: raiz.to_path_buf(), _vigia: vigia, avisos, emisor, sin_acceso })
    }

    fn reflejar(&self, aviso: notify::Result<Event>, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let aviso =
            aviso.map_err(|e| ErrorFuente::io(format!("aviso de {}", self.raiz.display()), io::Error::other(e)))?;
        if aviso.need_rescan() {
            // El sistema perdió avisos: lo único seguro es volver a leer todo.
            self.subarbol(self.raiz.clone(), destino);
            return Ok(());
        }
        for ruta in &aviso.paths {
            self.reflejar_ruta(ruta, trae_contenido(&aviso.kind), destino);
        }
        Ok(())
    }

    fn reflejar_ruta(&self, ruta: &Path, trae_contenido: bool, destino: &mut dyn FnMut(Cambio)) {
        let metadatos = match fs::symlink_metadata(ruta) {
            Ok(metadatos) => metadatos,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return destino(Cambio::Quitar(clave_de(ruta)));
            }
            // Sin permiso u ocupado: se queda como estaba hasta el siguiente aviso.
            Err(_) => return,
        };
        let Some(entrada) = entrada_de(ruta, &metadatos) else {
            return;
        };
        let es_carpeta = entrada.es_carpeta;
        destino(Cambio::Poner(entrada));
        if es_carpeta && trae_contenido {
            self.subarbol(ruta.to_path_buf(), destino);
        }
    }

    fn subarbol(&self, ruta: PathBuf, destino: &mut dyn FnMut(Cambio)) {
        escanear(ruta, &self.sin_acceso, &mut |entrada| destino(Cambio::Poner(entrada)));
    }
}

/// Lo que le llega a `esperar`: un aviso del sistema o el corte.
enum Llega {
    Aviso(notify::Result<Event>),
    Corte,
}

/// Una carpeta que aparece (creada, movida o renombrada) llega con todo lo
/// que tiene dentro, y de eso no siempre hay aviso propio.
fn trae_contenido(tipo: &EventKind) -> bool {
    matches!(tipo, EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_)) | EventKind::Any | EventKind::Other)
}

impl VigilanteCambios for VigilanteRecorrido {
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let fin =
            |tipo: io::ErrorKind| ErrorFuente::io(format!("se dejó de vigilar {}", self.raiz.display()), tipo.into());
        let primero = self.avisos.recv().map_err(|_| fin(io::ErrorKind::BrokenPipe))?;
        let mut siguiente = Some(primero);
        while let Some(llega) = siguiente {
            match llega {
                Llega::Aviso(aviso) => self.reflejar(aviso, destino)?,
                Llega::Corte => return Err(fin(io::ErrorKind::Interrupted)),
            }
            siguiente = self.avisos.try_recv().ok();
        }
        Ok(())
    }

    /// Al soltarse el vigilante se apaga la vigilancia del sistema.
    fn corte(&self) -> Option<Corte> {
        let emisor = Mutex::new(self.emisor.clone());
        Some(Arc::new(move || {
            let _ = emisor.lock().unwrap_or_else(PoisonError::into_inner).send(Llega::Corte);
        }))
    }
}
