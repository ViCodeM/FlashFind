//! «Iniciar con Windows»: FlashFind en la lista de programas que arrancan al
//! entrar a la sesión (la de este usuario, sin pedir administrador).

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const ARRANQUE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALOR: &str = "FlashFind";

/// Si FlashFind arranca con Windows.
pub fn prendido() -> bool {
    leer(ARRANQUE, VALOR).is_some()
}

/// Prende o apaga el arranque con este mismo programa.
pub fn poner(prender: bool) -> Result<(), String> {
    if !prender {
        return borrar(ARRANQUE, VALOR);
    }
    let exe = std::env::current_exe().map_err(|e| format!("No se sabe dónde está FlashFind: {e}"))?;
    escribir(ARRANQUE, VALOR, &format!("\"{}\" {}", exe.display(), crate::orden::ESCONDIDO))
}

pub(crate) fn leer(clave: &str, valor: &str) -> Option<String> {
    let (clave, valor) = (ancho(clave), ancho(valor));
    let mut bytes: u32 = 0;
    // Primero se pregunta el tamaño (sin búfer) y después se lee.
    if consultar(&clave, &valor, std::ptr::null_mut(), &mut bytes) != ERROR_SUCCESS {
        return None;
    }
    let mut texto = vec![0u16; (bytes as usize).div_ceil(2)];
    if consultar(&clave, &valor, texto.as_mut_ptr().cast(), &mut bytes) != ERROR_SUCCESS {
        return None;
    }
    let fin = texto.iter().position(|c| *c == 0).unwrap_or(texto.len());
    Some(String::from_utf16_lossy(&texto[..fin]))
}

/// `datos` es nulo (solo el tamaño) o un búfer de `bytes` de largo.
fn consultar(clave: &[u16], valor: &[u16], datos: *mut std::ffi::c_void, bytes: &mut u32) -> u32 {
    // SAFETY: cadenas terminadas en cero; `datos` cumple lo de arriba.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            valor.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            datos,
            bytes,
        )
    }
}

fn escribir(clave: &str, valor: &str, texto: &str) -> Result<(), String> {
    let (clave, valor, datos) = (ancho(clave), ancho(valor), ancho(texto));
    // SAFETY: cadenas terminadas en cero; el tamaño incluye el cero final.
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            clave.as_ptr(),
            valor.as_ptr(),
            REG_SZ,
            datos.as_ptr().cast(),
            (datos.len() * 2) as u32,
        )
    };
    if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("Windows no dejó guardar el inicio (código {r})")) }
}

fn borrar(clave: &str, valor: &str) -> Result<(), String> {
    let (clave, valor) = (ancho(clave), ancho(valor));
    // SAFETY: cadenas terminadas en cero.
    let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, clave.as_ptr(), valor.as_ptr()) };
    // Si no estaba, ya está apagado.
    if r == ERROR_SUCCESS || r == windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!("Windows no dejó quitar el inicio (código {r})"))
    }
}

fn ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod pruebas {
    use windows_sys::Win32::System::Registry::RegDeleteTreeW;

    use super::*;

    /// Una clave propia de la prueba, fuera de la lista de arranque real.
    struct ClaveDePrueba(String);

    impl Drop for ClaveDePrueba {
        fn drop(&mut self) {
            let clave = ancho(&self.0);
            // SAFETY: solo se borra la clave que creó la prueba.
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, clave.as_ptr()) };
        }
    }

    #[test]
    fn se_guarda_se_lee_y_se_quita() {
        let prueba = ClaveDePrueba(format!(r"Software\FlashFind-Pruebas-{}", std::process::id()));
        assert_eq!(leer(&prueba.0, VALOR), None);
        escribir(&prueba.0, VALOR, r#""C:\Programas\FlashFind\flashfind.exe""#).unwrap();
        assert_eq!(leer(&prueba.0, VALOR).as_deref(), Some(r#""C:\Programas\FlashFind\flashfind.exe""#));
        borrar(&prueba.0, VALOR).unwrap();
        assert_eq!(leer(&prueba.0, VALOR), None);
        borrar(&prueba.0, VALOR).unwrap();
    }
}
