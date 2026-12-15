//! El icono que Windows le pone a cada archivo, igual que en el Explorador.
//! Se piden en un hilo aparte (la barra nunca espera) y se guardan:
//! - por extensión, sin tocar el archivo (todos los `.pdf` comparten uno);
//! - por archivo solo los que tienen icono propio (`.exe`, `.lnk`, `.ico`).
//!
//! Nunca se piden miniaturas: eso cargaría programas de terceros aquí dentro.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

/// Lo más que se guardan iconos de archivos sueltos (los de extensión son
/// pocos y se quedan): bajando por miles de programas, la memoria no crece
/// sin fin. Al pasarse se sueltan y se vuelven a pedir si se ven otra vez.
const MAXIMO_POR_ARCHIVO: usize = 1_500;

/// Tipos cuyo icono depende de cada archivo.
const CON_ICONO_PROPIO: [&str; 5] = ["exe", "lnk", "ico", "url", "cpl"];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Clave {
    Carpeta,
    Extension(String),
    Archivo(PathBuf),
}

impl Clave {
    pub fn de(nombre: &str, ruta: &Path, es_carpeta: bool) -> Self {
        if es_carpeta {
            return Clave::Carpeta;
        }
        let extension = Path::new(nombre).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if CON_ICONO_PROPIO.contains(&extension.as_str()) {
            Clave::Archivo(ruta.to_path_buf())
        } else {
            Clave::Extension(extension)
        }
    }
}

/// Píxeles BGRA premultiplicados, como los quiere GPUI.
pub struct Pixeles {
    pub ancho: u32,
    pub alto: u32,
    pub bgra: Vec<u8>,
}

pub struct Iconos {
    guardados: HashMap<Clave, Option<Arc<RenderImage>>>,
    /// Cuántos de `guardados` son de un archivo suelto.
    por_archivo: usize,
    pedidos: Sender<Clave>,
}

impl Iconos {
    /// `listo` se llama (desde el hilo de iconos) cada vez que llega uno.
    pub fn lanzar(listo: impl Fn(Clave, Option<Pixeles>) + Send + 'static) -> std::io::Result<Self> {
        let (pedidos, recibidos) = mpsc::channel::<Clave>();
        std::thread::Builder::new().name("iconos".into()).spawn(move || {
            windows::preparar_hilo();
            for clave in recibidos {
                let pixeles = windows::pedir(&clave);
                listo(clave, pixeles);
            }
        })?;
        Ok(Self { guardados: HashMap::new(), por_archivo: 0, pedidos })
    }

    /// El icono si ya está; si no, lo pide y por ahora no hay.
    pub fn obtener(&mut self, clave: Clave) -> Option<Arc<RenderImage>> {
        if let Some(guardado) = self.guardados.get(&clave) {
            return guardado.clone();
        }
        if matches!(clave, Clave::Archivo(_)) {
            self.hacer_lugar();
            self.por_archivo += 1;
        }
        // Se anota vacío para no pedirlo dos veces mientras llega.
        self.guardados.insert(clave.clone(), None);
        let _ = self.pedidos.send(clave);
        None
    }

    /// Solo se guarda si todavía se esperaba (pudo soltarse mientras llegaba).
    pub fn guardar(&mut self, clave: Clave, pixeles: Option<Pixeles>) {
        if let Some(lugar) = self.guardados.get_mut(&clave) {
            *lugar = pixeles.and_then(imagen);
        }
    }

    fn hacer_lugar(&mut self) {
        if self.por_archivo < MAXIMO_POR_ARCHIVO {
            return;
        }
        self.guardados.retain(|clave, _| !matches!(clave, Clave::Archivo(_)));
        self.por_archivo = 0;
    }
}

fn imagen(p: Pixeles) -> Option<Arc<RenderImage>> {
    let buffer = RgbaImage::from_raw(p.ancho, p.alto, p.bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(buffer), 1))))
}

#[cfg(windows)]
pub(crate) use windows::pixeles_de_mapa;

