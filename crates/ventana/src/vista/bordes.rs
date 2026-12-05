//! Las franjas invisibles de los lados y de abajo que se toman con el ratón
//! para cambiar el tamaño de la barra. Van encima de todo lo demás.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, CursorStyle, DispatchPhase, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, ParentElement, Styled, canvas, div, px,
};

use super::medidas::BORDE;
use crate::barra::Barra;
use crate::sistema::ventana::Borde;

/// Las esquinas se toman un poco más grandes que los lados: así es fácil atinarles.
const ESQUINA: f32 = BORDE * 2.;

pub fn dibujar(barra: &Barra, cx: &mut Context<Barra>) -> impl IntoElement {
    let franjas: [(Borde, CursorStyle); 5] = [
        (Borde::Izquierda, CursorStyle::ResizeLeftRight),
        (Borde::Derecha, CursorStyle::ResizeLeftRight),
        (Borde::Abajo, CursorStyle::ResizeUpDown),
        (Borde::AbajoIzquierda, CursorStyle::ResizeUpRightDownLeft),
        (Borde::AbajoDerecha, CursorStyle::ResizeUpLeftDownRight),
    ];
    div()
        .absolute()
        .inset_0()
        .children(franjas.map(|(borde, cursor)| franja(borde, cursor, cx)))
        .when(barra.estirando(), |d| d.child(seguir_al_cursor(cx)))
}

/// Mientras se estira, cada movimiento del ratón lleva el borde y soltar el
/// botón termina. Se escucha en toda la ventana: el cursor sale de la franja
/// (y de la barra) al estirar, y GPUI sigue mandando sus movimientos porque
/// tiene el ratón capturado desde que se apretó el botón.
fn seguir_al_cursor(cx: &mut Context<Barra>) -> impl IntoElement {
    let barra = cx.entity();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let al_mover = barra.clone();
            window.on_mouse_event(move |_: &MouseMoveEvent, fase, window, cx| {
                if fase == DispatchPhase::Bubble {
                    al_mover.read(cx).estirar(window);
                }
            });
            let al_soltar = barra.clone();
            window.on_mouse_event(move |evento: &MouseUpEvent, fase, window, cx| {
                if fase == DispatchPhase::Bubble && evento.button == MouseButton::Left {
                    al_soltar.update(cx, |b, cx| b.terminar_de_estirar(window, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

fn franja(borde: Borde, cursor: CursorStyle, cx: &mut Context<Barra>) -> AnyElement {
    let base = div().absolute();
    let lugar = match borde {
        Borde::Izquierda => base.left_0().top_0().bottom_0().w(px(BORDE)),
        Borde::Derecha => base.right_0().top_0().bottom_0().w(px(BORDE)),
        Borde::Abajo => base.left_0().right_0().bottom_0().h(px(BORDE)),
        Borde::AbajoIzquierda => base.left_0().bottom_0().size(px(ESQUINA)),
        Borde::AbajoDerecha => base.right_0().bottom_0().size(px(ESQUINA)),
    };
    lugar
        .cursor(cursor)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |barra, _, window, cx| {
                barra.empezar_a_estirar(borde, window);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .into_any_element()
}
