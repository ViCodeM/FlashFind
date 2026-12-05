//! Dónde se guarda el índice. Nunca junto a los documentos del usuario.

use std::io;
use std::path::{Path, PathBuf};

const ARCHIVO: &str = "indice.ffidx";

/// Para la CLI sin servicio: en los datos locales del usuario.
pub fn indice_del_usuario() -> Option<PathBuf> {
    let carpeta = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?
    };
    Some(carpeta.join("FlashFind").join(ARCHIVO))
}

/// Para el servicio: en los datos del equipo (`%ProgramData%` o `/var/lib`).
/// Trae nombres de carpetas que solo ve un administrador, así que su carpeta
/// se deja privada con [`preparar_carpeta_privada`].
pub fn indice_del_servicio() -> Option<PathBuf> {
    let carpeta = if cfg!(windows) {
        PathBuf::from(std::env::var_os("ProgramData")?).join("FlashFind")
    } else {
        PathBuf::from("/var/lib/flashfind")
    };
    Some(carpeta.join(ARCHIVO))
}

/// Crea la carpeta (si falta) y la deja legible solo por el sistema y los
/// administradores, también lo que se cree dentro después.
pub fn preparar_carpeta_privada(carpeta: &Path) -> io::Result<()> {
    std::fs::create_dir_all(carpeta)?;
    solo_sistema_y_administradores(carpeta)
}

#[cfg(windows)]
fn solo_sistema_y_administradores(carpeta: &Path) -> io::Result<()> {
    use flashfind_protocolo::seguridad::DescriptorSeguridad;
    // P: no hereda permisos de arriba. OICI: vale para lo que se cree dentro.
    // FA: todo. SY: el sistema. BA: administradores.
    DescriptorSeguridad::de_sddl("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)")?.aplicar_a_archivo(carpeta)
}

#[cfg(unix)]
fn solo_sistema_y_administradores(carpeta: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(carpeta, std::fs::Permissions::from_mode(0o700))
}
