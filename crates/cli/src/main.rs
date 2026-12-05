//! `flashfind`: busca desde la terminal. Si el servicio de FlashFind está
//! corriendo le pregunta a él (sin administrador y sin leer el disco); si
//! no, indexa por su cuenta. Sirve también para medir el motor.

mod argumentos;
mod consola;
mod formato;
mod local;
mod remoto;

use std::io;
use std::process::ExitCode;

use clap::Parser;

use argumentos::Argumentos;

fn main() -> ExitCode {
    let argumentos = Argumentos::parse();
    if argumentos.quiere_local() {
        return local::correr(&argumentos);
    }
    match remoto::conectar() {
        Ok((mut remoto, bienvenida)) => {
            eprintln!("Conectado al servicio: {} entradas.", formato::miles(bienvenida.entradas));
            con_servicio(&mut remoto, &argumentos)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            eprintln!(
                "El servicio de FlashFind no está corriendo: indexo aquí (flashfind-servicio instalar lo deja fijo)."
            );
            local::correr(&argumentos)
        }
        Err(e) => {
            eprintln!("No se pudo usar el servicio: {e}. Con --local se indexa aquí.");
            ExitCode::FAILURE
        }
    }
}

fn con_servicio(remoto: &mut remoto::Remoto, argumentos: &Argumentos) -> ExitCode {
    let opciones = argumentos.opciones();
    match &argumentos.buscar {
        Some(texto) => consola::buscar_una_vez(remoto, texto, opciones),
        None => {
            remoto::avisar_en_segundo_plano();
            consola::modo_interactivo(remoto, opciones)
        }
    }
}
