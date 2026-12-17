//! Lo que la barra y la ventana completa comparten: el estado de la conexión
//! con el servicio, los iconos de Windows ya pedidos, las búsquedas recientes
//! y la configuración. Cuando algo cambia avisa a todas (nada se consulta
//! cada tantos segundos).

pub mod actualizar;

use std::sync::Arc;

use chrono::Local;
use gpui_kit::{Context, EventEmitter, RenderImage};

use crate::ajustes::{Ajustes, Elegido};
use crate::combinacion::Combinacion;
use crate::conexion::{self, Novedad};
use crate::historial::Historial;
use crate::senal::{Canal, Senal};
use crate::sistema::iconos::{Clave, Iconos, Pixeles};

/// El de la barra y el de la ventana completa.
pub type Atajos = (Option<Combinacion>, Option<Combinacion>);

pub struct Compartido {
    pub conexion: conexion::Estado,
    pub historial: Historial,
    pub ajustes: Ajustes,
    /// Lo que vive en el escritorio (lo lleva `Escritorio`), para mostrarlo
    /// en «Configuración».
    pub atajo: Option<Combinacion>,
    pub atajo_completa: Option<Combinacion>,
    pub inicio: bool,
    /// Cómo va la versión nueva.
    pub actualizacion: actualizar::Estado,
    buscador: Option<actualizar::Buscador>,
    iconos: Iconos,
    canal: Canal,
}

/// El índice del servicio cambió: cada ventana repite su búsqueda.
pub struct IndiceAlDia;

impl EventEmitter<IndiceAlDia> for Compartido {}

/// Se cambió algo en «Configuración» (el tema, por ejemplo).
pub struct AjustesCambiados;

impl EventEmitter<AjustesCambiados> for Compartido {}

impl Compartido {
    pub fn nuevo(iconos: Iconos, canal: Canal) -> Self {
        // En prueba no se tocan el historial ni los ajustes del usuario.
        let (historial, ajustes) = match crate::prueba::historial() {
            Some(busquedas) => (Historial::en_memoria(busquedas), Ajustes::en_memoria()),
            None => {
                let ajustes = Ajustes::del_usuario();
                (Historial::del_usuario(ajustes.elegido().cuantas_recientes), ajustes)
            }
        };
        let mut compartido = Self {
            conexion: conexion::Estado::SinServicio(String::new()),
            historial,
            ajustes,
            atajo: None,
            atajo_completa: None,
            inicio: false,
            actualizacion: actualizar::Estado::default(),
            // En prueba no se pregunta a GitHub.
            buscador: if crate::prueba::sin_foco() { None } else { actualizar::Buscador::lanzar(canal.clone()) },
            iconos,
            canal,
        };
        compartido.reconectar_si_hace_falta();
        compartido
    }

    pub fn novedad(&mut self, novedad: Novedad, cx: &mut Context<Self>) {
        if self.conexion.aplicar(novedad, Local::now()) {
            cx.emit(IndiceAlDia);
        }
        cx.notify();
    }

    /// Se abrió algo con esta búsqueda: queda arriba en las recientes.
    pub fn recordar(&mut self, texto: &str, cx: &mut Context<Self>) {
        if self.ajustes.elegido().guardar_historial && self.historial.agregar(texto) {
            cx.notify();
        }
    }

    pub fn olvidar(&mut self, indice: usize, cx: &mut Context<Self>) {
        if self.historial.quitar(indice) {
            cx.notify();
        }
    }

    pub fn olvidar_todo(&mut self, cx: &mut Context<Self>) {
        self.historial.borrar_todo();
        cx.notify();
    }

    /// Desde «Configuración»: se guarda y se aplica al momento.
    pub fn ajustar(&mut self, cambio: impl FnOnce(&mut Elegido), cx: &mut Context<Self>) {
        if !self.ajustes.cambiar(cambio) {
            return;
        }
        let elegido = self.ajustes.elegido().clone();
        self.historial.poner_limite(elegido.cuantas_recientes);
        // Apagado: lo guardado también se borra (no se queda nada atrás).
        if !elegido.guardar_historial {
            self.historial.borrar_todo();
        }
        cx.set_global(elegido.apariencia);
        cx.emit(AjustesCambiados);
        cx.notify();
    }

    /// Los atajos tomados (barra y ventana completa) y si arranca con
    /// Windows, como quedaron de verdad.
    pub fn escritorio_al_dia(&mut self, atajos: Atajos, inicio: bool, cx: &mut Context<Self>) {
        ((self.atajo, self.atajo_completa), self.inicio) = (atajos, inicio);
        cx.notify();
    }

    /// El icono, si ya está; si no, se pide a Windows y avisa cuando llegue.
    pub fn icono(&mut self, clave: Clave) -> Option<Arc<RenderImage>> {
        self.iconos.obtener(clave)
    }

    pub fn icono_listo(&mut self, clave: Clave, pixeles: Option<Pixeles>, cx: &mut Context<Self>) {
        self.iconos.guardar(clave, pixeles);
        cx.notify();
    }

    /// Sin servicio se intenta de nuevo solo al abrir una ventana: nunca cada tantos segundos.
    pub fn reconectar_si_hace_falta(&mut self) {
        if !self.conexion.hay_que_reconectar() {
            return;
        }
        self.conexion = conexion::Estado::Conectando;
        let canal = self.canal.clone();
        if let Err(e) = conexion::escuchar(move |n| canal.mandar(Senal::Conexion(n))) {
            self.conexion = conexion::Estado::SinServicio(format!("No se pudo escuchar al servicio: {e}"));
        }
    }
}
