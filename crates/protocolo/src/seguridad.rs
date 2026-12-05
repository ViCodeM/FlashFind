//! Permisos de Windows escritos en SDDL, el formato de texto del sistema.
//! Se usan para la carpeta del índice y para la tubería del servicio.

use std::ffi::c_void;
use std::io;
use std::path::Path;
use std::ptr;

use std::os::windows::io::{AsRawHandle, BorrowedHandle};

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
    SE_KERNEL_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, IsWellKnownSid, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};

/// ¿El objeto lo creó el sistema o un administrador? Así un cliente sabe que
/// la tubería es la del servicio y no una que otro usuario abrió con el mismo
/// nombre para hacerse pasar por él.
pub fn es_del_sistema(objeto: BorrowedHandle<'_>) -> io::Result<bool> {
    let mut dueno: PSID = ptr::null_mut();
    let mut descriptor = ptr::null_mut();
    // SAFETY: el handle es válido mientras dure el préstamo; el sistema
    // reserva `descriptor` (y `dueno` apunta dentro de él), que se libera abajo.
    let error = unsafe {
        GetSecurityInfo(
            objeto.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut dueno,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        )
    };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    let descriptor = DescriptorSeguridad(descriptor);
    // SAFETY: `dueno` apunta dentro de `descriptor`, que sigue vivo.
    let es = |tipo| unsafe { IsWellKnownSid(dueno, tipo) } != 0;
    let resultado = es(WinLocalSystemSid) || es(WinBuiltinAdministratorsSid);
    drop(descriptor);
    Ok(resultado)
}

/// Un descriptor de seguridad del sistema; se libera solo.
pub struct DescriptorSeguridad(*mut c_void);

// SAFETY: el descriptor es memoria propia que el sistema solo lee; no se
// comparte con nadie más mientras existe.
unsafe impl Send for DescriptorSeguridad {}
unsafe impl Sync for DescriptorSeguridad {}

impl DescriptorSeguridad {
    pub fn de_sddl(sddl: &str) -> io::Result<Self> {
        let texto = utf16(sddl);
        let mut descriptor = ptr::null_mut();
        // SAFETY: `texto` termina en cero y vive durante la llamada; el
        // sistema reserva el descriptor y lo libera `Drop` con `LocalFree`.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                texto.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(descriptor))
    }

    /// Para crear objetos (como una tubería) que nazcan con estos permisos.
    /// Vale mientras viva el descriptor.
    pub fn atributos(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0,
            bInheritHandle: 0,
        }
    }

    /// Cambia los permisos de un archivo o carpeta que ya existe.
    pub fn aplicar_a_archivo(&self, ruta: &Path) -> io::Result<()> {
        let dacl = self.dacl()?;
        let ruta = utf16(&ruta.to_string_lossy());
        // SAFETY: `ruta` termina en cero; `dacl` apunta dentro del descriptor,
        // que vive durante la llamada. Dueño y grupo no se tocan (nulos).
        let error = unsafe {
            SetNamedSecurityInfoW(
                ruta.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                dacl,
                ptr::null(),
            )
        };
        if error != 0 {
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        Ok(())
    }

    fn dacl(&self) -> io::Result<*const ACL> {
        let (mut presente, mut por_defecto) = (0, 0);
        let mut dacl: *mut ACL = ptr::null_mut();
        // SAFETY: el descriptor es válido mientras viva `self`; los demás son
        // variables locales.
        let ok = unsafe { GetSecurityDescriptorDacl(self.0, &mut presente, &mut dacl, &mut por_defecto) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if presente == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "el SDDL no trae permisos (D:)"));
        }
        Ok(dacl)
    }
}

impl Drop for DescriptorSeguridad {
    fn drop(&mut self) {
        // SAFETY: lo reservó `ConvertStringSecurityDescriptorToSecurityDescriptorW`
        // y se libera una sola vez.
        unsafe { LocalFree(self.0) };
    }
}

fn utf16(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_sddl_mal_escrito_es_error() {
        assert!(DescriptorSeguridad::de_sddl("esto no es sddl").is_err());
        assert!(DescriptorSeguridad::de_sddl("D:P(A;;GA;;;SY)").is_ok());
    }

    #[test]
    fn deja_la_carpeta_sin_permisos_heredados() {
        let carpeta = tempfile::tempdir().unwrap();
        let privada = carpeta.path().join("privada");
        std::fs::create_dir(&privada).unwrap();
        // El usuario actual (dueño) conserva el control: no hace falta ser administrador.
        DescriptorSeguridad::de_sddl("D:P(A;OICI;FA;;;OW)(A;OICI;FA;;;SY)")
            .unwrap()
            .aplicar_a_archivo(&privada)
            .unwrap();
        std::fs::write(privada.join("x"), b"1").unwrap();
    }
}
