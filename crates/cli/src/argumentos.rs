use clap::{Parser, ValueEnum};
use flashfind_dominio::{CREDITO, OpcionesBusqueda};

#[derive(Debug, Parser)]
#[command(name = "flashfind", version, about = "Buscador de archivos instantáneo", after_help = CREDITO)]
pub struct Argumentos {
    /// Unidades o carpetas a indexar (C:, D:, /home…). Sin nada: la del sistema.
    pub destinos: Vec<String>,

    /// Cómo leer el disco.
    #[arg(long, value_enum, default_value_t = TipoFuente::Auto)]
    pub fuente: TipoFuente,

    /// Busca una vez, muestra los resultados y sale (útil para medir).
    #[arg(long)]
    pub buscar: Option<String>,

    /// Distingue mayúsculas de minúsculas.
    #[arg(long)]
    pub mayusculas: bool,

    /// Solo palabras completas.
    #[arg(long)]
    pub palabra: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TipoFuente {
    /// MFT si se puede (NTFS y administrador); si no, recorrido de carpetas.
    Auto,
    /// Solo MFT de NTFS.
    Ntfs,
    /// Solo recorrido de carpetas.
    Recorrido,
}

impl Argumentos {
    pub fn destinos(&self) -> Vec<String> {
        if !self.destinos.is_empty() {
            return self.destinos.clone();
        }
        vec![if cfg!(windows) { "C:".into() } else { "/".into() }]
    }

    pub fn opciones(&self) -> OpcionesBusqueda {
        OpcionesBusqueda { distinguir_mayusculas: self.mayusculas, palabra_completa: self.palabra }
    }
}
