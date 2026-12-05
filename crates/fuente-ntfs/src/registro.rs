//! Un registro de la MFT (normalmente 1 KB): banderas, nombres, tamaño y fecha.

use crate::bytes::{u8_en, u16_en, u32_en, u64_en};
use crate::corridas::{Corrida, leer_corridas};

/// Las comprobaciones de fin de sector van cada 512 bytes, sea cual sea el sector real.
const PASO_FIRMA: usize = 512;
const MASCARA_REGISTRO: u64 = 0x0000_FFFF_FFFF_FFFF;
/// Diferencia entre 1601-01-01 (FILETIME) y 1970-01-01, en segundos.
const SEG_1601_A_1970: i64 = 11_644_473_600;

const ATR_INFORMACION: u32 = 0x10;
const ATR_LISTA: u32 = 0x20;
const ATR_NOMBRE: u32 = 0x30;
const ATR_DATOS: u32 = 0x80;
const ATR_FIN: u32 = 0xFFFF_FFFF;
const ESPACIO_DOS: u8 = 2;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RegistroMft {
    pub es_carpeta: bool,
    /// Registro base si este es una extensión; 0 si es base.
    pub base: u64,
    /// Tiene lista de atributos: parte de sus datos vive en extensiones.
    pub con_lista: bool,
    pub nombres: Vec<NombreMft>,
    pub tamano: Option<u64>,
    pub modificado: Option<i64>,
    /// Solo si se pidió: corridas del atributo de datos (para leer la MFT misma).
    pub corridas: Vec<Corrida>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NombreMft {
    pub padre: u64,
    pub nombre: String,
    /// Tamaño que guarda el nombre; se usa solo si no hay atributo de datos.
    pub tamano: u64,
}

/// Cómo llegan los bytes de comprobación al final de cada sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Firmas {
    /// Leído crudo del disco: deben estar y se corrigen; si no, está dañado.
    SinCorregir,
    /// Pedido a Windows: puede venir ya corregido.
    QuizaCorregidas,
}

/// Lee un registro en uso. `None` si está libre, no es un registro o está dañado.
/// Corrige en `datos` los bytes de comprobación de cada sector.
pub fn leer_registro(datos: &mut [u8], con_corridas: bool, firmas: Firmas) -> Option<RegistroMft> {
    if datos.get(0..4)? != b"FILE" {
        return None;
    }
    if !aplicar_firmas(datos) && firmas == Firmas::SinCorregir {
        return None;
    }
    let banderas = u16_en(datos, 0x16)?;
    if banderas & 0x01 == 0 {
        return None;
    }
    let mut registro = RegistroMft {
        es_carpeta: banderas & 0x02 != 0,
        base: u64_en(datos, 0x20)? & MASCARA_REGISTRO,
        ..Default::default()
    };
    let mut pos = u16_en(datos, 0x14)? as usize;
    while let Some(tipo) = u32_en(datos, pos) {
        let largo = u32_en(datos, pos + 4)? as usize;
        if tipo == ATR_FIN || largo == 0 {
            break;
        }
        let atributo = datos.get(pos..pos + largo)?;
        leer_atributo(&mut registro, tipo, atributo, con_corridas);
        pos += largo;
    }
    Some(registro)
}

/// Cada sector termina con el número de secuencia; el valor real está en el
/// arreglo de actualización. Si algún sector no lo tiene, no se toca nada y
/// se devuelve `false` (registro a medias, o ya corregido por Windows).
fn aplicar_firmas(datos: &mut [u8]) -> bool {
    let Some(cambios) = firmas_de(datos) else {
        return false;
    };
    for (fin_sector, original) in cambios {
        datos[fin_sector..fin_sector + 2].copy_from_slice(&original.to_le_bytes());
    }
    true
}

/// Posición y valor real de cada fin de sector, solo si todos traen la firma.
fn firmas_de(datos: &[u8]) -> Option<Vec<(usize, u16)>> {
    let inicio = u16_en(datos, 4)? as usize;
    let cantidad = u16_en(datos, 6)? as usize;
    let firma = u16_en(datos, inicio)?;
    (1..cantidad)
        .map(|i| {
            let fin_sector = i * PASO_FIRMA - 2;
            (u16_en(datos, fin_sector)? == firma).then_some((fin_sector, u16_en(datos, inicio + i * 2)?))
        })
        .collect()
}

