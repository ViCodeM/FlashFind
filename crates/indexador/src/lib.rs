//! El servicio que mantiene el índice al día: lee cada unidad (o la retoma
//! del índice guardado), deja un hilo vigilándola y rearma el índice en
//! segundo plano cuando algo cambia. Las búsquedas toman siempre el último
//! índice publicado y nunca esperan.

mod almacen;
mod armado;
mod carga;
mod guardian;
mod respuestas;
mod unidades;
mod vigilancia;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

use flashfind_motor::{Catalogo, Indice, Lectura};

pub use carga::{Candidata, Carga, Destino};
pub use guardian::Resultado as ResultadoGuardar;
pub use respuestas::responder;

/// Lo que pasa mientras el servicio trabaja. La interfaz lo recibe al
/// momento, sin preguntar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    /// Se aplicaron cambios y ya está publicado el índice nuevo.
    Actualizado { entradas: usize, cambios: usize, duracion: Duration },
    /// La capa de cambios se fundió en una base nueva, en segundo plano.
    BaseRearmada { entradas: usize, duracion: Duration },
    /// La vigilancia de un volumen se cayó; se intenta recuperar.
    VigilanciaCaida { volumen: String, motivo: String },
    /// Se siguió desde la última marca, sin releer el volumen.
    Retomado { volumen: String },
    /// El volumen se volvió a leer entero tras una caída.
    Recargado { volumen: String, entradas: usize },
    /// Se agotaron los intentos: ese volumen ya no se actualiza solo.
    SinVigilancia { volumen: String, motivo: String },
    /// El índice quedó guardado en disco.
    Guardado { bytes: u64, duracion: Duration },
    /// No se pudo guardar; se reintenta en la siguiente ocasión.
    NoGuardado { motivo: String },
}

/// Cambios que conviene juntar antes de reescribir el índice guardado.
/// Menos que eso se recupera del diario al abrir, sin escribir nada.
pub const CAMBIOS_PARA_GUARDAR: usize = 10_000;

pub struct Opciones {
    /// `\` en Windows y `/` en Linux.
    pub separador: char,
    /// Dónde se guarda el índice entre sesiones. `None`: no se guarda.
    pub archivo: Option<PathBuf>,
    /// Cambios que deben juntarse para reescribirlo (normalmente
    /// [`CAMBIOS_PARA_GUARDAR`]). Un volumen leído de cero siempre se guarda.
    pub cambios_para_guardar: usize,
    /// Carpetas que no entran al índice (de fábrica, ninguna).
    pub excluidas: Vec<String>,
}

type Publicado = RwLock<Arc<Indice>>;

/// Da el índice vigente. Clonarlo es barato: todos ven el mismo.
#[derive(Clone)]
pub struct Indexador {
    publicado: Arc<Publicado>,
    guardian: Option<Sender<guardian::Pedido>>,
    unidades: Arc<unidades::Unidades>,
}

/// Lo que deja el arranque: el indexador, por dónde llegan sus eventos y
/// cómo fue la primera lectura de cada destino.
pub struct Arranque {
    pub indexador: Indexador,
    pub eventos: Receiver<Evento>,
    pub cargas: Vec<Carga>,
    /// Problemas con el índice guardado (se leyó el disco en su lugar).
    pub avisos: Vec<String>,
}

