//! La ventana completa: una ventana normal (se mueve, se agranda, tiene botón
//! en la barra de tareas mientras está abierta) con todos los resultados en
//! una tabla que se ordena por columna. Se abre con «Ver todos». Cómo se
//! dibuja está en `dibujo`.

mod acciones_previa;
mod avisos;
mod dibujo;
mod lugar;
mod previa;
mod recientes;

use std::sync::Arc;

use flashfind_protocolo::Orden;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext, Bounds, Context, Entity, KeyDownEvent, RenderImage, Subscription, TitlebarOptions, Window,
    WindowBounds, WindowKind, WindowOptions, WindowVisibility, px, size,
};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::estado::ruta_de;
use crate::busqueda::filtros::Filtros;
use crate::busqueda::trabajador::Trabajador;
use crate::compartido::{AjustesCambiados, Compartido, IndiceAlDia};
use crate::filtrado::{ConFiltros, PanelDeFiltros};
use crate::operaciones::{Accion, ConOperaciones, Operaciones};
use crate::senal::{Canal, Senal};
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
    canal: Canal,
    pub(crate) tema: Tema,
    /// Los avisos de la esquina: lo que falló (abrir, carpeta…) y el cierre anterior.
    pub(crate) avisos: crate::vista::avisos::Avisos,
    /// Ya hay un repintado pedido para quitar el próximo aviso.
    reloj_avisos: bool,
    /// El menú de un resultado, los diálogos y el aviso del pie.
    pub(crate) operaciones: Operaciones,
    /// El panel de «Filtros».
    pub(crate) filtros: PanelDeFiltros,
    pub(crate) nativa: Option<Nativa>,
    /// El panel de la derecha con la vista previa del archivo elegido.
    pub(crate) previa: crate::vista_previa::VistaPrevia,
    /// Dónde va la lista de búsquedas recientes (con la caja vacía).
    pub(crate) lista_recientes: gpui_kit::ScrollHandle,
    /// Cómo la dejó el usuario (sin contar minimizada): se guarda al cerrar.
    lugar: lugar::LugarCompleta,
    _avisos: Vec<Subscription>,
}

