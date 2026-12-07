//! La barra flotante: busca mientras se escribe, atiende el teclado y se
//! esconde sola. Cómo se dibuja está en `vista::dibujo`.

mod alto;
mod estirar;
mod rasgos;
mod recientes;

use flashfind_protocolo::Respuesta;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, KeyDownEvent, Subscription, Window};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::trabajador::Trabajador;
use crate::compartido::{AjustesCambiados, Compartido, IndiceAlDia};
use crate::filtrado::{ConFiltros, PanelDeFiltros};
use crate::lugar::Lugar;
use crate::operaciones::{Accion, ConOperaciones, Operaciones};
use crate::senal::{Canal, Senal};
use crate::sistema::iconos::Clave;
use crate::sistema::ventana::{Estiron, Nativa};
use crate::vista::medidas;
use crate::vista::tema::{self, Tema};

pub struct Barra {
    pub(crate) entrada: Entity<InputState>,
    pub(crate) buscador: Buscador,
    pub(crate) compartido: Entity<Compartido>,
    pub(crate) tema: Tema,
    /// Por qué falló lo último que se intentó (abrir, carpeta…).
    pub(crate) problema: Option<String>,
    /// El menú de un resultado, los diálogos y el aviso del pie.
    pub(crate) operaciones: Operaciones,
    /// El panel de «Filtros».
    pub(crate) filtros: PanelDeFiltros,
    /// Las búsquedas recientes (copia de las de `Compartido`, al día).
    pub(crate) recientes: Vec<String>,
    /// La reciente marcada con las flechas, si hay.
    pub(crate) reciente: Option<usize>,
    /// Para que la marcada con las flechas quede a la vista.
    pub(crate) lista_recientes: gpui_kit::ScrollHandle,
    canal: Canal,
    /// Dónde está y de qué tamaño la dejó el usuario.
    lugar: Lugar,
    /// El último lugar escrito en disco: solo se vuelve a guardar si cambió.
    guardado: Lugar,
    /// Mientras se arrastra un borde para cambiar el tamaño.
    estiron: Option<Estiron>,
    /// El índice cambió con la barra escondida: se repite al mostrarla.
    repetir_al_mostrar: bool,
    nativa: Option<Nativa>,
    _avisos: Vec<Subscription>,
}

impl Barra {
    pub fn nueva(
        trabajador: Trabajador,
        compartido: Entity<Compartido>,
        canal: Canal,
        lugar: Lugar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entrada = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar archivos y carpetas"));
        let avisos = Self::escuchar(&entrada, &compartido, window, cx);
        let mut buscador = Buscador::nuevo(trabajador);
        buscador.busqueda.cambiar_filas(lugar.filas());
        let mut barra = Self {
            entrada,
            buscador,
            compartido: compartido.clone(),
            tema: Tema::de(window.appearance()),
            problema: None,
            operaciones: Operaciones::default(),
            filtros: PanelDeFiltros::default(),
            recientes: compartido.read(cx).historial.busquedas().to_vec(),
            reciente: None,
            lista_recientes: gpui_kit::ScrollHandle::new(),
            canal,
            lugar,
            guardado: lugar,
            estiron: None,
            repetir_al_mostrar: false,
            nativa: Nativa::de(window),
            _avisos: avisos,
        };
        barra.tema = tema::seguir(window, cx);
        barra.escribir_para_probar(window, cx);
        barra
    }

