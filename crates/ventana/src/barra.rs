//! La barra flotante: junta la búsqueda, la conexión y los iconos, atiende
//! el teclado y se esconde sola. Cómo se dibuja está en `vista::dibujo`.

use chrono::Local;
use flashfind_protocolo::Respuesta;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{
    App, AppContext, Context, Entity, KeyDownEvent, ScrollStrategy, Subscription, UniformListScrollHandle, Window, px,
    size,
};

use crate::busqueda::estado::{Busqueda, Resultado, ruta_de};
use crate::busqueda::resaltado;
use crate::busqueda::trabajador::Trabajador;
use crate::conexion::{self, Novedad};
use crate::lugar::Lugar;
use crate::senal::{Canal, Senal};
use crate::sistema::acciones;
use crate::sistema::iconos::{Clave, Iconos, Pixeles};
use crate::sistema::ventana::{Borde, Estiron, Nativa};
use crate::vista::medidas;
use crate::vista::tema::Tema;

pub struct Barra {
    pub(crate) entrada: Entity<InputState>,
    pub(crate) busqueda: Busqueda,
    pub(crate) palabras: Vec<String>,
    pub(crate) conexion: conexion::Estado,
    pub(crate) iconos: Iconos,
    pub(crate) tema: Tema,
    /// Por qué falló lo último que se intentó (abrir, carpeta…).
    pub(crate) problema: Option<String>,
    /// Hasta dónde se bajó en la lista de resultados.
    pub(crate) lista: UniformListScrollHandle,
    trabajador: Trabajador,
    canal: Canal,
    /// Dónde está y de qué tamaño la dejó el usuario.
    lugar: Lugar,
    /// El último lugar escrito en disco: solo se vuelve a guardar si cambió.
    guardado: Lugar,
    /// Mientras se arrastra un borde para cambiar el tamaño.
    estiron: Option<Estiron>,
    nativa: Option<Nativa>,
    _avisos: Vec<Subscription>,
}

impl Barra {
    pub fn nueva(
        trabajador: Trabajador,
        iconos: Iconos,
        canal: Canal,
        lugar: Lugar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entrada = cx.new(|cx| InputState::new(window, cx).placeholder("Buscar archivos y carpetas"));
        let avisos = vec![
            cx.subscribe_in(&entrada, window, |barra, _, evento: &InputEvent, window, cx| {
                if matches!(evento, InputEvent::Change) {
                    barra.al_escribir(window, cx);
                }
            }),
            cx.observe_window_activation(window, |barra, window, _| {
                if !window.is_window_active() {
                    barra.esconder(window);
                }
            }),
            cx.observe_window_appearance(window, |barra, window, cx| barra.seguir_tema(window, cx)),
        ];
        let mut busqueda = Busqueda::default();
        busqueda.cambiar_filas(lugar.filas());
        let mut barra = Self {
            entrada,
            busqueda,
            palabras: Vec::new(),
            conexion: conexion::Estado::SinServicio(String::new()),
            iconos,
            tema: Tema::de(window.appearance()),
            problema: None,
            lista: UniformListScrollHandle::new(),
            trabajador,
            canal,
            lugar,
            guardado: lugar,
            estiron: None,
            nativa: Nativa::de(window),
            _avisos: avisos,
        };
        barra.seguir_tema(window, cx);
        barra.reconectar_si_hace_falta();
        barra.escribir_para_probar(window, cx);
        barra
    }