/// Ventana normal con su título, donde y como la dejó el usuario (también
/// maximizada); la primera vez, centrada. Con su atajo, siempre maximizada.
pub fn opciones(maximizada: bool, cx: &gpui_kit::App) -> WindowOptions {
    let limites = lugar::LugarCompleta::leer(cx).map(|l| l.limites(maximizada)).unwrap_or_else(|| {
        let centrada = Bounds::centered(None, size(px(1100.), px(700.)), cx);
        if maximizada { WindowBounds::Maximized(centrada) } else { WindowBounds::Windowed(centrada) }
    });
    WindowOptions {
        window_bounds: Some(limites),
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
        canal: Canal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entrada = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar archivos y carpetas"));
        let avisos = Self::escuchar(&entrada, &compartido, window, cx);
        let buscador = Buscador::nuevo(trabajador);
        let ancho = compartido.read(cx).ajustes.elegido().previa.ancho;
        let c = canal.clone();
        let previa =
            crate::vista_previa::VistaPrevia::lanzar(ancho, move |n, contenido| c.mandar(Senal::Previa(n, contenido)));
        Self::guardar_al_cerrar(window, cx);
        let mut completa = Self {
            entrada,
            buscador,
            compartido,
            canal,
            tema: tema::seguir(window, cx),
            avisos: crate::vista::avisos::Avisos::default(),
            reloj_avisos: false,
            operaciones: Operaciones::default(),
            filtros: PanelDeFiltros::default(),
            nativa: Nativa::de(window),
            previa,
            lista_recientes: gpui_kit::ScrollHandle::new(),
            lugar: lugar::LugarCompleta::de(window.window_bounds()),
            _avisos: avisos,
        };
        completa.buscador.mostrar_todo(completa.compartido.read(cx).ajustes.elegido().mostrar_todo);
        if crate::prueba::filtros() {
            completa.filtros =
                PanelDeFiltros { abierto: true, unidades: crate::sistema::unidades::presentes(), ..Default::default() };
        }
        if crate::prueba::avisos() {
            crate::prueba::poner_avisos(&mut completa.avisos);
        } else {
            completa.avisar_cierre_anterior();
        }
        completa
    }

    fn escuchar(
        entrada: &Entity<InputState>,
        compartido: &Entity<Compartido>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            crate::sistema::recorte::vigilar(window, cx),
            cx.subscribe_in(entrada, window, |completa, _, evento: &InputEvent, window, cx| {
                completa.al_cambiar_la_entrada(evento, window, cx)
            }),
            cx.observe_window_appearance(window, |completa, window, cx| completa.tema = tema::seguir(window, cx)),
            cx.observe_window_bounds(window, |completa, window, _| completa.recordar_lugar(window)),
            cx.observe(compartido, |_, _, cx| cx.notify()),
            cx.subscribe(compartido, |completa, _, _: &IndiceAlDia, _| completa.buscador.repetir()),
            cx.subscribe_in(compartido, window, |completa, _, _: &AjustesCambiados, window, cx| {
                completa.tema = tema::seguir(window, cx);
                let todo = completa.compartido.read(cx).ajustes.elegido().mostrar_todo;
                completa.buscador.mostrar_todo(todo);
                cx.notify();
            }),
        ]
    }

    /// Al cerrarla queda guardado cómo estaba, para abrirla igual la próxima vez.
    fn guardar_al_cerrar(window: &mut Window, cx: &mut Context<Self>) {
        let completa = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let _ = completa.update(cx, |c, _| {
                c.recordar_lugar(window);
                c.lugar.guardar();
            });
            true
        });
    }

    /// Minimizada no cuenta: al volver a abrirla se quiere como estaba antes.
    fn recordar_lugar(&mut self, window: &Window) {
        if window.visibility() == WindowVisibility::Visible {
            self.lugar = lugar::LugarCompleta::de(window.window_bounds());
        }
    }

    fn al_cambiar_la_entrada(&mut self, evento: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(evento, InputEvent::Change) {
            self.al_escribir(window, cx);
        }
    }

    /// La trae al frente (maximizada, si se pide) y, si llega algo, lo
    /// busca: lo que se escribió y los filtros que se pusieron en la barra.
    pub fn buscar(
        &mut self,
        pedido: Option<(String, Filtros)>,
        maximizada: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compartido.update(cx, |c, _| c.reconectar_si_hace_falta());
        if let Some((texto, filtros)) = pedido {
            self.entrada.update(cx, |entrada, cx| entrada.set_value(texto, window, cx));
            self.al_escribir(window, cx);
            self.buscador.filtrar(|f| *f = filtros);
        }
        if let Some(nativa) = self.nativa {
            nativa.mostrar_al_frente();
            if maximizada {
                nativa.maximizar();
            }
        }
        // En prueba no se trae al frente (no se le quita la pantalla al
        // usuario), pero el campo sí queda listo para escribir.
        if !crate::prueba::sin_foco() {
            window.activate_window();
        }
        self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
    }

    pub fn recibir(
        &mut self,
        numero: u64,
        respuesta: crate::busqueda::trabajador::Contestacion,
        cx: &mut Context<Self>,
    ) {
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
        if golpe.key == "p" && golpe.modifiers.alt && !golpe.modifiers.control {
            self.alternar_previa(cx);
            cx.stop_propagation();
            return;
        }
        if self.filtros.abierto && golpe.key == "escape" {
            self.cerrar_filtros(window, cx);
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

    /// El engrane: abre «Configuración».
    pub(crate) fn configurar(&self) {
        self.canal.mandar(Senal::Configuracion);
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

    pub(crate) fn al_escribir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.buscador.escribir(&texto);
        self.buscador.busqueda.cambiar_filas(self.filas_a_la_vista(window));
        cx.notify();
    }

    /// Cuántas filas caben en la tabla con el alto actual (AvPág y RePág).
    fn filas_a_la_vista(&self, window: &Window) -> u32 {
        let etiquetas =
            if self.buscador.busqueda.filtros.cuantos() > 0 { crate::vista::filtros::ALTO_ETIQUETAS } else { 0. };
        let alto = f32::from(window.viewport_size().height) - ALTO_FUERA_DE_LA_LISTA - etiquetas;
        (alto / ALTO_FILA_TABLA).floor().max(1.) as u32
    }
}

impl ConFiltros for Completa {
    fn tema(&self) -> Tema {
        self.tema
    }

    fn buscador(&self) -> &Buscador {
        &self.buscador
    }

    fn buscador_mut(&mut self) -> &mut Buscador {
        &mut self.buscador
    }

    fn panel(&self) -> &PanelDeFiltros {
        &self.filtros
    }

    fn panel_mut(&mut self) -> &mut PanelDeFiltros {
        &mut self.filtros
    }

    /// Debajo del buscador, a la derecha (margen de 16 + campo de 40 + 6).
    fn donde_panel(&self, window: &Window) -> gpui_kit::Point<gpui_kit::Pixels> {
        let ancho = f32::from(window.viewport_size().width);
        gpui_kit::point(px(ancho - crate::vista::filtros::ANCHO_PANEL - 16.), px(62.))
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
        self.avisos.error(problema);
    }

    /// Lo que llevó a abrir algo queda en las búsquedas recientes.
    fn al_abrir(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.compartido.update(cx, |c, cx| c.recordar(&texto, cx));
    }

    fn donde_menu_de_teclado(&self, window: &Window) -> gpui_kit::Point<gpui_kit::Pixels> {
        let ancho = f32::from(window.viewport_size().width);
        gpui_kit::point(px(ancho - crate::vista::menu::ANCHO_MENU - 24.), px(140.))
    }
}
