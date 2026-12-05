//! El pie de la barra: si el servicio está en vivo, cuántos resultados hubo
//! y en cuánto tiempo, «Ver todos» y las teclas que sirven. Su hueco mueve
//! la barra.

use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    WindowControlArea, div, px,
};

use super::medidas::ALTO_PIE;
use super::partes;
use super::tema::Tema;
use crate::barra::Barra;
use crate::busqueda::estado::Resultado;

/// `ancho` es el de la barra: si es angosta, se muestran menos teclas para
/// que nada quede cortado.
pub fn dibujar(barra: &Barra, ancho: f32, cx: &mut Context<Barra>) -> Div {
    let tema = barra.tema;
    let busqueda = &barra.buscador.busqueda;
    let hay_filas = matches!(busqueda.resultado(), Resultado::Filas { filas, .. } if !filas.is_empty());
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(14.))
        .h(px(ALTO_PIE))
        .px(px(14.))
        .border_t_1()
        .border_color(tema.separador)
        .bg(tema.pie)
        .text_size(px(12.))
        .text_color(tema.tenue)
        .child(partes::conexion(&barra.compartido.read(cx).conexion, tema))
        .child(partes::cuenta_o_aviso(busqueda, &barra.operaciones, tema))
        .children(partes::opciones_prendidas(busqueda).map(|texto| div().text_color(tema.acento).child(texto)))
        // El hueco del pie sirve para arrastrar la barra a otro lado.
        .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
        .when(hay_filas, |pie| pie.child(ver_todos(tema, cx)))
        .children(TECLAS[..teclas_que_caben(ancho)].iter().map(|(tecla, que)| tecla_y_texto(tecla, que, &tema)))
}

const TECLAS: [(&str, &str); 3] = [("↑↓", "moverse"), ("Enter", "abrir"), ("Esc", "cerrar")];

/// Cuántas teclas caben junto al estado, la cuenta y «Ver todos».
fn teclas_que_caben(ancho: f32) -> usize {
    match ancho {
        a if a >= 760. => 3,
        a if a >= 680. => 2,
        a if a >= 600. => 1,
        _ => 0,
    }
}

/// Abre la ventana completa con lo mismo que se buscó aquí.
fn ver_todos(tema: Tema, cx: &mut Context<Barra>) -> impl IntoElement {
    div()
        .id("ver-todos")
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(6.))
        .h(px(24.))
        .rounded(px(5.))
        .text_color(tema.acento)
        .cursor_pointer()
        .hover(|b| b.bg(tema.seleccion))
        .child("Ver todos")
        .child(Icon::new(IconName::ExternalLink).size(px(13.)))
        .on_click(cx.listener(|barra, _, window, cx| barra.ver_todos(window, cx)))
}

fn tecla_y_texto(tecla: &str, que: &str, tema: &Tema) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .px(px(5.))
                .rounded(px(4.))
                .border_1()
                .border_color(tema.borde)
                .bg(tema.fondo)
                .text_size(px(11.))
                .child(tecla.to_string()),
        )
        .child(que.to_string())
}
