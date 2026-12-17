//! Lo que la barra y la ventana completa hacen igual al buscar: escribir,
//! prender opciones, ordenar, bajar por la lista pidiendo más y recibir.
//! Cada ventana tiene el suyo, con su propio hilo de consultas.

use flashfind_protocolo::Orden;
use gpui_kit::{ScrollStrategy, UniformListScrollHandle};

use super::estado::{Busqueda, Pedido};
use super::filtros::Filtros;
use super::resaltado;
use super::trabajador::{Contestacion, Trabajador};

pub struct Buscador {
    pub busqueda: Busqueda,
    /// Las palabras que se marcan en cada nombre.
    pub palabras: Vec<String>,
    /// Hasta dónde se bajó en la lista.
    pub lista: UniformListScrollHandle,
    trabajador: Trabajador,
}

impl Buscador {
    pub fn nuevo(trabajador: Trabajador) -> Self {
        Self { busqueda: Busqueda::default(), palabras: Vec::new(), lista: UniformListScrollHandle::new(), trabajador }
    }

    /// El texto cambió: se pregunta de nuevo y la lista vuelve arriba.
    pub fn escribir(&mut self, texto: &str) {
        self.palabras = resaltado::palabras(texto);
        if self.pedir(|b| b.escribir(texto)) {
            self.lista.scroll_to_item(0, ScrollStrategy::Top);
        }
    }

    /// Prende o apaga «Aa» (`mayusculas`) o «ab» (palabra completa).
    pub fn alternar(&mut self, mayusculas: bool) {
        self.pedir(|b| if mayusculas { b.alternar_mayusculas() } else { b.alternar_palabra() });
    }

    pub fn apagar_opciones(&mut self) {
        self.pedir(Busqueda::apagar_opciones);
    }

    pub fn ordenar(&mut self, orden: Orden) {
        if self.pedir(|b| b.ordenar(orden)) {
            self.lista.scroll_to_item(0, ScrollStrategy::Top);
        }
    }

    /// Cambia los filtros a partir de los actuales.
    pub fn filtrar(&mut self, cambio: impl FnOnce(&mut Filtros)) {
        let mut filtros = self.busqueda.filtros.clone();
        cambio(&mut filtros);
        if self.pedir(|b| b.cambiar_filtros(filtros)) {
            self.lista.scroll_to_item(0, ScrollStrategy::Top);
        }
    }

    /// Sin nada escrito: todos los archivos o las recientes.
    pub fn mostrar_todo(&mut self, todo: bool) {
        self.pedir(|b| b.mostrar_todo(todo));
    }

    /// El índice cambió: la misma búsqueda, al día.
    pub fn repetir(&mut self) {
        self.pedir(Busqueda::repetir);
    }

    /// Se ve hasta la fila `hasta`: si se acerca al final de lo cargado, se piden las siguientes.
    pub fn mas_si_hace_falta(&mut self, hasta: usize) {
        self.pedir(|b| b.mas_si_hace_falta(hasta));
    }

    /// `false` si era de un pedido viejo y se descartó.
    pub fn recibir(&mut self, numero: u64, c: Contestacion) -> bool {
        self.busqueda.recibir_con_avance(numero, c.respuesta, c.avance)
    }

    /// Mueve la selección `pasos` filas y deja la elegida a la vista.
    pub fn mover(&mut self, pasos: isize) {
        self.busqueda.mover(pasos);
        self.mostrar_elegida();
    }

    /// Lleva la selección a esa fila (Inicio y Fin) y la deja a la vista.
    pub fn ir_a(&mut self, indice: usize) {
        self.busqueda.ir_a(indice);
        self.mostrar_elegida();
    }

    fn mostrar_elegida(&mut self) {
        let elegida = self.busqueda.seleccion();
        self.lista.scroll_to_item(elegida, ScrollStrategy::Nearest);
        self.mas_si_hace_falta(elegida);
    }

    /// Hace el cambio y, si hay que preguntar, le pasa el pedido al hilo de consultas.
    fn pedir(&mut self, cambio: impl FnOnce(&mut Busqueda) -> Option<Pedido>) -> bool {
        let Some(pedido) = cambio(&mut self.busqueda) else { return false };
        self.trabajador.pedir(pedido);
        true
    }
}
