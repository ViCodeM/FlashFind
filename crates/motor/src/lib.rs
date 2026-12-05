//! Motor de FlashFind: guarda millones de entradas en columnas compactas y las
//! filtra en paralelo. No lee discos ni relojes: recibe entradas y consultas.

mod busqueda;
mod catalogo;
mod indice;
mod texto_en_bloque;

pub use busqueda::{Direccion, Orden, Peticion, Resultados, buscar};
pub use catalogo::{Catalogo, Guardado, Lectura, TODO_SIN_GUARDAR, VolumenId};
pub use indice::{Fila, IdEntrada, Indice};
