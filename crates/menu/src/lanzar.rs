//! Abre la ventana de FlashFind con la ruta elegida en el Explorador.

use std::path::PathBuf;
use std::process::Command;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::UI::Shell::{IShellItemArray, SIGDN_FILESYSPATH};
use windows::core::Result;

/// `flashfind-ventana.exe`, en la misma carpeta que esta biblioteca.
pub fn programa() -> Option<PathBuf> {
    let mut letras = [0u16; 1024];
    let largo = unsafe { GetModuleFileNameW(Some(crate::modulo().into()), &mut letras) } as usize;
    if largo == 0 || largo >= letras.len() {
        return None;
    }
    let biblioteca = PathBuf::from(String::from_utf16_lossy(&letras[..largo]));
    Some(biblioteca.parent()?.join("flashfind-ventana.exe"))
}

/// La ruta del primer elemento elegido (con varios, manda el primero).
pub fn primera_ruta(elegidos: &IShellItemArray) -> Result<String> {
    unsafe {
        let elemento = elegidos.GetItemAt(0)?;
        let nombre = elemento.GetDisplayName(SIGDN_FILESYSPATH)?;
        let ruta = nombre.to_string();
        CoTaskMemFree(Some(nombre.0 as *const _));
        ruta.map_err(|_| E_FAIL.into())
    }
}

pub fn abrir(bandera: &str, ruta: &str) -> Result<()> {
    let programa = programa().ok_or(windows::core::Error::from(E_FAIL))?;
    Command::new(programa)
        .arg(bandera)
        .arg(ruta)
        .spawn()
        .map(drop)
        .map_err(|_| E_FAIL.into())
}
