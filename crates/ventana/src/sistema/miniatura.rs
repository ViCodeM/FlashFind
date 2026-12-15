//! La miniatura que Windows hace de un archivo (la misma del Explorador):
//! fotos, videos, PDF… Si no tiene, su icono grande. Solo la pide el hilo de
//! la vista previa, nunca la lista: los proveedores de miniaturas son
//! programas de terceros y no deben frenar la búsqueda.

use std::path::Path;

use super::iconos::Pixeles;

/// Una vez al empezar el hilo que pide miniaturas.
pub fn preparar_hilo() {
    #[cfg(windows)]
    // SAFETY: se llama una vez al empezar el hilo de la vista previa.
    unsafe {
        let _ =
            windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
}

#[cfg(windows)]
pub fn pedir(ruta: &Path, lado: i32) -> Option<Pixeles> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::DeleteObject;
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT};
    use windows::core::HSTRING;

    let ruta = HSTRING::from(ruta.as_os_str());
    // SAFETY: COM ya está listo en este hilo; el mapa de bits se libera aquí.
    unsafe {
        let fabrica: IShellItemImageFactory = SHCreateItemFromParsingName(&ruta, None).ok()?;
        let mapa = fabrica.GetImage(SIZE { cx: lado, cy: lado }, SIIGBF_RESIZETOFIT).ok()?;
        let pixeles = super::iconos::pixeles_de_mapa(mapa.0 as _);
        let _ = DeleteObject(mapa.into());
        pixeles
    }
}

#[cfg(not(windows))]
pub fn pedir(_: &Path, _: i32) -> Option<Pixeles> {
    None
}
