//! Cómo se ordenan los resultados. Cada orden se reduce a una clave numérica:
//! comparar números es mucho más rápido que comparar textos.

use memchr::memmem;
use rayon::prelude::*;

use super::filtro::Espacio;
use crate::indice::{Base, Entradas, IdEntrada};
use crate::minusculas::minusculas;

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
    /// `nombre` es un espacio de trabajo para pasarlo a minúsculas.
    pub fn numero<E: Entradas + ?Sized>(&self, entradas: &E, id: IdEntrada, nombre: &mut String) -> u64 {
        match self.orden {
            Orden::Relevancia if self.aguja.is_none() => 0,
            Orden::Relevancia => {
                let texto = self.texto(entradas.nombre(id), nombre);
                let largo = texto.len().min(u32::MAX as usize) as u64;
                (puntaje_con_frase(texto, self.frase, self.aguja) << 32) | largo
            }
            Orden::Nombre | Orden::Ruta => 0,
            Orden::Tamano => entradas.tamano(id),
            // Voltear el bit de signo deja los i64 en orden como u64.
            Orden::Fecha => (entradas.modificado(id) as u64) ^ (1 << 63),
        }
    }

    /// El nombre como se compara: en minúsculas (en `espacio`) o tal cual.
    fn texto<'t>(&self, nombre: &'t str, espacio: &'t mut String) -> &'t [u8] {
        if !self.minusculas {
            return nombre.as_bytes();
        }
        minusculas(nombre, espacio);
        espacio.as_bytes()
    }

    /// En la base todo se reduce a números: el orden por nombre ya está
    /// calculado y el id ya ordena por ruta.
    fn clave_en_base(&self, base: &Base, id: IdEntrada, espacio: &mut String) -> (u64, u64) {
        let nombre = base.rango_nombre[id as usize] as u64;
        match self.orden {
            Orden::Nombre => (nombre, 0),
            Orden::Ruta => (id as u64, 0),
            _ => (self.numero(base, id, espacio), nombre),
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

/// Lo que junta cada hilo mientras recorre la base.
struct Parte {
    /// Cuántas coincidieron (todas, no solo las que se guardan).
    total: usize,
    mejores: Vec<ConClave>,
    /// Espacio de trabajo, reutilizado en todo el tramo.
    espacio: Espacio,
    nombre: String,
    /// Hasta dónde llega la página: más que eso nunca se guarda.
    fin: usize,
    voltear: bool,
}

impl Parte {
    fn nueva(fin: usize, voltear: bool) -> Self {
        Self { total: 0, mejores: Vec::new(), espacio: Espacio::default(), nombre: String::new(), fin, voltear }
    }

    fn anotar(&mut self, (a, b): (u64, u64), id: IdEntrada) {
        self.total += 1;
        if self.fin == 0 {
            return;
        }
        self.mejores.push((if self.voltear { (!a, !b) } else { (a, b) }, id));
        self.recortar();
    }

    fn juntar(mut self, mut otra: Parte) -> Self {
        self.total += otra.total;
        self.mejores.append(&mut otra.mejores);
        self.recortar();
        self
    }

    /// Recortar de a poco cuesta más que dejar crecer un poco la lista.
    fn recortar(&mut self) {
        if self.mejores.len() >= 2 * self.fin.max(MINIMO_POR_HILO) {
            quedarse_con_las_primeras(&mut self.mejores, self.fin);
        }
    }
}

/// Recorre toda la base en paralelo: cuenta lo que coincide y se queda solo
/// con las mejores `desde + cuantos`, sin juntar nunca la lista de todas
/// (con una letra serían cientos de miles: memoria que se pide y se suelta
/// en cada tecla). Devuelve el total y la página ya ordenada.
pub(super) fn pagina_de_base(
    base: &Base,
    criterio: &Criterio,
    coincide: impl Fn(IdEntrada, &mut Espacio) -> bool + Sync,
    desde: usize,
    cuantos: usize,
) -> (usize, Vec<IdEntrada>) {
    let fin = desde.saturating_add(cuantos);
    let voltear = criterio.direccion == Direccion::Descendente;
    let nueva = || Parte::nueva(fin, voltear);
    let mut parte = (0..base.len() as IdEntrada)
        .into_par_iter()
        .with_min_len(MINIMO_POR_HILO)
        .fold(nueva, |mut parte, id| {
            if coincide(id, &mut parte.espacio) {
                let clave = criterio.clave_en_base(base, id, &mut parte.nombre);
                parte.anotar(clave, id);
            }
            parte
        })
        .reduce(nueva, Parte::juntar);
    quedarse_con_las_primeras(&mut parte.mejores, fin);
    parte.mejores.sort_unstable();
    let ids = parte.mejores.iter().skip(desde).map(|&(_, id)| id).collect();
    (parte.total, ids)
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

    /// Con una letra coinciden cientos de miles: cada hilo cuenta todas
    /// pero nunca guarda más que lo que puede salir en la página.
    #[test]
    fn cuenta_todo_pero_no_guarda_todo() {
        let mut parte = Parte::nueva(50, false);
        for id in 0..200_000u32 {
            parte.anotar((u64::from(id % 977), 0), id);
            assert!(parte.mejores.len() < 2 * MINIMO_POR_HILO, "creció a {}", parte.mejores.len());
        }
        assert_eq!(parte.total, 200_000);
        let sin_pagina = Parte::nueva(0, false).juntar(Parte::nueva(0, false));
        assert!(sin_pagina.mejores.is_empty());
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
