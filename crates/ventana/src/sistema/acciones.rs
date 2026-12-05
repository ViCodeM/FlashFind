//! Lo que se hace con un archivo elegido. Cada acción devuelve el motivo si
//! falla, para mostrarlo en la barra.

use std::path::Path;

/// Lo abre con su programa (como doble clic en el Explorador).
pub fn abrir(ruta: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verbo: Vec<u16> = "open".encode_utf16().chain([0]).collect();
        let ancho: Vec<u16> = ruta.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        // SAFETY: las cadenas terminan en cero y viven durante la llamada.
        let codigo = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verbo.as_ptr(),
                ancho.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute devuelve más de 32 si salió bien.
        if codigo as isize > 32 {
            return Ok(());
        }
        Err(format!("No se pudo abrir {}: {}", ruta.display(), std::io::Error::last_os_error()))
    }
    #[cfg(not(windows))]
    Err(format!("Abrir {} llega con la Fase 4", ruta.display()))
}

/// Abre su carpeta en el Explorador con el archivo ya elegido.
pub fn abrir_ubicacion(ruta: &Path) -> Result<(), String> {
    let error = |e: std::io::Error| format!("No se pudo abrir la carpeta de {}: {e}", ruta.display());
    let texto = ruta.to_str().ok_or_else(|| error(std::io::ErrorKind::InvalidInput.into()))?;
    if texto.contains('"') {
        // En Windows una ruta no lleva comillas: si las trae, no es una ruta.
        return Err(error(std::io::ErrorKind::InvalidInput.into()));
    }
    let mut explorador = std::process::Command::new("explorer.exe");
    // Se lanza directo, sin terminal de por medio; el Explorador quiere la
    // ruta entre comillas justo después de la coma.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::raw_arg(&mut explorador, format!("/select,\"{texto}\""));
    explorador.spawn().map(|_| ()).map_err(error)
}
