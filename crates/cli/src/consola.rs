//! Buscar desde la terminal: una vez o en un bucle que lee consultas. No le
//! importa si contesta el servicio o esta misma CLI.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use chrono::Local;
use flashfind_dominio::OpcionesBusqueda;
use flashfind_protocolo::{Direccion, Fila, Orden, Pregunta, Respuesta};

use crate::estilo::{self, pintar};
use crate::{abrir, formato, tabla};

/// Lo más que se pide de una vez (`--limite`, `:limite`).
pub const LIMITE_MAXIMO: u32 = 500;

/// Los comandos del modo interactivo: cómo se escriben y qué hacen.
const COMANDOS: [(&str, &str); 12] = [
    (":mas", "los siguientes resultados (o Enter sin escribir nada)"),
    (":abrir N", "abre el resultado N con su programa"),
    (":carpeta N", "abre la carpeta del resultado N"),
    (":ruta N", "muestra la ruta completa del resultado N"),
    (":orden X", "relevancia, nombre, ruta, tamano o fecha"),
    (":asc  :desc", "de menor a mayor o al revés"),
    (":limite N", "cuántos resultados por página (1 a 500)"),
    (":mayus", "distinguir mayúsculas (sí / no)"),
    (":palabra", "solo palabras completas (sí / no)"),
    (":limpiar", "limpia la pantalla"),
    (":ayuda", "esta lista"),
    (":salir", "sale (también Ctrl+C)"),
];

/// Quien contesta las búsquedas.
pub trait Buscador {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String>;
}

/// Cómo se busca y se muestra; se arma con los argumentos.
#[derive(Debug, Clone)]
pub struct Sesion {
    pub opciones: OpcionesBusqueda,
    pub orden: Orden,
    pub direccion: Direccion,
    pub limite: u32,
    /// Solo las rutas, una por renglón, sin colores ni resumen (para otros programas).
    pub solo_rutas: bool,
    /// Lo último que se buscó y desde dónde va la siguiente página.
    ultima: Option<(String, u32)>,
    /// Las filas que se ven, para `:abrir N`.
    vistas: Vec<Fila>,
}

impl Sesion {
    pub fn nueva(
        opciones: OpcionesBusqueda,
        orden: Orden,
        direccion: Direccion,
        limite: u32,
        solo_rutas: bool,
    ) -> Self {
        Self { opciones, orden, direccion, limite, solo_rutas, ultima: None, vistas: Vec::new() }
    }

    fn pregunta(&self, texto: &str, desde: u32) -> Pregunta {
        let ahora = Local::now();
        Pregunta {
            texto: texto.to_string(),
            distinguir_mayusculas: self.opciones.distinguir_mayusculas,
            palabra_completa: self.opciones.palabra_completa,
            orden: self.orden,
            direccion: self.direccion,
            desde,
            cuantos: self.limite,
            ahora: ahora.timestamp(),
            desfase_seg: ahora.offset().local_minus_utc(),
        }
    }

    /// La fila `N` (desde 1) de las que se ven.
    fn vista(&self, numero: &str) -> Result<&Fila, String> {
        let n: usize =
            numero.trim().parse().map_err(|_| "Escribe el número del resultado, por ejemplo :abrir 3".to_string())?;
        n.checked_sub(1).and_then(|i| self.vistas.get(i)).ok_or_else(|| format!("No hay resultado {n} en pantalla."))
    }
}

/// Lo que se puede hacer con los resultados, por su número.
const ACCIONES: &str = "  :abrir 3 abre el 3 · :carpeta 3 abre su carpeta · :ruta 3 da su ruta · Enter, más · :salir";

/// Con `-b`. Desde una terminal (no pasada a otro programa) se queda
/// esperando: Enter trae los que siguen y los comandos (`:abrir 3`…)
/// funcionan con los números de la lista, hasta `:salir`.
pub fn buscar_una_vez(buscador: &mut dyn Buscador, texto: &str, mut sesion: Sesion) -> ExitCode {
    match mostrar(buscador, texto, 0, &mut sesion) {
        Ok(true) if !sesion.vistas.is_empty() && !sesion.solo_rutas && en_terminal() => {
            anstream::println!("{}", pintar(ACCIONES, estilo::TENUE));
            conversar(buscador, sesion)
        }
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            estilo::error(e);
            ExitCode::FAILURE
        }
    }
}

/// Cada búsqueda usa el índice vigente: lo creado o borrado ya aparece.
pub fn modo_interactivo(buscador: &mut dyn Buscador, sesion: Sesion, entradas: u64) -> ExitCode {
    bienvenida(entradas);
    conversar(buscador, sesion)
}

