//! El panel de vista previa a la derecha de la tabla: se abre y se cierra
//! (botón de la cabeza, su «×» o Alt+P), se ensancha arrastrando su borde
//! izquierdo y sus detalles se pliegan. Todo se recuerda en los ajustes.

use chrono::Local;
use gpui_kit::component::Icon;
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, CursorStyle, DispatchPhase, Div, HighlightStyle, ImageSource, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement, StatefulInteractiveElement,
    Styled, StyledImage, StyledText, Window, canvas, div, img, px, relative,
};

use super::Completa;
use crate::busqueda::estado::ruta_de;
use crate::formato;
use crate::sistema::reproductor::reloj;
use crate::sistema::visor::Lugar;
use crate::vista::tema::Tema;
use crate::vista_previa::video::avance;
use crate::vista_previa::{AjustesPrevia, Mostrado, Tramo, ajustes::ANCHO_MINIMO};

/// La franja que se toma para cambiar el ancho.
const FRANJA: f32 = 8.;
/// El margen de la ventana a la derecha del panel.
const MARGEN: f32 = 16.;
/// Lo menos que le queda a la tabla.
const TABLA_MINIMA: f32 = 320.;

pub(super) type Icono = gpui_kit::assets::IconName;

impl Completa {
    pub(crate) fn ajustes_previa(&self, cx: &gpui_kit::App) -> AjustesPrevia {
        self.compartido.read(cx).ajustes.elegido().previa.clone()
    }

    /// Abre o cierra el panel. Cerrado no guarda nada en memoria.
    pub(crate) fn alternar_previa(&mut self, cx: &mut Context<Self>) {
        let abierta = !self.ajustes_previa(cx).abierta;
        self.compartido.update(cx, |c, cx| c.ajustar(|e| e.previa.abierta = abierta, cx));
        if !abierta {
            self.previa.soltar();
        }
        cx.notify();
    }

