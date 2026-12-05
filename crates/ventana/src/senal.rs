//! Lo que llega de los otros hilos (atajo, bandeja, servicio, iconos) a la
//! barra. Todo pasa por un solo canal que la barra atiende en su hilo: nada
//! se consulta cada tantos segundos, cada cosa avisa cuando ocurre.

use flashfind_protocolo::Respuesta;
use futures::channel::mpsc::UnboundedSender;

use crate::conexion::Novedad;
use crate::sistema::iconos::{Clave, Pixeles};

pub enum Senal {
    /// El atajo: si está escondida se muestra, si se ve se esconde.
    Alternar,
    /// Desde la bandeja: mostrarla siempre.
    Mostrar,
    Salir,
    Contestacion(u64, Result<Respuesta, String>),
    Conexion(Novedad),
    Icono(Clave, Option<Pixeles>),
}

#[derive(Clone)]
pub struct Canal(UnboundedSender<Senal>);

impl Canal {
    pub fn nuevo(enviar: UnboundedSender<Senal>) -> Self {
        Self(enviar)
    }

    pub fn mandar(&self, senal: Senal) {
        // Si nadie escucha, el programa se está cerrando.
        let _ = self.0.unbounded_send(senal);
    }
}
