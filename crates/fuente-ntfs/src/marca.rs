//! La marca con la que se retoma un volumen NTFS: qué diario USN era y por
//! dónde iba. Con eso, al abrir de nuevo se leen solo los cambios desde ahí
//! en vez de toda la MFT.

use crate::ensamblador::{DESPLAZAMIENTO_ENLACE, Enlaces};

/// Cambia si cambia el formato, para no leer una marca vieja como nueva.
const VERSION: u8 = 1;
const LARGO: usize = 17;
const MASCARA_REGISTRO: u64 = (1 << DESPLAZAMIENTO_ENLACE) - 1;

/// Identificador del diario y USN desde el que leer lo que pase a partir de ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PosicionDiario {
    pub diario: u64,
    pub siguiente: i64,
}

/// Cómo está el diario ahora: dónde va y desde dónde todavía guarda cambios.
#[derive(Debug, Clone, Copy)]
pub struct EstadoDiario {
    pub actual: PosicionDiario,
    /// El cambio más viejo que Windows aún conserva.
    pub primero: i64,
}

pub fn codificar(posicion: PosicionDiario) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(LARGO);
    bytes.push(VERSION);
    bytes.extend_from_slice(&posicion.diario.to_le_bytes());
    bytes.extend_from_slice(&posicion.siguiente.to_le_bytes());
    bytes
}

pub fn decodificar(bytes: &[u8]) -> Option<PosicionDiario> {
    if bytes.len() != LARGO || bytes[0] != VERSION {
        return None;
    }
    let diario = u64::from_le_bytes(bytes[1..9].try_into().ok()?);
    let siguiente = i64::from_le_bytes(bytes[9..17].try_into().ok()?);
    Some(PosicionDiario { diario, siguiente })
}

/// Por qué no se puede seguir desde `marca` con el diario como está ahora.
pub fn impedimento(marca: PosicionDiario, ahora: &EstadoDiario) -> Option<&'static str> {
    if marca.diario != ahora.actual.diario {
        return Some("el diario de cambios se volvió a crear (formateo o reparación)");
    }
    if marca.siguiente < ahora.primero {
        return Some("el diario ya borró los cambios desde la última vez");
    }
    if marca.siguiente > ahora.actual.siguiente {
        return Some("la marca guardada va adelante del diario");
    }
    None
}

/// Cuántos nombres (enlaces duros) tenía cada registro, según las claves
/// que se habían entregado: un registro con la clave `n | 2 << 48` tenía 3.
pub fn enlaces_de(claves: &mut dyn Iterator<Item = u64>) -> Enlaces {
    let mut enlaces = Enlaces::new();
    for clave in claves {
        let indice = (clave >> DESPLAZAMIENTO_ENLACE) as usize;
        if indice > 0 {
            let cuantos = enlaces.entry(clave & MASCARA_REGISTRO).or_insert(1);
            *cuantos = (*cuantos).max(indice + 1);
        }
    }
    enlaces
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AQUI: PosicionDiario = PosicionDiario { diario: 7, siguiente: 5_000 };

    fn estado(diario: u64, primero: i64, siguiente: i64) -> EstadoDiario {
        EstadoDiario { actual: PosicionDiario { diario, siguiente }, primero }
    }

    #[test]
    fn la_marca_va_y_vuelve() {
        assert_eq!(decodificar(&codificar(AQUI)), Some(AQUI));
    }

    #[test]
    fn una_marca_rota_o_de_otra_version_no_se_usa() {
        let mut bytes = codificar(AQUI);
        assert_eq!(decodificar(&bytes[..10]), None);
        bytes[0] = VERSION + 1;
        assert_eq!(decodificar(&bytes), None);
    }

    #[test]
    fn solo_se_sigue_si_el_diario_aun_tiene_los_cambios() {
        assert_eq!(impedimento(AQUI, &estado(7, 1_000, 9_000)), None);
        assert_eq!(impedimento(AQUI, &estado(7, 5_000, 5_000)), None, "nada cambió desde la marca");
        assert!(impedimento(AQUI, &estado(8, 1_000, 9_000)).is_some(), "otro diario");
        assert!(impedimento(AQUI, &estado(7, 5_001, 9_000)).is_some(), "ya borró cambios que faltan");
        assert!(impedimento(AQUI, &estado(7, 1_000, 4_000)).is_some(), "marca de otro disco o del futuro");
    }

    #[test]
    fn cuenta_los_enlaces_duros_por_registro() {
        let claves = [20, 20 | 1 << 48, 20 | 2 << 48, 30, 40 | 1 << 48, 40];
        let enlaces = enlaces_de(&mut claves.into_iter());
        assert_eq!(enlaces.get(&20), Some(&3));
        assert_eq!(enlaces.get(&40), Some(&2));
        assert_eq!(enlaces.get(&30), None, "con un solo nombre no se anota");
    }
}
