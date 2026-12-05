//! Guarda el catálogo en disco para abrir la próxima vez sin releerlo.
//!
//! Escribir es lo que desgasta un SSD, así que se escribe poco: cuando se
//! pide (al cerrar) y, como mucho, cada [`GUARDAR_CADA`]; y en ambos casos
//! solo si se juntaron bastantes cambios. Los pocos que queden se recuperan
//! del diario del sistema al abrir, casi sin tocar el disco.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flashfind_motor::Catalogo;

use crate::{Evento, almacen};

pub(crate) const GUARDAR_CADA: Duration = Duration::from_secs(6 * 60 * 60);

/// Bytes escritos, `None` si no hacía falta guardar, o el motivo del fallo.
pub type Resultado = Result<Option<u64>, String>;

pub(crate) struct Pedido(pub SyncSender<Resultado>);

struct Guardian {
    ruta: PathBuf,
    catalogo: Arc<Mutex<Catalogo>>,
    /// Cambios que tienen que juntarse para que valga escribir.
    minimo: usize,
    eventos: Sender<Evento>,
}

pub(crate) fn iniciar(
    ruta: PathBuf,
    catalogo: Arc<Mutex<Catalogo>>,
    minimo: usize,
    eventos: Sender<Evento>,
) -> Sender<Pedido> {
    let (emisor, pedidos) = channel();
    let avisos = eventos.clone();
    let guardian = Guardian { ruta, catalogo, minimo, eventos };
    let hilo = std::thread::Builder::new().name("guardar índice".into());
    // Sin este hilo solo se pierde guardar: la búsqueda sigue funcionando.
    if let Err(e) = hilo.spawn(move || guardian.correr(&pedidos)) {
        let _ =
            avisos.send(Evento::NoGuardado { motivo: format!("no se pudo crear el hilo que guarda el índice: {e}") });
    }
    emisor
}

impl Guardian {
    fn correr(&self, pedidos: &Receiver<Pedido>) {
        loop {
            // Sin pedido es que se cumplió el plazo: también toca intentar.
            let pedido = match pedidos.recv_timeout(GUARDAR_CADA) {
                Ok(pedido) => Some(pedido),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let resultado = self.guardar_si_hace_falta();
            if let Some(Pedido(respuesta)) = pedido {
                let _ = respuesta.send(resultado);
            }
        }
    }

    fn guardar_si_hace_falta(&self) -> Resultado {
        let inicio = Instant::now();
        match almacen::escribir(&self.ruta, &self.catalogo, self.minimo) {
            Ok(None) => Ok(None),
            Ok(Some(bytes)) => {
                let _ = self.eventos.send(Evento::Guardado { bytes, duracion: inicio.elapsed() });
                Ok(Some(bytes))
            }
            Err(e) => {
                let motivo = format!("no se pudo guardar el índice en {}: {e}", self.ruta.display());
                let _ = self.eventos.send(Evento::NoGuardado { motivo: motivo.clone() });
                Err(motivo)
            }
        }
    }
}
