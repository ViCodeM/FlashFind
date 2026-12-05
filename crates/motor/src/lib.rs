//! Motor de FlashFind: guarda millones de entradas en columnas compactas y las
//! filtra en paralelo. No lee discos ni relojes: recibe entradas y consultas.

mod busqueda;
mod indice;
mod texto_en_bloque;

pub use busqueda::{Direccion, Orden, Peticion, Resultados, buscar};
pub use indice::{ConstructorIndice, Fila, IdEntrada, Indice};
