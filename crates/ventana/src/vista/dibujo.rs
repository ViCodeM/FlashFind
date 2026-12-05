//! Cómo se ve la barra: buscador arriba, resultados (o un mensaje) y el pie.

use chrono::Local;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Window, div, px, uniform_list,
};

use super::medidas::{ALTO_CABEZA, ALTO_FILA};
use super::tema::Tema;
use super::{bordes, fila, pie};
use crate::barra::Barra;
use crate::busqueda::estado::{Resultado, ruta_de};
use crate::sistema::iconos::Clave;

impl Render for Barra {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        div()
            .id("barra")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(tema.fondo)
            .border_1()
            .border_color(tema.borde)
            .text_color(tema.texto)
            .font_family("Segoe UI")
            .capture_key_down(cx.listener(Self::tecla))
            .child(self.cabeza(cx))
            .child(self.cuerpo(cx))
            .child(pie::dibujar(self, &tema))
            .child(bordes::dibujar(self, cx))
    }
}

impl Barra {
    fn cabeza(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(ALTO_CABEZA))
            .px(px(12.))
            .border_b_1()
            .border_color(self.tema.separador)
            .child(
                // La lupa también sirve para arrastrar la barra (como el pie).
                div()
                    .id("asa")
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(gpui_kit::WindowControlArea::Drag)
                    .child(Icon::new(IconName::Search).text_color(self.tema.tenue)),
            )
            .child(
                // Sin `min_w_0` el campo pide todo el ancho y saca de la vista a «Aa» y «ab».
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(17.))
                    .child(Input::new(&self.entrada).appearance(false).cleanable(true)),
            )
            .child(div().w(px(1.)).h(px(22.)).bg(self.tema.separador))
            .child(self.opcion("Aa", true, self.busqueda.distinguir_mayusculas, cx))
            .child(self.opcion("ab", false, self.busqueda.palabra_completa, cx).underline())
    }

    /// «Aa» y «ab»: prendidos se ven con el acento.
    fn opcion(
        &self,
        texto: &'static str,
        mayusculas: bool,
        prendida: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let tema = self.tema;
        div()
            .id(texto)
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .border_1()
            .text_size(px(13.))
            .cursor_pointer()
            .map(|b| {
                if prendida {
                    b.border_color(tema.acento).bg(tema.acento_fondo).text_color(tema.acento)
                } else {
                    b.border_color(tema.fondo).text_color(tema.tenue).hover(|b| b.bg(tema.seleccion))
                }
            })
            .on_click(cx.listener(move |barra, _, _, cx| barra.alternar(mayusculas, cx)))
            .child(texto)
    }

    fn cuerpo(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let mensaje = |texto: String, color| {
            div()
                .flex()
                .items_center()
                .h(px(ALTO_FILA))
                .mx(px(6.))
                .my(px(6.))
                .px(px(10.))
                .text_size(px(13.))
                .text_color(color)
                .child(texto)
                .into_any_element()
        };
        if let Some(problema) = &self.problema {
            return mensaje(problema.clone(), tema.error);
        }
        let cuantas = match self.busqueda.resultado() {
            Resultado::Vacio => return div().into_any_element(),
            Resultado::Invalida(motivo) => return mensaje(format!("Consulta no válida: {motivo}"), tema.error),
            Resultado::Fallo(motivo) => return mensaje(motivo.clone(), tema.sin_servicio),
            Resultado::Filas { filas, .. } if filas.is_empty() => {
                return mensaje(format!("Sin resultados para «{}»", self.busqueda.texto().trim()), tema.tenue);
            }
            Resultado::Filas { filas, .. } => filas.len(),
        };
        // Solo se dibujan las filas a la vista; la rueda del ratón y las
        // flechas bajan por todas, y al acercarse al final se piden más.
        let lista = uniform_list(
            "resultados",
            cuantas,
            cx.processor(move |barra, visibles: std::ops::Range<usize>, _, cx| {
                barra.mas_si_hace_falta(visibles.end);
                visibles.map(|i| barra.fila(i, tema, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.lista)
        .size_full();
        div().flex_1().min_h_0().p(px(6.)).child(lista).into_any_element()
    }

    fn fila(&mut self, i: usize, tema: Tema, cx: &mut Context<Self>) -> AnyElement {
        let Some(f) = self.busqueda.fila(i).cloned() else { return div().into_any_element() };
        let icono = self.icono(Clave::de(&f.nombre, &ruta_de(&f), f.es_carpeta));
        let elegida = self.busqueda.seleccion();
        let datos = fila::Datos {
            fila: &f,
            palabras: &self.palabras,
            distinguir_mayusculas: self.busqueda.distinguir_mayusculas,
            icono,
            elegida: i == elegida,
            hoy: Local::now().date_naive(),
        };
        fila::dibujar(datos, &tema)
            .id(("fila", i))
            .on_click(cx.listener(move |barra, evento: &gpui_kit::ClickEvent, window, cx| {
                barra.clic_en_fila(i, evento.click_count(), window, cx);
            }))
            .when(i != elegida, |f| f.hover(|f| f.bg(tema.seleccion)))
            .into_any_element()
    }
}
