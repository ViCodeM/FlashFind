//! Lo que se hace con un archivo elegido. Cada acción devuelve el motivo si
//! falla, para mostrarlo en la barra.

use std::path::Path;

/// Hace `trabajo` en un hilo aparte, con COM listo, y avisa al terminar.
///
/// Abrir o mandar a la papelera le pide a Windows algo que, con archivos de
/// la red, puede tardar; mientras espera, Windows atiende los mensajes de la
/// ventana del hilo que llamó. Si ese hilo es el de la ventana, la ventana
/// corre trabajo suyo a medio clic y se cae (pasó al abrir videos de una
/// unidad de red). En otro hilo eso no puede pasar.
pub fn aparte<T: Send + 'static>(
    trabajo: impl FnOnce() -> T + Send + 'static,
) -> futures::channel::oneshot::Receiver<T> {
    let (avisar, aviso) = futures::channel::oneshot::channel();
    let hilo = std::thread::Builder::new().name("accion".into()).spawn(move || {
        let _com = Com::iniciar();
        // Si falla de golpe, no se manda nada: quien espera lo da por fallido.
        if let Some(hecho) = super::fallos::atrapar(trabajo) {
            let _ = avisar.send(hecho);
        }
    });
    if let Err(error) = hilo {
        eprintln!("No se pudo abrir el hilo de la acción: {error}");
    }
    aviso
}

/// COM en este hilo mientras viva (ShellExecute lo pide).
struct Com(bool);

