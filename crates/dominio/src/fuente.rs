use crate::EntradaNueva;

/// Puerto: algo que sabe enumerar todo lo que hay en un volumen o carpeta
/// raíz y después avisar de cada cambio.
pub trait FuenteVolumen: Send + Sync {
    /// Texto con el que se muestra la raíz, p. ej. `C:` o `/home`.
    fn raiz(&self) -> &str;

    /// Clave que usan las entradas de primer nivel como `clave_padre`.
    fn clave_raiz(&self) -> u64;

    /// Entrega cada entrada al destino. La raíz misma no se entrega.
    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente>;

    /// Empieza a vigilar desde el momento en que empezó el último `enumerar`,
    /// para no perder lo que cambió mientras se leía.
    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente>;
}

/// Puerto: entrega los cambios de un volumen en cuanto el sistema los avisa.
pub trait VigilanteCambios: Send {
    /// Espera (sin consumir CPU) hasta que haya cambios y los entrega todos
    /// los que ya estén listos. Un error significa que ya no puede vigilar.
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente>;
}

/// Lo que le pasó a una entrada. Usa las mismas claves que `enumerar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cambio {
    /// Se creó o cambió (nombre, carpeta, tamaño o fecha): queda así.
    Poner(EntradaNueva),
    /// Ya no existe.
    Quitar(u64),
}

#[derive(Debug, thiserror::Error)]
pub enum ErrorFuente {
    #[error("hace falta ejecutar como administrador para leer {0}")]
    SinPermiso(String),
    #[error("{0} no se puede leer con esta fuente: {1}")]
    NoSoportado(String, String),
    #[error("{contexto}: {fuente}")]
    Io {
        contexto: String,
        #[source]
        fuente: std::io::Error,
    },
}

impl ErrorFuente {
    pub fn io(contexto: impl Into<String>, fuente: std::io::Error) -> Self {
        Self::Io { contexto: contexto.into(), fuente }
    }
}
