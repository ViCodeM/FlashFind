//! Qué carpeta de red es una ruta elegida: `\\servidor\carpeta` tal cual, o
//! una unidad de red (`Z:\algo`) con el nombre que tiene en la red, porque
//! el servicio no ve las letras que conectó el usuario.

use std::path::Path;

use windows_sys::Win32::NetworkManagement::WNet::WNetGetConnectionW;
use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;

/// `None` si no es de la red.
pub fn ruta_de_red(ruta: &Path) -> Option<String> {
    let texto = ruta.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    if texto.starts_with(r"\\") {
        return Some(texto);
    }
    let (unidad, resto) = texto.split_at_checked(2)?;
    if !unidad.ends_with(':') || !es_de_red(unidad) {
        return None;
    }
    Some(format!("{}{resto}", conexion_de(unidad)?))
}

/// Las unidades de red conectadas ahora: su letra y su carpeta en la red.
pub fn unidades_de_red() -> Vec<(char, String)> {
    let de_red = |letra: char| {
        let unidad = format!("{letra}:");
        if es_de_red(&unidad) { conexion_de(&unidad).map(|ruta| (letra, ruta)) } else { None }
    };
    super::unidades::presentes().into_iter().filter_map(de_red).collect()
}

fn es_de_red(unidad: &str) -> bool {
    let raiz = anchos(&format!("{unidad}\\"));
    // SAFETY: `raiz` termina en cero y vive durante la llamada.
    unsafe { GetDriveTypeW(raiz.as_ptr()) == DRIVE_REMOTE }
}

/// `Z:` → `\\servidor\carpeta`.
fn conexion_de(unidad: &str) -> Option<String> {
    let nombre = anchos(unidad);
    let mut remota = vec![0u16; 1024];
    let mut largo = remota.len() as u32;
    // SAFETY: `nombre` termina en cero; `remota` tiene `largo` lugares y vive durante la llamada.
    let error = unsafe { WNetGetConnectionW(nombre.as_ptr(), remota.as_mut_ptr(), &mut largo) };
    if error != 0 {
        return None;
    }
    let fin = remota.iter().position(|&c| c == 0).unwrap_or(remota.len());
    Some(String::from_utf16_lossy(&remota[..fin]).trim_end_matches('\\').to_string())
}

fn anchos(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_red_queda_igual_y_lo_local_no_es_de_la_red() {
        assert_eq!(ruta_de_red(Path::new(r"\\srv\Datos\")), Some(r"\\srv\Datos".into()));
        assert_eq!(ruta_de_red(Path::new(r"C:\Windows")), None);
        assert_eq!(ruta_de_red(Path::new("x")), None);
    }
}