impl Com {
    fn iniciar() -> Self {
        #[cfg(windows)]
        {
            use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
            // SAFETY: se inicia una vez en este hilo y se cierra en `drop`.
            let hecho = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            Self(hecho.is_ok())
        }
        #[cfg(not(windows))]
        Self(false)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.0 {
            // SAFETY: cierra el CoInitializeEx que salió bien en este hilo.
            unsafe { ::windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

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

/// Pone el archivo en el portapapeles como lo hace el Explorador: después se
/// pega con Ctrl+V en cualquier carpeta.
pub fn copiar_archivo(ruta: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return windows::copiar_archivo(ruta).map_err(|e| format!("No se pudo copiar {}: {e}", ruta.display()));
    #[cfg(not(windows))]
    Err(format!("Copiar {} llega con la Fase 4", ruta.display()))
}

/// Lo manda a la papelera de reciclaje (se puede recuperar desde ahí).
pub fn a_la_papelera(ruta: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return windows::a_la_papelera(ruta)
        .map_err(|e| format!("No se pudo enviar {} a la papelera: {e}", ruta.display()));
    #[cfg(not(windows))]
    Err(format!("La papelera llega con la Fase 4: {}", ruta.display()))
}

/// Le cambia el nombre dentro de la misma carpeta. Devuelve la ruta nueva.
pub fn renombrar(ruta: &Path, nuevo: &str) -> Result<std::path::PathBuf, String> {
    let nuevo = nuevo.trim();
    nombre_valido(nuevo)?;
    let destino = ruta.with_file_name(nuevo);
    if destino.exists() && !mismo_nombre_otras_mayusculas(ruta, &destino) {
        return Err(format!("Ya existe «{nuevo}» en esa carpeta."));
    }
    std::fs::rename(ruta, &destino).map_err(|e| format!("No se pudo renombrar: {e}"))?;
    Ok(destino)
}

/// Windows no deja estos caracteres en un nombre, ni nombres vacíos o que
/// terminen en punto o espacio.
pub fn nombre_valido(nombre: &str) -> Result<(), String> {
    const PROHIBIDOS: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
    if nombre.is_empty() {
        return Err("Escribe el nombre nuevo.".into());
    }
    if let Some(c) = nombre.chars().find(|c| PROHIBIDOS.contains(c) || c.is_control()) {
        return Err(format!("El nombre no puede llevar «{c}»."));
    }
    if nombre.ends_with(['.', ' ']) || nombre == "." || nombre == ".." {
        return Err("El nombre no puede terminar en punto ni en espacio.".into());
    }
    Ok(())
}

/// «informe.PDF» → «informe.pdf» es el mismo archivo: no choca consigo mismo.
fn mismo_nombre_otras_mayusculas(ruta: &Path, destino: &Path) -> bool {
    ruta.to_string_lossy().to_lowercase() == destino.to_string_lossy().to_lowercase()
}

#[cfg(windows)]
mod windows {
    use std::io;
    use std::path::Path;

    use windows_sys::Win32::Foundation::{GlobalFree, HANDLE};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GHND, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows_sys::Win32::System::Ole::CF_HDROP;
    use windows_sys::Win32::UI::Shell::{
        DROPFILES, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };

    /// La ruta en UTF-16 con dos ceros al final (así piden la lista de archivos).
    fn lista_de_una(ruta: &Path) -> Vec<u16> {
        ruta.as_os_str().to_string_lossy().encode_utf16().chain([0, 0]).collect()
    }

    pub fn copiar_archivo(ruta: &Path) -> io::Result<()> {
        let nombres = lista_de_una(ruta);
        let cabeza = size_of::<DROPFILES>();
        let total = cabeza + nombres.len() * 2;
        // SAFETY: se reserva memoria movible del tamaño exacto, se escribe
        // dentro de esos límites y se entrega al portapapeles, que pasa a
        // ser su dueño; si algo falla antes, se libera aquí.
        unsafe {
            let memoria = GlobalAlloc(GHND, total);
            if memoria.is_null() {
                return Err(io::Error::last_os_error());
            }
            let destino = GlobalLock(memoria) as *mut u8;
            if destino.is_null() {
                GlobalFree(memoria);
                return Err(io::Error::last_os_error());
            }
            let encabezado = DROPFILES { pFiles: cabeza as u32, pt: std::mem::zeroed(), fNC: 0, fWide: 1 };
            std::ptr::write_unaligned(destino as *mut DROPFILES, encabezado);
            std::ptr::copy_nonoverlapping(nombres.as_ptr() as *const u8, destino.add(cabeza), nombres.len() * 2);
            GlobalUnlock(memoria);
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                GlobalFree(memoria);
                return Err(io::Error::last_os_error());
            }
            EmptyClipboard();
            let puesto = SetClipboardData(CF_HDROP as u32, memoria as HANDLE);
            CloseClipboard();
            if puesto.is_null() {
                GlobalFree(memoria);
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn a_la_papelera(ruta: &Path) -> io::Result<()> {
        let nombres = lista_de_una(ruta);
        let mut operacion = SHFILEOPSTRUCTW {
            hwnd: std::ptr::null_mut(),
            wFunc: FO_DELETE,
            pFrom: nombres.as_ptr(),
            pTo: std::ptr::null(),
            // Con «deshacer» va a la papelera; la confirmación ya la dio el usuario en FlashFind.
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
            fAnyOperationsAborted: 0,
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: std::ptr::null(),
        };
        // SAFETY: la lista termina en dos ceros y vive durante la llamada.
        let codigo = unsafe { SHFileOperationW(&mut operacion) };
        match (codigo, operacion.fAnyOperationsAborted) {
            (0, 0) => Ok(()),
            (0, _) => Err(io::Error::new(io::ErrorKind::Interrupted, "se canceló")),
            (codigo, _) => Err(io::Error::from_raw_os_error(codigo)),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_que_windows_no_acepta() {
        assert!(nombre_valido("informe final.pdf").is_ok());
        assert!(nombre_valido("").is_err());
        assert!(nombre_valido("a/b.txt").is_err());
        assert!(nombre_valido("que?.txt").is_err());
        assert!(nombre_valido("termina.").is_err());
        assert!(nombre_valido("termina ").is_err());
    }

    #[test]
    fn renombrar_en_una_carpeta_de_prueba() {
        let carpeta = std::env::temp_dir().join(format!("flashfind-renombrar-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let original = carpeta.join("viejo.txt");
        std::fs::write(&original, "x").unwrap();
        std::fs::write(carpeta.join("ocupado.txt"), "y").unwrap();
        assert!(renombrar(&original, "ocupado.txt").is_err(), "no pisa otro archivo");
        let nuevo = renombrar(&original, " nuevo.txt ").unwrap();
        assert_eq!(nuevo, carpeta.join("nuevo.txt"));
        assert!(nuevo.exists() && !original.exists());
        let mayus = renombrar(&nuevo, "NUEVO.txt").unwrap();
        assert!(mayus.exists(), "solo cambiar mayúsculas sí se puede");
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
