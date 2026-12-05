//! `flashfind`: indexa unidades o carpetas, las mantiene al día y busca
//! desde la terminal. Sirve para medir el motor mientras se arma la ventana.

mod argumentos;
mod consola;
mod formato;
mod fuentes;
mod unidades;

use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use clap::Parser;
use flashfind_indexador::{Arranque, Carga, Evento, Indexador};

use argumentos::Argumentos;

fn main() -> ExitCode {
    let argumentos = Argumentos::parse();
    let Some((indexador, eventos)) = indexar(&argumentos) else {
        eprintln!("No se pudo leer ningún destino.");
        return ExitCode::FAILURE;
    };
    let opciones = argumentos.opciones();
    match &argumentos.buscar {
        Some(texto) => consola::buscar_una_vez(&indexador.indice(), texto, opciones),
        None => {
            avisar_en_segundo_plano(eventos);
            consola::modo_interactivo(&indexador, opciones)
        }
    }
}

fn indexar(argumentos: &Argumentos) -> Option<(Indexador, Receiver<Evento>)> {
    let inicio = Instant::now();
    let pedidos =
        if argumentos.destinos.is_empty() { fuentes::todas_las_unidades() } else { argumentos.destinos.clone() };
    let destinos = pedidos.iter().map(|d| fuentes::destino(d, argumentos.fuente)).collect();
    let Arranque { indexador, eventos, cargas } = Indexador::iniciar(destinos, std::path::MAIN_SEPARATOR);
    cargas.iter().for_each(mostrar_carga);
    if cargas.iter().all(|c| c.fuente.is_none()) {
        return None;
    }
    let indice = indexador.indice();
    eprintln!(
        "Índice listo: {} entradas en {}, memoria {}. Se actualiza solo.",
        formato::miles(indice.len() as u64),
        formato::duracion(inicio.elapsed()),
        formato::tamano(indice.bytes_en_memoria() as u64),
    );
    Some((indexador, eventos))
}

fn mostrar_carga(carga: &Carga) {
    let avisos = carga.avisos.iter().map(|a| format!(" ({a})")).collect::<String>();
    match carga.fuente {
        Some(fuente) => eprintln!(
            "{}: {} entradas por {fuente} en {}{avisos}",
            carga.destino,
            formato::miles(carga.entradas as u64),
            formato::duracion(carga.duracion),
        ),
        None => eprintln!("{}: no se pudo leer{avisos}", carga.destino),
    }
}

/// Los cambios se anuncian al momento, sin esperar a la siguiente búsqueda.
fn avisar_en_segundo_plano(eventos: Receiver<Evento>) {
    let hilo = std::thread::Builder::new().name("avisos".into());
    let lanzado = hilo.spawn(move || eventos.iter().for_each(|evento| eprintln!("\n· {}", describir(&evento))));
    if let Err(e) = lanzado {
        eprintln!("Los avisos de cambios no se mostrarán: {e}");
    }
}

fn describir(evento: &Evento) -> String {
    match evento {
        Evento::Actualizado { entradas, cambios, duracion } => format!(
            "{} cambios aplicados; {} entradas (rearmado en {})",
            formato::miles(*cambios as u64),
            formato::miles(*entradas as u64),
            formato::duracion(*duracion)
        ),
        Evento::VigilanciaCaida { volumen, motivo } => {
            format!("{volumen}: se perdió la vigilancia ({motivo}); releyendo")
        }
        Evento::Recargado { volumen, entradas } => {
            format!("{volumen}: releído, {} entradas", formato::miles(*entradas as u64))
        }
        Evento::SinVigilancia { volumen, motivo } => {
            format!("{volumen}: ya no se actualiza solo ({motivo})")
        }
    }
}
