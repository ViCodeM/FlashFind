//! Piezas que se ven igual en la barra y en la ventana completa.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Rgba, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use super::letrero;
use super::tema::Tema;
use crate::busqueda::estado::{Busqueda, Resultado};
use crate::conexion::Estado;
use crate::formato;
use crate::operaciones::Operaciones;

/// «Aa» y «ab» con su letrero. `alternar(.., true, ..)` es «Aa».
pub fn aa_y_ab<T: 'static>(
    busqueda: &Busqueda,
    tema: Tema,
    alternar: fn(&mut T, bool, &mut Context<T>),
    cx: &mut Context<T>,
) -> [Stateful<Div>; 2] {
    [
        opcion("Aa", busqueda.distinguir_mayusculas, tema)
            .tooltip(letrero::de("Distinguir mayúsculas y minúsculas", tema))
            .on_click(cx.listener(move |t, _, _, cx| alternar(t, true, cx))),
        opcion("ab", busqueda.palabra_completa, tema)
            .tooltip(letrero::de("Buscar solo la palabra completa", tema))
            .underline()
            .on_click(cx.listener(move |t, _, _, cx| alternar(t, false, cx))),
    ]
}

/// «Aa» o «ab»: prendido se ve con el acento. El clic lo pone quien lo usa.
pub fn opcion(texto: &'static str, prendida: bool, tema: Tema) -> Stateful<Div> {
    div()
        .id(texto)
        .h(px(28.))
        .px(px(8.))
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
                b.border_color(tema.fondo).text_color(tema.tenue).hover(|b| b.bg(tema.seleccion))
            }
        })
        .child(texto)
}

/// Un aviso en lugar de la lista (sin resultados, error, sin servicio).
pub fn mensaje(texto: String, color: Rgba, alto: f32) -> AnyElement {
    div()
        .flex()
        .items_center()
        .h(px(alto))
        .m(px(6.))
        .px(px(10.))
        .text_size(px(13.))
        .text_color(color)
        .child(texto)
        .into_any_element()
}

/// El aviso que va en lugar de la lista, o `None` si hay filas (o nada escrito).
pub fn aviso_de(busqueda: &Busqueda, problema: Option<&String>, tema: Tema) -> Option<(String, Rgba)> {
    if let Some(problema) = problema {
        return Some((problema.clone(), tema.error));
    }
    match busqueda.resultado() {
        Resultado::Invalida(motivo) => Some((format!("Consulta no válida: {motivo}"), tema.error)),
        Resultado::Fallo(motivo) => Some((motivo.clone(), tema.sin_servicio)),
        Resultado::Filas { filas, .. } if filas.is_empty() && busqueda.avance().is_some_and(|a| !a.terminado) => {
            Some(("Buscando dentro de los archivos…".to_string(), tema.tenue))
        }
        Resultado::Filas { filas, .. } if filas.is_empty() => {
            Some((format!("Sin resultados para «{}»", busqueda.texto().trim()), tema.tenue))
        }
        _ => None,
    }
}

/// El punto de color y la palabra: En vivo, Conectando… o Sin servicio.
pub fn conexion(estado: &Estado, tema: Tema) -> Div {
    let (color, texto) = match estado {
        Estado::EnVivo { .. } => (tema.en_vivo, "En vivo"),
        Estado::Conectando => (tema.tenue, "Conectando…"),
        Estado::SinServicio(_) => (tema.sin_servicio, "Sin servicio"),
    };
    div().flex().items_center().gap(px(6.)).child(div().size(px(8.)).rounded_full().bg(color)).child(texto)
}

/// «2.473 resultados · 11 ms», o vacío si aún no hay. Con `texto:`, cómo
/// va: «Buscando dentro: 1.200 de 8.000 archivos · 14 con el texto».
pub fn cuenta(busqueda: &Busqueda) -> String {
    let Resultado::Filas { total, microsegundos, .. } = busqueda.resultado() else { return String::new() };
    let palabra = if *total == 1 { "resultado" } else { "resultados" };
    match busqueda.avance() {
        Some(a) if !a.terminado => format!(
            "Buscando dentro: {} de {} archivos · {} con el texto",
            formato::miles(a.revisados),
            formato::miles(a.candidatos),
            formato::miles(*total)
        ),
        Some(a) => {
            let revisados = if a.recortado { "solo los primeros " } else { "" };
            format!(
                "{} {palabra} · {revisados}{} archivos revisados · {}",
                formato::miles(*total),
                formato::miles(a.candidatos),
                formato::tiempo(*microsegundos)
            )
        }
        None => format!("{} {palabra} · {}", formato::miles(*total), formato::tiempo(*microsegundos)),
    }
}

/// El aviso de lo último que se hizo («Ruta copiada») o, si no hay, la cuenta.
pub fn cuenta_o_aviso(busqueda: &Busqueda, operaciones: &Operaciones, tema: Tema) -> Div {
    match &operaciones.aviso {
        Some((_, aviso)) => div().text_color(tema.en_vivo).child(aviso.clone()),
        None => div().child(cuenta(busqueda)),
    }
}

/// Si «Aa» o «ab» están prendidos se dice con palabras: cambian mucho lo que sale.
pub fn opciones_prendidas(busqueda: &Busqueda) -> Option<SharedString> {
    let prendidas: Vec<&str> = [
        (busqueda.distinguir_mayusculas, "Distingue mayúsculas"),
        (busqueda.palabra_completa, "Solo palabra completa"),
    ]
    .into_iter()
    .filter_map(|(prendida, texto)| prendida.then_some(texto))
    .collect();
    (!prendidas.is_empty()).then(|| prendidas.join(" · ").into())
}
