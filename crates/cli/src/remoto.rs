//! Buscar a través del servicio: la CLI no necesita administrador ni lee
//! el disco; pregunta por la tubería y recibe los cambios al momento.

use std::fs::File;
use std::io;

use flashfind_protocolo::{
    Aviso, Bienvenida, Pregunta, Respuesta, TOPE_DEL_CLIENTE, TOPE_DEL_SERVICIO, TUBERIA, TipoConexion, enviar,
    recibir, saludar,
};

use crate::consola::Buscador;
use crate::formato;

pub struct Remoto {
    conexion: File,
}

impl Buscador for Remoto {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String> {
        enviar(&mut self.conexion, pregunta, TOPE_DEL_CLIENTE).map_err(perdido)?;
        recibir(&mut self.conexion, TOPE_DEL_SERVICIO).map_err(perdido)
    }
}

fn perdido(error: io::Error) -> String {
    format!("Se perdió la conexión con el servicio: {error}")
}

/// Conecta con el servicio. `NotFound` si no está corriendo.
pub fn conectar() -> io::Result<(Remoto, Bienvenida)> {
    let mut conexion = abrir()?;
    let bienvenida = saludar(&mut conexion, TipoConexion::Consultas)?;
    Ok((Remoto { conexion }, bienvenida))
}

/// Solo se le cree a una tubería que haya creado el sistema.
fn abrir() -> io::Result<File> {
    #[cfg(windows)]
    return flashfind_protocolo::tuberia::conectar(TUBERIA, true);
    #[cfg(not(windows))]
    Err(io::Error::new(io::ErrorKind::NotFound, format!("{TUBERIA}: el servicio de Linux llega en la Fase 4")))
}

/// Muestra cada cambio en cuanto el servicio lo empuja.
pub fn avisar_en_segundo_plano() {
    let hilo = std::thread::Builder::new().name("avisos".into());
    let lanzado = hilo.spawn(|| {
        if let Err(e) = escuchar_avisos() {
            eprintln!("\n· Ya no llegan avisos del servicio: {e}");
        }
    });
    if let Err(e) = lanzado {
        eprintln!("Los avisos de cambios no se mostrarán: {e}");
    }
}

fn escuchar_avisos() -> io::Result<()> {
    let mut conexion = abrir()?;
    saludar(&mut conexion, TipoConexion::Avisos)?;
    loop {
        mostrar_aviso(&recibir(&mut conexion, TOPE_DEL_SERVICIO)?);
    }
}

fn mostrar_aviso(aviso: &Aviso) {
    match aviso {
        Aviso::IndiceAlDia { entradas } => eprintln!("\n· índice al día: {} entradas", formato::miles(*entradas)),
        Aviso::Problema(texto) => eprintln!("\n· {texto}"),
    }
}
