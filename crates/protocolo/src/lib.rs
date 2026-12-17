//! Lo que se dicen el servicio de FlashFind y quien busca (la ventana o la
//! CLI) por la tubería local: los mensajes, cómo se escriben y la tubería
//! misma. No sabe de índices, así cualquier cliente lo usa sin arrastrar el motor.
//!
//! Cada conexión empieza con un [`Saludo`] y el servicio contesta con una
//! [`Bienvenida`]. Después, según el tipo:
//! - [`TipoConexion::Consultas`]: el cliente manda [`Pregunta`] y recibe [`Respuesta`];
//! - [`TipoConexion::Avisos`]: el servicio empuja un [`Aviso`] cada vez que algo cambia.

pub mod cliente;
mod marco;
#[cfg(windows)]
pub mod seguridad;
#[cfg(windows)]
pub mod tuberia;

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

pub use marco::{TOPE_DEL_CLIENTE, TOPE_DEL_SERVICIO, enviar, recibir};

/// Cambia si cambia cualquier mensaje: un cliente de otra versión no se entiende.
pub const VERSION: u16 = 4;

/// Nombre de la tubería del servicio en Windows.
pub const TUBERIA: &str = r"\\.\pipe\FlashFind";

/// Más filas que esto por página no se mandan aunque se pidan.
pub const FILAS_POR_PAGINA_MAXIMO: u32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoConexion {
    Consultas,
    Avisos,
    /// Ver y cambiar qué se indexa: [`PedidoIndice`] y [`RespuestaIndice`].
    Indice,
}

/// Lo que el usuario eligió indexar. De fábrica, todo: todas las unidades
/// y ninguna carpeta excluida (igual que Everything).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AjustesIndice {
    /// Letras de las unidades que no se indexan.
    pub sin_unidades: Vec<char>,
    /// Carpetas que no entran al índice, con su ruta completa.
    pub excluidas: Vec<String>,
    /// Carpetas de red que sí entran (`\\servidor\carpeta`); se leen como
    /// el usuario que está frente al equipo.
    pub red: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PedidoIndice {
    Estado,
    /// Guarda los ajustes y rearma el índice leyendo el disco otra vez.
    Guardar(AjustesIndice),
    /// Lee el disco otra vez con los mismos ajustes.
    Reconstruir,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoIndice {
    /// Las unidades del equipo que se pueden indexar (fijas y extraíbles).
    pub unidades: Vec<char>,
    pub ajustes: AjustesIndice,
    pub entradas: u64,
    /// Última vez que cambió el índice, en segundos desde 1970 (UTC); 0 si aún no.
    pub actualizado: i64,
    /// Si esta conexión puede cambiar los ajustes: solo quien está sentado
    /// frente al equipo (la sesión de la consola).
    pub puede_cambiar: bool,
    /// Cómo quedó cada carpeta de red la última vez que se intentó leer.
    pub red: Vec<CarpetaRed>,
}

/// Una carpeta de red y cómo le fue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarpetaRed {
    pub ruta: String,
    pub estado: EstadoRed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EstadoRed {
    /// Aún no se intenta: se espera a que alguien entre al equipo.
    Esperando,
    /// Leída y vigilada, con cuántas entradas.
    Leida(u64),
    /// No se pudo, y por qué, en palabras para el usuario.
    NoSePudo(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RespuestaIndice {
    Estado(EstadoIndice),
    /// Aceptado: el servicio se reinicia y vuelve a leer el disco.
    Reconstruyendo,
    /// No se hizo, y por qué (para mostrarlo tal cual).
    Rechazado(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saludo {
    pub version: u16,
    pub tipo: TipoConexion,
}

/// La contesta el servicio. Si la versión no es la del cliente, cierra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bienvenida {
    pub version: u16,
    /// Entradas que tiene el índice en este momento.
    pub entradas: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Orden {
    #[default]
    Relevancia,
    Nombre,
    Ruta,
    Tamano,
    Fecha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Direccion {
    #[default]
    Ascendente,
    Descendente,
}

/// Una búsqueda. El texto lo interpreta el servicio con la misma sintaxis
/// de siempre; la hora va aquí porque `fecha:hoy` depende de la del usuario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pregunta {
    pub texto: String,
    pub distinguir_mayusculas: bool,
    pub palabra_completa: bool,
    pub orden: Orden,
    pub direccion: Direccion,
    /// Primer resultado de la página (0 = desde el principio).
    pub desde: u32,
    pub cuantos: u32,
    /// Segundos desde 1970 en UTC.
    pub ahora: i64,
    /// Segundos que hay que sumar a UTC para tener la hora local.
    pub desfase_seg: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Respuesta {
    Pagina(Pagina),
    /// La consulta tiene un error (comillas sin cerrar, regex mala…).
    ConsultaInvalida(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pagina {
    /// Cuántas entradas cumplen la consulta en total.
    pub total: u64,
    /// Entradas del índice al buscar.
    pub entradas: u64,
    pub filas: Vec<Fila>,
    /// Lo que tardó la búsqueda en el servicio.
    pub microsegundos: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fila {
    pub nombre: String,
    /// Carpeta que lo contiene; vacío en la raíz de una unidad.
    pub carpeta: String,
    pub es_carpeta: bool,
    pub tamano: u64,
    /// Segundos desde 1970 en UTC.
    pub modificado: i64,
}

/// Lo que el servicio empuja por una conexión de avisos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aviso {
    /// El índice cambió: lo que se muestre puede repetir su búsqueda.
    IndiceAlDia { entradas: u64 },
    /// Algo salió mal en el servicio (una unidad dejó de vigilarse, no se
    /// pudo guardar…). Es para mostrarlo tal cual.
    Problema(String),
}

/// Lo primero que hace un cliente al conectarse: saluda y comprueba que el
/// servicio hable la misma versión.
pub fn saludar(conexion: &mut (impl Read + Write), tipo: TipoConexion) -> io::Result<Bienvenida> {
    enviar(conexion, &Saludo { version: VERSION, tipo }, TOPE_DEL_CLIENTE)?;
    let bienvenida: Bienvenida = recibir(conexion, TOPE_DEL_SERVICIO)?;
    if bienvenida.version != VERSION {
        let motivo = format!("el servicio habla la versión {} y este programa la {VERSION}", bienvenida.version);
        return Err(io::Error::new(io::ErrorKind::InvalidData, motivo));
    }
    Ok(bienvenida)
}