/// Para pasar a la pantalla una imagen ya leída (la miniatura del panel).
pub fn a_imagen(p: Pixeles) -> Option<Arc<RenderImage>> {
    imagen(p)
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
        GetDIBits, GetObjectW, HBITMAP,
    };
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows_sys::Win32::UI::Shell::{
        SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    use super::{Clave, Pixeles};

    /// Windows pide COM listo en el hilo que pregunta iconos.
    pub fn preparar_hilo() {
        // SAFETY: se llama una vez al empezar el hilo de iconos.
        unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    }

    pub fn pedir(clave: &Clave) -> Option<Pixeles> {
        let (ruta, atributos, sin_tocar) = match clave {
            Clave::Carpeta => ("carpeta".to_string(), FILE_ATTRIBUTE_DIRECTORY, SHGFI_USEFILEATTRIBUTES),
            Clave::Extension(e) => (format!("archivo.{e}"), FILE_ATTRIBUTE_NORMAL, SHGFI_USEFILEATTRIBUTES),
            Clave::Archivo(r) => (r.to_string_lossy().into_owned(), 0, 0),
        };
        let ancho: Vec<u16> = ruta.encode_utf16().chain([0]).collect();
        // SAFETY: SHFILEINFOW es POD; la ruta termina en cero.
        let icono = unsafe {
            let mut info: SHFILEINFOW = std::mem::zeroed();
            let flags = SHGFI_ICON | SHGFI_LARGEICON | sin_tocar;
            let ok = SHGetFileInfoW(ancho.as_ptr(), atributos, &mut info, size_of::<SHFILEINFOW>() as u32, flags);
            if ok == 0 || info.hIcon.is_null() {
                return None;
            }
            info.hIcon
        };
        let pixeles = leer(icono);
        // SAFETY: el icono lo creó SHGetFileInfoW y solo se usa aquí.
        unsafe { DestroyIcon(icono) };
        pixeles
    }

    fn leer(icono: HICON) -> Option<Pixeles> {
        // SAFETY: estructura inicializada; los mapas de bits se liberan antes de salir.
        unsafe {
            let mut info: ICONINFO = std::mem::zeroed();
            if GetIconInfo(icono, &mut info) == 0 {
                return None;
            }
            let pixeles = pixeles_de_mapa(info.hbmColor);
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);
            pixeles
        }
    }

    /// Los píxeles de un mapa de bits de Windows (no lo libera: es de quien llama).
    pub fn pixeles_de_mapa(mapa_de_bits: HBITMAP) -> Option<Pixeles> {
        // SAFETY: llamadas GDI con estructuras inicializadas; el contexto se
        // libera antes de salir.
        unsafe {
            let mut mapa: BITMAP = std::mem::zeroed();
            GetObjectW(mapa_de_bits, size_of::<BITMAP>() as i32, (&raw mut mapa).cast());
            let (ancho, alto) = (mapa.bmWidth, mapa.bmHeight);
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ancho,
                biHeight: -alto,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bgra = vec![0u8; (ancho.max(0) * alto.max(0) * 4) as usize];
            let contexto = CreateCompatibleDC(std::ptr::null_mut());
            let filas =
                GetDIBits(contexto, mapa_de_bits, 0, alto as u32, bgra.as_mut_ptr().cast(), &mut bmi, DIB_RGB_COLORS);
            DeleteDC(contexto);
            if filas == 0 || bgra.is_empty() {
                return None;
            }
            premultiplicar(&mut bgra);
            Some(Pixeles { ancho: ancho as u32, alto: alto as u32, bgra })
        }
    }

    /// Iconos viejos no traen transparencia: se dejan opacos.
    fn premultiplicar(bgra: &mut [u8]) {
        let sin_alfa = bgra.chunks(4).all(|p| p[3] == 0);
        for p in bgra.chunks_mut(4) {
            if sin_alfa {
                p[3] = 255;
            }
            let alfa = u16::from(p[3]);
            for c in &mut p[..3] {
                *c = (u16::from(*c) * alfa / 255) as u8;
            }
        }
    }
}

#[cfg(not(windows))]
mod windows {
    use super::{Clave, Pixeles};

    pub fn preparar_hilo() {}

    pub fn pedir(_: &Clave) -> Option<Pixeles> {
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn comparte_por_extension_y_separa_los_de_icono_propio() {
        let r = Path::new(r"C:\x\Informe.PDF");
        assert_eq!(Clave::de("Informe.PDF", r, false), Clave::Extension("pdf".into()));
        assert_eq!(Clave::de("sin_extension", r, false), Clave::Extension(String::new()));
        assert_eq!(Clave::de("datos", r, true), Clave::Carpeta);
        let exe = Path::new(r"C:\Programas\app.exe");
        assert_eq!(Clave::de("app.exe", exe, false), Clave::Archivo(exe.to_path_buf()));
    }

    #[test]
    fn no_pide_dos_veces_lo_que_ya_se_pidio() {
        let (tx, rx) = mpsc::channel();
        let mut iconos = Iconos { guardados: HashMap::new(), por_archivo: 0, pedidos: tx };
        assert!(iconos.obtener(Clave::Carpeta).is_none());
        assert!(iconos.obtener(Clave::Carpeta).is_none());
        assert_eq!(rx.try_iter().count(), 1);
        let pixeles = Pixeles { ancho: 1, alto: 1, bgra: vec![0, 0, 0, 255] };
        iconos.guardar(Clave::Carpeta, Some(pixeles));
        assert!(iconos.obtener(Clave::Carpeta).is_some());
    }

    fn iconos() -> Iconos {
        let (pedidos, _) = mpsc::channel();
        Iconos { guardados: HashMap::new(), por_archivo: 0, pedidos }
    }

    #[test]
    fn los_de_archivo_no_crecen_sin_fin() {
        let mut i = iconos();
        i.obtener(Clave::Extension("pdf".into()));
        for n in 0..MAXIMO_POR_ARCHIVO + 10 {
            i.obtener(Clave::Archivo(PathBuf::from(format!("C:/p{n}.exe"))));
        }
        assert!(i.guardados.len() <= MAXIMO_POR_ARCHIVO + 1);
        assert!(i.guardados.contains_key(&Clave::Extension("pdf".into())), "los de extensión se quedan");
    }

    #[test]
    fn lo_que_llega_tarde_de_uno_soltado_no_se_guarda() {
        let mut i = iconos();
        i.guardar(Clave::Archivo(PathBuf::from("C:/x.exe")), None);
        assert!(i.guardados.is_empty());
    }
}
