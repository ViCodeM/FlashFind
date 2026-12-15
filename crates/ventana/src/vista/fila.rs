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

use super::icono_lenguaje;
use super::lenguajes::Insignia;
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
    let carpeta = div().text_size(px(12.)).text_color(tema.tenue).truncate().child(d.fila.carpeta.clone());
    let textos = div()
        .flex_1()
        .min_w_0()
        .child(div().text_size(px(14.)).text_color(tema.texto).truncate().child(nombre))
        .child(carpeta);
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_3()
        .h(px(ALTO_FILA))
        .px(px(10.))
        .rounded(px(5.))
        .border_1()
        .map(|fila| marcar_si_elegida(fila, d.elegida, tema))
        .child(icono(d.fila, d.icono.clone(), 20., tema.oscuro))
        .child(textos)
        .child(dato(formato::tamano(d.fila.tamano, d.fila.es_carpeta), ANCHO_TAMANO, tema))
        .child(dato(formato::fecha(d.fila.modificado, d.hoy), ANCHO_FECHA, tema))
}

fn marcar_si_elegida(fila: Div, elegida: bool, tema: &Tema) -> Div {
    if elegida { fila.border_color(tema.acento).bg(tema.seleccion) } else { fila.border_color(tema.fondo) }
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
/// Los archivos de código llevan en su lugar el icono de su lenguaje (como en
/// VS Code) o, si el tema no tiene uno, la insignia de colores.
pub fn icono(fila: &Fila, icono: Option<Arc<RenderImage>>, lado: f32, oscuro: bool) -> impl IntoElement {
    let caja = div().size(px(lado)).flex_none();
    if let Some(imagen) = (!fila.es_carpeta).then(|| icono_lenguaje::de(&fila.nombre, oscuro)).flatten() {
        return caja.child(img(ImageSource::Image(imagen)).size(px(lado)));
    }
    if let Some(insignia) = (!fila.es_carpeta).then(|| Insignia::de(&fila.nombre)).flatten() {
        return caja.child(dibujar_insignia(insignia, lado));
    }
    match icono {
        Some(imagen) => caja.child(img(ImageSource::Render(imagen)).size(px(lado))),
        None => caja,
    }
}

/// Un cuadrito redondeado del color del lenguaje con su abreviatura.
fn dibujar_insignia(insignia: Insignia, lado: f32) -> Div {
    let letra = if insignia.texto_oscuro() { gpui_kit::rgb(0x1E1E1E) } else { gpui_kit::rgb(0xFFFFFF) };
    let tamano = if insignia.texto.chars().count() > 2 { lado * 0.36 } else { lado * 0.46 };
    div()
        .size(px(lado))
        .rounded(px(lado * 0.2))
        .bg(gpui_kit::rgb(insignia.color))
        .text_color(letra)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(tamano))
        .font_weight(FontWeight::BOLD)
        .line_height(px(lado))
        .child(insignia.texto)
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
