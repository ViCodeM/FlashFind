//! Búsqueda: filtra todo el índice en paralelo y ordena solo la página que se ve.
//! Nunca junta la lista de todo lo que coincide: solo cuenta y guarda lo que
//! puede salir en la página.

mod filtro;
mod mezcla;
mod orden;

use crate::indice::{IdEntrada, Indice};
use filtro::Filtro;
use flashfind_dominio::{Consulta, ErrorConsulta, OpcionesBusqueda};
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
    let criterio = orden::Criterio {
        orden: peticion.orden,
        direccion: peticion.direccion,
        aguja: filtro.aguja_principal(),
        frase: filtro.frase(),
        minusculas: filtro.en_minusculas(),
    };
    let mut espacio = filtro::Espacio::default();
    let de_capa: Vec<IdEntrada> = indice.capa_ids().filter(|&id| filtro.coincide(indice, id, &mut espacio)).collect();
    let coincide = |id, espacio: &mut filtro::Espacio| !capa.quitado(id) && filtro.coincide(base, id, espacio);

    let (total, ids) = if de_capa.is_empty() {
        orden::pagina_de_base(base, &criterio, coincide, peticion.desde, peticion.cuantos)
    } else {
        // La capa puede meterse en cualquier parte: de la base hacen falta
        // todas las que podrían quedar hasta el final de la página.
        let fin = peticion.desde.saturating_add(peticion.cuantos);
        let (de_base, primeros_de_base) = orden::pagina_de_base(base, &criterio, coincide, 0, fin);
        let total = de_base + de_capa.len();
        (total, mezcla::pagina(indice, &criterio, &primeros_de_base, de_capa, peticion.desde, peticion.cuantos))
    };
    Ok(Resultados { total, ids })
}

#[cfg(test)]
mod pruebas;
