//! Las búsquedas recientes en la ventana completa: se ven en la tabla con
//! la caja vacía, igual que en la barra. Un clic la vuelve a buscar.

use gpui_kit::{Context, Window};

use super::Completa;
use crate::vista::recientes::ConRecientes;

impl ConRecientes for Completa {
    fn buscar_reciente(&mut self, indice: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(texto) = self.compartido.read(cx).historial.busquedas().get(indice).cloned() else { return };
        self.entrada.update(cx, |entrada, cx| {
            entrada.set_value(texto, window, cx);
            entrada.focus(window, cx);
        });
        self.al_escribir(window, cx);
    }

    fn olvidar(&mut self, indice: usize, _: &mut Window, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.olvidar(indice, cx));
    }

    fn olvidar_todo(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.olvidar_todo(cx));
    }
}
