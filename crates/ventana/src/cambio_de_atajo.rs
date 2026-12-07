//! La ventanita «Cambiar atajo» (de la barra o de la ventana completa), desde
//! el icono junto al reloj o «Configuración»: se pulsa la combinación nueva y
//! se guarda. Quien de verdad la toma es el `Atajo`
//! (por el canal); si otro programa la usa, aquí se avisa en rojo y el
//! atajo anterior sigue funcionando.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Bounds, Context, Div, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, Rgba, StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions,
    div, px, rgba, size,
};

use crate::combinacion::{Combinacion, Pulsada};
use crate::senal::{Canal, Senal};
use crate::sistema::atajo::Cual;
use crate::vista::tema::{self, Tema};

pub struct CambioDeAtajo {
    cual: Cual,
    actual: Option<Combinacion>,
    nueva: Option<Combinacion>,
    error: Option<String>,
    /// Esperando a que el `Atajo` diga si pudo tomarla.
    guardando: bool,
    foco: FocusHandle,
    canal: Canal,
    tema: Tema,
}

pub fn opciones(cual: Cual, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(480.), px(300.)), cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(format!("Atajo de {} — FlashFind", cual.nombre()).into()),
            ..Default::default()
        }),
        kind: WindowKind::Normal,
        is_resizable: false,
        is_minimizable: false,
        focus: !crate::prueba::sin_foco(),
        ..Default::default()
    }
}

impl CambioDeAtajo {
    pub fn nuevo(
        cual: Cual,
        actual: Option<Combinacion>,
        canal: Canal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let foco = cx.focus_handle();
        window.focus(&foco, cx);
        let avisos = cx.observe_window_appearance(window, |c, window, cx| c.tema = tema::seguir(window, cx));
        avisos.detach();
        let mut cambio = Self {
            cual,
            actual,
            nueva: None,
            error: None,
            guardando: false,
            foco,
            canal,
            tema: tema::seguir(window, cx),
        };
        if let Some(c) = crate::prueba::atajo() {
            cambio.elegir(c);
        }
        cambio
    }

    /// Si está abierta para `cual`, la trae al frente; si es la del otro
    /// atajo, la cierra. Dice si la trajo.
    pub fn traer_si_es(&mut self, cual: Cual, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.cual != cual {
            window.remove_window();
            return false;
        }
        window.activate_window();
        window.focus(&self.foco, cx);
        true
    }

    /// Si la que se pulsó está libre. Si ya se pulsó otra, no cuenta.
    pub fn probado(&mut self, combinacion: Combinacion, resultado: Result<(), String>, cx: &mut Context<Self>) {
        if self.nueva.as_ref() == Some(&combinacion) {
            self.error = resultado.err();
            cx.notify();
        }
    }

    /// Lo que contestó el `Atajo`: si se pudo, se cierra.
    pub fn guardado(&mut self, resultado: Result<(), String>, window: &mut Window, cx: &mut Context<Self>) {
        self.guardando = false;
        match resultado {
            Ok(()) => window.remove_window(),
            Err(motivo) => self.error = Some(motivo),
        }
        cx.notify();
    }

    fn tecla(&mut self, evento: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let golpe = &evento.keystroke;
        let m = &golpe.modifiers;
        let sin_modificador = !(m.control || m.alt || m.platform || m.shift);
        match golpe.key.as_str() {
            "escape" if sin_modificador => return window.remove_window(),
            "enter" if sin_modificador => return self.guardar(cx),
            _ => {}
        }
        let pulsada = Pulsada { tecla: &golpe.key, ctrl: m.control, alt: m.alt, shift: m.shift, win: m.platform };
        match Combinacion::de_pulsada(&pulsada) {
            Ok(None) => return,
            Ok(Some(c)) => self.elegir(c),
            Err(motivo) => (self.nueva, self.error) = (None, Some(motivo.into())),
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn guardar(&mut self, cx: &mut Context<Self>) {
        let Some(nueva) = self.nueva.clone() else { return };
        if self.guardando || self.error.is_some() {
            return;
        }
        self.guardando = true;
        self.canal.mandar(Senal::GuardarAtajo(self.cual, nueva));
        cx.notify();
    }

    fn de_fabrica(&mut self, cx: &mut Context<Self>) {
        self.elegir(self.cual.de_fabrica());
        cx.notify();
    }

    /// La pone en la caja y pregunta si está libre: el aviso sale al momento.
    fn elegir(&mut self, nueva: Combinacion) {
        self.canal.mandar(Senal::ProbarAtajo(self.cual, nueva.clone()));
        (self.nueva, self.error) = (Some(nueva), None);
    }
}

impl Render for CambioDeAtajo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        let actual = self.actual.as_ref().map_or_else(
            || div().text_color(tema.error).child("ninguno (estaba ocupado)").into_any_element(),
            |c| teclas(c, tema, 12.).into_any_element(),
        );
        div()
            .id("cambio-de-atajo")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(Self::tecla))
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(20.))
            .bg(tema.fondo)
            .text_color(tema.texto)
            .font_family("Segoe UI")
            .text_size(px(14.))
            .child(titulo(self.cual))
            .child(fila_actual(actual, tema))
            .child(self.caja(tema))
            .child(self.debajo(tema))
            .child(div().flex_1())
            .child(self.botones(tema, cx))
    }
}

