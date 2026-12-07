//! Lo que depende del sistema operativo y de este equipo: qué unidades hay,
//! con qué fuente se lee cada una y dónde se guarda el índice. Es el único
//! crate que conoce las fuentes concretas; los demás reciben puertos.

pub mod disco;
#[cfg(windows)]
pub mod expulsion;
mod fuentes;
pub mod rutas;
mod unidades;

pub use fuentes::{TipoFuente, destino, todas_las_unidades};
