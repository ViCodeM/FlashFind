//! Decide con qué fuentes se lee cada destino: es el único lugar que conoce
//! las implementaciones concretas.

use std::sync::Arc;

use flashfind_fuente_recorrido::FuenteRecorrido;
use flashfind_indexador::{Candidata, Destino};

/// Qué fuentes se prueban.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TipoFuente {
    /// MFT si se puede (NTFS y administrador); si no, recorrido de carpetas.
    #[default]
    Auto,
    /// Solo MFT de NTFS.
    Ntfs,
    /// Solo recorrido de carpetas.
    Recorrido,
}

const MFT: &str = "MFT";
const RECORRIDO: &str = "recorrido de carpetas";

/// Las fuentes que se prueban, en orden, para un destino.
pub fn destino(nombre: &str, tipo: TipoFuente) -> Destino {
    let letra = letra_de_unidad(nombre);
    let mut candidatas = Vec::new();
    if let (TipoFuente::Auto | TipoFuente::Ntfs, Some(l)) = (tipo, letra) {
        candidatas.extend(por_mft(l));
    }
    if tipo != TipoFuente::Ntfs {
        let fuente = Arc::new(FuenteRecorrido::nueva(ruta_para_recorrer(nombre, letra)));
        candidatas.push(Candidata { tipo: RECORRIDO, fuente });
    }
    Destino { nombre: nombre.to_string(), candidatas }
}

/// Sin destinos pedidos: todas las unidades locales, como hace Everything.
pub fn todas_las_unidades() -> Vec<String> {
    crate::unidades::locales()
}

/// En Windows `C:` es «la carpeta actual en C», no la raíz: una unidad se
/// recorre siempre desde `C:\`.
fn ruta_para_recorrer(destino: &str, letra: Option<char>) -> String {
    letra.map_or_else(|| destino.to_string(), |l| format!("{l}:\\"))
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

#[cfg(windows)]
fn por_mft(letra: char) -> Option<Candidata> {
    Some(Candidata { tipo: MFT, fuente: Arc::new(flashfind_fuente_ntfs::FuenteNtfs::nueva(letra)) })
}

#[cfg(not(windows))]
fn por_mft(_: char) -> Option<Candidata> {
    None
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

    #[test]
    fn una_unidad_se_recorre_desde_su_raiz() {
        assert_eq!(ruta_para_recorrer("C:", letra_de_unidad("C:")), r"C:\");
        assert_eq!(ruta_para_recorrer("d", letra_de_unidad("d")), r"d:\");
        assert_eq!(ruta_para_recorrer(r"C:\Dev", letra_de_unidad(r"C:\Dev")), r"C:\Dev");
    }

    fn tipos(destino: &Destino) -> Vec<&'static str> {
        destino.candidatas.iter().map(|c| c.tipo).collect()
    }

    #[test]
    fn una_unidad_prueba_la_mft_y_luego_el_recorrido() {
        assert_eq!(tipos(&destino("C:", TipoFuente::Auto)), [MFT, RECORRIDO]);
        assert_eq!(tipos(&destino("C:", TipoFuente::Ntfs)), [MFT]);
        assert_eq!(tipos(&destino("C:", TipoFuente::Recorrido)), [RECORRIDO]);
    }

    #[test]
    fn una_carpeta_solo_se_recorre() {
        assert_eq!(tipos(&destino(r"C:\Dev", TipoFuente::Auto)), [RECORRIDO]);
        assert!(tipos(&destino(r"C:\Dev", TipoFuente::Ntfs)).is_empty());
    }
}
