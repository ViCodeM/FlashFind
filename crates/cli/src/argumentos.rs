use clap::{Parser, ValueEnum};
use flashfind_dominio::{CREDITO, OpcionesBusqueda};

#[derive(Debug, Parser)]
#[command(name = "flashfind", version, about = "Buscador de archivos instantáneo", after_help = CREDITO)]
pub struct Argumentos {
    /// Unidades o carpetas a indexar (C:, D:, /home…). Sin nada: todas las unidades locales.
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

    /// Dónde guardar el índice para abrir sin releer el disco.
    /// De fábrica: en los datos locales del usuario.
    #[arg(long, value_name = "RUTA")]
    pub indice: Option<std::path::PathBuf>,

    /// No guarda ni usa el índice guardado: lee todo el disco cada vez.
    #[arg(long, conflicts_with = "indice")]
    pub sin_guardar: bool,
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
    pub fn archivo_del_indice(&self) -> Option<std::path::PathBuf> {
        if self.sin_guardar {
            return None;
        }
        self.indice.clone().or_else(crate::disco::archivo_por_defecto)
    }

    pub fn opciones(&self) -> OpcionesBusqueda {
        OpcionesBusqueda { distinguir_mayusculas: self.mayusculas, palabra_completa: self.palabra }
    }
}
