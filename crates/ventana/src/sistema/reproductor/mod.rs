//! Reproduce un video dentro del panel de vista previa. Primero con mpv
//! (trae ffmpeg: abre casi cualquier formato, con su sonido); si mpv no
//! está junto al programa, con Media Foundation, el motor de Windows. El
//! video se dibuja en una ventana hija del tamaño del hueco; los controles
//! los dibuja la ventana completa. No se lee el archivo entero: se va
//! leyendo al reproducir.

use std::path::Path;
use std::time::Duration;

pub use super::visor::Lugar;

#[cfg(windows)]
mod hueco;
#[cfg(windows)]
mod media_foundation;
#[cfg(windows)]
mod mpv;

/// Cómo empieza: sonando o en pausa, con o sin sonido y a qué volumen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arranque {
    pub arrancar: bool,
    pub mudo: bool,
    /// De 0 a 100.
    pub volumen: u8,
}

/// Lo que los controles del panel le piden a un motor de video.
pub trait Motor {
    fn mover(&self, lugar: Lugar);
    /// Se esconde mientras algo de la ventana lo tapa (un menú, un diálogo).
    fn mostrar(&self, visible: bool);
    fn sonando(&self) -> bool;
    /// Acaba de llegar al final (se avisa una vez por final).
    fn termino(&self) -> bool;
    /// Desde el final, vuelve a empezar.
    fn reproducir(&self);
    fn pausar(&self);
    fn posicion(&self) -> Option<Duration>;
    fn duracion(&self) -> Option<Duration>;
    fn ir_a(&self, momento: Duration);
    fn silenciar(&self, mudo: bool);
    /// De 0 a 100.
    fn volumen(&self, volumen: u8);
    /// Se abrió pero no pudo leer el video.
    fn fallo(&self) -> bool;
    /// Abre el mismo video a pantalla completa, desde donde va. `None` si
    /// este motor no sabe (Media Foundation).
    fn pantalla_completa(&self, _: &Arranque, _repetir: bool) -> Option<Box<dyn Grande>> {
        None
    }
}

/// El video a pantalla completa, en su propia ventana (Esc la cierra).
pub trait Grande {
    /// Ya se cerró.
    fn cerrado(&mut self) -> bool;
    /// Dónde iba (para seguir desde ahí en el panel).
    fn posicion(&self) -> Option<Duration>;
}

/// El motor que tocó para este video.
pub struct Reproductor(Box<dyn Motor>);

impl Reproductor {
    #[cfg(windows)]
    pub fn abrir(padre: isize, lugar: Lugar, ruta: &Path, a: &Arranque) -> Option<Self> {
        let padre = windows::Win32::Foundation::HWND(padre as _);
        if let Some(m) = mpv::Mpv::abrir(padre, lugar, ruta, a) {
            return Some(Self(Box::new(m)));
        }
        media_foundation::MediaFoundation::abrir(padre, lugar, ruta, a).map(|m| Self(Box::new(m) as Box<dyn Motor>))
    }

    #[cfg(not(windows))]
    pub fn abrir(_: isize, _: Lugar, _: &Path, _: &Arranque) -> Option<Self> {
        None
    }
}

impl std::ops::Deref for Reproductor {
    type Target = dyn Motor;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

/// Si se puede reproducir en el panel: con mpv, cualquier video que exista
/// (si no lo lee, lo avisa al abrirlo); sin él, lo que Windows sepa leer.
#[cfg(windows)]
pub fn se_puede_abrir(ruta: &Path) -> bool {
    if mpv::programa().is_some() { ruta.is_file() } else { media_foundation::se_puede_abrir(ruta) }
}

/// Si está mpv, que es quien sabe abrir la pantalla completa.
#[cfg(windows)]
pub fn hay_pantalla_completa() -> bool {
    mpv::programa().is_some()
}

#[cfg(not(windows))]
pub fn hay_pantalla_completa() -> bool {
    false
}

#[cfg(not(windows))]
pub fn se_puede_abrir(_: &Path) -> bool {
    false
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
