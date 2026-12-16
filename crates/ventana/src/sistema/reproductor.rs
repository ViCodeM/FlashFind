//! Reproduce un video dentro del panel de vista previa con Media Foundation,
//! el motor de video de Windows: lee lo que Windows sabe leer (MP4, MKV,
//! MOV, AVI, WMV, WebM, MPEG, TS, 3GP…) y lo que sumen las extensiones de
//! video instaladas (HEVC, AV1, VP9). El video se dibuja en una ventana
//! hija propia, del tamaño del hueco; los controles los dibuja la ventana
//! completa. No se lee el archivo entero: se va leyendo al reproducir.

#[cfg(not(windows))]
use std::path::Path;
use std::time::Duration;

pub use super::visor::Lugar;

#[cfg(windows)]
mod windows_impl {
    use std::path::Path;
    use std::sync::Once;
    use std::time::Duration;

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BLACK_BRUSH, BeginPaint, EndPaint, FillRect, GetStockObject, HBRUSH, PAINTSTRUCT,
    };
    use windows::Win32::Media::MediaFoundation::{
        IMFMediaSource, IMFPMediaPlayer, MF_OBJECT_TYPE,
        MF_RESOLUTION_CONTENT_DOES_NOT_HAVE_TO_MATCH_EXTENSION_OR_MIME_TYPE, MF_RESOLUTION_MEDIASOURCE,
        MF_RESOLUTION_READ, MF_VERSION, MFCreateSourceResolver, MFP_MEDIAPLAYER_STATE_PLAYING,
        MFP_MEDIAPLAYER_STATE_STOPPED, MFP_OPTION_NONE, MFP_POSITIONTYPE_100NS, MFPCreateMediaPlayer, MFSTARTUP_LITE,
        MFStartup,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0, PropVariantToInt64,
    };
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::System::Variant::VT_I8;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, MoveWindow, RegisterClassW,
        SW_HIDE, SW_SHOWNA, SetWindowLongPtrW, ShowWindow, WINDOW_EX_STYLE, WM_ERASEBKGND, WM_PAINT, WNDCLASSW,
        WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
    };
    use windows::core::{HSTRING, IUnknown, Interface, PCWSTR, w};

    use super::Lugar;

    const CLASE: windows::core::PCWSTR = w!("FlashFindVideo");

    /// Si Media Foundation sabe abrir el archivo. Lo pregunta el hilo de la
    /// vista previa: así un formato que Windows no lee cae en su miniatura.
    pub fn se_puede_abrir(ruta: &Path) -> bool {
        match fuente(ruta) {
            // SAFETY: la fuente es nuestra y no se vuelve a usar.
            Some(f) => unsafe { f.cast::<IMFMediaSource>().is_ok_and(|f| f.Shutdown().is_ok()) },
            None => false,
        }
    }

    /// La fuente del video. Windows la reconoce por su contenido, no solo por
    /// la extensión: un .vob, .divx o .mpe que es MPEG o AVI por dentro abre igual.
    fn fuente(ruta: &Path) -> Option<IUnknown> {
        thread_local! {
            // SAFETY: una vez por hilo; Media Foundation lleva la cuenta.
            static LISTO: bool = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE).is_ok() };
        }
        if !LISTO.with(|l| *l) {
            return None;
        }
        let url = HSTRING::from(ruta.as_os_str());
        let banderas = (MF_RESOLUTION_MEDIASOURCE
            | MF_RESOLUTION_READ
            | MF_RESOLUTION_CONTENT_DOES_NOT_HAVE_TO_MATCH_EXTENSION_OR_MIME_TYPE)
            .0 as u32;
        // SAFETY: Media Foundation está listo en este hilo.
        unsafe {
            let resolutor = MFCreateSourceResolver().ok()?;
            let mut tipo = MF_OBJECT_TYPE::default();
            let mut objeto = None;
            resolutor.CreateObjectFromURL(&url, banderas, None, &mut tipo, &mut objeto).ok()?;
            objeto
        }
    }

    pub struct Reproductor {
        jugador: IMFPMediaPlayer,
        /// La ventana hija donde se dibuja; se destruye al soltarlo.
        hueco: HWND,
    }

    impl Reproductor {
        pub fn abrir(padre: isize, lugar: Lugar, ruta: &Path, arrancar: bool, mudo: bool) -> Option<Self> {
            // SAFETY: en el hilo de la pantalla, que tiene su bucle de mensajes;
            // el jugador y su ventana se sueltan juntos en Drop.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let hueco = crear_hueco(HWND(padre as _), lugar)?;
                let Some(jugador) = crear_jugador(hueco, ruta, arrancar) else {
                    let _ = DestroyWindow(hueco);
                    return None;
                };
                let _ = jugador.SetBorderColor(COLORREF(0));
                let _ = jugador.SetMute(mudo);
                SetWindowLongPtrW(hueco, GWLP_USERDATA, jugador.as_raw() as isize);
                Some(Self { jugador, hueco })
            }
        }

        pub fn mover(&self, lugar: Lugar) {
            // SAFETY: la ventana hija y el jugador viven mientras exista `self`.
            unsafe {
                let _ = MoveWindow(self.hueco, lugar.x, lugar.y, lugar.ancho, lugar.alto, true);
                let _ = self.jugador.UpdateVideo();
            }
        }

        /// Se esconde mientras algo de la ventana lo tapa (un menú, un diálogo).
        pub fn mostrar(&self, visible: bool) {
            // SAFETY: la ventana hija vive mientras exista `self`.
            unsafe {
                let _ = ShowWindow(self.hueco, if visible { SW_SHOWNA } else { SW_HIDE });
            }
        }

        pub fn sonando(&self) -> bool {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe { self.jugador.GetState().is_ok_and(|e| e == MFP_MEDIAPLAYER_STATE_PLAYING) }
        }

        /// Llegó al final (o no ha empezado).
        pub fn detenido(&self) -> bool {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe { self.jugador.GetState().is_ok_and(|e| e == MFP_MEDIAPLAYER_STATE_STOPPED) }
        }

        pub fn reproducir(&self) {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe {
                let _ = self.jugador.Play();
            }
        }

        pub fn pausar(&self) {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe {
                let _ = self.jugador.Pause();
            }
        }

        pub fn posicion(&self) -> Option<Duration> {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe { self.jugador.GetPosition(&MFP_POSITIONTYPE_100NS).ok().and_then(|v| a_duracion(&v)) }
        }

        pub fn duracion(&self) -> Option<Duration> {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe { self.jugador.GetDuration(&MFP_POSITIONTYPE_100NS).ok().and_then(|v| a_duracion(&v)) }
        }

        pub fn ir_a(&self, momento: Duration) {
            let valor = de_duracion(momento);
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe {
                let _ = self.jugador.SetPosition(&MFP_POSITIONTYPE_100NS, &valor);
            }
        }

        pub fn silenciar(&self, mudo: bool) {
            // SAFETY: el jugador vive mientras exista `self`.
            unsafe {
                let _ = self.jugador.SetMute(mudo);
            }
        }
    }

    /// El jugador con la fuente ya puesta (y sonando, si se pidió).
    unsafe fn crear_jugador(hueco: HWND, ruta: &Path, arrancar: bool) -> Option<IMFPMediaPlayer> {
        // SAFETY: en el hilo de la pantalla; si algo falla, el jugador se apaga.
        unsafe {
            let mut jugador = None;
            MFPCreateMediaPlayer(PCWSTR::null(), false, MFP_OPTION_NONE, None, Some(hueco), Some(&mut jugador)).ok()?;
            let jugador = jugador?;
            let listo = (|| {
                let fuente = fuente(ruta)?;
                let mut elemento = None;
                jugador.CreateMediaItemFromObject(&fuente, true, 0, Some(&mut elemento)).ok()?;
                jugador.SetMediaItem(elemento.as_ref()?).ok()?;
                if arrancar {
                    jugador.Play().ok()?;
                }
                Some(())
            })();
            if listo.is_none() {
                let _ = jugador.Shutdown();
                return None;
            }
            Some(jugador)
        }
    }

    impl Drop for Reproductor {
        fn drop(&mut self) {
            // SAFETY: primero se quita el puntero de la ventana (ya no pinta con
            // él), luego se apaga el jugador y al final se destruye la ventana.
            unsafe {
                SetWindowLongPtrW(self.hueco, GWLP_USERDATA, 0);
                let _ = self.jugador.Shutdown();
                let _ = DestroyWindow(self.hueco);
            }
        }
    }

    /// Una ventana hija en negro que le pide al jugador el cuadro actual al
    /// repintarse (así no queda en blanco en pausa).
    unsafe fn crear_hueco(padre: HWND, l: Lugar) -> Option<HWND> {
        static REGISTRADA: Once = Once::new();
        // SAFETY: la clase se registra una vez, con su procedimiento estático.
        unsafe {
            REGISTRADA.call_once(|| {
                let clase = WNDCLASSW {
                    lpfnWndProc: Some(procedimiento),
                    lpszClassName: CLASE,
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    ..Default::default()
                };
                RegisterClassW(&clase);
            });
            let estilo = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASE,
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

    unsafe extern "system" fn procedimiento(hwnd: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        // SAFETY: el puntero guardado es el del jugador, que vive mientras la
        // ventana lo tenga (Drop lo borra antes de soltarlo).
        unsafe {
            match mensaje {
                WM_ERASEBKGND => LRESULT(1),
                WM_PAINT => {
                    let mut pintura = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &mut pintura);
                    let crudo = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut core::ffi::c_void;
                    match IMFPMediaPlayer::from_raw_borrowed(&crudo) {
                        Some(jugador) => {
                            let _ = jugador.UpdateVideo();
                        }
                        None => {
                            FillRect(dc, &pintura.rcPaint, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                        }
                    }
                    let _ = EndPaint(hwnd, &pintura);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, mensaje, w, l),
            }
        }
    }

    /// Media Foundation cuenta en unidades de 100 ns.
    fn a_duracion(valor: &PROPVARIANT) -> Option<Duration> {
        // SAFETY: se lee como entero, sea del tipo que sea.
        let cien_ns = unsafe { PropVariantToInt64(valor).ok()? };
        Some(Duration::from_nanos(u64::try_from(cien_ns).ok()? * 100))
    }

    fn de_duracion(momento: Duration) -> PROPVARIANT {
        let cien_ns = i64::try_from(momento.as_nanos() / 100).unwrap_or(i64::MAX);
        PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: core::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_I8,
                    Anonymous: PROPVARIANT_0_0_0 { hVal: cien_ns },
                    ..Default::default()
                }),
            },
        }
    }
}

