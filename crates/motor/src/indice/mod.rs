//! El índice: columnas compactas, una posición por entrada.

mod arbol;
mod constructor;

pub(crate) use constructor::ConstructorIndice;

use crate::texto_en_bloque::TextoEnBloque;

pub type IdEntrada = u32;

pub(crate) const SIN_PADRE: u32 = u32::MAX;
/// Padre desconocido mientras se arma: la entrada no entra al índice.
pub(crate) const HUERFANA: u32 = u32::MAX - 1;
const SIN_RUTA: u32 = u32::MAX;

/// Índice listo para buscar. Las entradas quedan en orden de ruta (recorrido
/// en preorden con los hijos por nombre), así que el id ya ordena por ruta.
#[derive(Debug)]
pub struct Indice {
    pub(crate) nombres: TextoEnBloque,
    pub(crate) nombres_min: TextoEnBloque,
    pub(crate) padre: Vec<u32>,
    pub(crate) tamano: Vec<u64>,
    pub(crate) modificado: Vec<i64>,
    pub(crate) carpeta: Vec<bool>,
    /// Posición de cada entrada si se ordena todo por nombre.
    pub(crate) rango_nombre: Vec<u32>,
    /// Ruta completa de cada carpeta (las de archivos se arman al vuelo).
    rutas: TextoEnBloque,
    rutas_min: TextoEnBloque,
    ruta_de: Vec<u32>,
    separador: char,
}

/// Lo que una vista necesita para pintar una fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fila<'a> {
    pub nombre: &'a str,
    /// Carpeta que lo contiene; vacío en la raíz de un volumen.
    pub carpeta: &'a str,
    pub es_carpeta: bool,
    pub tamano: u64,
    pub modificado: i64,
}

impl Indice {
    pub fn len(&self) -> usize {
        self.padre.len()
    }

    pub fn is_empty(&self) -> bool {
        self.padre.is_empty()
    }

    pub fn separador(&self) -> char {
        self.separador
    }

    pub fn fila(&self, id: IdEntrada) -> Fila<'_> {
        let i = id as usize;
        Fila {
            nombre: self.nombres.obtener(id),
            carpeta: self.ruta_padre(id, false),
            es_carpeta: self.carpeta[i],
            tamano: self.tamano[i],
            modificado: self.modificado[i],
        }
    }

    pub fn ruta_completa(&self, id: IdEntrada) -> String {
        let mut ruta = String::new();
        self.escribir_ruta(id, false, &mut ruta);
        ruta
    }

    /// Memoria aproximada que ocupan las columnas.
    pub fn bytes_en_memoria(&self) -> usize {
        let n = self.padre.capacity();
        self.nombres.bytes()
            + self.nombres_min.bytes()
            + self.rutas.bytes()
            + self.rutas_min.bytes()
            + n * (size_of::<u32>() * 3 + size_of::<u64>() + size_of::<i64>() + size_of::<bool>())
    }

    pub(crate) fn nombre_en(&self, id: IdEntrada, minusculas: bool) -> &str {
        if minusculas { self.nombres_min.obtener(id) } else { self.nombres.obtener(id) }
    }

    /// Deja en `destino` la ruta completa de la entrada.
    pub(crate) fn escribir_ruta(&self, id: IdEntrada, minusculas: bool, destino: &mut String) {
        destino.clear();
        let base = self.ruta_padre(id, minusculas);
        unir_ruta(base, self.nombre_en(id, minusculas), self.separador, destino);
    }

    fn ruta_padre(&self, id: IdEntrada, minusculas: bool) -> &str {
        let padre = self.padre[id as usize];
        if padre == SIN_PADRE {
            return "";
        }
        let posicion = self.ruta_de[padre as usize];
        debug_assert_ne!(posicion, SIN_RUTA, "el padre siempre es carpeta");
        if minusculas { self.rutas_min.obtener(posicion) } else { self.rutas.obtener(posicion) }
    }
}

/// `base` + separador + `nombre`, sin duplicar el separador (raíz `/`).
pub(crate) fn unir_ruta(base: &str, nombre: &str, separador: char, destino: &mut String) {
    destino.push_str(base);
    if !base.is_empty() && !base.ends_with(separador) {
        destino.push(separador);
    }
    destino.push_str(nombre);
}
