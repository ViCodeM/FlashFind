/// Una entrada (archivo o carpeta) tal como la entrega una fuente.
///
/// `clave` y `clave_padre` son identificadores propios de la fuente (número de
/// registro de la MFT, contador del recorrido…). El motor las traduce a sus
/// propios índices; no tienen que llegar en orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaNueva {
    pub clave: u64,
    pub clave_padre: u64,
    pub nombre: String,
    pub es_carpeta: bool,
    /// Bytes. En carpetas la fuente manda 0: el motor suma su contenido.
    pub tamano: u64,
    /// Última modificación, segundos Unix en UTC.
    pub modificado: i64,
}
