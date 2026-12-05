//! Las búsquedas recientes, cuando la barra está sin nada escrito: un
//! título con «Borrar historial» y una fila por búsqueda (reloj, texto y su
//! × para quitarla). Clic o Enter la vuelve a buscar.

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};

use super::tema::Tema;
use crate::barra::Barra;

const ALTO_TITULO: f32 = 30.;
const ALTO_RECIENTE: f32 = 36.;
/// Margen arriba y abajo de la lista.
const MARGEN: f32 = 12.;

/// Lo que ocupan `n` búsquedas recientes con su título.
pub fn alto(n: usize) -> f32 {
    ALTO_TITULO + n as f32 * ALTO_RECIENTE + MARGEN
}

pub fn dibujar(barra: &Barra, cx: &mut Context<Barra>) -> AnyElement {
    let tema = barra.tema;
    let titulo = titulo(tema, cx);
    let filas: Vec<_> = barra
        .recientes
        .iter()
        .enumerate()
        .map(|(i, texto)| fila(i, texto.clone(), barra.reciente == Some(i), tema, cx))
        .collect();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .p(px(6.))
        .child(titulo)
        // Pueden ser hasta 100: las que no caben se ven bajando con la rueda.
        .child(
            div()
                .id("lista-de-recientes")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&barra.lista_recientes)
                .children(filas),
        )
        .into_any_element()
}

fn titulo(tema: Tema, cx: &mut Context<Barra>) -> AnyElement {
    div()
        .h(px(ALTO_TITULO))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.))
        .text_color(tema.tenue)
        .child("Búsquedas recientes")
        .child(
            div()
                .id("borrar-historial")
                .px(px(6.))
                .py(px(2.))
                .rounded(px(5.))
                .text_color(tema.acento)
                .cursor_pointer()
                .hover(|b| b.bg(tema.seleccion))
                .child("Borrar historial")
                .on_click(cx.listener(|barra, _, window, cx| barra.olvidar_todo(window, cx))),
        )
        .into_any_element()
}

fn fila(i: usize, texto: String, elegida: bool, tema: Tema, cx: &mut Context<Barra>) -> AnyElement {
    div()
        .id(("reciente", i))
        .h(px(ALTO_RECIENTE))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(5.))
        .border_1()
        .cursor_pointer()
        .map(|f| if elegida { f.border_color(tema.acento).bg(tema.seleccion) } else { f.border_color(tema.fondo) })
        .when(!elegida, |f| f.hover(|f| f.bg(tema.seleccion)))
        .child(Icon::new(gpui_kit::assets::IconName::RotateCcwClock).size(px(16.)).text_color(tema.tenue))
        .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).text_color(tema.texto).child(texto))
        .child(quitar(i, tema, cx))
        .on_click(cx.listener(move |barra, _, window, cx| barra.buscar_reciente(i, window, cx)))
        .into_any_element()
}

/// La × de una búsqueda: la quita del historial sin buscarla.
fn quitar(i: usize, tema: Tema, cx: &mut Context<Barra>) -> impl IntoElement {
    div()
        .id(("quitar-reciente", i))
        .flex_none()
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .text_color(tema.tenue)
        .hover(|x| x.bg(tema.acento_fondo).text_color(tema.texto))
        .child(Icon::new(gpui_kit::assets::IconName::X).size(px(13.)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |barra, _, window, cx| {
            cx.stop_propagation();
            barra.olvidar(i, window, cx);
        }))
}
