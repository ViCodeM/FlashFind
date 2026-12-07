use std::sync::Arc;

use crate::EntradaNueva;

/// Suelta la unidad desde otro hilo (p. ej. al expulsar una USB): el
/// `esperar` en curso vuelve con error y, al soltarse el vigilante, la
/// unidad queda libre. Se puede llamar más de una vez.
pub type Corte = Arc<dyn Fn() + Send + Sync>;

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

    /// Prepara `vigilar` para seguir desde `marca` (la que dio un vigilante
    /// anterior) sin volver a leer todo el volumen. `claves` son las que la
    /// fuente había entregado hasta esa marca. Si ya no se puede seguir
    /// desde ahí (o la fuente no sabe), devuelve error y hay que `enumerar`.
    fn reanudar(&self, marca: &[u8], claves: &mut dyn Iterator<Item = u64>) -> Result<(), ErrorFuente> {
        let _ = (marca, claves);
        Err(ErrorFuente::NoSoportado(self.raiz().into(), "no puede seguir desde un índice guardado".into()))
    }
}

/// Puerto: entrega los cambios de un volumen en cuanto el sistema los avisa.
pub trait VigilanteCambios: Send {
    /// Espera (sin consumir CPU) hasta que haya cambios y los entrega todos
    /// los que ya estén listos. Un error significa que ya no puede vigilar.
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente>;

    /// Entrega sin esperar los cambios que ya estaban anotados (p. ej. los
    /// de mientras el programa estuvo cerrado). Las fuentes que no guardan
    /// historia no tienen nada que entregar aquí.
    fn ponerse_al_dia(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let _ = destino;
        Ok(())
    }

    /// Hasta dónde ya entregó. Con ella, `FuenteVolumen::reanudar` sigue sin
    /// perder nada. `None` si la fuente no puede retomar.
    fn marca(&self) -> Option<Vec<u8>> {
        None
    }

    /// Cómo cortarlo desde otro hilo. `None` si no se puede (solo se suelta
    /// cuando su `esperar` vuelve solo).
    fn corte(&self) -> Option<Corte> {
        None
    }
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