/// Se lee y se escribe en la terminal, no en un archivo ni en otro programa.
fn en_terminal() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// Pregunta, contesta y vuelve a preguntar hasta `:salir` (o Ctrl+Z / Ctrl+C).
fn conversar(buscador: &mut dyn Buscador, mut sesion: Sesion) -> ExitCode {
    let entrada = io::stdin();
    loop {
        anstream::print!("{} ", pintar("flashfind ›", estilo::MARCA));
        // Si la terminal no acepta el vaciado, el aviso sale con la siguiente línea.
        let _ = io::stdout().flush();
        let mut linea = String::new();
        match entrada.lock().read_line(&mut linea) {
            Ok(0) => return ExitCode::SUCCESS,
            Ok(_) => {}
            Err(e) => {
                estilo::error(format!("No se pudo leer la entrada: {e}"));
                return ExitCode::FAILURE;
            }
        }
        if let Some(salida) = procesar(buscador, &mut sesion, linea.trim()) {
            return salida;
        }
    }
}

fn bienvenida(entradas: u64) {
    anstream::println!();
    anstream::println!(
        "  {}  {}",
        pintar("FlashFind", estilo::MARCA),
        pintar(format!("v{} · {} entradas", env!("CARGO_PKG_VERSION"), formato::miles(entradas)), estilo::TENUE)
    );
    anstream::println!(
        "  {}",
        pintar(
            "Escribe y pulsa Enter. Filtros: ext:pdf  tamaño:>10mb  fecha:hoy  dentro:\"C:\\Dev\". :ayuda para los comandos.",
            estilo::TENUE
        )
    );
    anstream::println!("{}", pintar(ACCIONES, estilo::TENUE));
    anstream::println!();
}

fn ayuda() {
    anstream::println!("{}", pintar("Comandos", estilo::MARCA));
    for (comando, que) in COMANDOS {
        anstream::println!("  {}{}  {}", pintar(comando, estilo::COMANDO), " ".repeat(12 - comando.len()), que);
    }
}

/// Un comando o una búsqueda. Devuelve cómo salir, si hay que salir.
fn procesar(buscador: &mut dyn Buscador, sesion: &mut Sesion, linea: &str) -> Option<ExitCode> {
    let resultado = match linea.strip_prefix(':') {
        Some("salir" | "q") => return Some(ExitCode::SUCCESS),
        Some("mas" | "más") => siguiente(buscador, sesion),
        None if linea.is_empty() => siguiente(buscador, sesion),
        Some(comando) => {
            match aplicar_comando(sesion, comando) {
                Ok(Some(texto)) => estilo::bien(texto),
                Ok(None) => {}
                Err(texto) => estilo::aviso(texto),
            }
            Ok(true)
        }
        None => mostrar(buscador, linea, 0, sesion),
    };
    match resultado {
        Ok(_) => None,
        Err(error) => {
            estilo::error(error);
            Some(ExitCode::FAILURE)
        }
    }
}

/// La página que sigue de la última búsqueda.
fn siguiente(buscador: &mut dyn Buscador, sesion: &mut Sesion) -> Result<bool, String> {
    match sesion.ultima.clone() {
        Some((texto, desde)) => mostrar(buscador, &texto, desde, sesion),
        None => Ok(true),
    }
}

/// `Ok(Some)` para confirmar, `Ok(None)` si ya se mostró algo, `Err` para avisar.
fn aplicar_comando(sesion: &mut Sesion, comando: &str) -> Result<Option<String>, String> {
    let (nombre, valor) = comando.split_once(' ').unwrap_or((comando, ""));
    let valor = valor.trim();
    let hecho = |texto: String| Ok(Some(texto));
    match nombre {
        "orden" => match orden_de(valor) {
            Some(orden) => {
                sesion.orden = orden;
                hecho(format!("Orden: {valor}"))
            }
            None => Err("Órdenes: relevancia, nombre, ruta, tamano, fecha".into()),
        },
        "asc" => {
            sesion.direccion = Direccion::Ascendente;
            hecho("De menor a mayor".into())
        }
        "desc" => {
            sesion.direccion = Direccion::Descendente;
            hecho("De mayor a menor".into())
        }
        "mayus" => hecho(alternar(&mut sesion.opciones.distinguir_mayusculas, "Distinguir mayúsculas")),
        "palabra" => hecho(alternar(&mut sesion.opciones.palabra_completa, "Palabra completa")),
        "limite" | "límite" => match limite_de(valor) {
            Some(n) => {
                sesion.limite = n;
                hecho(format!("{n} resultados por página"))
            }
            None => Err(format!("El límite va de 1 a {LIMITE_MAXIMO}.")),
        },
        "abrir" => {
            let ruta = ruta_de(sesion.vista(valor)?);
            abrir::abrir(&ruta).map_err(|e| format!("No se pudo abrir: {e}"))?;
            hecho(format!("Abriendo {}", ruta.display()))
        }
        "carpeta" => {
            let ruta = ruta_de(sesion.vista(valor)?);
            abrir::mostrar_en_carpeta(&ruta).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))?;
            hecho(format!("Abriendo la carpeta de {}", ruta.display()))
        }
        "ruta" => {
            anstream::println!("{}", ruta_de(sesion.vista(valor)?).display());
            Ok(None)
        }
        "limpiar" | "cls" => {
            anstream::print!("\u{1b}[2J\u{1b}[H");
            Ok(None)
        }
        _ => {
            ayuda();
            Ok(None)
        }
    }
}

