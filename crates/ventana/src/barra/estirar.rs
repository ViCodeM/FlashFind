//! Cambiar el tamaño de la barra arrastrando un borde.

use gpui_kit::{Context, Window, px, size};

use super::Barra;
use crate::sistema::ventana::Borde;
use crate::vista::medidas;

impl Barra {
    /// Se tomó un borde: desde aquí lo sigue al cursor hasta soltar el botón.
    pub(crate) fn empezar_a_estirar(&mut self, borde: Borde, window: &mut Window) {
        let minimo = (medidas::ANCHO_MINIMO, medidas::alto(0, false));
        self.estiron = self.nativa.and_then(|n| n.empezar_a_estirar(borde, minimo, window.scale_factor()));
    }

    pub(crate) fn estirando(&self) -> bool {
        self.estiron.is_some()
    }

    /// El tamaño nuevo se le pide a GPUI, que acomoda todo al momento.
    pub(crate) fn estirar(&self, window: &mut Window) {
        let (Some(nativa), Some(estiron)) = (self.nativa, &self.estiron) else { return };
        let Some(r) = nativa.estirar(estiron) else { return };
        let escala = window.scale_factor();
        window.resize(size(px((r.der - r.izq) as f32 / escala), px((r.abajo - r.arriba) as f32 / escala)));
    }

    /// Se soltó el borde: queda el nuevo ancho (y el alto máximo, si fue un
    /// borde de abajo) y cuántas filas caben.
    pub(crate) fn terminar_de_estirar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(estiron) = self.estiron.take() else { return };
        let tamano = window.bounds().size;
        self.lugar.ancho = f32::from(tamano.width).max(medidas::ANCHO_MINIMO);
        if estiron.borde.cambia_alto() {
            self.lugar.alto_maximo = f32::from(tamano.height).max(medidas::alto_minimo());
        }
        self.recordar_lugar(window);
        self.buscador.busqueda.cambiar_filas(self.lugar.filas());
        self.ajustar_alto(window);
        cx.notify();
    }
}
