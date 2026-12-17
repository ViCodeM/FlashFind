//! El video que se está reproduciendo en el panel y dónde está. Lo
//! comparten el estado y el dibujo: el dibujo sabe dónde quedó el hueco y
//! los controles (reproducir, pausa, la barra de tiempo y el sonido) le
//! hablan al reproductor por aquí.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::sistema::reproductor::{Arranque, Grande, Lugar, Reproductor};

#[derive(Default)]
pub struct HuecoDelVideo {
    reproductor: Option<Reproductor>,
    /// El archivo que tiene abierto el reproductor.
    ruta: Option<PathBuf>,
    lugar: Lugar,
    /// No se pudo abrir: se avisa en vez de intentar en cada cuadro.
    fallo: bool,
    /// Sin sonido. Se queda igual al pasar de un video a otro.
    pub mudo: bool,
    /// Si arranca solo al elegirlo (de los ajustes).
    pub arrancar: bool,
    /// De 0 a 100 (de los ajustes). Se queda igual al pasar de un video a otro.
    pub volumen: u8,
    /// Al terminar vuelve a empezar (de los ajustes).
    pub repetir: bool,
    /// El mismo video abierto a pantalla completa; el del panel espera en pausa.
    grande: Option<Box<dyn Grande>>,
    /// Cuándo se abrió: mientras carga se repinta, pero no para siempre.
    abierto: Option<Instant>,
}

/// Lo más que se espera, repintando, a que un video diga cuánto dura. Uno
/// de la red o muy pesado puede tardar varios segundos en abrir.
const ESPERA_AL_CARGAR: Duration = Duration::from_secs(30);

impl HuecoDelVideo {
    /// Lo abre la primera vez, lo mueve si el panel cambió de lugar y lo
    /// vuelve a mostrar si estaba escondido.
    pub fn poner(&mut self, padre: isize, lugar: Lugar, ruta: &Path) {
        if self.ruta.as_deref() != Some(ruta) {
            self.quitar();
            self.ruta = Some(ruta.to_path_buf());
            let arranque = Arranque { arrancar: self.arrancar, mudo: self.mudo, volumen: self.volumen };
            self.reproductor = Reproductor::abrir(padre, lugar, ruta, &arranque);
            self.fallo = self.reproductor.is_none();
            self.abierto = Some(Instant::now());
        } else if let Some(r) = &self.reproductor {
            if self.lugar != lugar {
                r.mover(lugar);
            }
            r.mostrar(true);
        }
        self.lugar = lugar;
    }

    /// Mientras algo lo tapa se esconde y se pausa, sin perder dónde iba.
    pub fn esconder(&mut self) {
        if let Some(r) = &self.reproductor {
            r.pausar();
            r.mostrar(false);
        }
    }

    /// Lo cierra y suelta su memoria.
    pub fn quitar(&mut self) {
        self.grande = None;
        self.reproductor = None;
        self.ruta = None;
        self.fallo = false;
        self.abierto = None;
    }

    /// Lo vuelve a abrir desde cero (después de un fallo).
    pub fn reintentar(&mut self) {
        self.quitar();
    }

    /// Se abrió pero todavía no sabe cuánto dura: sigue cargando. Mientras,
    /// la ventana se repinta para mostrarlo (o su fallo) en cuanto llegue.
    pub fn cargando(&self) -> bool {
        let Some(r) = &self.reproductor else { return false };
        let a_tiempo = self.abierto.is_some_and(|a| a.elapsed() < ESPERA_AL_CARGAR);
        a_tiempo && !r.fallo() && r.duracion().is_none()
    }

    /// No se pudo abrir, o se abrió pero no lo pudo leer.
    pub fn fallo(&self) -> bool {
        self.fallo || self.reproductor.as_ref().is_some_and(|r| r.fallo())
    }

