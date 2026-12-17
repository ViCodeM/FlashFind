//! Dominio de FlashFind: qué es una entrada del disco, qué es una consulta y qué
//! contratos deben cumplir las fuentes que leen un volumen. No hace E/S.

pub mod consulta;
pub mod entrada;
pub mod fuente;

pub use consulta::{
    Ambito, Condicion, Consulta, ContextoTiempo, ErrorConsulta, Expresion, OpcionesBusqueda, Rango, Separada,
    TipoEntrada, leer_consulta, separar_texto,
};
pub use entrada::EntradaNueva;
pub use fuente::{Cambio, Corte, ErrorFuente, FuenteVolumen, VigilanteCambios};

/// Crédito que muestra toda interfaz del sistema.
pub const CREDITO: &str = "Desarrollado por Ing. Víctor Maldonado";
