//! Diario USN de NTFS: Windows anota ahí cada cambio. Este módulo solo
//! interpreta los bytes; pedirlos al sistema está en `win32`.

use crate::bytes::{u16_en, u32_en, u64_en};

const MOTIVO_BORRADO: u32 = 0x0000_0200;
const MOTIVO_NOMBRE_VIEJO: u32 = 0x0000_1000;
const VERSION_REGISTRO: u16 = 2;
const MASCARA_REGISTRO: u64 = 0x0000_FFFF_FFFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    /// Ya no existe.
    Borrar,
    /// Cambió algo (o es nuevo): hay que leer cómo quedó.
    Releer,
}

/// Lo que devuelve una lectura del diario: desde dónde seguir y qué registros
/// de la MFT cambiaron, cada uno una vez y con su último estado.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lote {
    pub siguiente: i64,
    pub acciones: Vec<(u64, Accion)>,
}

/// `datos` empieza con el USN siguiente (8 bytes) y sigue con registros V2.
pub fn leer_lote(datos: &[u8]) -> Option<Lote> {
    let siguiente = u64_en(datos, 0)? as i64;
    let mut acciones: Vec<(u64, Accion)> = Vec::new();
    let mut pos = 8;
    while let Some(largo) = u32_en(datos, pos).map(|l| l as usize) {
        if largo == 0 {
            break;
        }
        if let Some((registro, accion)) = leer_evento(datos.get(pos..pos + largo)?) {
            // El último evento de cada registro es el que cuenta.
            match acciones.iter_mut().find(|(r, _)| *r == registro) {
                Some(existente) => existente.1 = accion,
                None => acciones.push((registro, accion)),
            }
        }
        pos += largo;
    }
    Some(Lote { siguiente, acciones })
}

fn leer_evento(r: &[u8]) -> Option<(u64, Accion)> {
    if u16_en(r, 4)? != VERSION_REGISTRO {
        return None;
    }
    let registro = u64_en(r, 8)? & MASCARA_REGISTRO;
    let motivo = u32_en(r, 40)?;
    let accion = if motivo & MOTIVO_BORRADO != 0 {
        Accion::Borrar
    } else if motivo == MOTIVO_NOMBRE_VIEJO {
        // Llega otro evento con el nombre nuevo.
        return None;
    } else {
        Accion::Releer
    };
    Some((registro, accion))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn evento(registro: u64, motivo: u32) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0..4].copy_from_slice(&64u32.to_le_bytes());
        r[4..6].copy_from_slice(&2u16.to_le_bytes());
        r[8..16].copy_from_slice(&(registro | (7 << 48)).to_le_bytes());
        r[40..44].copy_from_slice(&motivo.to_le_bytes());
        r
    }

    fn lote(eventos: &[Vec<u8>]) -> Vec<u8> {
        let mut datos = 4242i64.to_le_bytes().to_vec();
        eventos.iter().for_each(|e| datos.extend(e));
        datos
    }

    #[test]
    fn junta_eventos_y_se_queda_con_el_ultimo() {
        const CREADO: u32 = 0x100;
        const CERRADO: u32 = 0x8000_0000;
        let datos = lote(&[
            evento(100, CREADO),
            evento(101, MOTIVO_NOMBRE_VIEJO),
            evento(100, CREADO | CERRADO),
            evento(102, MOTIVO_BORRADO | CERRADO),
            evento(103, CREADO),
            evento(103, MOTIVO_BORRADO | CERRADO),
        ]);
        let l = leer_lote(&datos).unwrap();
        assert_eq!(l.siguiente, 4242);
        assert_eq!(l.acciones, [(100, Accion::Releer), (102, Accion::Borrar), (103, Accion::Borrar)]);
    }

    #[test]
    fn sin_registros_o_cortado() {
        assert_eq!(leer_lote(&lote(&[])).unwrap().acciones, []);
        assert_eq!(leer_lote(&[1, 2]), None);
        let mut cortado = lote(&[evento(5, 0x100)]);
        cortado.truncate(30);
        assert_eq!(leer_lote(&cortado), None);
    }
}
