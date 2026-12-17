//! La sección «Índice» en la ventana: pedirle al servicio (en otro hilo),
//! elegir carpetas con el cuadro de Windows y dibujarla.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, PathPromptOptions,
    SharedString, StatefulInteractiveElement, Styled, div, px,
};

use flashfind_protocolo::{EstadoIndice, EstadoRed, PedidoIndice};

use super::Configuracion;
use super::dibujo::{enlace, fila, grupo, pastilla, tarjeta};
use super::indice::{self, Carga, Lista};
use crate::formato;
use crate::vista::tema::Tema;

impl Configuracion {
    pub(super) fn pedir_estado(&mut self, cx: &mut Context<Self>) {
        self.indice.conectadas = crate::sistema::red::unidades_de_red();
        self.pedir(PedidoIndice::Estado, cx);
    }

    /// Lo manda en otro hilo; la respuesta llega a `indice.recibido`.
    fn pedir(&mut self, pedido: PedidoIndice, cx: &mut Context<Self>) {
        if let (PedidoIndice::Estado, Some(ejemplo)) = (&pedido, crate::prueba::indice()) {
            self.indice.recibido(Ok(flashfind_protocolo::RespuestaIndice::Estado(ejemplo)));
            return;
        }
        let tarea = cx.background_executor().spawn(async move { indice::pedir(&pedido) });
        cx.spawn(async move |c, cx| {
            let respuesta = tarea.await;
            let _ = c.update(cx, |c, cx| {
                c.indice.recibido(respuesta);
                cx.notify();
            });
        })
        .detach();
    }

    /// El índice cambió o el servicio volvió: si se está viendo, se pide otra vez.
    pub(super) fn indice_al_dia(&mut self, cx: &mut Context<Self>) {
        if self.seccion == super::Seccion::Indice {
            self.pedir_estado(cx);
        }
    }

    fn guardar_indice(&mut self, cx: &mut Context<Self>) {
        self.indice.mensaje = None;
        self.pedir(PedidoIndice::Guardar(self.indice.borrador.clone()), cx);
    }

    fn reconstruir(&mut self, cx: &mut Context<Self>) {
        self.indice.mensaje = None;
        self.pedir(PedidoIndice::Reconstruir, cx);
    }

    fn editar_indice(&mut self, cambio: impl FnOnce(&mut indice::SeccionIndice), cx: &mut Context<Self>) {
        cambio(&mut self.indice);
        cx.notify();
    }

