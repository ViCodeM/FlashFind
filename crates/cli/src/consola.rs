//! Buscar desde la terminal: una vez o en un bucle que lee consultas. No le
//! importa si contesta el servicio o esta misma CLI.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::time::Instant;

use chrono::Local;
use flashfind_dominio::OpcionesBusqueda;
use flashfind_protocolo::{Direccion, Fila, Orden, Pregunta, Respuesta};

use crate::formato;

const FILAS: u32 = 20;
const AYUDA: &str = "Escribe y pulsa Enter para buscar. Comandos: :orden relevancia|nombre|ruta|tamano|fecha, \
:asc, :desc, :mayus, :palabra, :salir";

/// Quien contesta las búsquedas.
pub trait Buscador {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String>;
}

struct Sesion {
    opciones: OpcionesBusqueda,
    orden: Orden,
    direccion: Direccion,
}

impl Sesion {
    fn nueva(opciones: OpcionesBusqueda) -> Self {
        Self { opciones, orden: Orden::Relevancia, direccion: Direccion::Ascendente }
    }

    fn pregunta(&self, texto: &str) -> Pregunta {
        let ahora = Local::now();
        Pregunta {
            texto: texto.to_string(),
            distinguir_mayusculas: self.opciones.distinguir_mayusculas,
            palabra_completa: self.opciones.palabra_completa,
            orden: self.orden,
            direccion: self.direccion,
            desde: 0,
            cuantos: FILAS,
            ahora: ahora.timestamp(),
            desfase_seg: ahora.offset().local_minus_utc(),
        }
    }
}

pub fn buscar_una_vez(buscador: &mut dyn Buscador, texto: &str, opciones: OpcionesBusqueda) -> ExitCode {
    match mostrar(buscador, texto, &Sesion::nueva(opciones)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Cada búsqueda usa el índice vigente: lo creado o borrado ya aparece.
pub fn modo_interactivo(buscador: &mut dyn Buscador, opciones: OpcionesBusqueda) -> ExitCode {
    let mut sesion = Sesion::nueva(opciones);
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
        if let Some(salida) = procesar(buscador, &mut sesion, linea.trim_end_matches(['\r', '\n'])) {
            return salida;
        }
    }
}

/// Un comando o una búsqueda. Devuelve cómo salir, si hay que salir.
fn procesar(buscador: &mut dyn Buscador, sesion: &mut Sesion, linea: &str) -> Option<ExitCode> {
    match linea.strip_prefix(':') {
        Some("salir") => Some(ExitCode::SUCCESS),
        Some(comando) => {
            println!("{}", aplicar_comando(sesion, comando));
            None
        }
        None => {
            let error = mostrar(buscador, linea, sesion).err()?;
            eprintln!("{error}");
            Some(ExitCode::FAILURE)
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

/// Busca e imprime. `Ok(false)` si la consulta tenía un error; `Err` si ya
/// no hay quien conteste.
fn mostrar(buscador: &mut dyn Buscador, texto: &str, sesion: &Sesion) -> Result<bool, String> {
    let inicio = Instant::now();
    let pagina = match buscador.preguntar(&sesion.pregunta(texto))? {
        Respuesta::Pagina(pagina) => pagina,
        Respuesta::ConsultaInvalida(motivo) => {
            println!("Consulta no válida: {motivo}");
            return Ok(false);
        }
    };
    let tiempo = inicio.elapsed();
    pagina.filas.iter().for_each(imprimir);
    println!("{} resultados en {}", formato::miles(pagina.total), formato::duracion(tiempo));
    Ok(true)
}

fn imprimir(fila: &Fila) {
    let tamano =
        if fila.es_carpeta { format!("[{}]", formato::tamano(fila.tamano)) } else { formato::tamano(fila.tamano) };
    println!("{:<40}  {:<60}  {:>12}  {}", fila.nombre, fila.carpeta, tamano, formato::fecha(fila.modificado));
}