    /// Solo en desarrollo: `FLASHFIND_PRUEBA_TEXTO` deja escrito ese texto al
    /// arrancar, para capturar la barra sin mandar teclas al escritorio.
    #[cfg(debug_assertions)]
    fn escribir_para_probar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(texto) = std::env::var("FLASHFIND_PRUEBA_TEXTO") else { return };
        self.entrada.update(cx, |entrada, cx| entrada.set_value(texto, window, cx));
        self.al_escribir(window, cx);
    }

    #[cfg(not(debug_assertions))]
    fn escribir_para_probar(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    pub fn atender(&mut self, senal: Senal, window: &mut Window, cx: &mut Context<Self>) {
        match senal {
            Senal::Alternar if self.nativa.is_some_and(Nativa::visible) => self.esconder(window),
            Senal::Alternar | Senal::Mostrar => self.mostrar(window, cx),
            Senal::Contestacion(numero, respuesta) => self.recibir(numero, respuesta, window),
            Senal::Conexion(novedad) => self.novedad(novedad),
            Senal::Icono(clave, pixeles) => self.icono_listo(clave, pixeles),
            Senal::Salir => {
                self.recordar_lugar(window);
                cx.quit();
            }
        }
        cx.notify();
    }

    pub(crate) fn tecla(&mut self, evento: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let golpe = &evento.keystroke;
        let pagina = self.busqueda.filas() as isize;
        match golpe.key.as_str() {
            "up" => self.busqueda.mover(-1),
            "down" => self.busqueda.mover(1),
            "pageup" => self.busqueda.mover(-pagina),
            "pagedown" => self.busqueda.mover(pagina),
            "enter" => self.abrir(golpe.modifiers.control, window),
            "escape" => self.esconder(window),
            _ => return,
        }
        cx.stop_propagation();
        let elegida = self.busqueda.seleccion();
        self.lista.scroll_to_item(elegida, ScrollStrategy::Nearest);
        self.mas_si_hace_falta(elegida);
        self.ajustar_alto(window);
        cx.notify();
    }

    /// La lista muestra hasta la fila `hasta`: si se acerca al final de lo
    /// cargado, se piden las siguientes.
    pub(crate) fn mas_si_hace_falta(&mut self, hasta: usize) {
        if let Some(pedido) = self.busqueda.mas_si_hace_falta(hasta) {
            self.trabajador.pedir(pedido);
        }
    }

    pub(crate) fn clic_en_fila(&mut self, indice: usize, clics: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.busqueda.elegir(indice);
        if clics >= 2 {
            self.abrir(false, window);
            self.ajustar_alto(window);
        }
        cx.notify();
    }

    /// Prende o apaga «Aa» (`mayusculas`) o «ab» (palabra completa) y repite la búsqueda.
    pub(crate) fn alternar(&mut self, mayusculas: bool, cx: &mut Context<Self>) {
        let pedido = if mayusculas { self.busqueda.alternar_mayusculas() } else { self.busqueda.alternar_palabra() };
        if let Some(pedido) = pedido {
            self.trabajador.pedir(pedido);
        }
        cx.notify();
    }

    /// Abre lo elegido (o su carpeta) y, si salió bien, se esconde.
    pub(crate) fn abrir(&mut self, ubicacion: bool, window: &Window) {
        let Some(fila) = self.busqueda.seleccionada() else { return };
        let ruta = ruta_de(fila);
        let hecho = if ubicacion { acciones::abrir_ubicacion(&ruta) } else { acciones::abrir(&ruta) };
        match hecho {
            Ok(()) => self.esconder(window),
            Err(motivo) => self.problema = Some(motivo),
        }
    }

    /// Se tomó un borde: desde aquí lo sigue al cursor hasta soltar el botón.
    pub(crate) fn empezar_a_estirar(&mut self, borde: Borde, window: &mut Window) {
        let minimo = (medidas::ANCHO_MINIMO, medidas::alto(0, false));
        self.estiron = self.nativa.and_then(|n| n.empezar_a_estirar(borde, minimo, window.scale_factor()));
    }

    pub(crate) fn estirando(&self) -> bool {
        self.estiron.is_some()
    }

    pub(crate) fn estirar(&self) {
        if let (Some(nativa), Some(estiron)) = (self.nativa, &self.estiron) {
            nativa.estirar(estiron);
        }
    }

    /// Se soltó el borde: queda el nuevo ancho (y el alto máximo, si fue un
    /// borde de abajo) y se piden las filas que ahora caben.
    pub(crate) fn terminar_de_estirar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(estiron) = self.estiron.take() else { return };
        let tamano = window.bounds().size;
        self.lugar.ancho = f32::from(tamano.width).max(medidas::ANCHO_MINIMO);
        if estiron.borde.cambia_alto() {
            self.lugar.alto_maximo = f32::from(tamano.height).max(medidas::alto_minimo());
        }
        self.recordar_lugar(window);
        self.busqueda.cambiar_filas(self.lugar.filas());
        self.ajustar_alto(window);
        cx.notify();
    }

    pub(crate) fn icono(&mut self, clave: Clave) -> Option<std::sync::Arc<gpui_kit::RenderImage>> {
        self.iconos.obtener(clave)
    }

    fn al_escribir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.problema = None;
        self.palabras = resaltado::palabras(&texto);
        if let Some(pedido) = self.busqueda.escribir(&texto) {
            self.trabajador.pedir(pedido);
            self.lista.scroll_to_item(0, ScrollStrategy::Top);
        }
        self.ajustar_alto(window);
        cx.notify();
    }

    fn recibir(&mut self, numero: u64, respuesta: Result<Respuesta, String>, window: &mut Window) {
        if self.busqueda.recibir(numero, respuesta) {
            self.ajustar_alto(window);
        }
    }

    fn novedad(&mut self, novedad: Novedad) {
        if self.conexion.aplicar(novedad, Local::now())
            && let Some(pedido) = self.busqueda.repetir()
        {
            self.trabajador.pedir(pedido);
        }
    }

    fn icono_listo(&mut self, clave: Clave, pixeles: Option<Pixeles>) {
        self.iconos.guardar(clave, pixeles);
    }

    fn mostrar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reconectar_si_hace_falta();
        if let Some(pedido) = self.busqueda.apagar_opciones() {
            self.trabajador.pedir(pedido);
        }
        self.ajustar_alto(window);
        if let Some(nativa) = self.nativa {
            let escala = window.scale_factor();
            nativa.colocar((self.lugar.x * escala).round() as i32, (self.lugar.y * escala).round() as i32);
            nativa.mostrar_al_frente();
        }
        self.entrada.update(cx, |entrada, cx| {
            entrada.select_all(window, cx);
            entrada.focus(window, cx);
        });
    }

    fn esconder(&mut self, window: &Window) {
        self.problema = None;
        self.recordar_lugar(window);
        if let Some(nativa) = self.nativa {
            nativa.esconder();
        }
    }

    /// Sin servicio se intenta de nuevo solo al abrir la barra: nunca cada tantos segundos.
    fn reconectar_si_hace_falta(&mut self) {
        if !self.conexion.hay_que_reconectar() {
            return;
        }
        self.conexion = conexion::Estado::Conectando;
        let canal = self.canal.clone();
        if let Err(e) = conexion::escuchar(move |n| canal.mandar(Senal::Conexion(n))) {
            self.conexion = conexion::Estado::SinServicio(format!("No se pudo escuchar al servicio: {e}"));
        }
    }

    /// Anota dónde quedó (se pudo arrastrar) y lo guarda solo si cambió.
    fn recordar_lugar(&mut self, window: &Window) {
        let origen = window.bounds().origin;
        self.lugar.x = f32::from(origen.x);
        self.lugar.y = f32::from(origen.y);
        if self.lugar != self.guardado {
            self.lugar.guardar();
            self.guardado = self.lugar;
        }
    }

    /// El alto sigue a lo que se muestra, hasta el alto máximo que eligió el
    /// usuario. Mientras estira un borde, manda él.
    fn ajustar_alto(&self, window: &mut Window) {
        if self.estiron.is_some() {
            return;
        }
        let (filas, mensaje) = match self.busqueda.resultado() {
            Resultado::Vacio => (0, false),
            Resultado::Filas { filas, .. } if !filas.is_empty() => {
                (filas.len().min(self.busqueda.filas() as usize), false)
            }
            _ => (0, true),
        };
        let alto = medidas::alto(filas, mensaje || self.problema.is_some()).min(self.lugar.alto_maximo);
        window.resize(size(px(self.lugar.ancho), px(alto)));
    }

    fn seguir_tema(&mut self, window: &mut Window, cx: &mut App) {
        self.tema = Tema::de(window.appearance());
        let modo = if self.tema.oscuro { ThemeMode::Dark } else { ThemeMode::Light };
        Theme::change(modo, Some(window), cx);
    }
}
