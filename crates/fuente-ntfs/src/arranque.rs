//! Sector de arranque de NTFS: dónde está la MFT y de qué tamaño son sus registros.

use crate::bytes::{u8_en, u16_en, u64_en};

pub const BYTES_ARRANQUE: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometria {
    pub bytes_por_sector: u64,
    pub bytes_por_cluster: u64,
    pub inicio_mft: u64,
    pub bytes_por_registro: u64,
}

/// `None` si el sector no es de un volumen NTFS sano.
pub fn leer_arranque(sector: &[u8]) -> Option<Geometria> {
    if sector.get(3..11)? != b"NTFS    " {
        return None;
    }
    let bytes_por_sector = u16_en(sector, 0x0B)? as u64;
    let sectores_por_cluster = u8_en(sector, 0x0D)? as u64;
    let bytes_por_cluster = bytes_por_sector * sectores_por_cluster;
    let lcn_mft = u64_en(sector, 0x30)?;
    // Positivo: clusters por registro. Negativo: el registro mide 2^-n bytes.
    let por_registro = u8_en(sector, 0x40)? as i8;
    let bytes_por_registro = if por_registro < 0 {
        1u64.checked_shl((-(por_registro as i32)) as u32)?
    } else {
        por_registro as u64 * bytes_por_cluster
    };
    if bytes_por_sector < 256 || bytes_por_cluster == 0 || bytes_por_registro < 256 {
        return None;
    }
    Some(Geometria {
        bytes_por_sector,
        bytes_por_cluster,
        inicio_mft: lcn_mft.checked_mul(bytes_por_cluster)?,
        bytes_por_registro,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sector_de_prueba() -> Vec<u8> {
        let mut s = vec![0u8; BYTES_ARRANQUE];
        s[3..11].copy_from_slice(b"NTFS    ");
        s[0x0B..0x0D].copy_from_slice(&512u16.to_le_bytes());
        s[0x0D] = 8;
        s[0x30..0x38].copy_from_slice(&786_432u64.to_le_bytes());
        s[0x40] = (-10i8) as u8;
        s
    }

    #[test]
    fn geometria_tipica() {
        let g = leer_arranque(&sector_de_prueba()).unwrap();
        assert_eq!(g.bytes_por_cluster, 4096);
        assert_eq!(g.bytes_por_registro, 1024);
        assert_eq!(g.inicio_mft, 786_432 * 4096);
    }

    #[test]
    fn no_ntfs() {
        let mut s = sector_de_prueba();
        s[3..11].copy_from_slice(b"EXFAT   ");
        assert_eq!(leer_arranque(&s), None);
        assert_eq!(leer_arranque(&[0u8; 10]), None);
    }
}
