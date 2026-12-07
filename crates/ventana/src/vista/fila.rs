//! Una fila de resultado: icono, nombre con lo buscado marcado, la carpeta
//! debajo y a la derecha tamaño y fecha.

use std::ops::Range;
use std::sync::Arc;

use chrono::NaiveDate;
use flashfind_protocolo::Fila;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Div, FontWeight, HighlightStyle, ImageSource, IntoElement, ParentElement, RenderImage, Styled, StyledText, div,
    img, px,
};

use super::medidas::ALTO_FILA;
use super::tema::Tema;
use crate::busqueda::resaltado;
use crate::formato;

/// Anchos del tamaño y la fecha a la derecha (los títulos que ordenan van encima).
pub const ANCHO_TAMANO: f32 = 72.;
pub const ANCHO_FECHA: f32 = 96.;

pub struct Datos<'a> {
    pub fila: &'a Fila,
    pub palabras: &'a [String],
    pub distinguir_mayusculas: bool,
    pub icono: Option<Arc<RenderImage>>,
    pub elegida: bool,
    pub hoy: NaiveDate,
}

pub fn dibujar(d: Datos<'_>, tema: &Tema) -> Div {
    let nombre = nombre_marcado(&d, tema);
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_3()
        .h(px(ALTO_FILA))
        .px(px(10.))
        .rounded(px(5.))
        .border_1()
        .map(
            |fila| {
                if d.elegida {
                    fila.border_color(tema.acento).bg(tema.seleccion)
                } else {
                    fila.border_color(tema.fondo)
                }
            },
        )
        .child(icono(d.icono.clone(), 20.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(14.)).text_color(tema.texto).truncate().child(nombre))
                .child(div().text_size(px(12.)).text_color(tema.tenue).truncate().child(d.fila.carpeta.clone())),
        )
        .child(dato(formato::tamano(d.fila.tamano, d.fila.es_carpeta), ANCHO_TAMANO, tema))
        .child(dato(formato::fecha(d.fila.modificado, d.hoy), ANCHO_FECHA, tema))
}

/// El nombre con lo buscado marcado (en negrita y con el color de marca).
pub fn nombre_marcado(d: &Datos<'_>, tema: &Tema) -> StyledText {
    let tramos = resaltado::tramos(&d.fila.nombre, d.palabras, d.distinguir_mayusculas);
    let marca = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        color: Some(tema.marca_texto.into()),
        background_color: Some(tema.marca_fondo.into()),
        ..Default::default()
    };
    StyledText::new(d.fila.nombre.clone()).with_highlights(rangos(&tramos).into_iter().map(|r| (r, marca)))
}

/// El icono de Windows. Mientras llega, un hueco del mismo tamaño (la fila no brinca).
pub fn icono(icono: Option<Arc<RenderImage>>, lado: f32) -> impl IntoElement {
    let caja = div().size(px(lado)).flex_none();
    match icono {
        Some(imagen) => caja.child(img(ImageSource::Render(imagen)).size(px(lado))),
        None => caja,
    }
}

fn dato(texto: String, ancho: f32, tema: &Tema) -> Div {
    div().w(px(ancho)).flex_none().text_right().text_size(px(12.)).text_color(tema.tenue).child(texto)
}

/// Los tramos marcados, en bytes del nombre.
fn rangos(tramos: &[(String, bool)]) -> Vec<Range<usize>> {
    let mut inicio = 0;
    let mut salida = Vec::new();
    for (texto, marcado) in tramos {
        let fin = inicio + texto.len();
        if *marcado {
            salida.push(inicio..fin);
        }
        inicio = fin;
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rangos_en_bytes_aun_con_acentos() {
        let tramos = vec![("Año ".to_string(), false), ("informe".to_string(), true)];
        assert_eq!(rangos(&tramos), vec![5..12], "«ñ» ocupa dos bytes");
    }
}
