//! Recorre una carpeta y todo lo que tiene, en paralelo.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use flashfind_dominio::EntradaNueva;

use crate::entrada::entrada_de;

/// Lotes en camino entre los hilos que leen y el que entrega.
const LOTES_EN_COLA: usize = 256;

/// Lo que se le pide a cada hilo antes de leer (p. ej. hacerse pasar por el
/// usuario para leer una carpeta de red con sus credenciales).
pub type Preparar = Arc<dyn Fn() + Send + Sync>;

/// Lo que comparten el recorrido y la vigilancia de una misma fuente.
#[derive(Clone, Default)]
pub(crate) struct Recorrer {
    /// Carpetas que no se pudieron abrir (permisos).
    pub sin_acceso: Arc<AtomicUsize>,
    pub preparar: Option<Preparar>,
}

/// Entrega todo lo que hay debajo de `base` (sin `base`). Cuenta en
/// `sin_acceso` las carpetas que no se pudieron abrir. Solo falla si no
/// hay hilos para leer.
pub(crate) fn escanear(
    base: PathBuf,
    recorrer: &Recorrer,
    destino: &mut dyn FnMut(EntradaNueva),
) -> std::io::Result<()> {
    let propios = recorrer.preparar.as_ref().map(hilos_preparados).transpose()?;
    let (emisor, receptor) = sync_channel(LOTES_EN_COLA);
    let sin_acceso = &*recorrer.sin_acceso;
    std::thread::scope(|hilos| {
        hilos.spawn(|| match &propios {
            None => rayon::scope(|s| carpeta(s, base, sin_acceso, emisor)),
            Some(propios) => propios.scope(|s| carpeta(s, base, sin_acceso, emisor)),
        });
        for lote in receptor {
            lote.into_iter().for_each(&mut *destino);
        }
    });
    Ok(())
}

/// Hilos propios (no los de todos), cada uno preparado al nacer. Se
/// deshacen al terminar el recorrido.
fn hilos_preparados(preparar: &Preparar) -> std::io::Result<rayon::ThreadPool> {
    let al_nacer = Arc::clone(preparar);
    rayon::ThreadPoolBuilder::new()
        .thread_name(|i| format!("recorrer {i}"))
        .start_handler(move |_| al_nacer())
        .build()
        .map_err(std::io::Error::other)
}

fn carpeta<'s>(
    s: &rayon::Scope<'s>,
    ruta: PathBuf,
    sin_acceso: &'s AtomicUsize,
    emisor: SyncSender<Vec<EntradaNueva>>,
) {
    let Ok(lector) = fs::read_dir(&ruta) else {
        sin_acceso.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let mut lote = Vec::new();
    for hijo in lector.flatten() {
        let ruta_hija = hijo.path();
        let Some(nueva) = hijo.metadata().ok().and_then(|m| entrada_de(&ruta_hija, &m)) else {
            continue;
        };
        if nueva.es_carpeta {
            let emisor_hijo = emisor.clone();
            s.spawn(move |s| carpeta(s, ruta_hija, sin_acceso, emisor_hijo));
        }
        lote.push(nueva);
    }
    // Si el receptor ya no está, el recorrido se canceló: no hay a quién avisar.
    let _ = emisor.send(lote);
}
