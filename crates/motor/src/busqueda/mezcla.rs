//! Junta en una sola página lo que coincidió en la base y en la capa de
//! cambios. La base ya llega ordenada; la capa es pequeña y se ordena aquí.
//! Para compararlas se usan los textos de verdad (nombre y partes de la
//! ruta), que dan el mismo orden que las claves numéricas de la base.

use std::cmp::Ordering;

use super::orden::{Criterio, Direccion, Orden};
use crate::indice::{Entradas, IdEntrada, Indice};
use crate::minusculas::Nombre;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Clave<'a> {
    numero: u64,
    /// El nombre, o cada parte de la ruta.
    textos: Vec<Nombre<'a>>,
}

fn clave<'a>(indice: &'a Indice, criterio: &Criterio, id: IdEntrada, espacio: &mut String) -> Clave<'a> {
    let textos = match criterio.orden {
        Orden::Ruta => indice.partes_de_ruta(id).into_iter().map(Nombre).collect(),
        _ => vec![Nombre(indice.nombre(id))],
    };
    Clave { numero: criterio.numero(indice, id, espacio), textos }
}

/// `de_base` ya viene ordenado y trae al menos `desde + cuantos` (o todos);
/// `de_capa` llega en cualquier orden.
pub(super) fn pagina(
    indice: &Indice,
    criterio: &Criterio,
    de_base: &[IdEntrada],
    de_capa: Vec<IdEntrada>,
    desde: usize,
    cuantos: usize,
) -> Vec<IdEntrada> {
    let comparar = |a: &Clave, b: &Clave| match criterio.direccion {
        Direccion::Ascendente => a.cmp(b),
        Direccion::Descendente => b.cmp(a),
    };
    let mut espacio = String::new();
    let mut capa: Vec<(Clave, IdEntrada)> =
        de_capa.into_iter().map(|id| (clave(indice, criterio, id, &mut espacio), id)).collect();
    capa.sort_unstable_by(|a, b| comparar(&a.0, &b.0));

    let fin = desde.saturating_add(cuantos);
    let mut juntos = Vec::with_capacity(fin.min(de_base.len() + capa.len()));
    let mut base = de_base.iter().map(|&id| (clave(indice, criterio, id, &mut espacio), id)).peekable();
    let mut capa = capa.into_iter().peekable();
    while juntos.len() < fin {
        let toma_base = match (base.peek(), capa.peek()) {
            (Some(b), Some(c)) => comparar(&b.0, &c.0) != Ordering::Greater,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        let siguiente = if toma_base { base.next() } else { capa.next() };
        juntos.extend(siguiente.map(|(_, id)| id));
    }
    juntos.into_iter().skip(desde).collect()
}
