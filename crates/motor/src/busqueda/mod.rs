//! Búsqueda: filtra todo el índice en paralelo y ordena solo la página que se ve.

mod filtro;
mod orden;

use flashfind_dominio::{Consulta, ErrorConsulta, OpcionesBusqueda};
use rayon::prelude::*;

use crate::indice::{IdEntrada, Indice};
use filtro::Filtro;
pub use orden::{Direccion, Orden};

#[derive(Debug, Clone, Copy)]
pub struct Peticion<'a> {
    pub consulta: &'a Consulta,
    pub opciones: OpcionesBusqueda,
    pub orden: Orden,
    pub direccion: Direccion,
    /// Primer resultado de la página (0 = desde el principio).
    pub desde: usize,
    pub cuantos: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resultados {
    /// Cuántas entradas cumplen la consulta en total.
    pub total: usize,
    /// Solo la página pedida, ya ordenada.
    pub ids: Vec<IdEntrada>,
}

pub fn buscar(indice: &Indice, peticion: &Peticion) -> Result<Resultados, ErrorConsulta> {
    let filtro = Filtro::compilar(peticion.consulta, peticion.opciones, indice.separador())?;
    let coinciden: Vec<IdEntrada> = (0..indice.len() as IdEntrada)
        .into_par_iter()
        .map_init(String::new, |ruta, id| filtro.coincide(indice, id, ruta).then_some(id))
        .flatten()
        .collect();

    let total = coinciden.len();
    let clave = orden::Clave {
        indice,
        orden: peticion.orden,
        aguja: filtro.aguja_principal(),
        minusculas: filtro.en_minusculas(),
    };
    let ids = orden::pagina(coinciden, &clave, peticion.direccion, peticion.desde, peticion.cuantos);
    Ok(Resultados { total, ids })
}

#[cfg(test)]
mod pruebas;