    fn alternar_detalles(&mut self, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.ajustar(|e| e.previa.detalles = !e.previa.detalles, cx));
        cx.notify();
    }

    pub(crate) fn recibir_previa(
        &mut self,
        numero: u64,
        contenido: crate::vista_previa::Contenido,
        cx: &mut Context<Self>,
    ) {
        if self.previa.recibir(numero, contenido) {
            cx.notify();
        }
    }

    /// Pide la vista previa de la fila elegida si cambió. Se llama al dibujar.
    pub(crate) fn seguir_la_seleccion(&mut self, ajustes: &AjustesPrevia) {
        if ajustes.abierta {
            let fila = self.buscador.busqueda.seleccionada().cloned();
            self.previa.seguir(fila.as_ref(), ajustes, self.tema.oscuro);
        }
    }

    /// Mientras se arrastra, el borde sigue al cursor; al soltar se guarda.
    fn arrastrar(&mut self, window: &Window, x: f32, cx: &mut Context<Self>) {
        let ancho_ventana = f32::from(window.viewport_size().width);
        let maximo = (ancho_ventana - TABLA_MINIMA - 2. * MARGEN).max(ANCHO_MINIMO as f32);
        self.previa.ancho = AjustesPrevia::ancho_valido((ancho_ventana - MARGEN - x).min(maximo)) as f32;
        cx.notify();
    }

    fn soltar_borde(&mut self, cx: &mut Context<Self>) {
        self.previa.arrastrando = false;
        let ancho = AjustesPrevia::ancho_valido(self.previa.ancho);
        self.compartido.update(cx, |c, cx| c.ajustar(|e| e.previa.ancho = ancho, cx));
        cx.notify();
    }

    /// El botón de la cabeza que abre y cierra el panel.
    pub(crate) fn boton_previa(&self, abierta: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        let icono = if abierta { Icono::PanelRightClose } else { Icono::PanelRightOpen };
        let letrero = if abierta { "Ocultar vista previa (Alt+P)" } else { "Mostrar vista previa (Alt+P)" };
        div()
            .id("previa")
            .flex_none()
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .border_1()
            .border_color(tema.borde)
            .text_color(if abierta { tema.acento } else { tema.tenue })
            .cursor_pointer()
            .hover(|b| b.bg(tema.seleccion).text_color(tema.texto))
            .child(Icon::new(icono).size(px(16.)))
            .tooltip(crate::vista::letrero::de(letrero, tema))
            .on_click(cx.listener(|c, _, _, cx| c.alternar_previa(cx)))
    }

    /// La franja para arrastrar y el panel, si está abierto.
    pub(crate) fn previa(&mut self, ajustes: &AjustesPrevia, tapado: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !ajustes.abierta {
            return Vec::new();
        }
        if !self.previa.arrastrando {
            self.previa.ancho = ajustes.ancho as f32;
        }
        vec![self.franja(cx).into_any_element(), self.panel(ajustes, tapado, cx).into_any_element()]
    }

    fn franja(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        let arrastrando = self.previa.arrastrando;
        div()
            .id("borde-previa")
            .flex_none()
            .w(px(FRANJA))
            .h_full()
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .child(div().w(px(2.)).h_full().rounded(px(1.)).when(arrastrando, |d| d.bg(tema.acento)))
            .hover(|d| d.bg(tema.seleccion))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|c, _, _, cx| {
                    c.previa.arrastrando = true;
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .when(arrastrando, |d| d.child(seguir_al_cursor(cx)))
    }

    fn panel(&mut self, ajustes: &AjustesPrevia, tapado: bool, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let fila = self.buscador.busqueda.seleccionada().cloned();
        let nombre = fila.as_ref().map_or_else(String::new, |f| f.nombre.clone());
        div()
            .flex_none()
            .w(px(self.previa.ancho))
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(tema.borde)
            .bg(tema.fondo)
            .overflow_hidden()
            .child(self.titulo(nombre, cx))
            .child(self.vista(tapado, cx))
            .children(fila.as_ref().map(|f| self.detalles(f, ajustes.detalles, cx)))
            .children(fila.map(|_| self.acciones_previa(cx)))
    }

    fn titulo(&self, nombre: String, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let cerrar = div()
            .id("cerrar-previa")
            .flex_none()
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .text_color(tema.tenue)
            .cursor_pointer()
            .hover(|b| b.bg(tema.seleccion).text_color(tema.texto))
            .child(Icon::new(Icono::X).size(px(14.)))
            .tooltip(crate::vista::letrero::de("Ocultar vista previa (Alt+P)", tema))
            .on_click(cx.listener(|c, _, _, cx| c.alternar_previa(cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(36.))
            .pl(px(12.))
            .pr(px(6.))
            .border_b_1()
            .border_color(tema.separador)
            .text_size(px(13.))
            .child(div().flex_1().min_w_0().truncate().font_weight(gpui_kit::FontWeight::SEMIBOLD).child(nombre))
            .child(cerrar)
    }

    /// Lo que se muestra del archivo. El visor de Windows es una ventana
    /// aparte: se coloca donde quedó este hueco y se quita si algo lo tapa.
    fn vista(&mut self, tapado: bool, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let caja = div().flex_1().min_h_0().w_full().relative().overflow_hidden();
        if tapado || !matches!(self.previa.mostrado, Mostrado::Visor) {
            self.previa.hueco.borrow_mut().quitar();
        }
        match (&self.previa.mostrado, tapado) {
            (Mostrado::Video | Mostrado::Audio(_), true) => self.previa.video.borrow_mut().esconder(),
            (Mostrado::Video | Mostrado::Audio(_), false) => {}
            _ => self.previa.video.borrow_mut().quitar(),
        }
        match &self.previa.mostrado {
            Mostrado::Imagen(imagen) => caja
                .p(px(8.))
                .child(
                    img(ImageSource::Render(imagen.clone()))
                        .id("imagen-previa")
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element(),
            Mostrado::Texto(texto, tramos) => codigo(caja, texto, tramos),
            Mostrado::Markdown(texto) => markdown(caja, texto, tema),
            Mostrado::Visor if !tapado => caja.child(self.hueco_del_visor(cx)).into_any_element(),
            Mostrado::Visor => aviso(caja, "", tema),
            Mostrado::Video | Mostrado::Audio(_) if self.previa.video.borrow().fallo() => {
                self.previa.video.borrow_mut().esconder();
                self.fallo_del_video(caja, cx)
            }
            Mostrado::Video => {
                let pantalla = div().flex_1().min_h_0().w_full().bg(gpui_kit::black());
                let pantalla = if tapado { pantalla } else { pantalla.child(self.hueco_del_video()) };
                caja.flex().flex_col().child(pantalla).child(self.controles_video(cx)).into_any_element()
            }
            Mostrado::Audio(cancion) => {
                let cancion = cancion.clone();
                let mut arriba = div().flex_1().min_h_0().w_full().relative().child(portada(&cancion, tema));
                // El reproductor solo pone el sonido: su ventana queda de un punto, escondida.
                if !tapado {
                    arriba = arriba.child(div().absolute().top_0().left_0().size(px(1.)).child(self.hueco_del_video()));
                }
                caja.flex()
                    .flex_col()
                    .child(arriba)
                    .child(etiquetas(&cancion, tema))
                    .child(self.controles_video(cx))
                    .into_any_element()
            }
            Mostrado::Cargando => aviso(caja, "Cargando…", tema),
            Mostrado::Nada(motivo) => aviso(caja, motivo, tema),
        }
    }

    /// Un lienzo vacío que, al pintarse, deja el visor justo encima.
    fn hueco_del_visor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let hueco = self.previa.hueco.clone();
        let ruta = self.previa.ruta().map(std::path::Path::to_path_buf);
        let padre = self.nativa.map(|n| n.crudo());
        let _ = cx;
        canvas(
            |_, _, _| {},
            move |limites, _, window, _| {
                let (Some(ruta), Some(padre)) = (&ruta, padre) else { return };
                let escala = window.scale_factor();
                let a_fisico = |v: gpui_kit::Pixels| (f32::from(v) * escala).round() as i32;
                let lugar = Lugar {
                    x: a_fisico(limites.origin.x),
                    y: a_fisico(limites.origin.y),
                    ancho: a_fisico(limites.size.width),
                    alto: a_fisico(limites.size.height),
                };
                hueco.borrow_mut().poner(padre, lugar, ruta);
            },
        )
        .size_full()
    }

    /// Como el del visor: al pintarse, el video queda justo encima.
    fn hueco_del_video(&self) -> impl IntoElement {
        let video = self.previa.video.clone();
        let ruta = self.previa.ruta().map(std::path::Path::to_path_buf);
        let padre = self.nativa.map(|n| n.crudo());
        canvas(
            |_, _, _| {},
            move |limites, _, window, _| {
                let (Some(ruta), Some(padre)) = (&ruta, padre) else { return };
                let escala = window.scale_factor();
                let a_fisico = |v: gpui_kit::Pixels| (f32::from(v) * escala).round() as i32;
                let lugar = Lugar {
                    x: a_fisico(limites.origin.x),
                    y: a_fisico(limites.origin.y),
                    ancho: a_fisico(limites.size.width),
                    alto: a_fisico(limites.size.height),
                };
                video.borrow_mut().poner(padre, lugar, ruta);
            },
        )
        .size_full()
    }

    /// Reproducir o pausar, la barra de tiempo (se toca para saltar), el
    /// tiempo, repetir, el sonido y su volumen. Mientras suena se repinta
    /// cuatro veces por segundo.
    fn controles_video(&mut self, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let repetir = self.ajustes_previa(cx).video_repetir;
        let (sonando, (posicion, total), mudo, volumen, creciendo, puede_crecer, cargando) = {
            let mut v = self.previa.video.borrow_mut();
            v.repetir = repetir;
            let creciendo = v.creciendo();
            (v.sonando(), v.tiempo(), v.mudo, v.volumen, creciendo, v.puede_crecer(), v.cargando())
        };
        // A pantalla completa se mira de vez en cuando si ya se cerró; y
        // mientras carga, hasta que salga (o falle).
        if sonando || creciendo || cargando || self.previa.vigilando_video() {
            self.pedir_reloj(cx);
        }
        let (icono, letrero) = if sonando { (Icono::Pause, "Pausa") } else { (Icono::Play, "Reproducir") };
        let reproducir = boton_video("video-reproducir", icono, letrero, tema).on_click(cx.listener(|c, _, _, cx| {
            c.previa.video.borrow().alternar();
            c.previa.vigilar_video();
            cx.notify();
        }));
        let (icono, letrero) = if mudo { (Icono::VolumeX, "Con sonido") } else { (Icono::Volume2, "Sin sonido") };
        let sonido = boton_video("video-sonido", icono, letrero, tema).on_click(cx.listener(|c, _, _, cx| {
            c.previa.video.borrow_mut().alternar_sonido();
            cx.notify();
        }));
        let tiempo = match total {
            Some(t) => format!("{} / {}", reloj(posicion), reloj(t)),
            None => reloj(posicion),
        };
        let letrero = if repetir { "Repetir: sí" } else { "Repetir: no" };
        let repetir_boton = boton_video("video-repetir", Icono::Repeat, letrero, tema)
            .text_color(if repetir { tema.acento } else { tema.tenue })
            .on_click(cx.listener(move |c, _, _, cx| {
                c.compartido.update(cx, |co, cx| co.ajustar(|e| e.previa.video_repetir = !repetir, cx));
                cx.notify();
            }));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(6.))
            .border_t_1()
            .border_color(tema.separador)
            .child(reproducir)
            .child(self.barra_de_tiempo(avance(posicion, total), cx))
            .child(div().flex_none().text_size(px(12.)).text_color(tema.tenue).child(tiempo))
            .child(repetir_boton)
            .child(sonido)
            .child(self.barra_de_volumen(volumen, mudo, cx))
            .when(puede_crecer, |d| {
                d.child(
                    boton_video("video-pantalla-completa", Icono::Maximize, "Pantalla completa (Esc para salir)", tema)
                        .on_click(cx.listener(|c, _, _, cx| {
                            c.previa.video.borrow_mut().pantalla_completa();
                            cx.notify();
                        })),
                )
            })
    }

    /// No se pudo reproducir: el aviso y un botón para volver a intentarlo
    /// (un video de la red puede fallar una vez y abrir a la siguiente).
    fn fallo_del_video(&self, caja: Div, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let reintentar = div()
            .id("video-reintentar")
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(5.))
            .border_1()
            .border_color(tema.borde)
            .text_color(tema.texto)
            .cursor_pointer()
            .hover(|b| b.bg(tema.seleccion))
            .child(Icon::new(Icono::RefreshCw).size(px(14.)))
            .child("Reintentar")
            .on_click(cx.listener(|c, _, _, cx| {
                c.previa.video.borrow_mut().reintentar();
                cx.notify();
            }));
        caja.flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .p(px(16.))
            .text_size(px(12.))
            .text_color(tema.tenue)
            .child("No se pudo reproducir este archivo.")
            .child(reintentar)
            .into_any_element()
    }

    /// La barra se toca para saltar a ese momento.
    fn barra_de_tiempo(&self, lleno: f32, cx: &mut Context<Self>) -> gpui_kit::Stateful<Div> {
        let barra =
            self.barra("video-barra", lleno, self.tema.acento, self.previa.barra.clone(), cx, |c, fraccion, cx| {
                c.previa.video.borrow().ir_a(fraccion);
                c.previa.vigilar_video();
                cx.notify();
            });
        barra.flex_1().min_w(px(40.))
    }

    /// El volumen, de 0 a 100: se toca a la altura que se quiere y se
    /// recuerda para los siguientes videos.
    fn barra_de_volumen(&self, volumen: u8, mudo: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        let lleno = f32::from(volumen) / 100.;
        let color = if mudo { tema.tenue } else { tema.acento };
        let barra =
            self.barra("video-volumen", lleno, color, self.previa.barra_volumen.clone(), cx, |c, fraccion, cx| {
                let volumen = (fraccion.clamp(0., 1.) * 100.).round() as u8;
                c.previa.video.borrow_mut().poner_volumen(volumen);
                c.compartido.update(cx, |co, cx| co.ajustar(|e| e.previa.video_volumen = volumen, cx));
                cx.notify();
            });
        barra.flex_none().w(px(64.)).tooltip(crate::vista::letrero::de("Volumen", tema))
    }

    /// Una barra delgada que se toca para elegir un punto: `al_tocar`
    /// recibe la fracción, de 0 (izquierda) a 1 (derecha).
    fn barra(
        &self,
        id: &'static str,
        lleno: f32,
        color: gpui_kit::Rgba,
        medida: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
        cx: &mut Context<Self>,
        al_tocar: fn(&mut Self, f32, &mut Context<Self>),
    ) -> gpui_kit::Stateful<Div> {
        let tema = self.tema;
        let medidor = medida.clone();
        let medir = canvas(
            move |limites, _, _| medidor.set((f32::from(limites.origin.x), f32::from(limites.size.width))),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let pista = div()
            .w_full()
            .h(px(4.))
            .rounded(px(2.))
            .bg(tema.borde)
            .child(div().h_full().w(relative(lleno)).rounded(px(2.)).bg(color));
        div()
            .id(id)
            .h(px(20.))
            .relative()
            .flex()
            .items_center()
            .cursor_pointer()
            .child(medir)
            .child(pista)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |c, e: &MouseDownEvent, _, cx| {
                    let (x, ancho) = medida.get();
                    if ancho > 0. {
                        al_tocar(c, (f32::from(e.position.x) - x) / ancho, cx);
                    }
                }),
            )
    }

    /// Un solo repintado pendiente a la vez, en un cuarto de segundo.
    fn pedir_reloj(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.previa.reloj_pedido, true) {
            return;
        }
        cx.spawn(async move |c, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
            let _ = c.update(cx, |c, cx| {
                c.previa.reloj_pedido = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn detalles(&self, f: &flashfind_protocolo::Fila, abiertos: bool, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let flecha = if abiertos { Icono::ChevronDown } else { Icono::ChevronRight };
        let cabeza = div()
            .id("detalles-previa")
            .flex()
            .items_center()
            .gap_1()
            .h(px(32.))
            .px(px(10.))
            .text_size(px(12.))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|d| d.bg(tema.seleccion))
            .child(Icon::new(flecha).size(px(14.)).text_color(tema.tenue))
            .child("Detalles")
            .on_click(cx.listener(|c, _, _, cx| c.alternar_detalles(cx)));
        let hoy = Local::now().date_naive();
        let tipo = tipo_de(f);
        let ubicacion = ruta_de(f).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        div().flex_none().flex().flex_col().border_t_1().border_color(tema.separador).child(cabeza).when(
            abiertos,
            |d| {
                d.pb(px(8.))
                    .child(dato("Tipo", tipo, tema))
                    .when(!f.es_carpeta, |d| d.child(dato("Tamaño", formato::tamano(f.tamano, false), tema)))
                    .child(dato("Modificado", formato::fecha(f.modificado, hoy), tema))
                    .child(dato("Ubicación", ubicacion, tema))
            },
        )
    }
}

fn boton_video(id: &'static str, icono: Icono, letrero: &'static str, tema: Tema) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_color(tema.texto)
        .cursor_pointer()
        .hover(|b| b.bg(tema.seleccion))
        .child(Icon::new(icono).size(px(16.)))
        .tooltip(crate::vista::letrero::de(letrero, tema))
}

