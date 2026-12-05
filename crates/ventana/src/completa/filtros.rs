//! El botón «Filtros», su panel y las etiquetas con × debajo del buscador.
//! Cada opción es una pastilla: prendida se ve con el acento, y un segundo
//! clic la apaga. Todo cambia la búsqueda al momento.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, point, px,
};

use super::Completa;
use crate::busqueda::filtros::{CLASES, FECHAS, Filtros, TAMANOS, TIPOS};
use crate::vista::tema::Tema;

const ANCHO_PANEL: f32 = 380.;
/// Debajo del buscador (margen de 16 + campo de 40 + 6).
const ARRIBA_DEL_PANEL: f32 = 62.;

/// «Filtros» o «Filtros (2)»: con filtros puestos se ve con el acento.
pub fn boton(completa: &Completa, cx: &mut Context<Completa>) -> Stateful<Div> {
    let tema = completa.tema;
    let cuantos = completa.buscador.busqueda.filtros.cuantos();
    let texto = if cuantos == 0 { "Filtros".to_string() } else { format!("Filtros ({cuantos})") };
    div()
        .id("filtros")
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(5.))
        .border_1()
        .text_size(px(13.))
        .cursor_pointer()
        .map(|b| {
            if cuantos > 0 || completa.filtros_abierto {
                b.border_color(tema.acento).bg(tema.acento_fondo).text_color(tema.acento)
            } else {
                b.border_color(tema.borde).text_color(tema.tenue).hover(|b| b.bg(tema.seleccion))
            }
        })
        .child(Icon::new(Lucide::ListFilter).size(px(14.)))
        .child(texto)
        .on_click(cx.listener(|c, _, _, cx| c.abrir_filtros(cx)))
}

/// Las etiquetas de los filtros puestos, cada una con su ×.
pub fn etiquetas(completa: &Completa, cx: &mut Context<Completa>) -> Option<Div> {
    let tema = completa.tema;
    let etiquetas = completa.buscador.busqueda.filtros.etiquetas();
    if etiquetas.is_empty() {
        return None;
    }
    let mas_de_una = etiquetas.len() > 1;
    let pastillas = etiquetas.into_iter().enumerate().map(|(i, (grupo, texto))| {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(26.))
            .pl(px(10.))
            .pr(px(4.))
            .rounded(px(5.))
            .border_1()
            .border_color(tema.borde)
            .bg(tema.fondo)
            .text_size(px(12.))
            .child(texto)
            .child(
                div()
                    .id(("quitar-filtro", i))
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .text_color(tema.tenue)
                    .cursor_pointer()
                    .hover(|x| x.bg(tema.seleccion).text_color(tema.texto))
                    .child(Icon::new(Lucide::X).size(px(12.)))
                    .on_click(cx.listener(move |c, _, _, cx| c.filtrar(|f| f.quitar(grupo), cx))),
            )
    });
    Some(
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(pastillas)
            .when(mas_de_una, |fila| fila.child(quitar_todos(tema, cx))),
    )
}

fn quitar_todos(tema: Tema, cx: &mut Context<Completa>) -> impl IntoElement {
    div()
        .id("quitar-filtros")
        .px(px(6.))
        .h(px(26.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .text_size(px(12.))
        .text_color(tema.acento)
        .cursor_pointer()
        .hover(|b| b.bg(tema.seleccion))
        .child("Quitar filtros")
        .on_click(cx.listener(|c, _, _, cx| c.filtrar(|f| *f = Filtros::default(), cx)))
}

/// El panel abierto: un grupo por renglón, encima de la tabla.
pub fn panel(completa: &Completa, window: &Window, cx: &mut Context<Completa>) -> impl IntoElement {
    let tema = completa.tema;
    let f = &completa.buscador.busqueda.filtros;
    let unidades: Vec<(char, SharedString)> =
        completa.unidades.iter().map(|u| (*u, SharedString::from(format!("{u}:")))).collect();
    let grupos = [
        grupo("Unidad", "u", &unidades, f.unidad, |f, v| f.unidad = v, tema, cx),
        grupo("Tipo", "t", &con_nombres(&TIPOS), f.tipo, |f, v| f.tipo = v, tema, cx),
        grupo("Clase", "c", &con_nombres(&CLASES), f.clase, |f, v| f.clase = v, tema, cx),
        grupo("Modificado", "m", &con_nombres(&FECHAS), f.fecha, |f, v| f.fecha = v, tema, cx),
        grupo("Tamaño", "s", &con_nombres(&TAMANOS), f.tamano, |f, v| f.tamano = v, tema, cx),
    ];
    let ancho = f32::from(window.viewport_size().width);
    let donde = point(px(ancho - ANCHO_PANEL - 16.), px(ARRIBA_DEL_PANEL));
    deferred(
        anchored().position(donde).snap_to_window_with_margin(px(8.)).child(
            div()
                .id("panel-filtros")
                .w(px(ANCHO_PANEL))
                .flex()
                .flex_col()
                .gap(px(14.))
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(tema.borde)
                .bg(tema.fondo)
                .text_color(tema.texto)
                .on_mouse_down_out(cx.listener(|c, _, _, cx| c.cerrar_filtros(cx)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(grupos)
                .child(div().h(px(1.)).bg(tema.borde))
                .child(pie_del_panel(tema, cx)),
        ),
    )
    .with_priority(1)
}

fn con_nombres<T: Copy>(lista: &[(T, &'static str)]) -> Vec<(T, SharedString)> {
    lista.iter().map(|(v, n)| (*v, SharedString::from(*n))).collect()
}

/// Un grupo: su título y sus pastillas. Clic en la prendida la apaga.
#[allow(clippy::too_many_arguments)]
fn grupo<T: Copy + PartialEq + 'static>(
    titulo: &'static str,
    clave: &'static str,
    opciones: &[(T, SharedString)],
    actual: Option<T>,
    poner: fn(&mut Filtros, Option<T>),
    tema: Tema,
    cx: &mut Context<Completa>,
) -> AnyElement {
    let pastillas = opciones.iter().enumerate().map(|(i, (valor, nombre))| {
        let prendida = actual == Some(*valor);
        let nuevo = if prendida { None } else { Some(*valor) };
        div()
            .id(SharedString::from(format!("filtro-{clave}-{i}")))
            .h(px(28.))
            .px(px(10.))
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
                    b.border_color(tema.borde).text_color(tema.texto).hover(|b| b.bg(tema.seleccion))
                }
            })
            .child(nombre.clone())
            .on_click(cx.listener(move |c, _, _, cx| c.filtrar(move |f| poner(f, nuevo), cx)))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(div().text_size(px(12.)).text_color(tema.tenue).child(titulo))
        .child(div().flex().flex_wrap().gap(px(6.)).children(pastillas))
        .into_any_element()
}

fn pie_del_panel(tema: Tema, cx: &mut Context<Completa>) -> impl IntoElement {
    div().flex().justify_between().items_center().child(quitar_todos(tema, cx)).child(
        div()
            .id("listo-filtros")
            .h(px(30.))
            .px(px(14.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .bg(tema.acento)
            .text_color(gpui_kit::rgba(0xFFFFFFFF))
            .text_size(px(13.))
            .cursor_pointer()
            .child("Listo")
            .on_click(cx.listener(|c, _, _, cx| c.cerrar_filtros(cx))),
    )
}