    /// El cuadro de carpetas de Windows; lo elegido va al borrador.
    fn elegir_carpeta(&mut self, lista: Lista, cx: &mut Context<Self>) {
        let boton = match lista {
            Lista::Excluidas => "Excluir",
            Lista::Red => "Agregar",
        };
        let opciones =
            PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some(boton.into()) };
        let elegidas = cx.prompt_for_paths(opciones);
        cx.spawn(async move |c, cx| {
            let Ok(Ok(Some(rutas))) = elegidas.await else { return };
            let _ = c.update(cx, |c, cx| c.editar_indice(|i| rutas.iter().for_each(|r| poner(i, lista, r)), cx));
        })
        .detach();
    }

    pub(super) fn seccion_indice(&self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let cuerpo = match &self.indice.carga {
            Carga::Lista(estado) => self.indice_listo(estado, cx),
            Carga::Pidiendo => nota("Preguntando al servicio…", tema).into_any_element(),
            Carga::SinServicio(motivo) => nota(motivo.clone(), tema).into_any_element(),
        };
        let actualizar =
            enlace("actualizar-indice", "Actualizar", tema).on_click(cx.listener(|c, _, _, cx| c.pedir_estado(cx)));
        let mensaje = self.indice.mensaje.clone().map(|m| nota(m, tema).text_color(tema.acento));
        div()
            .id("indice")
            .flex()
            .flex_col()
            .gap_3()
            .children(mensaje)
            .child(cuerpo)
            .when(!matches!(self.indice.carga, Carga::Lista(_)), |d| d.child(actualizar))
            .into_any_element()
    }

    fn indice_listo(&self, estado: &EstadoIndice, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let puede = estado.puede_cambiar;
        let hoy = chrono::Local::now().date_naive();
        let al_dia = match estado.actualizado {
            0 => String::new(),
            s => format!(" · al día desde {}", formato::fecha(s, hoy)),
        };
        let reconstruir =
            enlace("reconstruir", "Reconstruir índice", tema).on_click(cx.listener(|c, _, _, cx| c.reconstruir(cx)));
        let unidades = estado.unidades.iter().map(|&letra| {
            pastilla(format!("{letra}:"), self.indice.prendida(letra), tema)
                .on_click(cx.listener(move |c, _, _, cx| c.editar_indice(|i| i.alternar_unidad(letra), cx)))
        });
        tarjeta(tema)
            .child(fila(
                "Entradas",
                format!("{} en el índice{al_dia}", formato::miles(estado.entradas)),
                solo_si(puede, reconstruir),
                tema,
            ))
            .child(fila("Unidades", "Las apagadas no se buscan.", solo_si(puede, grupo(unidades)), tema))
            .children(self.carpetas(Lista::Excluidas, puede, cx))
            .children(self.carpetas(Lista::Red, puede, cx))
            .when(!puede, |t| t.child(div().px(px(16.)).py(px(10.)).child(nota(SOLO_DESDE_EL_EQUIPO, tema))))
            .when(puede && self.indice.hay_cambios(), |t| t.child(self.guardar_o_descartar(cx)))
            .into_any_element()
    }

    /// El título de la lista con su «Agregar…» y una fila por carpeta, con su «Quitar».
    fn carpetas(&self, lista: Lista, puede: bool, cx: &mut Context<Self>) -> Vec<Div> {
        let (titulo, texto, id, boton) = match lista {
            Lista::Excluidas => (
                "Carpetas excluidas",
                "Lo que hay dentro no se busca. De fábrica no hay ninguna.",
                "agregar-excluida",
                "Agregar carpeta…",
            ),
            Lista::Red => (
                "Carpetas de red",
                "Se leen con tu usuario: conéctalas antes en Windows.",
                "agregar-red",
                "Agregar carpeta de red…",
            ),
        };
        let agregar =
            enlace(id, boton, self.tema).on_click(cx.listener(move |c, _, _, cx| c.elegir_carpeta(lista, cx)));
        let mut filas = vec![fila(titulo, texto, solo_si(puede, agregar), self.tema)];
        if lista == Lista::Red && puede {
            filas.extend(self.sugeridas(cx));
        }
        let rutas = self.indice.lista(lista).iter().enumerate();
        filas.extend(rutas.map(|(i, ruta)| self.carpeta(lista, i, ruta, puede, cx)));
        filas
    }

    /// Las unidades de red conectadas que faltan, para agregarlas de un clic.
    fn sugeridas(&self, cx: &mut Context<Self>) -> Option<Div> {
        let sugeridas = self.indice.sugeridas();
        if sugeridas.is_empty() {
            return None;
        }
        let pastillas = sugeridas.into_iter().map(|(letra, ruta)| {
            let nombre = ruta.rsplit('\\').next().unwrap_or_default().to_string();
            pastilla(format!("+ {letra}: {nombre}"), false, self.tema)
                .on_click(cx.listener(move |c, _, _, cx| c.editar_indice(|i| i.agregar_de_red(ruta.clone()), cx)))
        });
        Some(div().px(px(16.)).pb(px(10.)).flex().flex_wrap().gap(px(4.)).children(pastillas))
    }

    fn carpeta(&self, lista: Lista, i: usize, ruta: &str, puede: bool, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let id = match lista {
            Lista::Excluidas => "quitar-excluida",
            Lista::Red => "quitar-red",
        };
        let quitar = div()
            .id((id, i))
            .px(px(8.))
            .text_size(px(13.))
            .text_color(tema.acento)
            .cursor_pointer()
            .child("Quitar")
            .on_click(cx.listener(move |c, _, _, cx| c.editar_indice(|s| s.quitar(lista, i), cx)));
        div()
            .px(px(16.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(tema.separador)
            .text_size(px(13.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().child(ruta.to_string()))
                    .when_some(self.como_le_fue(lista, ruta), |d, linea| d.child(linea)),
            )
            .when(puede, |d| d.child(quitar))
    }

    /// Bajo cada carpeta de red: si se leyó o por qué no. Una recién
    /// agregada (aún sin guardar) no dice nada: el servicio no la conoce.
    fn como_le_fue(&self, lista: Lista, ruta: &str) -> Option<Div> {
        let tema = self.tema;
        if lista != Lista::Red {
            return None;
        }
        let estado = &self.indice.estado()?.red.iter().find(|c| c.ruta == ruta)?.estado;
        let (texto, color) = match estado {
            EstadoRed::Esperando => ("Se lee cuando entres a Windows.".to_string(), tema.tenue),
            EstadoRed::Leida(n) => (format!("Leída: {} entradas", formato::miles(*n)), tema.tenue),
            EstadoRed::NoSePudo(motivo) => (format!("No se pudo leer. {motivo}"), tema.error),
        };
        Some(div().text_size(px(12.)).text_color(color).child(texto))
    }

    fn guardar_o_descartar(&self, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let descartar = enlace("descartar-indice", "Descartar", tema)
            .on_click(cx.listener(|c, _, _, cx| c.editar_indice(|i| i.descartar(), cx)));
        let guardar = pastilla("Guardar y reconstruir", true, tema)
            .font_weight(FontWeight::MEDIUM)
            .on_click(cx.listener(|c, _, _, cx| c.guardar_indice(cx)));
        div()
            .px(px(16.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div().flex_1().text_size(px(12.)).text_color(tema.tenue).child("Al guardar se vuelve a leer el disco."),
            )
            .child(descartar)
            .child(guardar)
    }
}

/// Una carpeta local en la lista de red no sirve: se avisa y no se agrega.
fn poner(seccion: &mut indice::SeccionIndice, lista: Lista, ruta: &std::path::Path) {
    match lista {
        Lista::Excluidas => seccion.agregar(ruta),
        Lista::Red => match crate::sistema::red::ruta_de_red(ruta) {
            Some(de_red) => seccion.agregar_de_red(de_red),
            None => seccion.mensaje = Some(format!("{} no es una carpeta de red.", ruta.display())),
        },
    }
}

const SOLO_DESDE_EL_EQUIPO: &str = "Solo quien usa este equipo puede cambiar qué se indexa.";

fn nota(texto: impl Into<SharedString>, tema: Tema) -> Div {
    div().text_size(px(13.)).text_color(tema.tenue).child(texto.into())
}

/// El control, o nada si esta sesión no puede cambiar el índice.
fn solo_si(puede: bool, control: impl IntoElement) -> AnyElement {
    if puede { control.into_any_element() } else { div().into_any_element() }
}
