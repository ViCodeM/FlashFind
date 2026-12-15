//! La tabla de la ventana completa: encabezados que ordenan y filas de una
//! línea (icono y nombre, carpeta, tamaño, fecha).

use flashfind_protocolo::{Direccion, Orden};
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Div, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful, Styled, div, px};

use super::fila::{self, Datos};
use super::medidas::{ALTO_ENCABEZADO, ALTO_FILA_TABLA, ANCHO_FECHA, ANCHO_TAMANO};
use super::tema::Tema;
use crate::formato;

/// Una columna: qué orden pide, cómo se llama y cuánto ocupa.
pub struct Columna {
    pub orden: Orden,
    pub titulo: &'static str,
    ancho: Ancho,
    derecha: bool,
}

#[derive(Clone, Copy)]
enum Ancho {
    /// Se reparte el espacio que sobra en esta proporción.
    Parte(f32),
    Fijo(f32),
}

pub const COLUMNAS: [Columna; 4] = [
    Columna { orden: Orden::Nombre, titulo: "Nombre", ancho: Ancho::Parte(3.), derecha: false },
    Columna { orden: Orden::Ruta, titulo: "Carpeta", ancho: Ancho::Parte(4.), derecha: false },
    Columna { orden: Orden::Tamano, titulo: "Tamaño", ancho: Ancho::Fijo(ANCHO_TAMANO), derecha: true },
    Columna { orden: Orden::Fecha, titulo: "Modificado", ancho: Ancho::Fijo(ANCHO_FECHA), derecha: true },
];

/// La celda con el ancho de su columna (la fila y el encabezado cuadran).
fn celda(columna: &Columna) -> Div {
    let base = div().flex().items_center().gap_2().min_w_0().overflow_hidden();
    let base = match columna.ancho {
        Ancho::Parte(parte) => base.flex_basis(px(0.)).flex_grow(parte).flex_shrink(1.),
        Ancho::Fijo(ancho) => base.w(px(ancho)).flex_none(),
    };
    base.when(columna.derecha, |d| d.justify_end())
}

/// El encabezado de una columna; la ordenada lleva la flecha de su sentido.
pub fn encabezado(columna: &Columna, orden: Orden, direccion: Direccion, tema: Tema) -> Stateful<Div> {
    que_ordena(celda(columna), columna.titulo, columna.orden == orden, direccion, tema)
}

/// Un título que ordena (la tabla y la barra lo usan igual): el ordenado va en
/// negrita y con la flecha de su sentido. `base` trae el ancho y la alineación.
pub fn que_ordena(base: Div, titulo: &'static str, activa: bool, direccion: Direccion, tema: Tema) -> Stateful<Div> {
    let flecha = if direccion == Direccion::Ascendente { IconName::ChevronUp } else { IconName::ChevronDown };
    base.id(titulo)
        .h_full()
        .px(px(8.))
        .rounded(px(5.))
        .cursor_pointer()
        .text_color(if activa { tema.texto } else { tema.tenue })
        .when(activa, |d| d.font_weight(FontWeight::SEMIBOLD))
        .hover(|d| d.bg(tema.seleccion))
        .child(titulo)
        .when(activa, |d| d.child(Icon::new(flecha).size(px(14.)).text_color(tema.acento)))
}

/// La fila de encabezados (sin los clics: los pone quien la usa).
pub fn fila_de_encabezados(tema: Tema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(ALTO_ENCABEZADO))
        .px(px(6.))
        .border_b_1()
        .border_color(tema.borde)
        .text_size(px(12.))
}

/// El hueco del encabezado sobre la columna de los tres puntos.
pub fn hueco_del_menu() -> Div {
    div().w(px(28.)).flex_none()
}

/// Una fila de la tabla.
pub fn dibujar(d: Datos<'_>, tema: Tema) -> Div {
    let [nombre, carpeta, tamano, fecha] = &COLUMNAS;
    let texto = |s: String| -> SharedString { s.into() };
    div()
        .w_full()
        .flex()
        .items_center()
        .h(px(ALTO_FILA_TABLA))
        .px(px(6.))
        .rounded(px(5.))
        .border_1()
        .map(|f| if d.elegida { f.border_color(tema.acento).bg(tema.seleccion) } else { f.border_color(tema.fondo) })
        .text_size(px(13.))
        .child(
            celda(nombre)
                .px(px(8.))
                .child(fila::icono(d.fila, d.icono.clone(), 18., tema.oscuro))
                .child(div().min_w_0().truncate().text_color(tema.texto).child(fila::nombre_marcado(&d, &tema))),
        )
        .child(
            celda(carpeta)
                .px(px(8.))
                .child(div().min_w_0().truncate().text_color(tema.tenue).child(d.fila.carpeta.clone())),
        )
        .child(
            celda(tamano)
                .px(px(8.))
                .text_color(tema.tenue)
                .child(texto(formato::tamano(d.fila.tamano, d.fila.es_carpeta))),
        )
        .child(celda(fecha).px(px(8.)).text_color(tema.tenue).child(texto(formato::fecha(d.fila.modificado, d.hoy))))
}
