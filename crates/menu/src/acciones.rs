//! Qué ofrece el menú: los mismos textos y banderas que el menú clásico
//! (instalador\flashfind.iss), para que los dos hagan lo mismo.

use windows::core::GUID;

/// Sobre una carpeta, una unidad o el fondo de una carpeta abierta.
pub const CARPETA: GUID = GUID::from_u128(0x8140c6ac_81f1_4018_a19b_215920115be8);
/// Sobre un archivo.
pub const ARCHIVO: GUID = GUID::from_u128(0xc72fd986_fcaf_49ab_84fa_9e762f4121ee);

/// Un texto del menú y la bandera con que se abre la ventana.
pub type Accion = (&'static str, &'static str);

pub const BUSCAR_AQUI: Accion = ("Buscar aquí con FlashFind", "--buscar-en");
pub const TITULO_DE_ARCHIVO: &str = "Buscar con FlashFind";

pub const DE_ARCHIVO: [Accion; 4] = [
    ("En su carpeta", "--su-carpeta"),
    ("Con el mismo nombre", "--mismo-nombre"),
    ("Del mismo tipo", "--mismo-tipo"),
    ("Duplicados (mismo nombre y tamaño)", "--duplicados"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clase {
    Carpeta,
    Archivo,
}

impl Clase {
    pub fn de(guid: GUID) -> Option<Self> {
        match guid {
            CARPETA => Some(Self::Carpeta),
            ARCHIVO => Some(Self::Archivo),
            _ => None,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_clase_por_su_guid() {
        assert_eq!(Clase::de(CARPETA), Some(Clase::Carpeta));
        assert_eq!(Clase::de(ARCHIVO), Some(Clase::Archivo));
        assert_eq!(Clase::de(GUID::zeroed()), None);
    }

    #[test]
    fn las_banderas_son_las_de_la_ventana() {
        let todas: Vec<&str> = DE_ARCHIVO.iter().map(|a| a.1).collect();
        assert_eq!(
            todas,
            ["--su-carpeta", "--mismo-nombre", "--mismo-tipo", "--duplicados"]
        );
        assert_eq!(BUSCAR_AQUI.1, "--buscar-en");
    }
}
