//! Cómo se ordenan los resultados. Cada orden se reduce a una clave numérica:
//! comparar números es mucho más rápido que comparar textos.

use memchr::memmem;
use rayon::prelude::*;

use crate::indice::{Base, Entradas, IdEntrada};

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

/// Cómo ordenar una búsqueda: lo que se pidió y lo que hace falta para medir
/// la relevancia.
#[derive(Clone, Copy)]
pub(super) struct Criterio<'a> {
    pub orden: Orden,
    pub direccion: Direccion,
    pub aguja: Option<&'a [u8]>,
    /// Varias palabras escritas, juntas con su espacio («visual studio»):
    /// lo que las tiene así, tal cual, va antes que lo que las tiene sueltas.
    pub frase: Option<&'a [u8]>,
    pub minusculas: bool,
}

impl Criterio<'_> {
    /// Lo que no es nombre ni ruta, reducido a un número que ordena igual.
    pub fn numero<E: Entradas + ?Sized>(&self, entradas: &E, id: IdEntrada) -> u64 {
        match self.orden {
            Orden::Relevancia if self.aguja.is_none() => 0,
            Orden::Relevancia => {
                let texto = entradas.nombre_en(id, self.minusculas).as_bytes();
                let largo = texto.len().min(u32::MAX as usize) as u64;
                (puntaje_con_frase(texto, self.frase, self.aguja) << 32) | largo
            }
            Orden::Nombre | Orden::Ruta => 0,
            Orden::Tamano => entradas.tamano(id),
            // Voltear el bit de signo deja los i64 en orden como u64.
            Orden::Fecha => (entradas.modificado(id) as u64) ^ (1 << 63),
        }
    }

    /// En la base todo se reduce a números: el orden por nombre ya está
    /// calculado y el id ya ordena por ruta.
    fn clave_en_base(&self, base: &Base, id: IdEntrada) -> (u64, u64) {
        let nombre = base.rango_nombre[id as usize] as u64;
        match self.orden {
            Orden::Nombre => (nombre, 0),
            Orden::Ruta => (id as u64, 0),
            _ => (self.numero(base, id), nombre),
        }
    }
}

/// 0 igual (o igual sin extensión), 1 empieza así, 2 empieza una palabra,
/// 3 está en medio.
pub(super) fn puntaje(nombre: &[u8], aguja: Option<&[u8]>) -> u64 {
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

/// Con varias palabras: 0 a 3 si el nombre tiene la frase entera (igual,
/// empieza, empieza una palabra, en medio); si solo tiene las palabras
/// sueltas, 4 a 7 según la primera.
pub(super) fn puntaje_con_frase(nombre: &[u8], frase: Option<&[u8]>, aguja: Option<&[u8]>) -> u64 {
    match frase {
        Some(frase) if memmem::find(nombre, frase).is_some() => puntaje(nombre, Some(frase)),
        Some(_) => 4 + puntaje(nombre, aguja),
        None => puntaje(nombre, aguja),
    }
}

type ConClave = ((u64, u64), IdEntrada);

/// Por debajo de esto no vale la pena recortar seguido.
const MINIMO_POR_HILO: usize = 1024;

/// Deja las `n` de clave más chica (sin ordenarlas).
fn quedarse_con_las_primeras(lista: &mut Vec<ConClave>, n: usize) {
    if n < lista.len() {
        lista.select_nth_unstable(n);
        lista.truncate(n);
    }
}

/// Ordena solo lo necesario para la página pedida (ids de la base) y la devuelve.
pub(super) fn pagina(
    ids: Vec<IdEntrada>,
    base: &Base,
    criterio: &Criterio,
    desde: usize,
    cuantos: usize,
) -> Vec<IdEntrada> {
    let fin = desde.saturating_add(cuantos).min(ids.len());
    if desde >= fin {
        return Vec::new();
    }
    let voltear = criterio.direccion == Direccion::Descendente;
    // Cada hilo se queda solo con las mejores `fin` mientras recorre: con una
    // letra (cientos de miles de resultados) no se arma una lista de todas.
    let tope = 2 * fin.max(MINIMO_POR_HILO);
    let mut con_clave: Vec<ConClave> = ids
        .into_par_iter()
        .fold(Vec::new, |mut parte, id| {
            let (a, b) = criterio.clave_en_base(base, id);
            parte.push((if voltear { (!a, !b) } else { (a, b) }, id));
            if parte.len() >= tope {
                quedarse_con_las_primeras(&mut parte, fin);
            }
            parte
        })
        .reduce(Vec::new, |mut a, mut b| {
            a.append(&mut b);
            if a.len() >= tope {
                quedarse_con_las_primeras(&mut a, fin);
            }
            a
        });
    quedarse_con_las_primeras(&mut con_clave, fin);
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

    #[test]
    fn la_frase_con_su_espacio_va_primero() {
        let (frase, aguja) = (Some(b"visual studio".as_slice()), Some(b"visual".as_slice()));
        let tal_cual = puntaje_con_frase(b"visual studio mpf", frase, aguja);
        let pegada = puntaje_con_frase(b"visualstudio", frase, aguja);
        let sueltas = puntaje_con_frase(b"studio de visual", frase, aguja);
        assert_eq!(puntaje_con_frase(b"visual studio", frase, aguja), 0);
        assert!(tal_cual < pegada && tal_cual < sueltas, "{tal_cual} {pegada} {sueltas}");
        assert_eq!(puntaje_con_frase(b"informe.pdf", None, Some(b"informe")), 0);
    }
}
