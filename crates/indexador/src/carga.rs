//! Primera lectura de cada destino, todos a la vez. Si hay un índice
//! guardado y la fuente puede seguir desde su marca, no se lee el disco.

use std::sync::Arc;
use std::time::{Duration, Instant};

use flashfind_dominio::FuenteVolumen;
use flashfind_motor::{Catalogo, Lectura};

/// Una forma de leer un destino, con el nombre que se le muestra al usuario.
pub struct Candidata {
    pub tipo: &'static str,
    pub fuente: Arc<dyn FuenteVolumen>,
}

/// Una unidad o carpeta y las fuentes que se prueban en orden.
pub struct Destino {
    pub nombre: String,
    pub candidatas: Vec<Candidata>,
}

/// Cómo fue la lectura de un destino.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carga {
    pub destino: String,
    /// La fuente que funcionó; `None` si ninguna.
    pub fuente: Option<&'static str>,
    /// `true` si se siguió desde el índice guardado, sin leer todo el disco.
    pub retomada: bool,
    pub entradas: usize,
    pub duracion: Duration,
    /// Por qué no sirvieron las fuentes (o el índice guardado) anteriores.
    pub avisos: Vec<String>,
}

type Leido = (Arc<dyn FuenteVolumen>, Lectura);

/// Lee todos los destinos a la vez. `guardadas` son las lecturas del índice
/// guardado; cada una se usa para el destino cuya fuente tenga su misma raíz.
pub(crate) fn leer_todos(destinos: Vec<Destino>, mut guardadas: Vec<Lectura>) -> (Vec<Leido>, Vec<Carga>) {
    let trabajos: Vec<_> = destinos
        .into_iter()
        .map(|destino| {
            let guardada = tomar_guardada(&destino, &mut guardadas);
            (destino, guardada)
        })
        .collect();
    let resultados: Vec<(Option<Leido>, Carga)> = std::thread::scope(|hilos| {
        let tareas: Vec<_> = trabajos.into_iter().map(|(d, g)| hilos.spawn(move || leer_destino(d, g))).collect();
        tareas.into_iter().map(|t| t.join().unwrap_or_else(|p| std::panic::resume_unwind(p))).collect()
    });
    let mut leidos = Vec::new();
    let mut cargas = Vec::new();
    for (leido, carga) in resultados {
        leidos.extend(leido);
        cargas.push(carga);
    }
    (leidos, cargas)
}

fn tomar_guardada(destino: &Destino, guardadas: &mut Vec<Lectura>) -> Option<Lectura> {
    let posicion = guardadas.iter().position(|g| destino.candidatas.iter().any(|c| c.fuente.raiz() == g.raiz()))?;
    Some(guardadas.swap_remove(posicion))
}

fn leer_destino(destino: Destino, mut guardada: Option<Lectura>) -> (Option<Leido>, Carga) {
    let inicio = Instant::now();
    let mut avisos = Vec::new();
    for candidata in destino.candidatas {
        let Some((lectura, retomada)) = obtener(&candidata, &mut guardada, &mut avisos) else {
            continue;
        };
        let carga = Carga {
            destino: destino.nombre,
            fuente: Some(candidata.tipo),
            retomada,
            entradas: lectura.entradas(),
            duracion: inicio.elapsed(),
            avisos,
        };
        return (Some((candidata.fuente, lectura)), carga);
    }
    let carga = Carga {
        destino: destino.nombre,
        fuente: None,
        retomada: false,
        entradas: 0,
        duracion: inicio.elapsed(),
        avisos,
    };
    (None, carga)
}

/// Lo retomado del índice guardado o, si no se puede, lo leído del disco.
/// El `bool` dice si se retomó.
fn obtener(candidata: &Candidata, guardada: &mut Option<Lectura>, avisos: &mut Vec<String>) -> Option<(Lectura, bool)> {
    if let Some(lectura) = retomar(candidata, guardada, avisos) {
        return Some((lectura, true));
    }
    match Catalogo::leer(&*candidata.fuente) {
        Ok(lectura) => Some((lectura, false)),
        Err(e) => {
            avisos.push(format!("{}: {e}", candidata.tipo));
            None
        }
    }
}

/// Usa lo guardado si es de esta fuente y ella puede seguir desde su marca.
/// Si no puede, lo guardado se descarta (ya no cuadra con el disco).
fn retomar(candidata: &Candidata, guardada: &mut Option<Lectura>, avisos: &mut Vec<String>) -> Option<Lectura> {
    let lectura = guardada.take_if(|g| g.raiz() == candidata.fuente.raiz())?;
    let marca = lectura.marca()?;
    let resultado = candidata.fuente.reanudar(marca, &mut lectura.claves());
    match resultado {
        Ok(()) => Some(lectura),
        Err(e) => {
            avisos.push(format!("{}: no se retomó el índice guardado ({e})", candidata.tipo));
            None
        }
    }
}
