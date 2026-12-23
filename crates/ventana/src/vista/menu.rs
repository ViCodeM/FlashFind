//! El menú de un resultado y el botón de tres puntos que lo abre. Igual en
//! la barra y en la ventana completa.

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    ClickEvent, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, anchored, deferred, div, point, px,
};

use super::tema::Tema;
use crate::operaciones::{Accion, ConOperaciones, Menu, Opcion};

pub const ANCHO_MENU: f32 = 300.;
const ALTO_OPCION: f32 = 36.;

/// Lo que mide abierto: sus renglones, la raya y los márgenes.
pub fn alto(menu: &Menu) -> f32 {
    ALTO_OPCION * menu.opciones().len() as f32 + 9. + 8.
}

/// Los tres puntos al final de una fila.
pub fn boton<V: ConOperaciones>(fila: usize, tema: Tema, cx: &mut Context<V>) -> Stateful<Div> {
    div()
        .id(("menu", fila))
        .flex_none()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_color(tema.tenue)
        .cursor_pointer()
        .hover(|b| b.bg(tema.acento_fondo).text_color(tema.texto))
        .child(Icon::new(gpui_kit::assets::IconName::EllipsisVertical).size(px(16.)))
        .on_click(cx.listener(move |v, evento: &ClickEvent, window, cx| {
            cx.stop_propagation();
            let donde = evento.position() + point(px(-ANCHO_MENU + 20.), px(14.));
            v.abrir_menu(fila, donde, window, cx);
        }))
}

/// El menú abierto, encima de todo y dentro de la ventana.
pub fn dibujar<V: ConOperaciones>(menu: &Menu, tema: Tema, cx: &mut Context<V>) -> impl IntoElement {
    let mut lista: Vec<gpui_kit::AnyElement> = Vec::new();
    for (i, (que, texto, atajo)) in menu.opciones().into_iter().enumerate() {
        // La papelera va aparte, debajo de una raya; los equipos, debajo de «Volver».
        if Menu::raya_antes(que) {
            lista.push(div().h(px(1.)).my(px(4.)).bg(tema.borde).into_any_element());
        }
        let peligro = que == Opcion::Accion(Accion::Papelera);
        lista.push(opcion(i, que, texto, atajo, i == menu.marcada, peligro, tema, cx));
    }
    deferred(
        anchored().position(menu.donde).snap_to_window_with_margin(px(8.)).child(
            div()
                .id("menu-abierto")
                .w(px(ANCHO_MENU))
                .p(px(4.))
                .rounded(px(8.))
                .border_1()
                .border_color(tema.borde)
                .bg(tema.fondo)
                .text_size(px(14.))
                .on_mouse_down_out(cx.listener(|v, _, window, cx| v.cancelar(window, cx)))
                .children(lista),
        ),
    )
    .with_priority(1)
}

#[allow(clippy::too_many_arguments)]
fn opcion<V: ConOperaciones>(
    i: usize,
    que: Opcion,
    texto: String,
    atajo: &'static str,
    marcada: bool,
    peligro: bool,
    tema: Tema,
    cx: &mut Context<V>,
) -> gpui_kit::AnyElement {
    div()
        .id(("opcion", i))
        .h(px(ALTO_OPCION))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_between()
        .rounded(px(5.))
        .cursor_pointer()
        .text_color(if peligro { tema.error } else { tema.texto })
        .when(marcada, |o| o.bg(tema.seleccion))
        .hover(|o| o.bg(tema.seleccion))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |v, _, window, cx| v.elegir(que, window, cx)))
        .child(texto)
        .child(div().text_size(px(12.)).text_color(tema.tenue).child(atajo))
        .into_any_element()
}

/// Para la fila: con clic derecho se abre el mismo menú donde está el ratón.
pub fn con_clic_derecho<V: ConOperaciones>(fila_div: Stateful<Div>, fila: usize, cx: &mut Context<V>) -> Stateful<Div> {
    fila_div.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |v, evento: &gpui_kit::MouseDownEvent, window, cx| {
            v.abrir_menu(fila, evento.position, window, cx);
        }),
    )
}