pub fn orden_de(texto: &str) -> Option<Orden> {
    Some(match texto {
        "relevancia" => Orden::Relevancia,
        "nombre" => Orden::Nombre,
        "ruta" => Orden::Ruta,
        "tamano" | "tamaño" => Orden::Tamano,
        "fecha" => Orden::Fecha,
        _ => return None,
    })
}

pub fn limite_de(texto: &str) -> Option<u32> {
    texto.trim().parse().ok().filter(|n| (1..=LIMITE_MAXIMO).contains(n))
}

fn alternar(valor: &mut bool, texto: &str) -> String {
    *valor = !*valor;
    format!("{texto}: {}", if *valor { "sí" } else { "no" })
}

fn ruta_de(fila: &Fila) -> PathBuf {
    std::path::Path::new(&fila.carpeta).join(&fila.nombre)
}

/// Busca e imprime desde la fila `desde`. `Ok(false)` si la consulta tenía
/// un error; `Err` si ya no hay quien conteste.
fn mostrar(buscador: &mut dyn Buscador, texto: &str, desde: u32, sesion: &mut Sesion) -> Result<bool, String> {
    let inicio = Instant::now();
    let pagina = match buscador.preguntar(&sesion.pregunta(texto, desde))? {
        Respuesta::Pagina(pagina) => pagina,
        Respuesta::ConsultaInvalida(motivo) => {
            estilo::aviso(format!("Consulta no válida: {motivo}"));
            return Ok(false);
        }
    };
    let tiempo = inicio.elapsed();
    if sesion.solo_rutas {
        pagina.filas.iter().for_each(|f| println!("{}", ruta_de(f).display()));
        return Ok(true);
    }
    let palabras = tabla::palabras(texto);
    let ancho = tabla::ancho_de_la_terminal();
    for (i, fila) in pagina.filas.iter().enumerate() {
        anstream::println!("{}", tabla::fila(desde as usize + i + 1, fila, &palabras, ancho));
    }
    let vistas = desde as u64 + pagina.filas.len() as u64;
    let resumen =
        format!("{} resultados en {}", pintar(formato::miles(pagina.total), estilo::BIEN), formato::duracion(tiempo));
    let quedan = pagina.total.saturating_sub(vistas);
    if quedan > 0 {
        anstream::println!(
            "{resumen}  {}",
            pintar(format!("· viendo hasta el {} · Enter o :mas para seguir", formato::miles(vistas)), estilo::TENUE)
        );
        sesion.ultima = Some((texto.to_string(), vistas as u32));
    } else {
        anstream::println!("{resumen}");
        sesion.ultima = None;
    }
    if desde == 0 {
        sesion.vistas.clear();
    }
    sesion.vistas.extend(pagina.filas);
    Ok(true)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use flashfind_protocolo::Pagina;

    struct Falso(u64);

    impl Buscador for Falso {
        fn preguntar(&mut self, p: &Pregunta) -> Result<Respuesta, String> {
            let filas = (p.desde..(p.desde + p.cuantos).min(self.0 as u32))
                .map(|i| Fila {
                    nombre: format!("a{i}.txt"),
                    carpeta: r"C:\x".into(),
                    es_carpeta: false,
                    tamano: 1,
                    modificado: 0,
                })
                .collect();
            Ok(Respuesta::Pagina(Pagina { total: self.0, entradas: self.0, filas, microsegundos: 1 }))
        }
    }

    fn sesion() -> Sesion {
        Sesion::nueva(OpcionesBusqueda::default(), Orden::Relevancia, Direccion::Ascendente, 2, false)
    }

    #[test]
    fn enter_trae_la_siguiente_pagina() {
        let (mut b, mut s) = (Falso(5), sesion());
        assert!(procesar(&mut b, &mut s, "a").is_none());
        assert_eq!(s.ultima.as_ref().map(|u| u.1), Some(2));
        assert!(procesar(&mut b, &mut s, "").is_none());
        assert!(procesar(&mut b, &mut s, ":mas").is_none());
        assert_eq!(s.vistas.len(), 5);
        assert_eq!(s.ultima, None);
        assert_eq!(s.vista("5").unwrap().nombre, "a4.txt");
        assert!(s.vista("6").is_err() && s.vista("x").is_err());
    }

    #[test]
    fn los_comandos_cambian_la_sesion() {
        let mut s = sesion();
        assert!(aplicar_comando(&mut s, "orden tamaño").is_ok());
        assert_eq!(s.orden, Orden::Tamano);
        assert!(aplicar_comando(&mut s, "orden nada").is_err());
        assert!(aplicar_comando(&mut s, "limite 50").is_ok());
        assert_eq!(s.limite, 50);
        assert!(aplicar_comando(&mut s, "limite 9999").is_err());
        assert!(aplicar_comando(&mut s, "desc").is_ok());
        assert_eq!(s.direccion, Direccion::Descendente);
        assert!(aplicar_comando(&mut s, "abrir 1").is_err());
    }

    #[test]
    fn salir_sale() {
        assert!(procesar(&mut Falso(0), &mut sesion(), ":salir").is_some());
    }
}
