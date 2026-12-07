//! La barra flotante: busca mientras se escribe, atiende el teclado y se
//! esconde sola. Cómo se dibuja está en `vista::dibujo`.

use flashfind_protocolo::Respuesta;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, KeyDownEvent, Pixels, Point, Subscription, Window, point, px, size};

use crate::busqueda::buscador::Buscador;
use crate::busqueda::estado::{Resultado, ruta_de};
use crate::busqueda::trabajador::Trabajador;
use crate::compartido::{AjustesCambiados, Compartido, IndiceAlDia};
use crate::filtrado::{ConFiltros, PanelDeFiltros};
use crate::lugar::Lugar;
use crate::operaciones::{Accion, ConOperaciones, Operaciones};
use crate::senal::{Canal, Senal};
use crate::sistema::iconos::Clave;
use crate::sistema::ventana::{Borde, Estiron, Nativa};
use crate::vista::medidas;
use crate::vista::tema::{self, Tema};
use crate::vista::{dialogo, filtros, menu, recientes};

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
                if matches!(evento, InputEvent::Change) {
                    barra.al_escribir(window, cx);
                }
            }),
            cx.observe_window_activation(window, |barra, window, _| {
                if !window.is_window_active() {
                    barra.esconder(window);
                }
            }),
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

    /// Se tomó un borde: desde aquí lo sigue al cursor hasta soltar el botón.
    pub(crate) fn empezar_a_estirar(&mut self, borde: Borde, window: &mut Window) {
        let minimo = (medidas::ANCHO_MINIMO, medidas::alto(0, false));
        self.estiron = self.nativa.and_then(|n| n.empezar_a_estirar(borde, minimo, window.scale_factor()));
    }

    pub(crate) fn estirando(&self) -> bool {
        self.estiron.is_some()
    }

    /// El tamaño nuevo se le pide a GPUI, que acomoda todo al momento.
    pub(crate) fn estirar(&self, window: &mut Window) {
        let (Some(nativa), Some(estiron)) = (self.nativa, &self.estiron) else { return };
        let Some(r) = nativa.estirar(estiron) else { return };
        let escala = window.scale_factor();
        window.resize(size(px((r.der - r.izq) as f32 / escala), px((r.abajo - r.arriba) as f32 / escala)));
    }

    /// Se soltó el borde: queda el nuevo ancho (y el alto máximo, si fue un
    /// borde de abajo) y cuántas filas caben.
    pub(crate) fn terminar_de_estirar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(estiron) = self.estiron.take() else { return };
        let tamano = window.bounds().size;
        self.lugar.ancho = f32::from(tamano.width).max(medidas::ANCHO_MINIMO);
        if estiron.borde.cambia_alto() {
            self.lugar.alto_maximo = f32::from(tamano.height).max(medidas::alto_minimo());
        }
        self.recordar_lugar(window);
        self.buscador.busqueda.cambiar_filas(self.lugar.filas());
        self.ajustar_alto(window);
        cx.notify();
    }

    /// Sin nada escrito ni filtros, en lugar de resultados se ven las
    /// búsquedas recientes.
    pub(crate) fn mostrar_recientes(&self) -> bool {
        !self.recientes.is_empty()
            && self.buscador.busqueda.filtros.cuantos() == 0
            && self.buscador.busqueda.texto().trim().is_empty()
    }

    /// Clic (o Enter) en una reciente: se vuelve a escribir y se busca.
    pub(crate) fn buscar_reciente(&mut self, indice: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(texto) = self.recientes.get(indice).cloned() else { return };
        self.entrada.update(cx, |entrada, cx| {
            entrada.set_value(texto, window, cx);
            entrada.focus(window, cx);
        });
        self.al_escribir(window, cx);
    }

    pub(crate) fn olvidar(&mut self, indice: usize, _: &mut Window, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.olvidar(indice, cx));
    }

    pub(crate) fn olvidar_todo(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.reciente = None;
        self.compartido.update(cx, |c, cx| c.olvidar_todo(cx));
    }

    /// Flechas y Enter sobre las recientes. `false`: la tecla no era para ellas.
    fn tecla_de_recientes(&mut self, tecla: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.mostrar_recientes() {
            return false;
        }
        let ultima = self.recientes.len() - 1;
        self.reciente = match (tecla, self.reciente) {
            ("down", None) => Some(0),
            ("down", Some(i)) => Some((i + 1).min(ultima)),
            ("up", Some(0)) => None,
            ("up", Some(i)) => Some(i - 1),
            ("enter", Some(i)) => {
                self.buscar_reciente(i, window, cx);
                return true;
            }
            ("up", None) => None,
            _ => return false,
        };
        if let Some(i) = self.reciente {
            self.lista_recientes.scroll_to_item(i);
        }
        cx.notify();
        true
    }

    /// Anota en el historial lo que llevó a algo (abrir o «Ver todos»).
    fn anotar(&self, texto: &str, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.recordar(texto, cx));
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

    /// Anota dónde quedó (se pudo arrastrar) y lo guarda solo si cambió. En
    /// prueba no se guarda: el lugar es el del usuario, no el de la prueba.
    fn recordar_lugar(&mut self, window: &Window) {
        let origen = window.bounds().origin;
        self.lugar.x = f32::from(origen.x);
        self.lugar.y = f32::from(origen.y);
        if self.lugar != self.guardado && !crate::prueba::sin_foco() {
            self.lugar.guardar();
            self.guardado = self.lugar;
        }
    }

    /// El alto sigue a lo que se muestra, hasta el alto máximo que eligió el
    /// usuario. Mientras estira un borde, manda él.
    ///
    /// Escondida no se toca: cambiar el tamaño de una ventana en Windows la
    /// activa (GPUI no pasa `SWP_NOACTIVATE`) y le quitaría el teclado a lo
    /// que el usuario tenga delante (#132).
    fn ajustar_alto(&self, window: &mut Window) {
        if self.se_ve() {
            self.poner_alto(window);
        }
    }

    /// Calcula el alto y, solo si cambió, se lo pide a la ventana.
    fn poner_alto(&self, window: &mut Window) {
        if self.estiron.is_some() {
            return;
        }
        let busqueda = &self.buscador.busqueda;
        let (filas, mensaje) = match busqueda.resultado() {
            Resultado::Vacio => (0, false),
            Resultado::Filas { filas, .. } if !filas.is_empty() => (filas.len().min(busqueda.filas() as usize), false),
            _ => (0, true),
        };
        let etiquetas = self.alto_de_etiquetas();
        let cuerpo = if self.mostrar_recientes() && self.problema.is_none() {
            medidas::alto(0, false) + recientes::alto(self.recientes.len())
        } else {
            medidas::alto(filas, mensaje || self.problema.is_some())
        };
        let mut alto = (cuerpo + etiquetas).min(self.lugar.alto_maximo);
        // El menú, los diálogos y el panel de filtros se dibujan dentro de la
        // barra: mientras estén abiertos, crece lo que haga falta para que se
        // vean enteros.
        if self.filtros.abierto {
            alto = alto.max(self.arriba_del_panel() + filtros::ALTO_PANEL + 8.);
        } else if self.operaciones.dialogo.is_some() {
            alto = alto.max(medidas::ALTO_CABEZA + dialogo::ALTO_DIALOGO);
        } else if let Some(abierto) = &self.operaciones.menu {
            alto = alto.max(f32::from(abierto.donde.y) + menu::ALTO_MENU + 12.);
        }
        let ahora = window.bounds().size;
        let igual =
            (f32::from(ahora.width) - self.lugar.ancho).abs() < 0.5 && (f32::from(ahora.height) - alto).abs() < 0.5;
        if !igual {
            window.resize(size(px(self.lugar.ancho), px(alto)));
        }
    }

    fn alto_de_etiquetas(&self) -> f32 {
        if self.buscador.busqueda.filtros.cuantos() > 0 { filtros::ALTO_ETIQUETAS } else { 0. }
    }

    /// El panel de filtros se abre justo debajo del buscador y las etiquetas.
    fn arriba_del_panel(&self) -> f32 {
        medidas::ALTO_CABEZA + self.alto_de_etiquetas() + 4.
    }
}

impl ConFiltros for Barra {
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

    fn donde_panel(&self, window: &Window) -> Point<Pixels> {
        let ancho = f32::from(window.viewport_size().width);
        point(px((ancho - filtros::ANCHO_PANEL - 8.).max(8.)), px(self.arriba_del_panel()))
    }

    fn tras_filtros(&mut self, window: &mut Window, _: &mut Context<Self>) {
        self.problema = None;
        self.ajustar_alto(window);
    }
}

impl ConOperaciones for Barra {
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

    fn al_abrir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let texto = self.entrada.read(cx).value().to_string();
        self.anotar(&texto, cx);
        self.esconder(window);
    }

    fn al_cambiar(&mut self, window: &mut Window, _: &mut Context<Self>) {
        self.ajustar_alto(window);
    }

    fn donde_menu_de_teclado(&self, window: &Window) -> Point<Pixels> {
        let ancho = f32::from(window.bounds().size.width);
        point(px(ancho - menu::ANCHO_MENU - 12.), px(medidas::ALTO_CABEZA + 8.))
    }
}
