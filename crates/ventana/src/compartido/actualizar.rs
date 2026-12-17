//! Lo que pasa con la versión nueva, paso a paso: se busca (en su hilo, al
//! abrir y cada 12 horas), se baja y comprueba (en otro hilo) y se abre el
//! instalador. Cómo se pregunta, se baja y se instala está en
//! `sistema::actualizacion`; aquí solo qué sigue según lo elegido.

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use gpui_kit::Context;

use super::Compartido;
use crate::ajustes::Actualizar;
use crate::senal::{Canal, Senal};
use crate::sistema::actualizacion::{self, Nueva};

/// Lo que se espera al abrir antes de preguntar (que arranque tranquilo).
const AL_ABRIR: Duration = Duration::from_secs(20);

/// Cómo va, para mostrarlo en «Configuración».
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Estado {
    #[default]
    SinBuscar,
    Buscando,
    AlDia,
    /// Hay una nueva y se espera el botón (o «Solo avisar»).
    Hay(Nueva),
    Descargando(Nueva),
    /// Se abrió el instalador: cierra FlashFind y lo vuelve a abrir.
    Instalando(Nueva),
    Fallo(String),
}

/// Lo que llega de los hilos.
#[derive(Debug)]
pub enum Paso {
    Buscada { pedida: bool, resultado: Result<Option<Nueva>, String> },
    Descargada(Nueva, Result<PathBuf, String>),
    Abierta(Nueva, Result<(), String>),
}

/// Para pedir una búsqueda ya («Buscar ahora»).
pub struct Buscador(Sender<()>);

impl Buscador {
    /// Pregunta al abrir y cada 12 horas, o cuando se le pide.
    pub fn lanzar(canal: Canal) -> Option<Self> {
        let (pedir, pedidos) = mpsc::channel::<()>();
        let hilo = std::thread::Builder::new().name("actualizacion".into()).spawn(move || {
            // El instalador de la vez anterior ya no hace falta.
            if let Some(carpeta) = actualizacion::carpeta() {
                actualizacion::limpiar(&carpeta, None);
            }
            let mut espera = AL_ABRIR;
            loop {
                let pedida = match pedidos.recv_timeout(espera) {
                    Ok(()) => true,
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let resultado = crate::sistema::fallos::atrapar(actualizacion::buscar)
                    .unwrap_or_else(|| Err("No se pudo buscar por un error de FlashFind.".into()));
                canal.mandar(Senal::Actualizacion(Paso::Buscada { pedida, resultado }));
                espera = actualizacion::CADA;
            }
        });
        hilo.ok().map(|_| Self(pedir))
    }

    pub fn ahora(&self) {
        let _ = self.0.send(());
    }
}

impl Compartido {
    pub fn paso_de_actualizacion(&mut self, paso: Paso, cx: &mut Context<Self>) {
        let modo = self.ajustes.elegido().actualizar;
        self.actualizacion = match paso {
            // Lo que se busca solo no cuenta con «No buscar».
            Paso::Buscada { pedida: false, .. } if modo == Actualizar::Nunca => return,
            // Ya se está bajando o instalando: lo mismo de antes sigue.
            Paso::Buscada { .. } if self.ocupado() => return,
            Paso::Buscada { resultado: Ok(None), .. } => Estado::AlDia,
            Paso::Buscada { resultado: Ok(Some(n)), pedida } if modo == Actualizar::Instalar && !pedida => {
                self.descargar(n)
            }
            Paso::Buscada { resultado: Ok(Some(n)), .. } => Estado::Hay(n),
            Paso::Buscada { resultado: Err(e), .. } => Estado::Fallo(e),
            Paso::Descargada(n, Ok(ruta)) => self.abrir_instalador(n, ruta),
            Paso::Descargada(_, Err(e)) | Paso::Abierta(_, Err(e)) => Estado::Fallo(e),
            Paso::Abierta(n, Ok(())) => Estado::Instalando(n),
        };
        cx.notify();
    }

    /// «Buscar ahora» en «Configuración».
    pub fn buscar_actualizacion(&mut self, cx: &mut Context<Self>) {
        if self.ocupado() {
            return;
        }
        if let Some(b) = &self.buscador {
            b.ahora();
            self.actualizacion = Estado::Buscando;
            cx.notify();
        }
    }

    /// El botón «Instalar» cuando ya se sabe que hay una nueva.
    pub fn instalar_actualizacion(&mut self, cx: &mut Context<Self>) {
        if let Estado::Hay(n) = &self.actualizacion {
            self.actualizacion = self.descargar(n.clone());
            cx.notify();
        }
    }

    fn ocupado(&self) -> bool {
        matches!(self.actualizacion, Estado::Descargando(_) | Estado::Instalando(_))
    }

    fn descargar(&self, n: Nueva) -> Estado {
        let canal = self.canal.clone();
        let nueva = n.clone();
        let hilo = std::thread::Builder::new().name("descarga".into()).spawn(move || {
            let resultado = crate::sistema::fallos::atrapar(|| actualizacion::descargar(&nueva))
                .unwrap_or_else(|| Err("No se pudo descargar por un error de FlashFind.".into()));
            canal.mandar(Senal::Actualizacion(Paso::Descargada(nueva, resultado)));
        });
        match hilo {
            Ok(_) => Estado::Descargando(n),
            Err(e) => Estado::Fallo(format!("No se pudo empezar la descarga: {e}")),
        }
    }

    /// La pregunta de Windows espera al usuario: va en otro hilo.
    fn abrir_instalador(&self, n: Nueva, ruta: PathBuf) -> Estado {
        let canal = self.canal.clone();
        let nueva = n.clone();
        let hilo = std::thread::Builder::new().name("instalador".into()).spawn(move || {
            let resultado = crate::sistema::fallos::atrapar(|| actualizacion::instalar(&ruta))
                .unwrap_or_else(|| Err("No se pudo abrir el instalador por un error de FlashFind.".into()));
            canal.mandar(Senal::Actualizacion(Paso::Abierta(nueva, resultado)));
        });
        match hilo {
            Ok(_) => Estado::Instalando(n),
            Err(e) => Estado::Fallo(format!("No se pudo abrir el instalador: {e}")),
        }
    }
}

impl Estado {
    /// La línea que se ve en «Configuración».
    pub fn texto(&self) -> String {
        let actual = actualizacion::ACTUAL;
        match self {
            Estado::SinBuscar => format!("Versión {actual}."),
            Estado::Buscando => format!("Versión {actual}. Buscando versiones nuevas…"),
            Estado::AlDia => format!("Versión {actual}. Es la más nueva."),
            Estado::Hay(n) => format!("Versión {actual}. Hay una nueva: {}.", n.version),
            Estado::Descargando(n) => format!("Descargando la versión {}…", n.version),
            Estado::Instalando(n) => format!("Instalando la versión {}; FlashFind se vuelve a abrir solo.", n.version),
            Estado::Fallo(e) => format!("Versión {actual}. {e}"),
        }
    }
}
