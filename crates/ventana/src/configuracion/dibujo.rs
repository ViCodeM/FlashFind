//! Cómo se ve «Configuración», con el estilo de Nucleo.VM: las secciones a
//! la izquierda y, a la derecha, una tarjeta con una fila por ajuste (título,
//! una línea que lo explica y su control).

use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px, rgba,
};

use super::{Configuracion, Seccion};
use gpui_kit::component::input::Input;

use crate::ajustes::{Apariencia, CUANTAS, Elegido, MAXIMO, RECOMENDADAS};
use crate::combinacion::Combinacion;
use crate::sistema::atajo::Cual;
use crate::vista::tema::Tema;

impl Render for Configuracion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        div()
            .id("configuracion")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .size_full()
            .flex()
            .bg(tema.pagina)
            .text_color(tema.texto)
            .font_family("Segoe UI")
            .text_size(px(14.))
            .child(self.lateral(cx))
            .child(self.derecha(cx))
    }
}

impl Configuracion {
    /// La sección elegida: su título y lo que tiene.
    fn derecha(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(20.))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(self.seccion.nombre()))
            .child(desplazable(self.contenido(cx)))
    }

    fn lateral(&self, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let opciones = Seccion::TODAS.map(|seccion| {
            opcion_lateral(seccion, seccion == self.seccion, tema)
                .on_click(cx.listener(move |c, _, _, cx| c.elegir_seccion(seccion, cx)))
        });
        div()
            .w(px(190.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .bg(tema.fondo)
            .border_r_1()
            .border_color(tema.borde)
            .children(opciones)
    }

    fn contenido(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.seccion {
            Seccion::General => self.general(cx),
            Seccion::Busqueda => self.busqueda(cx),
            Seccion::Indice => self.seccion_indice(cx),
            Seccion::VistaPrevia => self.seccion_previa(cx),
            Seccion::AcercaDe => acerca_de(self.tema),
        }
    }

    fn general(&self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let c = self.compartido.read(cx);
        let (inicio, apariencia) = (c.inicio, c.ajustes.elegido().apariencia);
        let (modo, estado) = (c.ajustes.elegido().actualizar, c.actualizacion.clone());
        let (atajo, atajo_completa) = (c.atajo.clone(), c.atajo_completa.clone());
        let barra = self.cambio_de_atajo(Cual::Barra, atajo, cx);
        let completa = self.cambio_de_atajo(Cual::Completa, atajo_completa, cx);
        let temas = Apariencia::TODAS.map(|a| {
            pastilla(a.nombre(), a == apariencia, tema)
                .on_click(cx.listener(move |c, _, _, cx| c.elegir_apariencia(a, cx)))
        });
        let modos = crate::ajustes::Actualizar::TODAS.map(|m| {
            pastilla(m.nombre(), m == modo, tema)
                .on_click(cx.listener(move |c, _, _, cx| c.ajustar(|e| e.actualizar = m, cx)))
        });
        let boton = match &estado {
            crate::compartido::actualizar::Estado::Hay(_) => {
                Some(enlace("instalar-version", "Instalar", tema).on_click(
                    cx.listener(|c, _, _, cx| c.compartido.update(cx, |co, cx| co.instalar_actualizacion(cx))),
                ))
            }
            crate::compartido::actualizar::Estado::Buscando
            | crate::compartido::actualizar::Estado::Descargando(_)
            | crate::compartido::actualizar::Estado::Instalando(_) => None,
            _ => Some(
                enlace("buscar-version", "Buscar ahora", tema)
                    .on_click(cx.listener(|c, _, _, cx| c.compartido.update(cx, |co, cx| co.buscar_actualizacion(cx)))),
            ),
        };
        tarjeta(tema)
            .child(fila(
                "Atajo para abrir la barra",
                "La combinación que muestra la barra desde cualquier programa.",
                barra,
                tema,
            ))
            .child(fila(
                "Atajo para la ventana completa",
                "Abre la ventana completa maximizada desde cualquier programa.",
                completa,
                tema,
            ))
            .child(fila(
                "Iniciar con Windows",
                "Queda junto al reloj, sin ventana, lista para el atajo.",
                interruptor("inicio", inicio, tema).on_click(cx.listener(|c, _, _, _| c.alternar_inicio())),
                tema,
            ))
            .child(fila("Tema", "Claro, oscuro o el mismo que usa Windows.", grupo(temas), tema))
            .child(fila(
                "Actualizaciones",
                "Se buscan al abrir y cada 12 horas. Windows pide permiso al instalar.",
                grupo(modos),
                tema,
            ))
            .child(fila("Versión", estado.texto(), div().children(boton), tema))
            .into_any_element()
    }

    /// Las teclas del atajo y su «Cambiar».
    fn cambio_de_atajo(&self, cual: Cual, atajo: Option<Combinacion>, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let teclas = match &atajo {
            Some(a) => teclas(a.teclas(), tema),
            None => div().text_color(tema.error).child("ninguno"),
        };
        let id = match cual {
            Cual::Barra => "cambiar-atajo",
            Cual::Completa => "cambiar-atajo-completa",
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(teclas)
            .child(enlace(id, "Cambiar", tema).on_click(cx.listener(move |c, _, _, _| c.cambiar_atajo(cual))))
    }

    fn busqueda(&self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let c = self.compartido.read(cx);
        let elegido = c.ajustes.elegido().clone();
        let guardadas = c.historial.busquedas().len();
        let cuantas = self.pastillas_de_cuantas(&elegido, cx);
        let ayuda = if self.cuantas_mal {
            format!("Escribe un número de 1 a {MAXIMO}.")
        } else {
            format!("Recomendado: {RECOMENDADAS}. O escribe otro número, de 1 a {MAXIMO}.")
        };
        let caja = self.caja_de_cuantas();
        let borrar = self.enlace_de_borrar(guardadas, cx);
        let guardar = interruptor("guardar-historial", elegido.guardar_historial, tema)
            .on_click(cx.listener(|c, _, _, cx| c.alternar_historial(cx)));
        let apagar = interruptor("apagar-al-abrir", elegido.apagar_al_abrir, tema)
            .on_click(cx.listener(|c, _, _, cx| c.alternar_apagar_al_abrir(cx)));
        let todo = interruptor("mostrar-todo", elegido.mostrar_todo, tema)
            .on_click(cx.listener(|c, _, _, cx| c.alternar_mostrar_todo(cx)));
        tarjeta(tema)
            .child(fila(
                "Mostrar todos los archivos al abrir",
                "La ventana completa empieza con la lista de todo y se filtra al escribir. Apagado, muestra las búsquedas recientes.",
                todo,
                tema,
            ))
            .child(fila(
                "Guardar búsquedas recientes",
                "Se ven con la barra vacía. Al apagarlo se borran las guardadas.",
                guardar,
                tema,
            ))
            .child(fila("Cuántas guardar", ayuda, grupo(cuantas).child(caja), tema))
            .child(fila("Historial", format!("{guardadas} guardadas en este equipo."), borrar, tema))
            .child(fila(
                "Al abrir la barra, apagar «Aa», «ab» y los filtros",
                "Así cada búsqueda empieza igual. Apagado, quedan como los dejaste.",
                apagar,
                tema,
            ))
            .into_any_element()
    }
}

impl Configuracion {
    /// Las cantidades de siempre; tenues si no se guarda el historial.
    fn pastillas_de_cuantas(&self, elegido: &Elegido, cx: &mut Context<Self>) -> [Stateful<Div>; CUANTAS.len()] {
        let (tema, prendido) = (self.tema, elegido.guardar_historial);
        let actual = elegido.cuantas_recientes;
        CUANTAS.map(|n| {
            pastilla(n.to_string(), n == actual, tema)
                .when(!prendido, |b| b.opacity(0.5))
                .on_click(cx.listener(move |c, _, window, cx| c.elegir_cuantas(n, window, cx)))
        })
    }

    /// Para escribir cuántas guardar; en rojo si no es de 1 a 100.
    fn caja_de_cuantas(&self) -> Div {
        let tema = self.tema;
        div()
            .w(px(64.))
            .h(px(30.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .border_1()
            .border_color(if self.cuantas_mal { tema.error } else { tema.borde })
            .bg(tema.pagina)
            .text_size(px(13.))
            .child(Input::new(&self.cuantas).appearance(false))
    }

    fn enlace_de_borrar(&self, guardadas: usize, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        if guardadas == 0 {
            return div().text_size(px(13.)).text_color(tema.tenue).child("No hay ninguna guardada").into_any_element();
        }
        enlace("borrar-historial", "Borrar historial", tema)
            .on_click(cx.listener(|c, _, _, cx| c.borrar_historial(cx)))
            .into_any_element()
    }
}

/// Una sección a la izquierda: la elegida con borde azul.
fn opcion_lateral(seccion: Seccion, elegida: bool, tema: Tema) -> Stateful<Div> {
    let icono = match seccion {
        Seccion::General => gpui_kit::assets::IconName::Settings,
        Seccion::Busqueda => gpui_kit::assets::IconName::Search,
        Seccion::Indice => gpui_kit::assets::IconName::HardDrive,
        Seccion::VistaPrevia => gpui_kit::assets::IconName::PanelRight,
        Seccion::AcercaDe => gpui_kit::assets::IconName::Info,
    };
    let base = div()
        .id(seccion.nombre())
        .h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(5.))
        .border_1()
        .cursor_pointer()
        .child(Icon::new(icono).size(px(16.)))
        .child(seccion.nombre());
    if elegida {
        return base.border_color(tema.acento).bg(tema.acento_fondo).text_color(tema.texto);
    }
    base.border_color(tema.fondo).text_color(tema.tenue).hover(|b| b.bg(tema.seleccion))
}

fn acerca_de(tema: Tema) -> AnyElement {
    tarjeta(tema)
        .child(
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("FlashFind"))
                .child(div().text_color(tema.tenue).child(format!("Versión {}", env!("CARGO_PKG_VERSION"))))
                .child("Busca archivos y carpetas al instante en todas tus unidades.")
                .child(div().text_color(tema.tenue).child("Desarrollado por Ing. Víctor Maldonado"))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(tema.tenue)
                        .child("Iconos de archivos: Material Icon Theme, © Material Extensions, licencia MIT."),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(tema.tenue)
                        .child("Colores del código: gramáticas de bat (two-face) y pysyntect, licencia MIT."),
                ),
        )
        .into_any_element()
}

/// La tarjeta blanca (u oscura) con borde, como las de Nucleo.
pub(super) fn tarjeta(tema: Tema) -> Div {
    div().flex().flex_col().rounded(px(8.)).border_1().border_color(tema.borde).bg(tema.fondo).overflow_hidden()
}

/// Un ajuste: a la izquierda qué es y para qué, a la derecha su control.
pub(super) fn fila(titulo: &'static str, ayuda: impl Into<SharedString>, control: impl IntoElement, tema: Tema) -> Div {
    div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .items_center()
        .gap_4()
        .border_b_1()
        .border_color(tema.separador)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().font_weight(FontWeight::MEDIUM).child(titulo))
                .child(div().text_size(px(12.)).text_color(tema.tenue).child(ayuda.into())),
        )
        .child(div().flex_none().child(control))
}