    /// Si está sonando. Al terminar vuelve a empezar (con «Repetir») o
    /// queda en pausa en el primer cuadro, no en un cuadro negro.
    pub fn sonando(&self) -> bool {
        let Some(r) = &self.reproductor else { return false };
        if r.termino() {
            r.reproducir();
            if self.repetir {
                return true;
            }
            r.pausar();
        }
        r.sonando()
    }

    /// Reproducir o pausar.
    pub fn alternar(&self) {
        if let Some(r) = &self.reproductor {
            if r.sonando() { r.pausar() } else { r.reproducir() }
        }
    }

    pub fn alternar_sonido(&mut self) {
        self.mudo = !self.mudo;
        if let Some(r) = &self.reproductor {
            r.silenciar(self.mudo);
        }
    }

    /// De 0 a 100. Subirlo le quita lo mudo.
    pub fn poner_volumen(&mut self, volumen: u8) {
        self.volumen = volumen.min(100);
        let con_sonido = self.mudo && self.volumen > 0;
        if con_sonido {
            self.mudo = false;
        }
        if let Some(r) = &self.reproductor {
            r.volumen(self.volumen);
            if con_sonido {
                r.silenciar(false);
            }
        }
    }

    /// Si este video se puede ver a pantalla completa (con mpv).
    pub fn puede_crecer(&self) -> bool {
        crate::sistema::reproductor::hay_pantalla_completa() && self.reproductor.is_some() && !self.fallo()
    }

    /// Lo abre a pantalla completa desde donde va; el del panel se pausa.
    pub fn pantalla_completa(&mut self) {
        let Some(r) = &self.reproductor else { return };
        let sonando = r.sonando();
        let arranque = Arranque { arrancar: sonando || self.arrancar, mudo: self.mudo, volumen: self.volumen };
        r.pausar();
        self.grande = r.pantalla_completa(&arranque, self.repetir);
    }

    /// Está abierto a pantalla completa. Al cerrarse, el del panel queda
    /// en pausa donde se dejó.
    pub fn creciendo(&mut self) -> bool {
        let Some(g) = &mut self.grande else { return false };
        if !g.cerrado() {
            return true;
        }
        if let (Some(r), Some(p)) = (&self.reproductor, g.posicion()) {
            r.ir_a(p);
        }
        self.grande = None;
        false
    }

    /// Dónde va y cuánto dura, si ya se sabe.
    pub fn tiempo(&self) -> (Duration, Option<Duration>) {
        let Some(r) = &self.reproductor else { return (Duration::ZERO, None) };
        (r.posicion().unwrap_or_default(), r.duracion().filter(|d| !d.is_zero()))
    }

    /// Salta a esa fracción del video (0 = principio, 1 = final).
    pub fn ir_a(&self, fraccion: f32) {
        if let (Some(r), (_, Some(total))) = (&self.reproductor, self.tiempo()) {
            r.ir_a(total.mul_f32(fraccion.clamp(0., 1.)));
        }
    }
}

/// Qué tanto de la barra va lleno.
pub fn avance(posicion: Duration, total: Option<Duration>) -> f32 {
    match total {
        Some(t) if !t.is_zero() => (posicion.as_secs_f32() / t.as_secs_f32()).clamp(0., 1.),
        _ => 0.,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_barra_no_se_pasa() {
        let s = Duration::from_secs;
        assert_eq!(avance(s(5), Some(s(10))), 0.5);
        assert_eq!(avance(s(50), Some(s(10))), 1.);
        assert_eq!(avance(s(5), None), 0.);
        assert_eq!(avance(s(5), Some(s(0))), 0.);
    }

    #[test]
    fn sin_video_no_hace_nada() {
        let mut h = HuecoDelVideo::default();
        h.alternar();
        h.ir_a(0.5);
        h.alternar_sonido();
        assert!(h.mudo && !h.sonando() && !h.fallo());
        h.poner_volumen(250);
        assert!(!h.mudo && h.volumen == 100);
        assert_eq!(h.tiempo(), (Duration::ZERO, None));
    }
}
