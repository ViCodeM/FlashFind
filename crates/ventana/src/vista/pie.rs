//! El pie de la barra: si el servicio está en vivo, cuántos resultados hubo
//! y en cuánto tiempo, y las teclas que sirven. Su hueco mueve la barra.

use gpui_kit::{Div, InteractiveElement, IntoElement, ParentElement, Rgba, Styled, WindowControlArea, div, px};

use super::medidas::ALTO_PIE;
use super::tema::Tema;
use crate::barra::Barra;
use crate::busqueda::estado::Resultado;
use crate::conexion::Estado;
use crate::formato;

pub fn dibujar(barra: &Barra, tema: &Tema) -> Div {
    let (color, estado) = match &barra.conexion {
        Estado::EnVivo { .. } => (tema.en_vivo, "En vivo"),
        Estado::Conectando => (tema.tenue, "Conectando…"),
        Estado::SinServicio(_) => (tema.sin_servicio, "Sin servicio"),
    };
    let cuenta = match barra.busqueda.resultado() {
        Resultado::Filas { total, microsegundos, .. } => {
            let palabra = if *total == 1 { "resultado" } else { "resultados" };
            format!("{} {palabra} · {}", formato::miles(*total), formato::tiempo(*microsegundos))
        }
        _ => String::new(),
    };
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
        .child(div().flex().items_center().gap(px(6.)).child(punto(color)).child(estado))
        .child(cuenta)
        .children(opciones(barra).map(|texto| div().text_color(tema.acento).child(texto)))
        // El hueco del pie sirve para arrastrar la barra a otro lado.
        .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
        .children(TECLAS.iter().map(|(tecla, que)| tecla_y_texto(tecla, que, tema)))
}

const TECLAS: [(&str, &str); 4] = [("↑↓", "moverse"), ("Enter", "abrir"), ("Ctrl+Enter", "carpeta"), ("Esc", "cerrar")];

/// Si «Aa» o «ab» están prendidos se dice con palabras: cambian mucho lo que sale.
fn opciones(barra: &Barra) -> Option<String> {
    let b = &barra.busqueda;
    let prendidas: Vec<&str> =
        [(b.distinguir_mayusculas, "Distingue mayúsculas"), (b.palabra_completa, "Solo palabra completa")]
            .into_iter()
            .filter_map(|(prendida, texto)| prendida.then_some(texto))
            .collect();
    (!prendidas.is_empty()).then(|| prendidas.join(" · "))
}

fn punto(color: Rgba) -> impl IntoElement {
    div().size(px(8.)).rounded_full().bg(color)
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
