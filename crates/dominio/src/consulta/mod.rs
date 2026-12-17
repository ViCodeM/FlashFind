//! Qué escribe el usuario en la barra y cómo se entiende.
//!
//! Sintaxis:
//! - `foto vacaciones` → las dos palabras (Y).
//! - `jpg | png` o `jpg|png` → cualquiera (O). El O pesa más que el Y:
//!   `foto jpg|png` es `foto Y (jpg O png)`.
//! - `!temp` → que no tenga `temp`.
//! - `"dos palabras"` → texto exacto, sin comodines.
//! - `*.rs`, `inf?rme` → comodines contra el nombre completo.
//! - Con `\` o `/` el texto se busca en la ruta completa.
//! - Funciones: `ext:jpg;png`, `tamano:>10mb`, `fecha:hoy`, `ruta:dev`,
//!   `regex:^a.+z$`, `carpeta:`, `archivo:`, `dentro:C:\fotos` (también en
//!   inglés: `size:`, `dm:`, `path:`, `folder:`, `file:`, `in:`).

mod lector;
mod texto;
mod tokens;
mod valores;

pub use lector::leer_consulta;
pub use texto::{Separada, separar_texto};

/// Consulta ya entendida. Sin expresión significa «todo».
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Consulta {
    pub expresion: Option<Expresion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expresion {
    Y(Vec<Expresion>),
    O(Vec<Expresion>),
    No(Box<Expresion>),
    Condicion(Condicion),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condicion {
    /// El texto aparece dentro del nombre o de la ruta.
    Texto {
        aguja: String,
        ambito: Ambito,
    },
    /// Patrón con `*` y `?` que debe cubrir el nombre o la ruta entera.
    Comodin {
        patron: String,
        ambito: Ambito,
    },
    /// Expresión regular contra el nombre.
    Regex {
        patron: String,
    },
    /// Alguna de estas extensiones, en minúsculas y sin punto.
    Extension(Vec<String>),
    /// Bytes, ambos extremos incluidos.
    Tamano(Rango<u64>),
    /// Segundos Unix UTC, ambos extremos incluidos.
    Fecha(Rango<i64>),
    Tipo(TipoEntrada),
    /// Dentro de esa carpeta o de sus subcarpetas (sin contarla a ella).
    Dentro(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ambito {
    Nombre,
    Ruta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoEntrada {
    Carpeta,
    Archivo,
}

/// Rango cerrado; un extremo vacío no limita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rango<T> {
    pub desde: Option<T>,
    pub hasta: Option<T>,
}

impl<T: PartialOrd + Copy> Rango<T> {
    pub fn contiene(&self, valor: T) -> bool {
        self.desde.is_none_or(|d| valor >= d) && self.hasta.is_none_or(|h| valor <= h)
    }
}

/// Opciones generales que el usuario prende en la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpcionesBusqueda {
    pub distinguir_mayusculas: bool,
    pub palabra_completa: bool,
}

/// Lo que hace falta para entender `fecha:hoy`: el momento actual y la zona
/// horaria del usuario. Lo da la interfaz, así el dominio no lee el reloj.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextoTiempo {
    pub ahora: i64,
    /// Segundos que hay que sumar a UTC para tener la hora local.
    pub desfase_seg: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorConsulta {
    #[error("falta cerrar las comillas")]
    ComillasSinCerrar,
    #[error("tamaño no válido «{0}»: usa por ejemplo tamano:>10mb o tamano:1mb..5mb")]
    TamanoInvalido(String),
    #[error("fecha no válida «{0}»: usa hoy, ayer, semana, mes, año o 2026-12-31")]
    FechaInvalida(String),
    #[error("expresión regular no válida «{patron}»: {motivo}")]
    RegexInvalida { patron: String, motivo: String },
    #[error("«{0}:» necesita un valor")]
    FuncionSinValor(String),
}
