//! El servicio que mantiene el índice al día: lee cada unidad, deja un hilo
//! vigilándola y rearma el índice en segundo plano cuando algo cambia. Las
//! búsquedas toman siempre el último índice publicado y nunca esperan.

mod armado;
mod carga;
mod vigilancia;

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

use flashfind_motor::{Catalogo, Indice};

pub use carga::{Candidata, Carga, Destino};

/// Lo que pasa mientras el servicio trabaja. La interfaz lo recibe al
/// momento, sin preguntar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    /// Se aplicaron cambios y ya está publicado el índice nuevo.
    Actualizado { entradas: usize, cambios: usize, duracion: Duration },
    /// La vigilancia de un volumen se cayó; se intenta recargar.
    VigilanciaCaida { volumen: String, motivo: String },
    /// El volumen se volvió a leer entero tras una caída.
    Recargado { volumen: String, entradas: usize },
    /// Se agotaron los intentos: ese volumen ya no se actualiza solo.
    SinVigilancia { volumen: String, motivo: String },
}

type Publicado = RwLock<Arc<Indice>>;

/// Da el índice vigente. Clonarlo es barato: todos ven el mismo.
#[derive(Clone)]
pub struct Indexador {
    publicado: Arc<Publicado>,
}

/// Lo que deja el arranque: el indexador, por dónde llegan sus eventos y
/// cómo fue la primera lectura de cada destino.
pub struct Arranque {
    pub indexador: Indexador,
    pub eventos: Receiver<Evento>,
    pub cargas: Vec<Carga>,
}

impl Indexador {
    /// Lee todos los destinos a la vez (cada uno con la primera fuente que
    /// funcione), publica el índice y empieza a vigilar.
    pub fn iniciar(destinos: Vec<Destino>, separador: char) -> Arranque {
        let (lecturas, cargas) = carga::leer_todos(destinos);
        let mut catalogo = Catalogo::nuevo(separador);
        let volumenes: Vec<_> =
            lecturas.into_iter().map(|(fuente, lectura)| (catalogo.agregar(lectura), fuente)).collect();
        let publicado = Arc::new(RwLock::new(Arc::new(catalogo.armar())));
        let catalogo = Arc::new(Mutex::new(catalogo));

        let (emisor_eventos, eventos) = channel();
        let rearmar = armado::iniciar(Arc::clone(&catalogo), Arc::clone(&publicado), emisor_eventos.clone());
        for (volumen, fuente) in volumenes {
            vigilancia::iniciar(volumen, fuente, Arc::clone(&catalogo), rearmar.clone(), emisor_eventos.clone());
        }
        Arranque { indexador: Self { publicado }, eventos, cargas }
    }

    /// El índice más reciente. Se puede seguir usando aunque llegue otro.
    pub fn indice(&self) -> Arc<Indice> {
        Arc::clone(&self.publicado.read().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Un hilo que entró en pánico no debe dejar el catálogo inservible.
fn bloquear(catalogo: &Mutex<Catalogo>) -> std::sync::MutexGuard<'_, Catalogo> {
    catalogo.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod pruebas;
