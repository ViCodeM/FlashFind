//! Recorre una carpeta y todo lo que tiene, en paralelo.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use flashfind_dominio::EntradaNueva;

use crate::entrada::entrada_de;

/// Lotes en camino entre los hilos que leen y el que entrega.
const LOTES_EN_COLA: usize = 256;

/// Entrega todo lo que hay debajo de `base` (sin `base`). Cuenta en
/// `sin_acceso` las carpetas que no se pudieron abrir.
pub(crate) fn escanear(base: PathBuf, sin_acceso: &AtomicUsize, destino: &mut dyn FnMut(EntradaNueva)) {
    let (emisor, receptor) = sync_channel(LOTES_EN_COLA);
    std::thread::scope(|hilos| {
        hilos.spawn(|| rayon::scope(|s| carpeta(s, base, sin_acceso, emisor)));
        for lote in receptor {
            lote.into_iter().for_each(&mut *destino);
        }
    });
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
