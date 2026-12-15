//! El clic derecho de FlashFind en el menú nuevo del Explorador de Windows 11.
//!
//! Windows 11 solo muestra en su menú corto los comandos `IExplorerCommand`
//! de un paquete con identidad. Esta biblioteca es ese comando: el paquete
//! (instalador\menu-windows11) la registra y el Explorador la carga en un
//! proceso aparte (dllhost). Cada opción abre `flashfind-ventana.exe` con la
//! misma bandera que usa el menú clásico, así que se comportan igual.
//!
//! Desarrollado por Ing. Víctor Maldonado.

#![cfg(windows)]

mod acciones;
mod comando;
mod lanzar;
mod lista;

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, HINSTANCE, S_FALSE,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::Shell::IExplorerCommand;
use windows::core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, implement};

pub use acciones::{ARCHIVO, CARPETA, Clase};

/// La biblioteca misma, para hallar `flashfind-ventana.exe` a su lado.
static MODULO: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

pub(crate) fn modulo() -> HINSTANCE {
    HINSTANCE(MODULO.load(Ordering::Relaxed))
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(instancia: HINSTANCE, motivo: u32, _: *mut c_void) -> BOOL {
    if motivo == DLL_PROCESS_ATTACH {
        MODULO.store(instancia.0, Ordering::Relaxed);
    }
    true.into()
}

/// # Safety
/// Lo llama COM con punteros válidos.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    clase: *const GUID,
    interfaz: *const GUID,
    salida: *mut *mut c_void,
) -> HRESULT {
    if salida.is_null() || clase.is_null() {
        return windows::Win32::Foundation::E_POINTER;
    }
    unsafe { *salida = std::ptr::null_mut() };
    let Some(clase) = Clase::de(unsafe { *clase }) else {
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let fabrica: IClassFactory = Fabrica(clase).into();
    unsafe { fabrica.query(interfaz, salida) }
}

/// El proceso aparte la suelta al cerrarse; así nunca se descarga a medias.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[implement(IClassFactory)]
struct Fabrica(Clase);

impl IClassFactory_Impl for Fabrica_Impl {
    fn CreateInstance(
        &self,
        exterior: Ref<IUnknown>,
        interfaz: *const GUID,
        salida: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if exterior.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let comando: IExplorerCommand = comando::Comando::raiz(self.0).into();
        unsafe { comando.query(interfaz, salida).ok() }
    }

    fn LockServer(&self, _: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}