impl CambioDeAtajo {
    /// Donde se ve lo que se pulsa (borde azul: está escuchando).
    fn caja(&self, tema: Tema) -> Div {
        let dentro = match &self.nueva {
            Some(c) => teclas(c, tema, 15.).into_any_element(),
            None => div().text_color(tema.tenue).child("Pulsa la nueva combinación…").into_any_element(),
        };
        div()
            .h(px(56.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .border_1()
            .border_color(tema.acento)
            .bg(tema.pagina)
            .child(dentro)
    }

    /// El error en rojo o, si no hay, qué combinaciones valen.
    fn debajo(&self, tema: Tema) -> Div {
        let (texto, color) = match &self.error {
            Some(e) => (e.clone(), tema.error),
            None => ("Ctrl, Alt o Win más una letra, un número, F1 a F24 o Espacio.".to_string(), tema.tenue),
        };
        div().text_size(px(12.)).text_color(color).child(texto)
    }

    fn botones(&self, tema: Tema, cx: &mut Context<Self>) -> Div {
        let fabrica = self.cual.de_fabrica();
        let volver = enlace("de-fabrica", format!("Volver a {fabrica}"), tema)
            .on_click(cx.listener(|c, _, _, cx| c.de_fabrica(cx)));
        let cancelar = boton("cancelar", "Cancelar", tema.fondo, tema.borde, tema.texto)
            .hover(|b| b.bg(tema.seleccion))
            .on_click(cx.listener(|_, _, window, _| window.remove_window()));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(volver)
            .child(div().flex_1())
            .child(cancelar)
            .child(self.boton_guardar(tema, cx))
    }
}

impl CambioDeAtajo {
    /// Azul; apagado hasta que haya una combinación nueva y libre.
    fn boton_guardar(&self, tema: Tema, cx: &mut Context<Self>) -> gpui_kit::Stateful<Div> {
        let listo = self.nueva.is_some() && self.error.is_none() && !self.guardando;
        let texto = if self.guardando { "Guardando…" } else { "Guardar" };
        boton("guardar", texto, tema.acento, tema.acento, rgba(0xFFFFFFFF))
            .when(!listo, |b| b.opacity(0.5).cursor_default())
            .on_click(cx.listener(|c, _, _, cx| c.guardar(cx)))
    }
}

fn titulo(cual: Cual) -> Div {
    div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(format!("Atajo de {}", cual.nombre()))
}

fn fila_actual(actual: gpui_kit::AnyElement, tema: Tema) -> Div {
    div().flex().items_center().gap_2().child(div().text_color(tema.tenue).child("Atajo actual:")).child(actual)
}

/// Texto azul que se puede pulsar.
fn enlace(id: &'static str, texto: String, tema: Tema) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .px(px(6.))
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
fn teclas(c: &Combinacion, tema: Tema, letra: f32) -> Div {
    div().flex().items_center().gap(px(4.)).children(c.teclas().into_iter().map(move |t| {
        div()
            .px(px(7.))
            .py(px(2.))
            .rounded(px(4.))
            .border_1()
            .border_color(tema.borde)
            .bg(tema.fondo)
            .text_size(px(letra))
            .child(t)
    }))
}

fn boton(id: &'static str, texto: &'static str, fondo: Rgba, borde: Rgba, letra: Rgba) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(borde)
        .bg(fondo)
        .text_color(letra)
        .text_size(px(14.))
        .cursor_pointer()
        .child(texto)
}
