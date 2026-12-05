//! Lo que comparten la barra y la ventana completa para filtrar: el panel
//! (abierto o no, y las unidades que ofrece) y qué pasa al cambiar algo. Cómo
//! se ve está en `vista::filtros`.

use gpui_kit::{Context, Pixels, Point, Window};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::filtros::Filtros;
use crate::vista::tema::Tema;

#[derive(Debug, Default)]
pub struct PanelDeFiltros {
    pub abierto: bool,
    /// Se leen al abrir el panel: así aparece la USB recién puesta.
    pub unidades: Vec<char>,
}

pub trait ConFiltros: Sized + 'static {
    fn tema(&self) -> Tema;
    fn buscador(&self) -> &Buscador;
    fn buscador_mut(&mut self) -> &mut Buscador;
    fn panel(&self) -> &PanelDeFiltros;
    fn panel_mut(&mut self) -> &mut PanelDeFiltros;
    /// Dónde se abre el panel (arriba a la izquierda).
    fn donde_panel(&self, window: &Window) -> Point<Pixels>;
    /// Después de abrir, cerrar o cambiar algo (la barra ajusta su alto).
    fn tras_filtros(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn filtros(&self) -> &Filtros {
        &self.buscador().busqueda.filtros
    }

    fn abrir_filtros(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.panel_mut();
        panel.unidades = crate::sistema::unidades::presentes();
        panel.abierto = true;
        self.tras_filtros(window, cx);
        cx.notify();
    }

    fn cerrar_filtros(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panel_mut().abierto = false;
        self.tras_filtros(window, cx);
        cx.notify();
    }

    fn filtrar(&mut self, cambio: impl FnOnce(&mut Filtros), window: &mut Window, cx: &mut Context<Self>) {
        self.buscador_mut().filtrar(cambio);
        self.tras_filtros(window, cx);
        cx.notify();
    }
}
