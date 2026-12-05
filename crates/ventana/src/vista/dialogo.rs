//! Los diálogos propios (no los de Windows): renombrar y confirmar la
//! papelera. Como los modales de Nucleo.VM: fondo oscurecido, caja con
//! borde, título, texto y los botones a la derecha.

use gpui_kit::component::input::Input;
use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Rgba, StatefulInteractiveElement,
    Styled, deferred, div, px, rgba,
};

use super::tema::Tema;
use crate::operaciones::{ConOperaciones, Dialogo};

pub const ALTO_DIALOGO: f32 = 230.;

pub fn dibujar<V: ConOperaciones>(dialogo: &Dialogo, tema: Tema, cx: &mut Context<V>) -> impl IntoElement {
    let caja = match dialogo {
        Dialogo::Renombrar { ruta, entrada, error } => {
            let carpeta = ruta.parent().map(|p| p.display().to_string()).unwrap_or_default();
            caja(tema)
                .child(titulo("Renombrar"))
                .child(texto(format!("En {carpeta}"), tema.tenue))
                .child(
                    div()
                        .h(px(38.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(tema.acento)
                        .bg(tema.pagina)
                        .child(Input::new(entrada).appearance(false)),
                )
                .children(error.clone().map(|e| texto(e, tema.error)))
                .child(botones(tema, "Renombrar", tema.acento, rgba(0xFFFFFFFF), cx))
        }
        Dialogo::Papelera { ruta } => {
            let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            caja(tema)
                .child(titulo("Enviar a la papelera"))
                .child(texto(format!("«{nombre}» se puede recuperar desde la papelera de reciclaje."), tema.tenue))
                .child(botones(tema, "Enviar a la papelera", tema.error, rgba(0xFFFFFFFF), cx))
        }
    };
    deferred(
        div()
            .id("fondo-dialogo")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .bg(rgba(0x000000A6))
            .on_click(cx.listener(|v, _, window, cx| v.cancelar(window, cx)))
            .child(caja.id("caja-dialogo").on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())),
    )
    .with_priority(2)
}

fn caja(tema: Tema) -> Div {
    div()
        .w_full()
        .max_w(px(420.))
        .flex()
        .flex_col()
        .gap_3()
        .p(px(20.))
        .rounded(px(8.))
        .border_1()
        .border_color(tema.borde)
        .bg(tema.fondo)
        .text_color(tema.texto)
}

fn titulo(texto: &'static str) -> impl IntoElement {
    div().text_size(px(16.)).font_weight(gpui_kit::FontWeight::SEMIBOLD).child(texto)
}

fn texto(texto: String, color: Rgba) -> impl IntoElement {
    div().text_size(px(13.)).text_color(color).child(texto)
}

/// «Cancelar» y el botón principal (azul, o rojo si borra).
fn botones<V: ConOperaciones>(
    tema: Tema,
    principal: &'static str,
    color: Rgba,
    letra: Rgba,
    cx: &mut Context<V>,
) -> impl IntoElement {
    div()
        .flex()
        .justify_end()
        .gap_2()
        .mt(px(4.))
        .child(
            boton("cancelar", "Cancelar", tema.fondo, tema.borde, tema.texto)
                .hover(|b| b.bg(tema.seleccion))
                .on_click(cx.listener(|v, _, window, cx| v.cancelar(window, cx))),
        )
        .child(
            boton("confirmar", principal, color, color, letra)
                .on_click(cx.listener(|v, _, window, cx| v.confirmar(window, cx))),
        )
}

fn boton(id: &'static str, texto: &'static str, fondo: Rgba, borde: Rgba, letra: Rgba) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(borde)
        .bg(fondo)
        .text_color(letra)
        .text_size(px(14.))
        .cursor_pointer()
        .child(texto)
}
