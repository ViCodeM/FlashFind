//! Buscar desde la terminal: una vez o en un bucle que lee consultas.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::time::Instant;

use chrono::Local;
use flashfind_dominio::{ContextoTiempo, OpcionesBusqueda, leer_consulta};
use flashfind_indexador::Indexador;
use flashfind_motor::{Direccion, Indice, Orden, Peticion, buscar};

use crate::formato;

const FILAS: usize = 20;
const AYUDA: &str = "Escribe y pulsa Enter para buscar. Comandos: :orden relevancia|nombre|ruta|tamano|fecha, \
:asc, :desc, :mayus, :palabra, :salir";

struct Sesion {
    opciones: OpcionesBusqueda,
    orden: Orden,
    direccion: Direccion,
}

pub fn buscar_una_vez(indice: &Indice, texto: &str, opciones: OpcionesBusqueda) -> ExitCode {
    let sesion = Sesion { opciones, orden: Orden::Relevancia, direccion: Direccion::Ascendente };
    if mostrar(indice, texto, &sesion) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Cada búsqueda usa el índice vigente: lo creado o borrado ya aparece.
pub fn modo_interactivo(indexador: &Indexador, opciones: OpcionesBusqueda) -> ExitCode {
    let mut sesion = Sesion { opciones, orden: Orden::Relevancia, direccion: Direccion::Ascendente };
    println!("{AYUDA}");
    let entrada = io::stdin();
    loop {
        print!("> ");
        // Si la terminal no acepta el vaciado, el aviso sale con la siguiente línea.
        let _ = io::stdout().flush();
        let mut linea = String::new();
        match entrada.lock().read_line(&mut linea) {
            Ok(0) => return ExitCode::SUCCESS,
            Ok(_) => {}
            Err(e) => {
                eprintln!("No se pudo leer la entrada: {e}");
                return ExitCode::FAILURE;
            }
        }
        let linea = linea.trim_end_matches(['\r', '\n']);
        match linea.strip_prefix(':') {
            Some("salir") => return ExitCode::SUCCESS,
            Some(comando) => println!("{}", aplicar_comando(&mut sesion, comando)),
            None => {
                mostrar(&indexador.indice(), linea, &sesion);
            }
        }
    }
}

fn aplicar_comando(sesion: &mut Sesion, comando: &str) -> String {
    let (nombre, valor) = comando.split_once(' ').unwrap_or((comando, ""));
    match (nombre, valor.trim()) {
        ("orden", valor) => match orden_de(valor) {
            Some(orden) => {
                sesion.orden = orden;
                format!("Orden: {valor}")
            }
            None => "Órdenes: relevancia, nombre, ruta, tamano, fecha".into(),
        },
        ("asc", _) => cambiar(&mut sesion.direccion, Direccion::Ascendente, "Ascendente"),
        ("desc", _) => cambiar(&mut sesion.direccion, Direccion::Descendente, "Descendente"),
        ("mayus", _) => alternar(&mut sesion.opciones.distinguir_mayusculas, "Distinguir mayúsculas"),
        ("palabra", _) => alternar(&mut sesion.opciones.palabra_completa, "Palabra completa"),
        _ => AYUDA.into(),
    }
}

fn orden_de(texto: &str) -> Option<Orden> {
    Some(match texto {
        "relevancia" => Orden::Relevancia,
        "nombre" => Orden::Nombre,
        "ruta" => Orden::Ruta,
        "tamano" | "tamaño" => Orden::Tamano,
        "fecha" => Orden::Fecha,
        _ => return None,
    })
}

fn cambiar(direccion: &mut Direccion, nueva: Direccion, texto: &str) -> String {
    *direccion = nueva;
    texto.into()
}

fn alternar(valor: &mut bool, texto: &str) -> String {
    *valor = !*valor;
    format!("{texto}: {}", if *valor { "sí" } else { "no" })
}

/// Busca e imprime. Devuelve `false` si la consulta tenía un error.
fn mostrar(indice: &Indice, texto: &str, sesion: &Sesion) -> bool {
    let inicio = Instant::now();
    let consulta = match leer_consulta(texto, contexto_tiempo()) {
        Ok(c) => c,
        Err(e) => return avisar_error(&e),
    };
    let peticion = Peticion {
        consulta: &consulta,
        opciones: sesion.opciones,
        orden: sesion.orden,
        direccion: sesion.direccion,
        desde: 0,
        cuantos: FILAS,
    };
    let resultados = match buscar(indice, &peticion) {
        Ok(r) => r,
        Err(e) => return avisar_error(&e),
    };
    let tiempo = inicio.elapsed();
    for &id in &resultados.ids {
        let fila = indice.fila(id);
        let tamano =
            if fila.es_carpeta { format!("[{}]", formato::tamano(fila.tamano)) } else { formato::tamano(fila.tamano) };
        println!("{:<40}  {:<60}  {:>12}  {}", fila.nombre, fila.carpeta, tamano, formato::fecha(fila.modificado));
    }
    println!("{} resultados en {}", formato::miles(resultados.total as u64), formato::duracion(tiempo));
    true
}

fn avisar_error(error: &dyn std::fmt::Display) -> bool {
    println!("Consulta no válida: {error}");
    false
}

fn contexto_tiempo() -> ContextoTiempo {
    let ahora = Local::now();
    ContextoTiempo { ahora: ahora.timestamp(), desfase_seg: ahora.offset().local_minus_utc() }
}
