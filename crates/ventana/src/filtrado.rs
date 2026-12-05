//! Lo que comparten la barra y la ventana completa para filtrar: el panel
//! (abierto o no, y las unidades que ofrece) y qué pasa al cambiar algo. Cómo
//! se ve está en `vista::filtros`.

use std::time::{Duration, Instant};

use gpui_kit::{Context, Pixels, Point, Window};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::filtros::Filtros;
use crate::vista::tema::Tema;

#[derive(Debug, Default)]
pub struct PanelDeFiltros {
    pub abierto: bool,
    /// Se leen al abrir el panel: así aparece la USB recién puesta.
    pub unidades: Vec<char>,
    /// Cuándo lo cerró un clic afuera. Ese mismo clic, si fue en el botón
    /// «Filtros», llega después y no debe volver a abrirlo.
    pub cerrado_afuera: Option<Instant>,
}

/// Lo que tarda a lo más un clic entre que se pulsa y se suelta.
const MISMO_CLIC: Duration = Duration::from_millis(600);

impl PanelDeFiltros {
    /// `true` si el clic que llega es el mismo que acaba de cerrarlo.
    fn recien_cerrado(&mut self) -> bool {
        self.cerrado_afuera.take().is_some_and(|cuando| cuando.elapsed() < MISMO_CLIC)
    }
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
        panel.cerrado_afuera = None;
        self.tras_filtros(window, cx);
        cx.notify();
    }

    /// El botón «Filtros»: abre el panel o, si estaba abierto, lo cierra.
    fn alternar_filtros(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Con el panel abierto, al pulsar el botón primero llega el «clic
        // afuera» del panel, que ya lo cerró: no hay que reabrirlo.
        if self.panel_mut().recien_cerrado() {
            return;
        }
        if self.panel().abierto { self.cerrar_filtros(window, cx) } else { self.abrir_filtros(window, cx) }
    }

    /// Un clic fuera del panel lo cierra.
    fn cerrar_por_fuera(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.panel().abierto {
            return;
        }
        self.panel_mut().cerrado_afuera = Some(Instant::now());
        self.cerrar_filtros(window, cx);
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_clic_que_cerro_el_panel_no_lo_reabre() {
        let mut panel = PanelDeFiltros { cerrado_afuera: Some(Instant::now()), ..Default::default() };
        assert!(panel.recien_cerrado(), "el mismo clic: se ignora");
        assert!(!panel.recien_cerrado(), "se usa una sola vez");
    }

    #[test]
    fn un_clic_mucho_despues_si_abre() {
        let antes = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        let mut panel = PanelDeFiltros { cerrado_afuera: Some(antes), ..Default::default() };
        assert!(!panel.recien_cerrado());
    }
}
