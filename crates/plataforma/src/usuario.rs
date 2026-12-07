//! Leer la red como el usuario que está frente al equipo. El servicio corre
//! como el sistema, que no tiene las credenciales de nadie: para abrir
//! `\\servidor\carpeta` cada hilo que lee se hace pasar por ese usuario (su
//! sesión y lo que guardó en el Administrador de credenciales).

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use std::sync::Arc;

use windows_sys::Win32::Foundation::{ERROR_PRIVILEGE_NOT_HELD, HANDLE};
use windows_sys::Win32::Security::{ImpersonateLoggedOnUser, RevertToSelf};
use windows_sys::Win32::System::RemoteDesktop::{WTSGetActiveConsoleSessionId, WTSQueryUserToken};

/// Sin sesión en la consola, Windows da este número.
const SIN_SESION: u32 = 0xFFFF_FFFF;

pub struct Usuario {
    token: OwnedHandle,
}

/// Con quién leer la red. `Ok(Some)`: el usuario frente al equipo (corriendo
/// como servicio). `Ok(None)`: uno mismo (en modo consola ya se es el
/// usuario). `Err`: como servicio, pero aún no entra nadie.
pub fn para_la_red() -> io::Result<Option<Arc<Usuario>>> {
    match Usuario::de_la_consola() {
        Ok(usuario) => Ok(Some(Arc::new(usuario))),
        Err(e) if e.raw_os_error() == Some(ERROR_PRIVILEGE_NOT_HELD as i32) => Ok(None),
        Err(e) => Err(e),
    }
}

impl Usuario {
    /// Quien está frente al equipo. Falla si no hay nadie conectado o si
    /// este programa no corre como el sistema (en modo consola ya se es el usuario).
    pub fn de_la_consola() -> io::Result<Self> {
        // SAFETY: no recibe nada.
        let sesion = unsafe { WTSGetActiveConsoleSessionId() };
        if sesion == SIN_SESION {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no hay nadie conectado al equipo"));
        }
        let mut token: HANDLE = std::ptr::null_mut();
        // SAFETY: `token` es una variable válida donde Windows deja el handle.
        if unsafe { WTSQueryUserToken(sesion, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: Windows acaba de abrir este handle y es solo nuestro.
        Ok(Self { token: unsafe { OwnedHandle::from_raw_handle(token) } })
    }

    /// Este hilo actúa como el usuario hasta que se suelte lo devuelto.
    pub fn en_este_hilo(&self) -> io::Result<ComoUsuario> {
        self.para_siempre_en_este_hilo()?;
        Ok(ComoUsuario(()))
    }

    /// Para hilos que nacen solo para leer y luego se deshacen.
    pub fn para_siempre_en_este_hilo(&self) -> io::Result<()> {
        // SAFETY: el token es válido mientras viva `self`; Windows lo copia al hilo.
        if unsafe { ImpersonateLoggedOnUser(self.token.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

/// Mientras exista, el hilo es el usuario; al soltarse vuelve a ser el sistema.
pub struct ComoUsuario(());

impl Drop for ComoUsuario {
    fn drop(&mut self) {
        // SAFETY: deshace la suplantación de este mismo hilo.
        unsafe { RevertToSelf() };
    }
}
