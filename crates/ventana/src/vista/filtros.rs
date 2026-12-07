//! El botón «Filtros», su panel y las etiquetas con × debajo del buscador.
//! Igual en la barra y en la ventana completa. Cada opción es una pastilla:
//! prendida se ve con el acento, y un segundo clic la apaga. Todo cambia la
//! búsqueda al momento.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, px,
};

use super::tema::Tema;
use crate::busqueda::filtros::{CLASES, FECHAS, Filtros, TAMANOS, TIPOS};
use crate::filtrado::ConFiltros;

pub const ANCHO_PANEL: f32 = 380.;
/// Lo que mide abierto (cinco grupos, Clase en dos renglones, y el pie).
pub const ALTO_PANEL: f32 = 450.;
/// La fila de etiquetas con su margen.
pub const ALTO_ETIQUETAS: f32 = 26. + 16.;

/// «Filtros» o «Filtros (2)»: con filtros puestos se ve con el acento.
pub fn boton<V: ConFiltros>(v: &V, cx: &mut Context<V>) -> Stateful<Div> {
    let tema = v.tema();
    let cuantos = v.filtros().cuantos();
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
            if cuantos > 0 || v.panel().abierto {
                b.border_color(tema.acento).bg(tema.acento_fondo).text_color(tema.acento)
            } else {
                b.border_color(tema.borde).text_color(tema.tenue).hover(|b| b.bg(tema.seleccion))
            }
        })
        .child(Icon::new(Lucide::ListFilter).size(px(14.)))
        .child(texto)
        .on_click(cx.listener(|c, _, window, cx| c.alternar_filtros(window, cx)))
}

/// Las etiquetas de los filtros puestos, cada una con su ×.
pub fn etiquetas<V: ConFiltros>(v: &V, cx: &mut Context<V>) -> Option<Div> {
    let tema = v.tema();
    let etiquetas = v.filtros().etiquetas();
    if etiquetas.is_empty() {
        return None;
    }
    let mas_de_una = etiquetas.len() > 1;
    let pastillas = etiquetas.into_iter().enumerate().map(|(i, (grupo, texto))| {
        let quitar = quitar_uno(i, tema)
            .on_click(cx.listener(move |c, _, window, cx| c.filtrar(|f| f.quitar(grupo), window, cx)));
        etiqueta(texto, tema).child(quitar)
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

/// Una etiqueta: el filtro puesto; su × la pone quien la usa.
fn etiqueta(texto: impl IntoElement, tema: Tema) -> Div {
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
}

fn quitar_uno(i: usize, tema: Tema) -> Stateful<Div> {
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
}

fn quitar_todos<V: ConFiltros>(tema: Tema, cx: &mut Context<V>) -> impl IntoElement {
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
        .on_click(cx.listener(|c, _, window, cx| c.filtrar(|f| *f = Filtros::default(), window, cx)))
}

/// El panel abierto: un grupo por renglón, encima de la lista.
pub fn panel<V: ConFiltros>(v: &V, window: &Window, cx: &mut Context<V>) -> impl IntoElement {
    let tema = v.tema();
    let f = v.filtros().clone();
    let unidades: Vec<(char, SharedString)> =
        v.panel().unidades.iter().map(|u| (*u, SharedString::from(format!("{u}:")))).collect();
    let grupos = [
        grupo("Unidad", "u", &unidades, f.unidad, |f, v| f.unidad = v, tema, cx),
        grupo("Tipo", "t", &con_nombres(&TIPOS), f.tipo, |f, v| f.tipo = v, tema, cx),
        grupo("Clase", "c", &con_nombres(&CLASES), f.clase, |f, v| f.clase = v, tema, cx),
        grupo("Modificado", "m", &con_nombres(&FECHAS), f.fecha, |f, v| f.fecha = v, tema, cx),
        grupo("Tamaño", "s", &con_nombres(&TAMANOS), f.tamano, |f, v| f.tamano = v, tema, cx),
    ];
    let donde = v.donde_panel(window);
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
                .on_mouse_down_out(cx.listener(|c, _, window, cx| c.cerrar_por_fuera(window, cx)))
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
fn grupo<V: ConFiltros, T: Copy + PartialEq + 'static>(
    titulo: &'static str,
    clave: &'static str,
    opciones: &[(T, SharedString)],
    actual: Option<T>,
    poner: fn(&mut Filtros, Option<T>),
    tema: Tema,
    cx: &mut Context<V>,
) -> AnyElement {
    let pastillas = opciones.iter().enumerate().map(|(i, (valor, nombre))| {
        let prendida = actual == Some(*valor);
        let nuevo = if prendida { None } else { Some(*valor) };
        pastilla(format!("filtro-{clave}-{i}"), nombre.clone(), prendida, tema)
            .on_click(cx.listener(move |c, _, window, cx| c.filtrar(move |f| poner(f, nuevo), window, cx)))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(div().text_size(px(12.)).text_color(tema.tenue).child(titulo))
        .child(div().flex().flex_wrap().gap(px(6.)).children(pastillas))
        .into_any_element()
}

/// Una opción del panel: prendida, con el acento.
fn pastilla(id: String, nombre: SharedString, prendida: bool, tema: Tema) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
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
        .child(nombre)
}

fn pie_del_panel<V: ConFiltros>(tema: Tema, cx: &mut Context<V>) -> impl IntoElement {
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
            .on_click(cx.listener(|c, _, window, cx| c.cerrar_filtros(window, cx))),
    )
}