fn leer_atributo(registro: &mut RegistroMft, tipo: u32, atributo: &[u8], con_corridas: bool) {
    let no_residente = u8_en(atributo, 8) == Some(1);
    let sin_nombre = u8_en(atributo, 9) == Some(0);
    match tipo {
        ATR_LISTA => registro.con_lista = true,
        ATR_INFORMACION if !no_residente => {
            registro.modificado = contenido(atributo).and_then(|c| u64_en(c, 0x08)).map(filetime_a_unix);
        }
        ATR_NOMBRE if !no_residente => {
            if let Some(nombre) = contenido(atributo).and_then(leer_nombre) {
                registro.nombres.push(nombre);
            }
        }
        ATR_DATOS if sin_nombre && no_residente => leer_datos_no_residentes(registro, atributo, con_corridas),
        ATR_DATOS if sin_nombre => registro.tamano = u32_en(atributo, 0x10).map(u64::from),
        _ => {}
    }
}

fn leer_datos_no_residentes(registro: &mut RegistroMft, atributo: &[u8], con_corridas: bool) {
    // Un atributo grande puede venir en trozos; el tamaño real está en el primero.
    if u64_en(atributo, 0x10) == Some(0) {
        registro.tamano = u64_en(atributo, 0x30);
    }
    if con_corridas && let Some(inicio) = u16_en(atributo, 0x20) {
        registro.corridas.extend(leer_corridas(atributo.get(inicio as usize..).unwrap_or_default()));
    }
}

fn contenido(atributo: &[u8]) -> Option<&[u8]> {
    let largo = u32_en(atributo, 0x10)? as usize;
    let inicio = u16_en(atributo, 0x14)? as usize;
    atributo.get(inicio..inicio + largo)
}

/// Los nombres cortos 8.3 (espacio DOS) se ignoran: son copias del largo.
fn leer_nombre(c: &[u8]) -> Option<NombreMft> {
    let largo = u8_en(c, 0x40)? as usize;
    if u8_en(c, 0x41)? == ESPACIO_DOS {
        return None;
    }
    let utf16: Vec<u16> =
        c.get(0x42..0x42 + largo * 2)?.as_chunks::<2>().0.iter().map(|&p| u16::from_le_bytes(p)).collect();
    Some(NombreMft {
        padre: u64_en(c, 0)? & MASCARA_REGISTRO,
        nombre: String::from_utf16_lossy(&utf16),
        tamano: u64_en(c, 0x30)?,
    })
}

fn filetime_a_unix(ft: u64) -> i64 {
    (ft / 10_000_000) as i64 - SEG_1601_A_1970
}

#[cfg(test)]
pub(crate) mod prueba {
    //! Arma registros de mentira con el mismo formato que NTFS.

    pub struct Atributo {
        pub tipo: u32,
        pub cuerpo: Vec<u8>,
    }

    pub fn nombre(padre: u64, texto: &str, espacio: u8) -> Atributo {
        let utf16: Vec<u16> = texto.encode_utf16().collect();
        let mut c = vec![0u8; 0x42];
        c[0..8].copy_from_slice(&(padre | (3 << 48)).to_le_bytes());
        c[0x30..0x38].copy_from_slice(&77u64.to_le_bytes());
        c[0x40] = utf16.len() as u8;
        c[0x41] = espacio;
        utf16.iter().for_each(|u| c.extend(u.to_le_bytes()));
        residente(0x30, &c)
    }

    pub fn informacion(filetime: u64) -> Atributo {
        let mut c = vec![0u8; 0x30];
        c[8..16].copy_from_slice(&filetime.to_le_bytes());
        residente(0x10, &c)
    }

    pub fn datos_residentes(largo: usize) -> Atributo {
        residente(0x80, &vec![1u8; largo])
    }

    pub fn datos_no_residentes(tamano: u64, corridas: &[u8]) -> Atributo {
        let mut a = vec![0u8; 0x40];
        a[8] = 1;
        a[0x20..0x22].copy_from_slice(&0x40u16.to_le_bytes());
        a[0x30..0x38].copy_from_slice(&tamano.to_le_bytes());
        a.extend_from_slice(corridas);
        a.push(0);
        Atributo { tipo: 0x80, cuerpo: a }
    }

    fn residente(tipo: u32, c: &[u8]) -> Atributo {
        let mut a = vec![0u8; 0x18];
        a[0x10..0x14].copy_from_slice(&(c.len() as u32).to_le_bytes());
        a[0x14..0x16].copy_from_slice(&0x18u16.to_le_bytes());
        a.extend_from_slice(c);
        Atributo { tipo, cuerpo: a }
    }

