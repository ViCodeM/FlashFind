//! Archivos de texto y código.

use std::io::Read;
use std::path::Path;

use super::Buscado;

/// Lo que se mira del principio para saber si es binario.
const MUESTRA: usize = 8 * 1024;

/// `None` si no se pudo leer o parece binario.
pub fn contiene(ruta: &Path, buscado: &Buscado) -> Option<bool> {
    let mut bytes = Vec::new();
    std::fs::File::open(ruta).ok()?.read_to_end(&mut bytes).ok()?;
    let texto = a_texto(&bytes)?;
    Some(buscado.en(&texto))
}

/// UTF-16 (con su marca) o UTF-8; `None` si trae ceros (binario).
fn a_texto(bytes: &[u8]) -> Option<String> {
    if let Some(resto) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Some(de_utf16(resto, u16::from_le_bytes));
    }
    if let Some(resto) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Some(de_utf16(resto, u16::from_be_bytes));
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes[..bytes.len().min(MUESTRA)].contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn de_utf16(bytes: &[u8], de: fn([u8; 2]) -> u16) -> String {
    let unidades: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|par| de(*par)).collect();
    String::from_utf16_lossy(&unidades)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn utf8_utf16_y_binario() {
        assert_eq!(a_texto(b"\xEF\xBB\xBFhola").as_deref(), Some("hola"));
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("año".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(a_texto(&utf16).as_deref(), Some("año"));
        assert_eq!(a_texto(b"MZ\0\0"), None);
    }
}
