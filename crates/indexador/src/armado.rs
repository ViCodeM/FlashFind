//! Rearma el índice cuando llegan cambios. Junta los que llegan seguidos
//! (copiar mil archivos no rearma mil veces) y publica el nuevo de golpe.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use flashfind_motor::Catalogo;

use crate::{Evento, Publicado, bloquear};

/// Si en este tiempo no llega nada más, se rearma.
const QUIETUD: Duration = Duration::from_millis(100);
/// Aunque sigan llegando cambios, no se espera más que esto para mostrarlos.
const ESPERA_MAXIMA: Duration = Duration::from_secs(1);

struct Armado {
    catalogo: Arc<Mutex<Catalogo>>,
    publicado: Arc<Publicado>,
    eventos: Sender<Evento>,
}

/// Devuelve por dónde avisarle cuántos cambios se aplicaron al catálogo.
pub(crate) fn iniciar(
    catalogo: Arc<Mutex<Catalogo>>,
    publicado: Arc<Publicado>,
    eventos: Sender<Evento>,
) -> Sender<usize> {
    let (emisor, avisos) = channel();
    let armado = Armado { catalogo, publicado, eventos };
    let hilo = std::thread::Builder::new().name("rearmar índice".into());
    let lanzado = hilo.spawn(move || armado.correr(&avisos));
    // Sin este hilo el índice no se actualizaría: es un fallo del sistema, no del usuario.
    lanzado.expect("no se pudo crear el hilo que rearma el índice");
    emisor
}

impl Armado {
    fn correr(&self, avisos: &Receiver<usize>) {
        while let Ok(primero) = avisos.recv() {
            let cambios = primero + juntar_seguidos(avisos);
            let inicio = Instant::now();
            let indice = Arc::new(bloquear(&self.catalogo).armar());
            let entradas = indice.len();
            *self.publicado.write().unwrap_or_else(PoisonError::into_inner) = indice;
            let _ = self.eventos.send(Evento::Actualizado { entradas, cambios, duracion: inicio.elapsed() });
        }
    }
}

fn juntar_seguidos(avisos: &Receiver<usize>) -> usize {
    let inicio = Instant::now();
    let mut cambios = 0;
    while inicio.elapsed() < ESPERA_MAXIMA {
        match avisos.recv_timeout(QUIETUD) {
            Ok(n) => cambios += n,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        }
    }
    cambios
}
