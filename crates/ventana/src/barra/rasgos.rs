//! Lo que la barra presta a los filtros y al menú de cada resultado.

use gpui_kit::component::input::InputState;
use gpui_kit::{Context, Entity, Pixels, Point, Window, point, px};

use super::Barra;
use crate::busqueda::buscador::Buscador;
use crate::busqueda::estado::ruta_de;
use crate::filtrado::{ConFiltros, PanelDeFiltros};
use crate::operaciones::{ConOperaciones, Operaciones};
use crate::vista::medidas;
use crate::vista::tema::Tema;
use crate::vista::{filtros, menu};

impl ConFiltros for Barra {
    fn tema(&self) -> Tema {
        self.tema
    }

    fn buscador(&self) -> &Buscador {
        &self.buscador
    }

    fn buscador_mut(&mut self) -> &mut Buscador {
        &mut self.buscador
    }

    fn panel(&self) -> &PanelDeFiltros {
        &self.filtros
    }

    fn panel_mut(&mut self) -> &mut PanelDeFiltros {
        &mut self.filtros
    }

    fn donde_panel(&self, window: &Window) -> Point<Pixels> {
        let ancho = f32::from(window.viewport_size().width);
        point(px((ancho - filtros::ANCHO_PANEL - 8.).max(8.)), px(self.arriba_del_panel()))
    }

    fn tras_filtros(&mut self, window: &mut Window, _: &mut Context<Self>) {
        self.problema = None;
        self.ajustar_alto(window);
    }
}

impl ConOperaciones for Barra {
    fn operaciones(&mut self) -> &mut Operaciones {
        &mut self.operaciones
    }

    fn entrada(&self) -> &Entity<InputState> {
        &self.entrada
    }

    fn ruta_de_fila(&mut self, fila: Option<usize>) -> Option<std::path::PathBuf> {
        if let Some(fila) = fila {
            self.buscador.busqueda.elegir(fila);
        }
        self.buscador.busqueda.seleccionada().map(ruta_de)
    }

    fn fila_elegida(&self) -> usize {
        self.buscador.busqueda.seleccion()
    }

    fn mostrar_problema(&mut self, problema: String) {
        self.problema = Some(problema);
    }

    fn al_abrir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.anotar(&texto, cx);
        self.esconder(window);
    }

    fn al_cambiar(&mut self, window: &mut Window, _: &mut Context<Self>) {
        self.ajustar_alto(window);
    }

    fn donde_menu_de_teclado(&self, window: &Window) -> Point<Pixels> {
        let ancho = f32::from(window.bounds().size.width);
        point(px(ancho - menu::ANCHO_MENU - 12.), px(medidas::ALTO_CABEZA + 8.))
    }
}
