//! Búsqueda: filtra todo el índice en paralelo y ordena solo la página que se ve.

mod filtro;
mod mezcla;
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
    let (base, capa) = (&*indice.base, &indice.capa);
    let de_base: Vec<IdEntrada> = (0..base.len() as IdEntrada)
        .into_par_iter()
        .map_init(String::new, |ruta, id| (!capa.quitado(id) && filtro.coincide(base, id, ruta)).then_some(id))
        .flatten()
        .collect();
    let mut ruta = String::new();
    let de_capa: Vec<IdEntrada> = indice.capa_ids().filter(|&id| filtro.coincide(indice, id, &mut ruta)).collect();

    let total = de_base.len() + de_capa.len();
    let criterio = orden::Criterio {
        orden: peticion.orden,
        direccion: peticion.direccion,
        aguja: filtro.aguja_principal(),
        frase: filtro.frase(),
        minusculas: filtro.en_minusculas(),
    };
    let ids = if de_capa.is_empty() {
        orden::pagina(de_base, base, &criterio, peticion.desde, peticion.cuantos)
    } else {
        let fin = peticion.desde.saturating_add(peticion.cuantos);
        let primeros_de_base = orden::pagina(de_base, base, &criterio, 0, fin);
        mezcla::pagina(indice, &criterio, &primeros_de_base, de_capa, peticion.desde, peticion.cuantos)
    };
    Ok(Resultados { total, ids })
}

#[cfg(test)]
mod pruebas;