/// Como `fila`, pero el control va debajo del texto: para los que son
/// anchos (varias opciones y una caja) y no dejarían espacio a la ayuda.
pub(super) fn fila_abajo(
    titulo: &'static str,
    ayuda: impl Into<SharedString>,
    control: impl IntoElement,
    tema: Tema,
) -> Div {
    div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .border_b_1()
        .border_color(tema.separador)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().font_weight(FontWeight::MEDIUM).child(titulo))
                .child(div().text_size(px(12.)).text_color(tema.tenue).child(ayuda.into())),
        )
        .child(control)
}

/// Prendido: azul con el círculo a la derecha.
pub(super) fn interruptor(id: &'static str, prendido: bool, tema: Tema) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(40.))
        .h(px(22.))
        .p(px(2.))
        .flex()
        .items_center()
        .rounded(px(11.))
        .cursor_pointer()
        .map(|b| if prendido { b.justify_end().bg(tema.acento) } else { b.justify_start().bg(tema.borde) })
        .child(div().size(px(18.)).rounded(px(9.)).bg(rgba(0xFFFFFFFF)))
}

/// Las opciones juntas, como un control segmentado.
/// Ocupa lo que queda y se desplaza si no cabe; lo de adentro no se encoge.
fn desplazable(contenido: AnyElement) -> Stateful<Div> {
    div().id("contenido").flex_1().min_h_0().overflow_y_scroll().child(div().flex_none().child(contenido))
}