    /// Registro de 1024 bytes con sus firmas de sector puestas.
    pub fn registro(banderas: u16, base: u64, atributos: &[Atributo]) -> Vec<u8> {
        let mut r = vec![0u8; 1024];
        r[0..4].copy_from_slice(b"FILE");
        r[4..6].copy_from_slice(&0x30u16.to_le_bytes());
        r[6..8].copy_from_slice(&3u16.to_le_bytes());
        r[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
        r[0x16..0x18].copy_from_slice(&banderas.to_le_bytes());
        r[0x20..0x28].copy_from_slice(&base.to_le_bytes());
        let mut pos = 0x38;
        for a in atributos {
            let mut cuerpo = a.cuerpo.clone();
            cuerpo.resize(cuerpo.len().div_ceil(8) * 8, 0);
            cuerpo[0..4].copy_from_slice(&a.tipo.to_le_bytes());
            let largo = cuerpo.len() as u32;
            cuerpo[4..8].copy_from_slice(&largo.to_le_bytes());
            r[pos..pos + cuerpo.len()].copy_from_slice(&cuerpo);
            pos += cuerpo.len();
        }
        r[pos..pos + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        // Firma 0x0007; los valores reales de cada fin de sector van al arreglo.
        r[0x30..0x32].copy_from_slice(&7u16.to_le_bytes());
        for i in 1..3 {
            let fin = i * 512 - 2;
            let original = [r[fin], r[fin + 1]];
            r[0x30 + i * 2..0x32 + i * 2].copy_from_slice(&original);
            r[fin..fin + 2].copy_from_slice(&7u16.to_le_bytes());
        }
        r
    }
}

#[cfg(test)]
mod pruebas {
    use super::prueba::*;
    use super::*;

    // 2026-01-01 00:00:00 UTC
    const FT_2026: u64 = (1_767_225_600 + 11_644_473_600) * 10_000_000;

    #[test]
    fn archivo_con_nombre_largo_y_corto() {
        let mut r = registro(
            0x01,
            0,
            &[
                informacion(FT_2026),
                nombre(5, "INFORM~1.PDF", 2),
                nombre(5, "Informe año.pdf", 1),
                datos_no_residentes(123_456, &[0x11, 0x02, 0x10]),
            ],
        );
        let reg = leer_registro(&mut r, false, Firmas::SinCorregir).unwrap();
        assert!(!reg.es_carpeta);
        assert_eq!(reg.nombres.len(), 1);
        assert_eq!(reg.nombres[0].nombre, "Informe año.pdf");
        assert_eq!(reg.nombres[0].padre, 5);
        assert_eq!(reg.tamano, Some(123_456));
        assert_eq!(reg.modificado, Some(1_767_225_600));
        assert!(reg.corridas.is_empty());
    }

    #[test]
    fn carpeta_y_datos_residentes() {
        let mut r = registro(0x03, 0, &[nombre(5, "Dev", 1)]);
        assert!(leer_registro(&mut r, false, Firmas::SinCorregir).unwrap().es_carpeta);
        let mut r = registro(0x01, 0, &[nombre(5, "a.txt", 1), datos_residentes(10)]);
        assert_eq!(leer_registro(&mut r, false, Firmas::SinCorregir).unwrap().tamano, Some(10));
    }

    #[test]
    fn corridas_solo_si_se_piden() {
        let mut r = registro(0x01, 0, &[datos_no_residentes(4096, &[0x11, 0x02, 0x10])]);
        let reg = leer_registro(&mut r, true, Firmas::SinCorregir).unwrap();
        assert_eq!(reg.corridas, [Corrida { lcn: Some(0x10), clusters: 2 }]);
    }

    #[test]
    fn libre_o_danado_no_cuenta() {
        let mut libre = registro(0x00, 0, &[nombre(5, "x", 1)]);
        assert_eq!(leer_registro(&mut libre, false, Firmas::SinCorregir), None);

        let mut danado = registro(0x01, 0, &[nombre(5, "x", 1)]);
        danado[510] ^= 0xFF;
        assert_eq!(leer_registro(&mut danado, false, Firmas::SinCorregir), None);

        let mut basura = vec![0u8; 1024];
        assert_eq!(leer_registro(&mut basura, false, Firmas::SinCorregir), None);
    }

    #[test]
    fn registro_ya_corregido_por_windows() {
        let mut r = registro(0x01, 0, &[nombre(5, "corregido.txt", 1)]);
        let mut crudo = r.clone();
        assert!(leer_registro(&mut crudo, false, Firmas::SinCorregir).is_some());
        // `crudo` quedó corregido: así lo entrega FSCTL_GET_NTFS_FILE_RECORD.
        assert_eq!(leer_registro(&mut crudo.clone(), false, Firmas::SinCorregir), None);
        let reg = leer_registro(&mut crudo, false, Firmas::QuizaCorregidas).unwrap();
        assert_eq!(reg.nombres[0].nombre, "corregido.txt");
        assert!(leer_registro(&mut r, false, Firmas::QuizaCorregidas).is_some());
    }

    #[test]
    fn extension_conoce_su_base() {
        let mut r = registro(0x01, 42 | (9 << 48), &[datos_no_residentes(10, &[])]);
        assert_eq!(leer_registro(&mut r, false, Firmas::SinCorregir).unwrap().base, 42);
    }
}
