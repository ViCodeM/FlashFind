//! El respaldo: Media Foundation, el motor de video de Windows. Se usa si
//! mpv no está junto al programa. Lee lo que Windows sabe leer (MP4, MKV,
//! MOV, AVI, WMV, WebM, MPEG, TS, 3GP…) y lo que sumen las extensiones de
//! video instaladas (HEVC, AV1, VP9).

use std::cell::Cell;
use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Media::MediaFoundation::{
    IMFMediaSource, IMFPMediaPlayer, MF_OBJECT_TYPE,
    MF_RESOLUTION_CONTENT_DOES_NOT_HAVE_TO_MATCH_EXTENSION_OR_MIME_TYPE, MF_RESOLUTION_MEDIASOURCE, MF_RESOLUTION_READ,
    MF_VERSION, MFCreateSourceResolver, MFP_MEDIAPLAYER_STATE_PLAYING, MFP_MEDIAPLAYER_STATE_STOPPED, MFP_OPTION_NONE,
    MFP_POSITIONTYPE_100NS, MFPCreateMediaPlayer, MFSTARTUP_LITE, MFStartup,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0, PropVariantToInt64,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Variant::VT_I8;
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, GWLP_USERDATA, SetWindowLongPtrW};
use windows::core::{HSTRING, IUnknown, Interface, PCWSTR};

use super::{Arranque, Lugar, Motor, hueco};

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

pub struct MediaFoundation {
    jugador: IMFPMediaPlayer,
    /// La ventana hija donde se dibuja; se destruye al soltarlo.
    hueco: HWND,
    /// Sonaba la última vez que se miró: así se nota cuando termina.
    sonaba: Cell<bool>,
}

impl MediaFoundation {
    pub fn abrir(padre: HWND, lugar: Lugar, ruta: &Path, a: &Arranque) -> Option<Self> {
        // SAFETY: en el hilo de la pantalla, que tiene su bucle de mensajes;
        // el jugador y su ventana se sueltan juntos en Drop.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let hueco = hueco::crear(padre, lugar)?;
            let Some(jugador) = crear_jugador(hueco, ruta, a.arrancar) else {
                let _ = DestroyWindow(hueco);
                return None;
            };
            let _ = jugador.SetBorderColor(COLORREF(0));
            let _ = jugador.SetMute(a.mudo);
            let _ = jugador.SetVolume(f32::from(a.volumen) / 100.);
            SetWindowLongPtrW(hueco, GWLP_USERDATA, jugador.as_raw() as isize);
            Some(Self { jugador, hueco, sonaba: Cell::new(false) })
        }
    }

    /// Llegó al final (o no ha empezado).
    fn detenido(&self) -> bool {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe { self.jugador.GetState().is_ok_and(|e| e == MFP_MEDIAPLAYER_STATE_STOPPED) }
    }
}

impl Motor for MediaFoundation {
    fn mover(&self, lugar: Lugar) {
        hueco::mover(self.hueco, lugar);
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe {
            let _ = self.jugador.UpdateVideo();
        }
    }

    fn mostrar(&self, visible: bool) {
        hueco::mostrar(self.hueco, visible);
    }

    fn sonando(&self) -> bool {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe { self.jugador.GetState().is_ok_and(|e| e == MFP_MEDIAPLAYER_STATE_PLAYING) }
    }

    fn termino(&self) -> bool {
        let sonando = self.sonando();
        let termino = !sonando && self.sonaba.get() && self.detenido();
        self.sonaba.set(sonando);
        termino
    }

    fn reproducir(&self) {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe {
            let _ = self.jugador.Play();
        }
    }

    fn pausar(&self) {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe {
            let _ = self.jugador.Pause();
        }
    }

    fn posicion(&self) -> Option<Duration> {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe { self.jugador.GetPosition(&MFP_POSITIONTYPE_100NS).ok().and_then(|v| a_duracion(&v)) }
    }

    fn duracion(&self) -> Option<Duration> {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe { self.jugador.GetDuration(&MFP_POSITIONTYPE_100NS).ok().and_then(|v| a_duracion(&v)) }
    }

    fn ir_a(&self, momento: Duration) {
        let valor = de_duracion(momento);
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe {
            let _ = self.jugador.SetPosition(&MFP_POSITIONTYPE_100NS, &valor);
        }
    }

    fn silenciar(&self, mudo: bool) {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe {
            let _ = self.jugador.SetMute(mudo);
        }
    }

    fn volumen(&self, volumen: u8) {
        // SAFETY: el jugador vive mientras exista `self`.
        unsafe {
            let _ = self.jugador.SetVolume(f32::from(volumen) / 100.);
        }
    }

    fn fallo(&self) -> bool {
        false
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

impl Drop for MediaFoundation {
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
