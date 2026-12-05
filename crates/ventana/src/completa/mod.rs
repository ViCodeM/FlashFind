//! La ventana completa: una ventana normal (se mueve, se agranda, tiene botón
//! en la barra de tareas mientras está abierta) con todos los resultados en
//! una tabla que se ordena por columna. Se abre con «Ver todos». Cómo se
//! dibuja está en `dibujo`.

mod dibujo;
mod filtros;

use std::sync::Arc;

use flashfind_protocolo::{Orden, Respuesta};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext, Bounds, Context, Entity, KeyDownEvent, RenderImage, Subscription, TitlebarOptions, Window,
    WindowBounds, WindowKind, WindowOptions, px, size,
};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::estado::ruta_de;
use crate::busqueda::filtros::Filtros;
use crate::busqueda::trabajador::Trabajador;
use crate::compartido::{Compartido, IndiceAlDia};
use crate::operaciones::{Accion, ConOperaciones, Operaciones};
use crate::sistema::iconos::Clave;
use crate::sistema::ventana::Nativa;
use crate::vista::medidas::{ALTO_ENCABEZADO, ALTO_FILA_TABLA};
use crate::vista::tema::{self, Tema};

/// Lo que ocupan el buscador y el pie: el resto es para la tabla.
const ALTO_FUERA_DE_LA_LISTA: f32 = 64. + ALTO_ENCABEZADO + 36. + 16.;
/// La fila de etiquetas de los filtros, cuando hay alguno puesto.
const ALTO_ETIQUETAS: f32 = 26. + 12.;

pub struct Completa {
    pub(crate) entrada: Entity<InputState>,
    pub(crate) buscador: Buscador,
    pub(crate) compartido: Entity<Compartido>,
    pub(crate) tema: Tema,
    /// Por qué falló lo último que se intentó (abrir, carpeta…).
    pub(crate) problema: Option<String>,
    /// El menú de un resultado, los diálogos y el aviso del pie.
    pub(crate) operaciones: Operaciones,
    /// Si el panel de «Filtros» está abierto, y las unidades que ofrece.
    pub(crate) filtros_abierto: bool,
    pub(crate) unidades: Vec<char>,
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
        let mut completa = Self {
            entrada,
            buscador,
            compartido,
            tema: tema::seguir(window, cx),
            problema: None,
            operaciones: Operaciones::default(),
            filtros_abierto: false,
            unidades: Vec::new(),
            nativa: Nativa::de(window),
            _avisos: avisos,
        };
        if crate::prueba::filtros() {
            completa.unidades = crate::sistema::unidades::presentes();
            completa.filtros_abierto = true;
            completa.buscador.filtrar(|f| {
                f.unidad = Some('C');
                f.clase = Some(crate::busqueda::filtros::Clase::Documentos);
            });
        }
        completa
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
        if self.tecla_de_operaciones(evento, window, cx) {
            cx.stop_propagation();
            return;
        }
        let golpe = &evento.keystroke;
        if self.filtros_abierto && golpe.key == "escape" {
            self.cerrar_filtros(cx);
            cx.stop_propagation();
            return;
        }
        let pagina = self.filas_a_la_vista(window) as isize;
        match golpe.key.as_str() {
            "up" => self.buscador.mover(-1),
            "down" => self.buscador.mover(1),
            "pageup" => self.buscador.mover(-pagina),
            "pagedown" => self.buscador.mover(pagina),
            "home" if golpe.modifiers.control => self.buscador.ir_a(0),
            "end" if golpe.modifiers.control => self.buscador.ir_a(usize::MAX),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(crate) fn clic_en_fila(&mut self, indice: usize, clics: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.buscador.busqueda.elegir(indice);
        if clics >= 2 {
            self.ejecutar(Accion::Abrir, window, cx);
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

    /// Abre el panel; las unidades se leen ahora (por si se puso una USB).
    pub(crate) fn abrir_filtros(&mut self, cx: &mut Context<Self>) {
        self.unidades = crate::sistema::unidades::presentes();
        self.filtros_abierto = true;
        cx.notify();
    }

    pub(crate) fn cerrar_filtros(&mut self, cx: &mut Context<Self>) {
        self.filtros_abierto = false;
        cx.notify();
    }

    pub(crate) fn filtrar(&mut self, cambio: impl FnOnce(&mut Filtros), cx: &mut Context<Self>) {
        self.problema = None;
        self.buscador.filtrar(cambio);
        cx.notify();
    }

    pub(crate) fn icono(&self, clave: Clave, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        self.compartido.update(cx, |c, _| c.icono(clave))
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
        let etiquetas = if self.buscador.busqueda.filtros.cuantos() > 0 { ALTO_ETIQUETAS } else { 0. };
        let alto = f32::from(window.viewport_size().height) - ALTO_FUERA_DE_LA_LISTA - etiquetas;
        (alto / ALTO_FILA_TABLA).floor().max(1.) as u32
    }
}

impl ConOperaciones for Completa {
    fn operaciones(&mut self) -> &mut Operaciones {
        &mut self.operaciones
    }

    fn entrada(&self) -> &Entity<InputState> {
        &self.entrada
    }

    fn ruta_de_fila(&mut self, fila: Option<usize>) -> Option<std::path::PathBuf> {
        if let Some(fila) = fila {
            self.buscador.busqueda.elegir(fila);
        }
        self.buscador.busqueda.seleccionada().map(ruta_de)
    }

    fn fila_elegida(&self) -> usize {
        self.buscador.busqueda.seleccion()
    }

    fn mostrar_problema(&mut self, problema: String) {
        self.problema = Some(problema);
    }

    fn donde_menu_de_teclado(&self, window: &Window) -> gpui_kit::Point<gpui_kit::Pixels> {
        let ancho = f32::from(window.viewport_size().width);
        gpui_kit::point(px(ancho - crate::vista::menu::ANCHO_MENU - 24.), px(140.))
    }
}
