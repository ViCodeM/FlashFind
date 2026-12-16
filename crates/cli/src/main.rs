//! `flashfind`: busca desde la terminal. Si el servicio de FlashFind está
//! corriendo le pregunta a él (sin administrador y sin leer el disco); si
//! no, indexa por su cuenta. Sirve también para medir el motor.

mod abrir;
mod argumentos;
mod consola;
mod estilo;
mod formato;
mod local;
mod remoto;
mod tabla;

use std::io;
use std::process::ExitCode;

use clap::Parser;

use argumentos::Argumentos;

fn main() -> ExitCode {
    let argumentos = Argumentos::parse();
    argumentos.aplicar_colores();
    if argumentos.quiere_local() {
        return local::correr(&argumentos);
    }
    match remoto::conectar() {
        Ok((mut remoto, bienvenida)) => {
            if argumentos.buscar.is_none() {
                estilo::info(format!("Conectado al servicio: {} entradas.", formato::miles(bienvenida.entradas)));
            }
            con_servicio(&mut remoto, &argumentos, bienvenida.entradas)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            estilo::aviso(
                "El servicio de FlashFind no está corriendo: indexo aquí (flashfind-servicio instalar lo deja fijo).",
            );
            local::correr(&argumentos)
        }
        Err(e) => {
            estilo::error(format!("No se pudo usar el servicio: {e}. Con --local se indexa aquí."));
            ExitCode::FAILURE
        }
    }
}

fn con_servicio(remoto: &mut remoto::Remoto, argumentos: &Argumentos, entradas: u64) -> ExitCode {
    match &argumentos.buscar {
        Some(texto) => consola::buscar_una_vez(remoto, texto, argumentos.sesion()),
        None => {
            remoto::avisar_en_segundo_plano();
            consola::modo_interactivo(remoto, argumentos.sesion(), entradas)
        }
    }
}
