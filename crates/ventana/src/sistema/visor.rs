//! El visor que Windows tiene para un tipo de archivo (PDF, Word, Excel,
//! correos…), el mismo del panel de vista previa del Explorador. Corre en su
//! propio proceso (`prevhost.exe`), así que si falla no tumba FlashFind. Se
//! dibuja en una ventana hija propia, del tamaño del panel: algunos visores
//! (los de Office) ocupan todo su padre aunque se les dé un rectángulo.

use std::path::Path;

/// Dónde va el visor, en píxeles físicos de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lugar {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

#[cfg(windows)]
mod windows_impl {
    use std::path::Path;

    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::System::Com::{
        CLSCTX_LOCAL_SERVER, CLSIDFromString, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, STGM_READ,
        STGM_SHARE_DENY_NONE,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithFile, IInitializeWithStream};
    use windows::Win32::UI::Shell::{
        ASSOCF_INIT_DEFAULTTOSTAR, ASSOCSTR_SHELLEXTENSION, AssocQueryStringW, IInitializeWithItem, IPreviewHandler,
        IShellItem, SHCreateItemFromParsingName, SHCreateStreamOnFileEx,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, MoveWindow, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
        WS_VISIBLE,
    };
    use windows::core::{GUID, HSTRING, Interface, PWSTR, w};

    use super::Lugar;

    /// La clave con la que cada tipo de archivo anota su visor.
    const VISORES: windows::core::PCWSTR = w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}");

    pub fn clsid(ruta: &Path) -> Option<GUID> {
        let extension = format!(".{}", ruta.extension()?.to_string_lossy());
        let extension = HSTRING::from(extension);
        let mut texto = [0u16; 64];
        let mut largo = texto.len() as u32;
        // SAFETY: el búfer y su largo van juntos; los textos terminan en cero.
        unsafe {
            AssocQueryStringW(
                ASSOCF_INIT_DEFAULTTOSTAR,
                ASSOCSTR_SHELLEXTENSION,
                &extension,
                VISORES,
                Some(PWSTR(texto.as_mut_ptr())),
                &mut largo,
            )
            .ok()
            .ok()?;
            CLSIDFromString(windows::core::PCWSTR(texto.as_ptr())).ok()
        }
    }

    pub struct Visor {
        manejador: IPreviewHandler,
        /// La ventana hija donde se dibuja; se destruye al soltarlo.
        hueco: HWND,
    }

    impl Visor {
        pub fn abrir(padre: isize, lugar: Lugar, ruta: &Path) -> Option<Self> {
            let clsid = clsid(ruta)?;
            // SAFETY: COM en el hilo de la pantalla (si ya estaba, no hace nada);
            // el visor vive en su propio proceso.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let manejador: IPreviewHandler = CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER).ok()?;
                iniciar(&manejador, ruta)?;
                let hueco = crear_hueco(HWND(padre as _), lugar)?;
                // Desde aquí, si algo falla, Drop descarga y destruye.
                let visor = Self { manejador, hueco };
                visor.manejador.SetWindow(hueco, &interior(lugar)).ok()?;
                visor.manejador.DoPreview().ok()?;
                Some(visor)
            }
        }

        pub fn mover(&self, lugar: Lugar) {
            // SAFETY: la ventana hija y el visor viven mientras exista `self`.
            unsafe {
                let _ = MoveWindow(self.hueco, lugar.x, lugar.y, lugar.ancho, lugar.alto, true);
                let _ = self.manejador.SetRect(&interior(lugar));
            }
        }
    }

    impl Drop for Visor {
        fn drop(&mut self) {
            // SAFETY: se descarga una vez y luego se destruye su ventana.
            unsafe {
                let _ = self.manejador.Unload();
                let _ = DestroyWindow(self.hueco);
            }
        }
    }

    /// Una ventana hija sin nada, solo para darle al visor su propio padre.
    unsafe fn crear_hueco(padre: HWND, l: Lugar) -> Option<HWND> {
        let estilo = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        // SAFETY: clase de sistema «STATIC»; el padre es la ventana completa.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                estilo,
                l.x,
                l.y,
                l.ancho,
                l.alto,
                Some(padre),
                None,
                None,
                None,
            )
            .ok()
        }
    }

    /// Cada visor se inicia de una de tres formas: con la ruta, con el
    /// elemento del shell o con el contenido.
    unsafe fn iniciar(manejador: &IPreviewHandler, ruta: &Path) -> Option<()> {
        let texto = HSTRING::from(ruta.as_os_str());
        let modo = STGM_READ.0;
        // SAFETY: COM listo; cada interfaz se pide al mismo objeto.
        unsafe {
            if let Ok(i) = manejador.cast::<IInitializeWithFile>() {
                return i.Initialize(&texto, modo).ok();
            }
            if let Ok(i) = manejador.cast::<IInitializeWithItem>() {
                let item: IShellItem = SHCreateItemFromParsingName(&texto, None).ok()?;
                return i.Initialize(&item, modo).ok();
            }
            let i = manejador.cast::<IInitializeWithStream>().ok()?;
            let flujo = SHCreateStreamOnFileEx(&texto, (STGM_READ | STGM_SHARE_DENY_NONE).0, 0, false, None).ok()?;
            i.Initialize(&flujo, modo).ok()
        }
    }

    /// Dentro de su ventana hija, el visor ocupa todo.
    fn interior(l: Lugar) -> RECT {
        RECT { left: 0, top: 0, right: l.ancho, bottom: l.alto }
    }
}

#[cfg(windows)]
pub use windows_impl::Visor;

/// Si Windows tiene un visor para este tipo de archivo.
#[cfg(windows)]
pub fn tiene_visor(ruta: &Path) -> bool {
    windows_impl::clsid(ruta).is_some()
}

#[cfg(not(windows))]
pub fn tiene_visor(_: &Path) -> bool {
    false
}

#[cfg(not(windows))]
pub struct Visor;

#[cfg(not(windows))]
impl Visor {
    pub fn abrir(_: isize, _: Lugar, _: &Path) -> Option<Self> {
        None
    }

    pub fn mover(&self, _: Lugar) {}
}
