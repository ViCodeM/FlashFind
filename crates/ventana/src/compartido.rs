//! Lo que la barra y la ventana completa comparten: el estado de la conexión
//! con el servicio y los iconos de Windows ya pedidos. Cuando algo cambia
//! avisa a las dos (nada se consulta cada tantos segundos).

use std::sync::Arc;

use chrono::Local;
use gpui_kit::{Context, EventEmitter, RenderImage};

use crate::conexion::{self, Novedad};
use crate::senal::{Canal, Senal};
use crate::sistema::iconos::{Clave, Iconos, Pixeles};

pub struct Compartido {
    pub conexion: conexion::Estado,
    iconos: Iconos,
    canal: Canal,
}

/// El índice del servicio cambió: cada ventana repite su búsqueda.
pub struct IndiceAlDia;

impl EventEmitter<IndiceAlDia> for Compartido {}

impl Compartido {
    pub fn nuevo(iconos: Iconos, canal: Canal) -> Self {
        let mut compartido = Self { conexion: conexion::Estado::SinServicio(String::new()), iconos, canal };
        compartido.reconectar_si_hace_falta();
        compartido
    }

    pub fn novedad(&mut self, novedad: Novedad, cx: &mut Context<Self>) {
        if self.conexion.aplicar(novedad, Local::now()) {
            cx.emit(IndiceAlDia);
        }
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
