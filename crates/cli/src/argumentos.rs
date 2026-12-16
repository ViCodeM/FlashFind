use clap::{Parser, ValueEnum};
use flashfind_dominio::{CREDITO, OpcionesBusqueda};
use flashfind_protocolo::{Direccion, Orden};

use crate::consola::{LIMITE_MAXIMO, Sesion};

const EJEMPLOS: &str = "\x1b[1;4;94mEjemplos\x1b[0m
  flashfind --buscar \"factura ext:pdf\"          busca una vez y sale
  flashfind --buscar \"tamaño:>1gb\" --orden tamano --desc
  flashfind --buscar \"ext:rs\" --rutas > lista.txt   solo rutas, para otros programas
  flashfind                                      abre la consola (:ayuda para los comandos)
  flashfind C: D:                                indexa esas unidades aquí";

#[derive(Debug, Parser)]
#[command(
    name = "flashfind",
    version,
    about = "Busca archivos y carpetas al instante en todas tus unidades.",
    before_long_help = "\x1b[1;94mFlashFind\x1b[0m",
    after_help = format!("{EJEMPLOS}\n\n\x1b[2m{CREDITO}\x1b[0m"),
    styles = crate::estilo::de_la_ayuda(),
)]
pub struct Argumentos {
    /// Unidades o carpetas a indexar (C:, D:, /home…). Sin nada: todas las unidades locales.
    pub destinos: Vec<String>,

    /// Busca una vez, muestra los resultados y sale.
    #[arg(long, short, value_name = "CONSULTA")]
    pub buscar: Option<String>,

    /// Cuántos resultados por página (1 a 500).
    #[arg(long, short = 'n', value_name = "N", default_value_t = 20, value_parser = limite)]
    pub limite: u32,

    /// Cómo ordenar los resultados.
    #[arg(long, short, value_enum, default_value_t = OrdenArg::Relevancia)]
    pub orden: OrdenArg,

    /// De mayor a menor (el más grande, el más nuevo o de la Z a la A primero).
    #[arg(long)]
    pub desc: bool,

    /// Solo las rutas completas, una por renglón, sin colores ni resumen.
    #[arg(long)]
    pub rutas: bool,

    /// Distingue mayúsculas de minúsculas.
    #[arg(long)]
    pub mayusculas: bool,

    /// Solo palabras completas.
    #[arg(long)]
    pub palabra: bool,

    /// Cuándo usar colores.
    #[arg(long, value_enum, default_value_t = Colores::Auto, value_name = "CUANDO")]
    pub color: Colores,

    /// Cómo leer el disco al indexar aquí.
    #[arg(long, value_enum, default_value_t = TipoFuente::Auto)]
    pub fuente: TipoFuente,

    /// Dónde guardar el índice para abrir sin releer el disco.
    /// De fábrica: en los datos locales del usuario.
    #[arg(long, value_name = "RUTA")]
    pub indice: Option<std::path::PathBuf>,

    /// No guarda ni usa el índice guardado: lee todo el disco cada vez.
    #[arg(long, conflicts_with = "indice")]
    pub sin_guardar: bool,

    /// Indexa aquí aunque el servicio esté corriendo.
    #[arg(long)]
    pub local: bool,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OrdenArg {
    /// Lo más parecido primero.
    Relevancia,
    Nombre,
    Ruta,
    #[value(alias = "tamaño")]
    Tamano,
    Fecha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Colores {
    /// Solo si la salida es la terminal.
    Auto,
    Siempre,
    Nunca,
}

fn limite(texto: &str) -> Result<u32, String> {
    crate::consola::limite_de(texto).ok_or_else(|| format!("de 1 a {LIMITE_MAXIMO}"))
}

impl From<TipoFuente> for flashfind_plataforma::TipoFuente {
    fn from(tipo: TipoFuente) -> Self {
        match tipo {
            TipoFuente::Auto => Self::Auto,
            TipoFuente::Ntfs => Self::Ntfs,
            TipoFuente::Recorrido => Self::Recorrido,
        }
    }
}

impl From<OrdenArg> for Orden {
    fn from(orden: OrdenArg) -> Self {
        match orden {
            OrdenArg::Relevancia => Self::Relevancia,
            OrdenArg::Nombre => Self::Nombre,
            OrdenArg::Ruta => Self::Ruta,
            OrdenArg::Tamano => Self::Tamano,
            OrdenArg::Fecha => Self::Fecha,
        }
    }
}

impl Argumentos {
    pub fn archivo_del_indice(&self) -> Option<std::path::PathBuf> {
        if self.sin_guardar {
            return None;
        }
        self.indice.clone().or_else(flashfind_plataforma::rutas::indice_del_usuario)
    }

    /// Lo pedido solo tiene sentido indexando aquí: el servicio indexa
    /// todas las unidades, con su fuente y su índice.
    pub fn quiere_local(&self) -> bool {
        self.local
            || !self.destinos.is_empty()
            || self.fuente != TipoFuente::Auto
            || self.indice.is_some()
            || self.sin_guardar
    }

    pub fn opciones(&self) -> OpcionesBusqueda {
        OpcionesBusqueda { distinguir_mayusculas: self.mayusculas, palabra_completa: self.palabra }
    }

    pub fn sesion(&self) -> Sesion {
        let direccion = if self.desc { Direccion::Descendente } else { Direccion::Ascendente };
        Sesion::nueva(self.opciones(), self.orden.into(), direccion, self.limite, self.rutas)
    }

    /// Los colores se apagan con `--color nunca`, con `--rutas` o con `NO_COLOR`.
    pub fn aplicar_colores(&self) {
        let eleccion = match (self.color, self.rutas) {
            (Colores::Nunca, _) | (Colores::Auto, true) => anstream::ColorChoice::Never,
            (Colores::Siempre, _) => anstream::ColorChoice::Always,
            (Colores::Auto, false) => anstream::ColorChoice::Auto,
        };
        eleccion.write_global();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_opciones_nuevas_se_leen() {
        let a = Argumentos::try_parse_from(["flashfind", "-b", "x", "-n", "50", "-o", "tamaño", "--desc"]).unwrap();
        let s = a.sesion();
        assert_eq!((s.limite, s.orden, s.direccion), (50, Orden::Tamano, Direccion::Descendente));
        assert!(!a.quiere_local());
        assert!(Argumentos::try_parse_from(["flashfind", "-n", "0"]).is_err());
        assert!(Argumentos::try_parse_from(["flashfind", "--color", "nunca", "--rutas"]).is_ok());
    }

    #[test]
    fn la_ayuda_se_arma() {
        use clap::CommandFactory;
        Argumentos::command().debug_assert();
    }
}
