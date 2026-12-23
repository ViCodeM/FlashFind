//! Dónde queda la barra y qué alto tiene: sigue a lo que se muestra.

use gpui_kit::{Window, px, size};

use super::Barra;
use crate::busqueda::estado::Resultado;
use crate::vista::medidas;
use crate::vista::{dialogo, filtros, menu, recientes};

impl Barra {
    /// Anota dónde quedó (se pudo arrastrar) y lo guarda solo si cambió. En
    /// prueba no se guarda: el lugar es el del usuario, no el de la prueba.
    pub(super) fn recordar_lugar(&mut self, window: &Window) {
        let origen = window.bounds().origin;
        self.lugar.x = f32::from(origen.x);
        self.lugar.y = f32::from(origen.y);
        if self.lugar != self.guardado && !crate::prueba::sin_foco() {
            self.lugar.guardar();
            self.guardado = self.lugar;
        }
    }

    /// El alto sigue a lo que se muestra, hasta el alto máximo que eligió el
    /// usuario. Mientras estira un borde, manda él.
    ///
    /// Escondida no se toca: cambiar el tamaño de una ventana en Windows la
    /// activa (GPUI no pasa `SWP_NOACTIVATE`) y le quitaría el teclado a lo
    /// que el usuario tenga delante (#132).
    pub(super) fn ajustar_alto(&self, window: &mut Window) {
        if self.se_ve() {
            self.poner_alto(window);
        }
    }

    /// Calcula el alto y, solo si cambió, se lo pide a la ventana.
    pub(super) fn poner_alto(&self, window: &mut Window) {
        if self.estiron.is_some() {
            return;
        }
        let busqueda = &self.buscador.busqueda;
        let (filas, mensaje) = match busqueda.resultado() {
            Resultado::Vacio => (0, false),
            Resultado::Filas { filas, .. } if !filas.is_empty() => (filas.len().min(busqueda.filas() as usize), false),
            _ => (0, true),
        };
        let etiquetas = self.alto_de_etiquetas();
        let cuerpo = if self.mostrar_recientes() && self.problema.is_none() {
            medidas::alto(0, false) + recientes::alto(self.recientes.len())
        } else {
            medidas::alto(filas, mensaje || self.problema.is_some())
        };
        let mut alto = (cuerpo + etiquetas).min(self.lugar.alto_maximo);
        // El menú, los diálogos y el panel de filtros se dibujan dentro de la
        // barra: mientras estén abiertos, crece lo que haga falta para que se
        // vean enteros.
        if self.filtros.abierto {
            alto = alto.max(self.arriba_del_panel() + filtros::ALTO_PANEL + 8.);
        } else if self.operaciones.dialogo.is_some() {
            alto = alto.max(medidas::ALTO_CABEZA + dialogo::ALTO_DIALOGO);
        } else if let Some(abierto) = &self.operaciones.menu {
            alto = alto.max(f32::from(abierto.donde.y) + menu::alto(abierto) + 12.);
        }
        let ahora = window.bounds().size;
        let igual =
            (f32::from(ahora.width) - self.lugar.ancho).abs() < 0.5 && (f32::from(ahora.height) - alto).abs() < 0.5;
        if !igual {
            window.resize(size(px(self.lugar.ancho), px(alto)));
        }
    }

    pub(super) fn alto_de_etiquetas(&self) -> f32 {
        if self.buscador.busqueda.filtros.cuantos() > 0 { filtros::ALTO_ETIQUETAS } else { 0. }
    }

    /// El panel de filtros se abre justo debajo del buscador y las etiquetas.
    pub(super) fn arriba_del_panel(&self) -> f32 {
        medidas::ALTO_CABEZA + self.alto_de_etiquetas() + 4.
    }
}
