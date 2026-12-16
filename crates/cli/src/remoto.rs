//! Buscar a través del servicio: la CLI no necesita administrador ni lee
//! el disco; pregunta por la tubería y recibe los cambios al momento.

use std::io;

use flashfind_protocolo::cliente::{Avisos, Consultas};
use flashfind_protocolo::{Aviso, Bienvenida, Pregunta, Respuesta};

use crate::consola::Buscador;
use crate::{estilo, formato};

pub struct Remoto {
    consultas: Consultas,
}

impl Buscador for Remoto {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String> {
        self.consultas.preguntar(pregunta).map_err(|e| format!("Se perdió la conexión con el servicio: {e}"))
    }
}

/// Conecta con el servicio. `NotFound` si no está corriendo.
pub fn conectar() -> io::Result<(Remoto, Bienvenida)> {
    let (consultas, bienvenida) = Consultas::conectar()?;
    Ok((Remoto { consultas }, bienvenida))
}

/// Muestra cada cambio en cuanto el servicio lo empuja.
pub fn avisar_en_segundo_plano() {
    let hilo = std::thread::Builder::new().name("avisos".into());
    let lanzado = hilo.spawn(|| {
        if let Err(e) = escuchar_avisos() {
            estilo::aviso(format!("Ya no llegan avisos del servicio: {e}"));
        }
    });
    if let Err(e) = lanzado {
        estilo::aviso(format!("Los avisos de cambios no se mostrarán: {e}"));
    }
}

fn escuchar_avisos() -> io::Result<()> {
    let (mut avisos, _) = Avisos::conectar()?;
    loop {
        mostrar_aviso(&avisos.siguiente()?);
    }
}

fn mostrar_aviso(aviso: &Aviso) {
    match aviso {
        Aviso::IndiceAlDia { entradas } => {
            estilo::info(format!("Índice al día: {} entradas", formato::miles(*entradas)))
        }
        Aviso::Problema(texto) => estilo::aviso(texto),
    }
}