fn tipo_de(f: &flashfind_protocolo::Fila) -> String {
    if f.es_carpeta {
        return "Carpeta".into();
    }
    match f.nombre.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() => format!("Archivo {}", ext.to_uppercase()),
        _ => "Archivo".into(),
    }
}

fn dato(nombre: &'static str, valor: String, tema: Tema) -> Div {
    div()
        .flex()
        .gap_2()
        .px(px(12.))
        .py(px(3.))
        .text_size(px(12.))
        .child(div().flex_none().w(px(84.)).text_color(tema.tenue).child(nombre))
        .child(div().flex_1().min_w_0().truncate().child(valor))
}

/// Texto y código: letra de ancho fijo, sin partir renglones, con colores.
fn codigo(caja: Div, texto: &gpui_kit::SharedString, tramos: &[Tramo]) -> AnyElement {
    let contenido = div()
        .id("texto-previa")
        .size_full()
        .overflow_scroll()
        .p(px(10.))
        .font_family("Cascadia Mono")
        .text_size(px(12.))
        .whitespace_nowrap()
        .child(con_color(texto, tramos));
    caja.child(contenido).into_any_element()
}

/// Markdown con formato: títulos, listas, tablas y bloques de código.
fn markdown(caja: Div, texto: &gpui_kit::SharedString, tema: Tema) -> AnyElement {
    let contenido = div()
        .id("markdown-previa")
        .size_full()
        .overflow_y_scroll()
        .p(px(12.))
        .text_size(px(13.))
        .text_color(tema.texto)
        .child(TextView::markdown("markdown", texto.clone()).selectable(true));
    caja.child(contenido).into_any_element()
}

