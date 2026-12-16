//! El video que se está reproduciendo en el panel y dónde está. Lo
//! comparten el estado y el dibujo: el dibujo sabe dónde quedó el hueco y
//! los controles (reproducir, pausa, la barra de tiempo y el sonido) le
//! hablan al reproductor por aquí.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::sistema::reproductor::{Lugar, Reproductor};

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
    /// Sonaba la última vez que se miró: así se nota cuando termina.
    sonaba: bool,
    /// Al terminar vuelve a empezar (de los ajustes).
    pub repetir: bool,
}

impl HuecoDelVideo {
    /// Lo abre la primera vez, lo mueve si el panel cambió de lugar y lo
    /// vuelve a mostrar si estaba escondido.
    pub fn poner(&mut self, padre: isize, lugar: Lugar, ruta: &Path) {
        if self.ruta.as_deref() != Some(ruta) {
            self.quitar();
            self.ruta = Some(ruta.to_path_buf());
            self.reproductor = Reproductor::abrir(padre, lugar, ruta, self.arrancar, self.mudo);
            self.fallo = self.reproductor.is_none();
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
        self.reproductor = None;
        self.ruta = None;
        self.fallo = false;
        self.sonaba = false;
    }

    pub fn fallo(&self) -> bool {
        self.fallo
    }

    /// Si está sonando. Al terminar vuelve a empezar (con «Repetir») o
    /// queda en pausa en el primer cuadro, no en un cuadro negro.
    pub fn sonando(&mut self) -> bool {
        let Some(r) = &self.reproductor else { return false };
        let sonando = r.sonando();
        if !sonando && self.sonaba && r.detenido() {
            r.reproducir();
            if self.repetir {
                self.sonaba = true;
                return true;
            }
            r.pausar();
        }
        self.sonaba = sonando;
        sonando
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
        assert_eq!(h.tiempo(), (Duration::ZERO, None));
    }
}