    fn escuchar(
        entrada: &Entity<InputState>,
        compartido: &Entity<Compartido>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(entrada, window, |barra, _, evento: &InputEvent, window, cx| {
                barra.al_cambiar_la_entrada(evento, window, cx)
            }),
            cx.observe_window_activation(window, |barra, window, _| barra.al_cambiar_el_foco(window)),
            crate::sistema::recorte::vigilar(window, cx),
            cx.observe_window_appearance(window, |barra, window, cx| barra.tema = tema::seguir(window, cx)),
            cx.observe_in(compartido, window, |barra, compartido, window, cx| {
                barra.recientes = compartido.read(cx).historial.busquedas().to_vec();
                barra.reciente = barra.reciente.filter(|&i| i < barra.recientes.len());
                barra.ajustar_alto(window);
                cx.notify();
            }),
            cx.subscribe(compartido, |barra, _, _: &IndiceAlDia, _| barra.indice_al_dia()),
            cx.subscribe_in(compartido, window, |barra, _, _: &AjustesCambiados, window, cx| {
                barra.tema = tema::seguir(window, cx);
                cx.notify();
            }),
        ]
    }

    fn al_cambiar_la_entrada(&mut self, evento: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(evento, InputEvent::Change) {
            self.al_escribir(window, cx);
        }
    }

    /// Se esconde en cuanto otra ventana toma el foco.
    fn al_cambiar_el_foco(&mut self, window: &Window) {
        if !window.is_window_active() {
            self.esconder(window);
        }
    }

    /// Solo en desarrollo (ver `prueba`): deja escrito el texto de prueba.
    fn escribir_para_probar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(texto) = crate::prueba::texto() else { return };
        self.entrada.update(cx, |entrada, cx| entrada.set_value(texto, window, cx));
        self.al_escribir(window, cx);
    }

    pub fn atender(&mut self, senal: Senal, window: &mut Window, cx: &mut Context<Self>) {
        match senal {
            Senal::Alternar if self.nativa.is_some_and(Nativa::visible) => self.esconder(window),
            Senal::Alternar | Senal::Mostrar => self.mostrar(window, cx),
            Senal::Salir => {
                self.recordar_lugar(window);
                cx.quit();
            }
            _ => {}
        }
        cx.notify();
    }

    /// Escondida no se busca cada vez que cambia el disco (pasa a cada
    /// rato): se repite una sola vez, al mostrarla.
    fn indice_al_dia(&mut self) {
        if self.se_ve() {
            self.buscador.repetir();
        } else {
            self.repetir_al_mostrar = true;
        }
    }

    fn se_ve(&self) -> bool {
        self.nativa.is_some_and(Nativa::visible)
    }

    pub fn recibir(&mut self, numero: u64, respuesta: Result<Respuesta, String>, window: &mut Window) {
        if self.buscador.recibir(numero, respuesta) {
            self.ajustar_alto(window);
        }
    }

    pub(crate) fn tecla(&mut self, evento: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.tecla_de_operaciones(evento, window, cx) {
            cx.stop_propagation();
            return;
        }
        let golpe = &evento.keystroke;
        if self.filtros.abierto && golpe.key == "escape" {
            self.cerrar_filtros(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.tecla_de_recientes(golpe.key.as_str(), window, cx) {
            cx.stop_propagation();
            return;
        }
        let pagina = self.buscador.busqueda.filas() as isize;
        match golpe.key.as_str() {
            "up" => self.buscador.mover(-1),
            "down" => self.buscador.mover(1),
            "pageup" => self.buscador.mover(-pagina),
            "pagedown" => self.buscador.mover(pagina),
            "escape" => self.esconder(window),
            _ => return,
        }
        cx.stop_propagation();
        self.ajustar_alto(window);
        cx.notify();
    }

    pub(crate) fn clic_en_fila(&mut self, indice: usize, clics: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.buscador.busqueda.elegir(indice);
        if clics >= 2 {
            self.ejecutar(Accion::Abrir, window, cx);
        }
        cx.notify();
    }

    /// Clic en Nombre, Tamaño o Modificado: como en la ventana completa.
    pub(crate) fn ordenar(&mut self, orden: flashfind_protocolo::Orden, cx: &mut Context<Self>) {
        self.buscador.ordenar(orden);
        cx.notify();
    }

    pub(crate) fn alternar(&mut self, mayusculas: bool, cx: &mut Context<Self>) {
        self.buscador.alternar(mayusculas);
        cx.notify();
    }

    /// «Ver todos»: la ventana completa sigue con lo que se escribió aquí y
    /// con los mismos filtros.
    pub(crate) fn ver_todos(&mut self, window: &Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        let filtros = self.buscador.busqueda.filtros.clone();
        self.anotar(&texto, cx);
        self.esconder(window);
        self.canal.mandar(Senal::VerTodos(Some((texto, filtros))));
    }

    /// La × de arriba: igual que Esc.
    pub(crate) fn cerrar(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.esconder(window);
        cx.notify();
    }

    pub(crate) fn icono(&self, clave: Clave, cx: &mut Context<Self>) -> Option<std::sync::Arc<gpui_kit::RenderImage>> {
        self.compartido.update(cx, |c, _| c.icono(clave))
    }

    fn al_escribir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.reciente = None;
        self.problema = None;
        self.buscador.escribir(&texto);
        self.ajustar_alto(window);
        cx.notify();
    }

    fn mostrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, _| c.reconectar_si_hace_falta());
        if self.compartido.read(cx).ajustes.elegido().apagar_al_abrir {
            self.buscador.apagar_opciones();
        }
        self.reciente = None;
        self.empezar_de_cero(window, cx);
        if std::mem::take(&mut self.repetir_al_mostrar) {
            self.buscador.repetir();
        }
        self.probar_filtros_y_ancho();
        self.poner_alto(window);
        if let Some(nativa) = self.nativa {
            let escala = window.scale_factor();
            nativa.colocar((self.lugar.x * escala).round() as i32, (self.lugar.y * escala).round() as i32);
            nativa.mostrar_al_frente();
        }
        self.entrada.update(cx, |entrada, cx| entrada.focus(window, cx));
    }

    /// Cada vez que se abre, el campo vacío y lo más parecido arriba: lo de
    /// antes sigue a un clic en las recientes. En prueba se deja lo escrito.
    fn empezar_de_cero(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if crate::prueba::texto().is_some() {
            return;
        }
        self.buscador.busqueda.por_relevancia();
        if !self.entrada.read(cx).value().is_empty() {
            self.entrada.update(cx, |entrada, cx| entrada.set_value("", window, cx));
            self.al_escribir(window, cx);
        }
    }

    fn esconder(&mut self, window: &Window) {
        self.problema = None;
        self.filtros.abierto = false;
        self.operaciones.cancelar();
        self.recordar_lugar(window);
        if let Some(nativa) = self.nativa {
            nativa.esconder();
        }
    }

    /// Solo en desarrollo (ver `prueba`): filtros puestos y otro ancho.
    fn probar_filtros_y_ancho(&mut self) {
        if crate::prueba::filtros() {
            self.filtros =
                PanelDeFiltros { abierto: true, unidades: crate::sistema::unidades::presentes(), ..Default::default() };
            self.buscador.filtrar(crate::prueba::poner_filtros);
        }
        if let Some(ancho) = crate::prueba::ancho() {
            self.lugar.ancho = ancho.max(medidas::ANCHO_MINIMO);
        }
    }
}
