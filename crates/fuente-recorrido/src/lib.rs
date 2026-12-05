//! Recorre una carpeta y todo lo que tiene, en paralelo. Es la fuente de
//! respaldo: no necesita permisos especiales y sirve en cualquier disco.

use std::fs::{self, DirEntry};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::UNIX_EPOCH;

use flashfind_dominio::{EntradaNueva, ErrorFuente, FuenteVolumen};

const CLAVE_RAIZ: u64 = 0;
/// Lotes en camino entre los hilos que leen y el que arma el índice.
const LOTES_EN_COLA: usize = 256;

pub struct FuenteRecorrido {
    raiz: PathBuf,
    texto_raiz: String,
    sin_acceso: AtomicUsize,
}

impl FuenteRecorrido {
    pub fn nueva(raiz: impl Into<PathBuf>) -> Self {
        let raiz = raiz.into();
        let texto_raiz = texto_de_raiz(&raiz);
        Self { raiz, texto_raiz, sin_acceso: AtomicUsize::new(0) }
    }

    /// Carpetas que no se pudieron abrir en el último recorrido (permisos).
    pub fn carpetas_sin_acceso(&self) -> usize {
        self.sin_acceso.load(Ordering::Relaxed)
    }
}

/// `C:\` se muestra como `C:`; `/` y el resto, tal cual.
fn texto_de_raiz(raiz: &Path) -> String {
    let texto = raiz.to_string_lossy();
    let sin_barra = texto.trim_end_matches(['\\', '/']);
    if sin_barra.is_empty() { texto.into_owned() } else { sin_barra.to_string() }
}

impl FuenteVolumen for FuenteRecorrido {
    fn raiz(&self) -> &str {
        &self.texto_raiz
    }

    fn clave_raiz(&self) -> u64 {
        CLAVE_RAIZ
    }

    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        fs::read_dir(&self.raiz).map_err(|e| ErrorFuente::io(format!("no se pudo abrir {}", self.raiz.display()), e))?;
        self.sin_acceso.store(0, Ordering::Relaxed);

        let (emisor, receptor) = sync_channel(LOTES_EN_COLA);
        let recorrido = Recorrido { siguiente_clave: AtomicU64::new(CLAVE_RAIZ + 1), sin_acceso: &self.sin_acceso };
        std::thread::scope(|hilos| {
            hilos.spawn(|| {
                rayon::scope(|s| recorrido.carpeta(s, self.raiz.clone(), CLAVE_RAIZ, emisor));
            });
            for lote in receptor {
                lote.into_iter().for_each(&mut *destino);
            }
        });
        Ok(())
    }
}

struct Recorrido<'a> {
    siguiente_clave: AtomicU64,
    sin_acceso: &'a AtomicUsize,
}

impl<'a> Recorrido<'a> {
    fn carpeta<'s>(&'s self, s: &rayon::Scope<'s>, ruta: PathBuf, clave: u64, emisor: SyncSender<Vec<EntradaNueva>>) {
        let Ok(lector) = fs::read_dir(&ruta) else {
            self.sin_acceso.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let mut lote = Vec::new();
        for entrada in lector.flatten() {
            let Some(nueva) = self.entrada(&entrada, clave) else { continue };
            if nueva.es_carpeta {
                let (ruta_hija, clave_hija, emisor_hijo) = (entrada.path(), nueva.clave, emisor.clone());
                s.spawn(move |s| self.carpeta(s, ruta_hija, clave_hija, emisor_hijo));
            }
            lote.push(nueva);
        }
        // Si el receptor ya no está, el recorrido se canceló: no hay a quién avisar.
        let _ = emisor.send(lote);
    }

    /// Los enlaces simbólicos se listan pero no se siguen (evita ciclos).
    fn entrada(&self, entrada: &DirEntry, clave_padre: u64) -> Option<EntradaNueva> {
        let metadatos = entrada.metadata().ok()?;
        let es_carpeta = metadatos.is_dir() && !entrada.file_type().ok()?.is_symlink();
        let modificado = metadatos
            .modified()
            .ok()
            .map(|t| match t.duration_since(UNIX_EPOCH) {
                Ok(d) => d.as_secs() as i64,
                Err(e) => -(e.duration().as_secs() as i64),
            })
            .unwrap_or(0);
        Some(EntradaNueva {
            clave: self.siguiente_clave.fetch_add(1, Ordering::Relaxed),
            clave_padre,
            nombre: entrada.file_name().to_string_lossy().into_owned(),
            es_carpeta,
            tamano: if es_carpeta { 0 } else { metadatos.len() },
            modificado,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn entrega_todo_con_padres_correctos() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::write(dir.path().join("a/b/hoja.txt"), b"12345").unwrap();
        fs::write(dir.path().join("raiz.txt"), b"").unwrap();

        let fuente = FuenteRecorrido::nueva(dir.path());
        let mut entradas = Vec::new();
        fuente.enumerar(&mut |e| entradas.push(e)).unwrap();

        let por_nombre: HashMap<_, _> = entradas.iter().map(|e| (e.nombre.as_str(), e)).collect();
        assert_eq!(entradas.len(), 4);
        assert_eq!(por_nombre["a"].clave_padre, CLAVE_RAIZ);
        assert_eq!(por_nombre["raiz.txt"].clave_padre, CLAVE_RAIZ);
        assert_eq!(por_nombre["b"].clave_padre, por_nombre["a"].clave);
        assert_eq!(por_nombre["hoja.txt"].clave_padre, por_nombre["b"].clave);
        assert_eq!(por_nombre["hoja.txt"].tamano, 5);
        assert!(por_nombre["b"].es_carpeta && !por_nombre["hoja.txt"].es_carpeta);
        assert!(por_nombre["hoja.txt"].modificado > 1_700_000_000);
        assert_eq!(fuente.carpetas_sin_acceso(), 0);
    }

    #[test]
    fn carpeta_que_no_existe_es_error() {
        let fuente = FuenteRecorrido::nueva("Z:/no/existe/flashfind");
        assert!(fuente.enumerar(&mut |_| {}).is_err());
    }

    #[test]
    fn texto_de_la_raiz() {
        assert_eq!(texto_de_raiz(Path::new("C:\\")), "C:");
        assert_eq!(texto_de_raiz(Path::new("/")), "/");
        assert_eq!(texto_de_raiz(Path::new("/home/")), "/home");
    }
}
