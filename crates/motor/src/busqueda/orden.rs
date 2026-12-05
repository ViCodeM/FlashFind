//! Cómo se ordenan los resultados. Cada orden se reduce a una clave numérica:
//! comparar números es mucho más rápido que comparar textos.

use memchr::memmem;
use rayon::prelude::*;

use crate::indice::{IdEntrada, Indice};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orden {
    /// Lo que más se parece a lo escrito, primero.
    #[default]
    Relevancia,
    Nombre,
    Ruta,
    Tamano,
    Fecha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direccion {
    #[default]
    Ascendente,
    Descendente,
}

pub(super) struct Clave<'a> {
    pub indice: &'a Indice,
    pub orden: Orden,
    pub aguja: Option<&'a [u8]>,
    pub minusculas: bool,
}

impl Clave<'_> {
    fn de(&self, id: IdEntrada) -> (u64, u64) {
        let i = id as usize;
        let nombre = self.indice.rango_nombre[i] as u64;
        match self.orden {
            Orden::Relevancia if self.aguja.is_none() => (0, nombre),
            Orden::Relevancia => {
                let texto = self.indice.nombre_en(id, self.minusculas).as_bytes();
                let largo = texto.len().min(u32::MAX as usize) as u64;
                ((puntaje(texto, self.aguja) << 32) | largo, nombre)
            }
            Orden::Nombre => (nombre, 0),
            Orden::Ruta => (id as u64, 0),
            Orden::Tamano => (self.indice.tamano[i], nombre),
            // Voltear el bit de signo deja los i64 en orden como u64.
            Orden::Fecha => ((self.indice.modificado[i] as u64) ^ (1 << 63), nombre),
        }
    }
}

/// 0 igual (o igual sin extensión), 1 empieza así, 2 empieza una palabra,
/// 3 está en medio.
fn puntaje(nombre: &[u8], aguja: Option<&[u8]>) -> u64 {
    let Some(aguja) = aguja.filter(|a| !a.is_empty()) else {
        return 0;
    };
    let sin_extension = nombre.iter().rposition(|&b| b == b'.').map_or(nombre, |p| &nombre[..p]);
    if nombre == aguja || sin_extension == aguja {
        return 0;
    }
    if nombre.starts_with(aguja) {
        return 1;
    }
    match memmem::find(nombre, aguja) {
        Some(p) if !nombre[p - 1].is_ascii_alphanumeric() => 2,
        _ => 3,
    }
}

/// Ordena solo lo necesario para la página pedida y la devuelve.
pub(super) fn pagina(
    ids: Vec<IdEntrada>,
    clave: &Clave,
    direccion: Direccion,
    desde: usize,
    cuantos: usize,
) -> Vec<IdEntrada> {
    let fin = desde.saturating_add(cuantos).min(ids.len());
    if desde >= fin {
        return Vec::new();
    }
    let voltear = direccion == Direccion::Descendente;
    let mut con_clave: Vec<((u64, u64), IdEntrada)> = ids
        .into_par_iter()
        .map(|id| {
            let (a, b) = clave.de(id);
            (if voltear { (!a, !b) } else { (a, b) }, id)
        })
        .collect();
    if fin < con_clave.len() {
        con_clave.select_nth_unstable(fin);
        con_clave.truncate(fin);
    }
    con_clave.par_sort_unstable();
    con_clave[desde..fin].iter().map(|&(_, id)| id).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn puntaje_de_relevancia() {
        let a = Some(b"informe".as_slice());
        assert_eq!(puntaje(b"informe", a), 0);
        assert_eq!(puntaje(b"informe.pdf", a), 0);
        assert_eq!(puntaje(b"informe final.pdf", a), 1);
        assert_eq!(puntaje(b"mi informe.pdf", a), 2);
        assert_eq!(puntaje(b"preinforme.pdf", a), 3);
        assert_eq!(puntaje(b"x", None), 0);
    }
}
