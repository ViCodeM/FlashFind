//! La ventana completa: una ventana normal (se mueve, se agranda, tiene botón
//! en la barra de tareas mientras está abierta) con todos los resultados en
//! una tabla que se ordena por columna. Se abre con «Ver todos». Cómo se
//! dibuja está en `dibujo`.

mod dibujo;

use std::sync::Arc;

use flashfind_protocolo::{Orden, Respuesta};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext, Bounds, Context, Entity, KeyDownEvent, RenderImage, Subscription, TitlebarOptions, Window,
    WindowBounds, WindowKind, WindowOptions, px, size,
};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::estado::ruta_de;
use crate::busqueda::trabajador::Trabajador;
use crate::compartido::{Compartido, IndiceAlDia};
use crate::sistema::acciones;
use crate::sistema::iconos::Clave;
use crate::sistema::ventana::Nativa;
use crate::vista::medidas::{ALTO_ENCABEZADO, ALTO_FILA_TABLA};
use crate::vista::tema::{self, Tema};

/// Lo que ocupan el buscador y el pie: el resto es para la tabla.
const ALTO_FUERA_DE_LA_LISTA: f32 = 64. + ALTO_ENCABEZADO + 36. + 16.;

pub struct Completa {
    pub(crate) entrada: Entity<InputState>,
    pub(crate) buscador: Buscador,
    pub(crate) compartido: Entity<Compartido>,
    pub(crate) tema: Tema,
    /// Por qué falló lo último que se intentó (abrir, carpeta…).
    pub(crate) problema: Option<String>,
    nativa: Option<Nativa>,
    _avisos: Vec<Subscription>,
}

/// Ventana normal con su título, centrada en la pantalla principal.
pub fn opciones(cx: &gpui_kit::App) -> WindowOptions {
    let tamano = size(px(1100.), px(700.));
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, tamano, cx))),
        titlebar: Some(TitlebarOptions { title: Some("FlashFind".into()), ..Default::default() }),
        kind: WindowKind::Normal,
        window_min_size: Some(size(px(640.), px(360.))),
        focus: !crate::prueba::sin_foco(),
        ..Default::default()
    }
}

impl Completa {
    pub fn nueva(
        trabajador: Trabajador,
        compartido: Entity<Compartido>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entrada = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar archivos y carpetas"));
        let avisos = vec![
            cx.subscribe_in(&entrada, window, |completa, _, evento: &InputEvent, window, cx| {
                if matches!(evento, InputEvent::Change) {
                    completa.al_escribir(window, cx);
                }
            }),
            cx.observe_window_appearance(window, |completa, window, cx| completa.tema = tema::seguir(window, cx)),
            cx.observe(&compartido, |_, _, cx| cx.notify()),
            cx.subscribe(&compartido, |completa, _, _: &IndiceAlDia, _| completa.buscador.repetir()),
        ];
        let mut buscador = Buscador::nuevo(trabajador);
        // Empieza ordenada por nombre: aquí se buscan listas, no el mejor resultado.
        buscador.busqueda.orden = Orden::Nombre;
        Self {
            entrada,
            buscador,
            compartido,
            tema: tema::seguir(window, cx),
            problema: None,
            nativa: Nativa::de(window),
            _avisos: avisos,
        }
    }

    /// La trae al frente y, si llega un texto, lo busca (lo que se escribió en la barra).
    pub fn buscar(&mut self, texto: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, _| c.reconectar_si_hace_falta());
        if let Some(texto) = texto {
            self.entrada.update(cx, |entrada, cx| entrada.set_value(texto, window, cx));
            self.al_escribir(window, cx);
        }
        if let Some(nativa) = self.nativa {
            nativa.mostrar_al_frente();
        }
        if !crate::prueba::sin_foco() {
            window.activate_window();
            self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
        }
    }

    pub fn recibir(&mut self, numero: u64, respuesta: Result<Respuesta, String>, cx: &mut Context<Self>) {
        if self.buscador.recibir(numero, respuesta) {
            cx.notify();
        }
    }

    pub(crate) fn tecla(&mut self, evento: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let golpe = &evento.keystroke;
        let pagina = self.filas_a_la_vista(window) as isize;
        match golpe.key.as_str() {
            "up" => self.buscador.mover(-1),
            "down" => self.buscador.mover(1),
            "pageup" => self.buscador.mover(-pagina),
            "pagedown" => self.buscador.mover(pagina),
            "home" if golpe.modifiers.control => self.buscador.ir_a(0),
            "end" if golpe.modifiers.control => self.buscador.ir_a(usize::MAX),
            "enter" => self.abrir(golpe.modifiers.control),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(crate) fn clic_en_fila(&mut self, indice: usize, clics: usize, cx: &mut Context<Self>) {
        self.buscador.busqueda.elegir(indice);
        if clics >= 2 {
            self.abrir(false);
        }
        cx.notify();
    }

    pub(crate) fn alternar(&mut self, mayusculas: bool, cx: &mut Context<Self>) {
        self.buscador.alternar(mayusculas);
        cx.notify();
    }

    pub(crate) fn ordenar(&mut self, orden: Orden, cx: &mut Context<Self>) {
        self.buscador.ordenar(orden);
        cx.notify();
    }

    pub(crate) fn icono(&self, clave: Clave, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        self.compartido.update(cx, |c, _| c.icono(clave))
    }

    /// Abre lo elegido (o su carpeta). La ventana se queda: aquí se revisa una lista.
    fn abrir(&mut self, ubicacion: bool) {
        let Some(fila) = self.buscador.busqueda.seleccionada() else { return };
        let ruta = ruta_de(fila);
        let hecho = if ubicacion { acciones::abrir_ubicacion(&ruta) } else { acciones::abrir(&ruta) };
        self.problema = hecho.err();
    }

    fn al_escribir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.problema = None;
        self.buscador.escribir(&texto);
        self.buscador.busqueda.cambiar_filas(self.filas_a_la_vista(window));
        cx.notify();
    }

    /// Cuántas filas caben en la tabla con el alto actual (AvPág y RePág).
    fn filas_a_la_vista(&self, window: &Window) -> u32 {
        let alto = f32::from(window.viewport_size().height) - ALTO_FUERA_DE_LA_LISTA;
        (alto / ALTO_FILA_TABLA).floor().max(1.) as u32
    }
}
