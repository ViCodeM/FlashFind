//! Primera lectura de cada destino, todos a la vez.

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
    pub entradas: usize,
    pub duracion: Duration,
    /// Por qué no sirvieron las fuentes anteriores.
    pub avisos: Vec<String>,
}

type Leido = (Arc<dyn FuenteVolumen>, Lectura);

pub(crate) fn leer_todos(destinos: Vec<Destino>) -> (Vec<Leido>, Vec<Carga>) {
    let resultados: Vec<(Option<Leido>, Carga)> = std::thread::scope(|hilos| {
        let tareas: Vec<_> = destinos.into_iter().map(|d| hilos.spawn(move || leer_destino(d))).collect();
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

fn leer_destino(destino: Destino) -> (Option<Leido>, Carga) {
    let inicio = Instant::now();
    let mut avisos = Vec::new();
    for candidata in destino.candidatas {
        let lectura = match Catalogo::leer(&*candidata.fuente) {
            Ok(lectura) => lectura,
            Err(e) => {
                avisos.push(format!("{}: {e}", candidata.tipo));
                continue;
            }
        };
        let entradas = lectura.entradas();
        let carga = Carga {
            destino: destino.nombre,
            fuente: Some(candidata.tipo),
            entradas,
            duracion: inicio.elapsed(),
            avisos,
        };
        return (Some((candidata.fuente, lectura)), carga);
    }
    (None, Carga { destino: destino.nombre, fuente: None, entradas: 0, duracion: inicio.elapsed(), avisos })
}
