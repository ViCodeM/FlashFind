//! Un renglón del menú: la raíz (con o sin submenú) o una de sus opciones.

use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    ECF_DEFAULT, ECF_HASSUBCOMMANDS, ECS_ENABLED, IEnumExplorerCommand, IExplorerCommand,
    IExplorerCommand_Impl, IShellItemArray, SHStrDupW,
};
use windows::core::{BOOL, GUID, HSTRING, PWSTR, Ref, Result, implement};

use crate::acciones::{Accion, BUSCAR_AQUI, Clase, DE_ARCHIVO, TITULO_DE_ARCHIVO};
use crate::{lanzar, lista::Lista};

#[implement(IExplorerCommand)]
pub struct Comando {
    titulo: &'static str,
    /// Con qué bandera abre la ventana; la raíz con submenú no abre nada.
    bandera: Option<&'static str>,
    hijos: &'static [Accion],
    con_icono: bool,
}

impl Comando {
    pub fn raiz(clase: Clase) -> Self {
        match clase {
            Clase::Carpeta => Self::nuevo(BUSCAR_AQUI.0, Some(BUSCAR_AQUI.1), &[], true),
            Clase::Archivo => Self::nuevo(TITULO_DE_ARCHIVO, None, &DE_ARCHIVO, true),
        }
    }

    pub fn hoja(accion: Accion) -> Self {
        Self::nuevo(accion.0, Some(accion.1), &[], false)
    }

    fn nuevo(
        titulo: &'static str,
        bandera: Option<&'static str>,
        hijos: &'static [Accion],
        con_icono: bool,
    ) -> Self {
        Self { titulo, bandera, hijos, con_icono }
    }
}

fn copia(texto: &str) -> Result<PWSTR> {
    unsafe { SHStrDupW(&HSTRING::from(texto)) }
}

impl IExplorerCommand_Impl for Comando_Impl {
    fn GetTitle(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        copia(self.titulo)
    }

    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        if !self.con_icono {
            return Err(E_NOTIMPL.into());
        }
        let programa = lanzar::programa().ok_or(windows::core::Error::from(E_NOTIMPL))?;
        copia(&format!("{},0", programa.display()))
    }

    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Err(E_NOTIMPL.into())
    }

    fn GetState(&self, _: Ref<IShellItemArray>, _: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }

    fn Invoke(&self, elegidos: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> {
        let Some(bandera) = self.bandera else {
            return Ok(());
        };
        let ruta = lanzar::primera_ruta(elegidos.ok()?)?;
        lanzar::abrir(bandera, &ruta)
    }

    fn GetFlags(&self) -> Result<u32> {
        let bandera = if self.hijos.is_empty() { ECF_DEFAULT } else { ECF_HASSUBCOMMANDS };
        Ok(bandera.0 as u32)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        if self.hijos.is_empty() {
            return Err(E_NOTIMPL.into());
        }
        Ok(Lista::nueva(self.hijos, 0).into())
    }
}
