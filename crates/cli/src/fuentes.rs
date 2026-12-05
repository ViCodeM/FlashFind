//! Elige la fuente para cada destino: es el único lugar que conoce las
//! implementaciones concretas.

use std::fmt;
use std::time::Instant;

use flashfind_dominio::{ErrorFuente, FuenteVolumen};
use flashfind_fuente_recorrido::FuenteRecorrido;
use flashfind_motor::ConstructorIndice;

use crate::argumentos::TipoFuente;
use crate::formato;

pub struct Carga {
    fuente: &'static str,
    entradas: usize,
    segundos: std::time::Duration,
    aviso: Option<String>,
}

impl fmt::Display for Carga {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} entradas por {} en {}", formato::miles(self.entradas as u64), self.fuente, formato::duracion(self.segundos))?;
        if let Some(aviso) = &self.aviso {
            write!(f, " ({aviso})")?;
        }
        Ok(())
    }
}

pub fn cargar(constructor: &mut ConstructorIndice, destino: &str, tipo: TipoFuente) -> Result<Carga, ErrorFuente> {
    let letra = letra_de_unidad(destino);
    match (tipo, letra) {
        (TipoFuente::Recorrido, _) | (TipoFuente::Auto, None) => por_recorrido(constructor, destino, None),
        (TipoFuente::Ntfs, Some(l)) => por_mft(constructor, l),
        (TipoFuente::Ntfs, None) => Err(ErrorFuente::NoSoportado(destino.into(), "la MFT solo se lee de una unidad entera, p. ej. C:".into())),
        (TipoFuente::Auto, Some(l)) => por_mft(constructor, l).or_else(|e| match e {
            ErrorFuente::SinPermiso(_) | ErrorFuente::NoSoportado(..) => {
                por_recorrido(constructor, &format!("{l}:\\"), Some(format!("sin MFT: {e}")))
            }
            otro => Err(otro),
        }),
    }
}

/// `C`, `C:` o `C:\` → `C`. En Linux no hay unidades.
fn letra_de_unidad(destino: &str) -> Option<char> {
    if !cfg!(windows) {
        return None;
    }
    let mut letras = destino.trim_end_matches(['\\', '/']).chars();
    match (letras.next(), letras.next(), letras.next()) {
        (Some(l), None, None) | (Some(l), Some(':'), None) if l.is_ascii_alphabetic() => Some(l),
        _ => None,
    }
}

fn medir(
    constructor: &mut ConstructorIndice,
    fuente: &dyn FuenteVolumen,
    nombre: &'static str,
    aviso: Option<String>,
) -> Result<Carga, ErrorFuente> {
    let (antes, inicio) = (constructor.len(), Instant::now());
    constructor.cargar(fuente)?;
    Ok(Carga { fuente: nombre, entradas: constructor.len() - antes, segundos: inicio.elapsed(), aviso })
}

fn por_recorrido(constructor: &mut ConstructorIndice, ruta: &str, aviso: Option<String>) -> Result<Carga, ErrorFuente> {
    let fuente = FuenteRecorrido::nueva(ruta);
    let mut carga = medir(constructor, &fuente, "recorrido de carpetas", aviso)?;
    let sin_acceso = fuente.carpetas_sin_acceso();
    if sin_acceso > 0 {
        let nota = format!("{} carpetas sin permiso", formato::miles(sin_acceso as u64));
        carga.aviso = Some(carga.aviso.map_or(nota.clone(), |a| format!("{a}; {nota}")));
    }
    Ok(carga)
}

#[cfg(windows)]
fn por_mft(constructor: &mut ConstructorIndice, letra: char) -> Result<Carga, ErrorFuente> {
    medir(constructor, &flashfind_fuente_ntfs::FuenteNtfs::nueva(letra), "MFT", None)
}

#[cfg(not(windows))]
fn por_mft(_: &mut ConstructorIndice, letra: char) -> Result<Carga, ErrorFuente> {
    Err(ErrorFuente::NoSoportado(format!("{letra}:"), "la MFT solo existe en Windows".into()))
}

#[cfg(all(test, windows))]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_unidades() {
        assert_eq!(letra_de_unidad("C:"), Some('C'));
        assert_eq!(letra_de_unidad("d"), Some('d'));
        assert_eq!(letra_de_unidad(r"E:\"), Some('E'));
        assert_eq!(letra_de_unidad(r"C:\Dev"), None);
        assert_eq!(letra_de_unidad("1:"), None);
    }
}