/// El texto con los colores de su lenguaje; sin tramos, en el color normal.
fn con_color(texto: &gpui_kit::SharedString, tramos: &[Tramo]) -> StyledText {
    let estilos = tramos.iter().map(|t| {
        let estilo = HighlightStyle {
            color: Some(gpui_kit::rgb(t.color).into()),
            font_weight: t.negrita.then_some(gpui_kit::FontWeight::BOLD),
            font_style: t.cursiva.then_some(gpui_kit::FontStyle::Italic),
            ..Default::default()
        };
        (t.rango.clone(), estilo)
    });
    StyledText::new(texto.clone()).with_highlights(estilos)
}

/// La portada del audio o, si no trae, un disco de música.
fn portada(c: &crate::vista_previa::Cancion, tema: Tema) -> AnyElement {
    let caja = div().size_full().p(px(16.)).flex().items_center().justify_center();
    match &c.portada {
        Some(imagen) => caja
            .child(img(ImageSource::Render(imagen.clone())).id("portada").size_full().object_fit(ObjectFit::Contain))
            .into_any_element(),
        None => caja
            .child(
                div()
                    .size(px(160.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(tema.borde)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(tema.tenue)
                    .child(Icon::new(Icono::Music).size(px(56.))),
            )
            .into_any_element(),
    }
}

/// Título, artista, álbum, año, género y la calidad, con lo que traiga.
fn etiquetas(c: &crate::vista_previa::Cancion, tema: Tema) -> Div {
    let linea = |texto: &gpui_kit::SharedString, tamano: f32| {
        (!texto.is_empty()).then(|| div().text_size(px(tamano)).text_color(tema.tenue).truncate().child(texto.clone()))
    };
    div()
        .w_full()
        .px(px(12.))
        .pb(px(8.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(tema.texto)
                .truncate()
                .child(c.titulo.clone()),
        )
        .children(linea(&c.quien, 12.))
        .children(linea(&c.extra, 12.))
        .children(linea(&c.calidad, 11.))
}

fn aviso(caja: Div, texto: &'static str, tema: Tema) -> AnyElement {
    caja.flex()
        .items_center()
        .justify_center()
        .p(px(16.))
        .text_size(px(12.))
        .text_color(tema.tenue)
        .child(texto)
        .into_any_element()
}

/// Mientras se arrastra el borde se escucha en toda la ventana: el cursor
/// sale enseguida de la franja.
fn seguir_al_cursor(cx: &mut Context<Completa>) -> impl IntoElement {
    let completa = cx.entity();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let al_mover = completa.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, fase, window, cx| {
                if fase == DispatchPhase::Bubble {
                    al_mover.update(cx, |c, cx| c.arrastrar(window, f32::from(e.position.x), cx));
                }
            });
            let al_soltar = completa.clone();
            window.on_mouse_event(move |e: &MouseUpEvent, fase, _, cx| {
                if fase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                    al_soltar.update(cx, |c, cx| c.soltar_borde(cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fila(nombre: &str, es_carpeta: bool) -> flashfind_protocolo::Fila {
        flashfind_protocolo::Fila {
            nombre: nombre.into(),
            carpeta: r"C:\x".into(),
            es_carpeta,
            tamano: 0,
            modificado: 0,
        }
    }

    #[test]
    fn el_tipo_como_en_el_explorador() {
        assert_eq!(tipo_de(&fila("foto.jpg", false)), "Archivo JPG");
        assert_eq!(tipo_de(&fila("LEEME", false)), "Archivo");
        assert_eq!(tipo_de(&fila("fotos", true)), "Carpeta");
    }
}