#[cfg(windows)]
pub use windows_impl::{Reproductor, se_puede_abrir};

#[cfg(not(windows))]
pub fn se_puede_abrir(_: &Path) -> bool {
    false
}

#[cfg(not(windows))]
pub struct Reproductor;

#[cfg(not(windows))]
impl Reproductor {
    pub fn abrir(_: isize, _: Lugar, _: &Path, _: bool, _: bool) -> Option<Self> {
        None
    }
    pub fn mover(&self, _: Lugar) {}
    pub fn mostrar(&self, _: bool) {}
    pub fn sonando(&self) -> bool {
        false
    }
    pub fn detenido(&self) -> bool {
        false
    }
    pub fn reproducir(&self) {}
    pub fn pausar(&self) {}
    pub fn posicion(&self) -> Option<Duration> {
        None
    }
    pub fn duracion(&self) -> Option<Duration> {
        None
    }
    pub fn ir_a(&self, _: Duration) {}
    pub fn silenciar(&self, _: bool) {}
}

/// `1:05` o `1:02:05`.
pub fn reloj(t: Duration) -> String {
    let s = t.as_secs();
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tiempo_como_en_un_reproductor() {
        assert_eq!(reloj(Duration::from_secs(0)), "0:00");
        assert_eq!(reloj(Duration::from_secs(65)), "1:05");
        assert_eq!(reloj(Duration::from_secs(3725)), "1:02:05");
    }

    #[test]
    fn lo_que_no_existe_no_se_abre() {
        assert!(!se_puede_abrir(std::path::Path::new(r"C:\no\existe\video.mp4")));
    }
}