impl Indexador {
    /// Lee todos los destinos a la vez (retomando lo guardado si se puede, o
    /// con la primera fuente que funcione), publica el índice y empieza a vigilar.
    pub fn iniciar(destinos: Vec<Destino>, opciones: Opciones) -> Arranque {
        let mut avisos = Vec::new();
        let guardadas = leer_guardadas(&opciones, &mut avisos);
        let (lecturas, cargas) = carga::leer_todos(destinos, guardadas);
        let mut catalogo = Catalogo::nuevo(opciones.separador);
        catalogo.excluir(&opciones.excluidas);
        let volumenes: Vec<_> =
            lecturas.into_iter().map(|(fuente, lectura)| (catalogo.agregar(lectura), fuente)).collect();
        // Lo retomado ya está en el archivo; lo leído del disco, no.
        if cargas.iter().all(|c| c.retomada || c.fuente.is_none()) {
            catalogo.dar_por_guardado();
        }
        let catalogo = Arc::new(Mutex::new(catalogo));
        let publicado = Arc::new(RwLock::new(Arc::new(Catalogo::nuevo(opciones.separador).armar())));

        let (emisor_eventos, eventos) = channel();
        let rearmar = armado::iniciar(Arc::clone(&catalogo), Arc::clone(&publicado), emisor_eventos.clone());
        let unidades =
            Arc::new(unidades::Unidades::nuevas(Arc::clone(&catalogo), rearmar.clone(), emisor_eventos.clone()));
        let guardian = opciones.archivo.map(|ruta| {
            guardian::iniciar(ruta, Arc::clone(&catalogo), opciones.cambios_para_guardar, emisor_eventos.clone())
        });
        // La base se arma antes de vigilar: lo que cambió con el programa
        // cerrado entra encima, en la capa, y el primer índice publicado ya
        // está al día sin armar todo dos veces.
        bloquear(&catalogo).armar();
        for (volumen, fuente) in volumenes {
            unidades.vigilar(volumen, fuente);
        }
        let indice = Arc::new(bloquear(&catalogo).actualizar());
        *publicado.write().unwrap_or_else(PoisonError::into_inner) = indice;
        Arranque { indexador: Self { publicado, guardian, unidades }, eventos, cargas, avisos }
    }

    /// Una unidad que se conectó con el servicio corriendo: se lee y se
    /// vigila. `None` si ya se estaba vigilando.
    pub fn agregar(&self, destino: Destino) -> Option<Carga> {
        self.unidades.agregar(destino)
    }

    /// Suelta la unidad (para que Windows pueda expulsarla) y quita lo suyo
    /// del índice. `false` si no se conocía.
    pub fn quitar(&self, raiz: &str) -> bool {
        self.unidades.quitar(raiz)
    }

    /// Raíces de las unidades que se están vigilando.
    pub fn vigiladas(&self) -> Vec<String> {
        self.unidades.vigiladas()
    }

    /// El índice más reciente. Se puede seguir usando aunque llegue otro.
    pub fn indice(&self) -> Arc<Indice> {
        Arc::clone(&self.publicado.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Contesta una búsqueda con el índice vigente.
    pub fn responder(&self, pregunta: &flashfind_protocolo::Pregunta) -> flashfind_protocolo::Respuesta {
        responder(&self.indice(), pregunta)
    }

    /// Guarda ya, si hay algo sin guardar (p. ej. al cerrar). Espera a que
    /// termine. `Ok(None)` si no hacía falta o no hay archivo configurado.
    pub fn guardar(&self) -> ResultadoGuardar {
        let Some(guardian) = &self.guardian else {
            return Ok(None);
        };
        let (respuesta, resultado) = sync_channel(1);
        guardian.send(guardian::Pedido(respuesta)).map_err(|_| "el hilo que guarda ya no está".to_string())?;
        resultado.recv().map_err(|_| "el hilo que guarda se detuvo".to_string())?
    }
}

/// Lo guardado que sirve para esta sesión. Si no sirve se avisa y se lee el disco.
fn leer_guardadas(opciones: &Opciones, avisos: &mut Vec<String>) -> Vec<Lectura> {
    let Some(ruta) = &opciones.archivo else {
        return Vec::new();
    };
    match almacen::leer(ruta) {
        Ok(Some(guardado)) if guardado.separador == opciones.separador => guardado.volumenes,
        Ok(Some(_)) => {
            avisos.push(format!("{} es de otro sistema; se ignora", ruta.display()));
            Vec::new()
        }
        Ok(None) => Vec::new(),
        Err(e) => {
            avisos.push(format!("no se pudo usar el índice guardado {}: {e}", ruta.display()));
            Vec::new()
        }
    }
}

/// Un hilo que entró en pánico no debe dejar el catálogo inservible.
fn bloquear(catalogo: &Mutex<Catalogo>) -> std::sync::MutexGuard<'_, Catalogo> {
    catalogo.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod pruebas;
