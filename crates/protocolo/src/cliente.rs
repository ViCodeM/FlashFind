//! El lado de quien busca (la CLI o la ventana): abrir la tubería del
//! servicio, saludar y luego preguntar o escuchar avisos. Solo se le cree a
//! una tubería que haya creado el sistema.

use std::fs::File;
use std::io;

use crate::{
    Aviso, Bienvenida, PedidoIndice, Pregunta, Respuesta, RespuestaIndice, TOPE_DEL_CLIENTE, TOPE_DEL_SERVICIO,
    TUBERIA, TipoConexion, enviar, recibir, saludar,
};

/// Una conexión para preguntar. Si falla, ya no sirve: se abre otra.
pub struct Consultas {
    conexion: File,
}

impl Consultas {
    /// `NotFound` si el servicio no está corriendo.
    pub fn conectar() -> io::Result<(Self, Bienvenida)> {
        let mut conexion = abrir()?;
        let bienvenida = saludar(&mut conexion, TipoConexion::Consultas)?;
        Ok((Self { conexion }, bienvenida))
    }

    pub fn preguntar(&mut self, pregunta: &Pregunta) -> io::Result<Respuesta> {
        enviar(&mut self.conexion, pregunta, TOPE_DEL_CLIENTE)?;
        recibir(&mut self.conexion, TOPE_DEL_SERVICIO)
    }
}

/// Una conexión por la que el servicio empuja cada cambio.
pub struct Avisos {
    conexion: File,
}

impl Avisos {
    /// `NotFound` si el servicio no está corriendo.
    pub fn conectar() -> io::Result<(Self, Bienvenida)> {
        let mut conexion = abrir()?;
        let bienvenida = saludar(&mut conexion, TipoConexion::Avisos)?;
        Ok((Self { conexion }, bienvenida))
    }

    /// Espera (sin gastar) hasta el siguiente aviso. `Err` si el servicio se fue.
    pub fn siguiente(&mut self) -> io::Result<Aviso> {
        recibir(&mut self.conexion, TOPE_DEL_SERVICIO)
    }
}

/// Una conexión para ver y cambiar qué se indexa.
pub struct Indice {
    conexion: File,
}

impl Indice {
    /// `NotFound` si el servicio no está corriendo.
    pub fn conectar() -> io::Result<Self> {
        let mut conexion = abrir()?;
        saludar(&mut conexion, TipoConexion::Indice)?;
        Ok(Self { conexion })
    }

    pub fn pedir(&mut self, pedido: &PedidoIndice) -> io::Result<RespuestaIndice> {
        enviar(&mut self.conexion, pedido, TOPE_DEL_CLIENTE)?;
        recibir(&mut self.conexion, TOPE_DEL_SERVICIO)
    }
}

fn abrir() -> io::Result<File> {
    #[cfg(windows)]
    return crate::tuberia::conectar(TUBERIA, true);
    #[cfg(not(windows))]
    Err(io::Error::new(io::ErrorKind::NotFound, format!("{TUBERIA}: el servicio de Linux llega en la Fase 4")))
}
