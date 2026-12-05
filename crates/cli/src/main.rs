//! `flashfind`: indexa unidades o carpetas y busca desde la terminal.
//! Sirve para medir el motor mientras se arma la ventana.

mod argumentos;
mod consola;
mod formato;
mod fuentes;

use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use flashfind_motor::{ConstructorIndice, Indice};

use argumentos::Argumentos;

fn main() -> ExitCode {
    let argumentos = Argumentos::parse();
    let indice = match indexar(&argumentos) {
        Ok(indice) => indice,
        Err(mensaje) => {
            eprintln!("{mensaje}");
            return ExitCode::FAILURE;
        }
    };
    let opciones = argumentos.opciones();
    match &argumentos.buscar {
        Some(texto) => consola::buscar_una_vez(&indice, texto, opciones),
        None => consola::modo_interactivo(&indice, opciones),
    }
}

fn indexar(argumentos: &Argumentos) -> Result<Indice, String> {
    let inicio = Instant::now();
    let mut constructor = ConstructorIndice::nuevo(std::path::MAIN_SEPARATOR);
    for destino in argumentos.destinos() {
        let carga = fuentes::cargar(&mut constructor, &destino, argumentos.fuente).map_err(|e| format!("{destino}: {e}"))?;
        eprintln!("{destino}: {}", carga);
    }
    let lectura = inicio.elapsed();
    let indice = constructor.finalizar();
    eprintln!(
        "Índice listo: {} entradas, lectura {}, armado {}, memoria {}",
        formato::miles(indice.len() as u64),
        formato::duracion(lectura),
        formato::duracion(inicio.elapsed() - lectura),
        formato::tamano(indice.bytes_en_memoria() as u64),
    );
    Ok(indice)
}
