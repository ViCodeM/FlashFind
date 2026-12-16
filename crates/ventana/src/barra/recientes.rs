//! Las búsquedas recientes de la barra: se ven con el campo vacío y se
//! eligen con el ratón o con flechas y Enter.

use gpui_kit::{Context, Window};

use super::Barra;
use crate::vista::recientes::ConRecientes;

impl Barra {
    /// Sin nada escrito ni filtros, en lugar de resultados se ven las
    /// búsquedas recientes.
    pub(crate) fn mostrar_recientes(&self) -> bool {
        !self.recientes.is_empty()
            && self.buscador.busqueda.filtros.cuantos() == 0
            && self.buscador.busqueda.texto().trim().is_empty()
    }

    /// Flechas y Enter sobre las recientes. `false`: la tecla no era para ellas.
    pub(super) fn tecla_de_recientes(&mut self, tecla: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.mostrar_recientes() {
            return false;
        }
        let ultima = self.recientes.len() - 1;
        self.reciente = match (tecla, self.reciente) {
            ("down", None) => Some(0),
            ("down", Some(i)) => Some((i + 1).min(ultima)),
            ("up", Some(0)) => None,
            ("up", Some(i)) => Some(i - 1),
            ("enter", Some(i)) => {
                self.buscar_reciente(i, window, cx);
                return true;
            }
            ("up", None) => None,
            _ => return false,
        };
        if let Some(i) = self.reciente {
            self.lista_recientes.scroll_to_item(i);
        }
        cx.notify();
        true
    }

    /// Anota en el historial lo que llevó a algo (abrir o «Ver todos»).
    pub(super) fn anotar(&self, texto: &str, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.recordar(texto, cx));
    }
}

impl ConRecientes for Barra {
    /// Clic (o Enter) en una reciente: se vuelve a escribir y se busca.
    fn buscar_reciente(&mut self, indice: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(texto) = self.recientes.get(indice).cloned() else { return };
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
        self.reciente = None;
        self.compartido.update(cx, |c, cx| c.olvidar_todo(cx));
    }
}