pub(super) fn grupo(opciones: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div().flex().items_center().gap(px(4.)).children(opciones)
}

/// Una opción de un grupo: la elegida con borde azul (como «Aa» prendido).
pub(super) fn pastilla(texto: impl Into<SharedString>, elegida: bool, tema: Tema) -> Stateful<Div> {
    let texto: SharedString = texto.into();
    div()
        .id(texto.clone())
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .text_size(px(13.))
        .cursor_pointer()
        .map(|b| {
            if elegida {
                b.border_color(tema.acento).bg(tema.acento_fondo).text_color(tema.acento)
            } else {
                b.border_color(tema.borde).text_color(tema.tenue).hover(|b| b.bg(tema.seleccion))
            }
        })
        .child(texto)
}

/// Texto azul que se puede pulsar.
pub(super) fn enlace(id: &'static str, texto: &'static str, tema: Tema) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(8.))
        .h(px(30.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .text_size(px(13.))
        .text_color(tema.acento)
        .cursor_pointer()
        .hover(|b| b.bg(tema.seleccion))
        .child(texto)
}

/// La combinación dibujada como teclas, igual que en el pie de la barra.
fn teclas(teclas: Vec<String>, tema: Tema) -> Div {
    div().flex().items_center().gap(px(4.)).children(teclas.into_iter().map(move |t| {
        div()
            .px(px(7.))
            .py(px(2.))
            .rounded(px(4.))
            .border_1()
            .border_color(tema.borde)
            .bg(tema.pagina)
            .text_size(px(12.))
            .child(t)
    }))
}
