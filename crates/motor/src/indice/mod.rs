//! El índice que se busca: una base grande en columnas compactas, armada de
//! vez en cuando, y una capa pequeña con lo que cambió desde entonces. Así un
//! cambio se ve en milisegundos sin rehacer cientos de miles de entradas.

mod arbol;
mod capa;
#[cfg(test)]
mod constructor;

use std::ops::Range;
use std::sync::Arc;

pub(crate) use arbol::{Crudas, armar};
pub(crate) use capa::{Capa, ConstructorCapa, RutaEnCapa};
#[cfg(test)]
pub(crate) use constructor::ConstructorIndice;

use crate::texto_en_bloque::TextoEnBloque;

pub type IdEntrada = u32;

pub(crate) const SIN_PADRE: u32 = u32::MAX;
/// Padre desconocido mientras se arma: la entrada no entra al índice.
pub(crate) const HUERFANA: u32 = u32::MAX - 1;
/// La carpeta de una entrada que no está en ninguna (la raíz de un volumen).
pub(crate) const SIN_CARPETA: u64 = u64::MAX;

/// Lo que la búsqueda necesita leer de una entrada, venga de la base o de
/// la capa de cambios.
pub(crate) trait Entradas: Sync {
    /// Tal cual: las minúsculas se sacan al vuelo (ver `minusculas`).
    fn nombre(&self, id: IdEntrada) -> &str;
    /// Qué carpeta la contiene, como un número: dos entradas con el mismo
    /// número están en la misma carpeta ([`SIN_CARPETA`] en las raíces).
    fn carpeta_de(&self, id: IdEntrada) -> u64;
    /// Deja en `destino` la ruta de la carpeta que la contiene.
    fn escribir_carpeta(&self, id: IdEntrada, destino: &mut String);
    fn separador(&self) -> char;
    /// Deja en `destino` la ruta completa de la entrada.
    fn escribir_ruta(&self, id: IdEntrada, destino: &mut String) {
        self.escribir_carpeta(id, destino);
        juntar(destino, self.nombre(id), self.separador());
    }
    fn tamano(&self, id: IdEntrada) -> u64;
    fn modificado(&self, id: IdEntrada) -> i64;
    fn es_carpeta(&self, id: IdEntrada) -> bool;
}

/// Lo que una vista necesita para pintar una fila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila<'a> {
    pub nombre: &'a str,
    /// Carpeta que lo contiene; vacío en la raíz de un volumen. Se arma al
    /// pedir la fila: el índice no guarda rutas.
    pub carpeta: String,
    pub es_carpeta: bool,
    pub tamano: u64,
    pub modificado: i64,
}

/// Índice listo para buscar: la base más los cambios que llegaron después.
/// Los ids de la base van primero; los de la capa siguen a partir de
/// `base.len()`. Lo que la capa reemplazó de la base ya no aparece.
#[derive(Debug)]
pub struct Indice {
    pub(crate) base: Arc<Base>,
    pub(crate) capa: Capa,
}

impl Indice {
    pub(crate) fn nuevo(base: Arc<Base>, capa: Capa) -> Self {
        Self { base, capa }
    }

    /// Entradas que se pueden encontrar.
    pub fn len(&self) -> usize {
        self.base.len() - self.capa.cuantos_quitados() + self.capa.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn separador(&self) -> char {
        self.base.separador
    }

    /// Todas las entradas que se pueden encontrar: las de la base en orden de
    /// ruta y luego las que cambiaron.
    pub fn ids(&self) -> impl Iterator<Item = IdEntrada> + '_ {
        let de_base = (0..self.base.len() as IdEntrada).filter(|&id| !self.capa.quitado(id));
        de_base.chain(self.capa_ids())
    }

    /// Cuántas entradas se ven a través de la capa de cambios. Cuando son
    /// muchas conviene rearmar la base entera.
    pub fn cambios_encima(&self) -> usize {
        self.capa.len() + self.capa.cuantos_quitados()
    }

    pub fn fila(&self, id: IdEntrada) -> Fila<'_> {
        match self.en_capa(id) {
            Some(j) => self.capa.fila(j),
            None => self.base.fila(id),
        }
    }

    pub fn ruta_completa(&self, id: IdEntrada) -> String {
        let mut ruta = String::new();
        self.escribir_ruta(id, &mut ruta);
        ruta
    }

    /// Memoria aproximada que ocupan las columnas.
    pub fn bytes_en_memoria(&self) -> usize {
        self.base.bytes_en_memoria() + self.capa.bytes_en_memoria()
    }

    /// Posición en la capa, si el id es de ella.
    pub(crate) fn en_capa(&self, id: IdEntrada) -> Option<IdEntrada> {
        id.checked_sub(self.base.len() as IdEntrada)
    }

    pub(crate) fn capa_ids(&self) -> Range<IdEntrada> {
        let inicio = self.base.len() as IdEntrada;
        inicio..inicio + self.capa.len() as IdEntrada
    }

    /// Ruta completa partida en sus nombres, desde la raíz del volumen.
    /// Compararlas con `comparar_nombres` da el mismo orden que la base.
    pub(crate) fn partes_de_ruta(&self, id: IdEntrada) -> Vec<&str> {
        match self.en_capa(id) {
            Some(j) => self.capa.partes_de_ruta(j),
            None => self.base.partes_de_ruta(id),
        }
    }
}

impl Entradas for Indice {
    fn nombre(&self, id: IdEntrada) -> &str {
        match self.en_capa(id) {
            Some(j) => self.capa.nombre(j),
            None => self.base.nombre(id),
        }
    }

    fn carpeta_de(&self, id: IdEntrada) -> u64 {
        self.en_capa(id).map_or_else(|| self.base.carpeta_de(id), |j| self.capa.carpeta_de(j))
    }

    fn escribir_carpeta(&self, id: IdEntrada, destino: &mut String) {
        match self.en_capa(id) {
            Some(j) => self.capa.escribir_carpeta(j, destino),
            None => self.base.escribir_carpeta(id, destino),
        }
    }

    fn separador(&self) -> char {
        self.base.separador
    }

    fn tamano(&self, id: IdEntrada) -> u64 {
        self.en_capa(id).map_or_else(|| self.base.tamano(id), |j| self.capa.tamano(j))
    }

    fn modificado(&self, id: IdEntrada) -> i64 {
        self.en_capa(id).map_or_else(|| self.base.modificado(id), |j| self.capa.modificado(j))
    }

    fn es_carpeta(&self, id: IdEntrada) -> bool {
        self.en_capa(id).map_or_else(|| self.base.es_carpeta(id), |j| self.capa.es_carpeta(j))
    }
}

/// La parte grande del índice. Las entradas quedan en orden de ruta
/// (recorrido en preorden con los hijos por nombre), así que el id ya ordena
/// por ruta y el contenido de una carpeta es un tramo seguido.
#[derive(Debug)]
pub(crate) struct Base {
    pub(crate) nombres: TextoEnBloque,
    pub(crate) padre: Vec<u32>,
    pub(crate) tamano: Vec<u64>,
    pub(crate) modificado: Vec<i64>,
    pub(crate) carpeta: Vec<bool>,
    /// Posición de cada entrada si se ordena todo por nombre.
    pub(crate) rango_nombre: Vec<u32>,
    /// Clave de la fuente de cada entrada, para ubicarla en el catálogo.
    pub(crate) clave: Vec<u64>,
    /// Id de la raíz de cada volumen, en el orden del catálogo.
    pub(crate) raiz_de_volumen: Vec<u32>,
    /// Sin rutas guardadas: se arman al vuelo subiendo por `padre`.
    separador: char,
}

impl Base {
    pub fn len(&self) -> usize {
        self.padre.len()
    }

    pub fn fila(&self, id: IdEntrada) -> Fila<'_> {
        let i = id as usize;
        let mut carpeta = String::new();
        self.escribir_carpeta(id, &mut carpeta);
        Fila {
            nombre: self.nombres.obtener(id),
            carpeta,
            es_carpeta: self.carpeta[i],
            tamano: self.tamano[i],
            modificado: self.modificado[i],
        }
    }

    pub fn bytes_en_memoria(&self) -> usize {
        let n = self.padre.capacity();
        self.nombres.bytes() + n * (size_of::<u32>() * 2 + size_of::<u64>() * 2 + size_of::<i64>() + size_of::<bool>())
    }

    /// La entrada y todo lo que contiene: en preorden es un tramo seguido que
    /// termina en la primera entrada cuyo padre queda antes de `id`.
    pub fn subarbol(&self, id: IdEntrada) -> Range<IdEntrada> {
        let dentro = |j: &usize| self.padre[*j] != SIN_PADRE && self.padre[*j] >= id;
        let fin = (id as usize + 1..self.len()).find(|j| !dentro(j)).unwrap_or(self.len());
        id..fin as IdEntrada
    }

    fn partes_de_ruta(&self, id: IdEntrada) -> Vec<&str> {
        let mut partes = Vec::new();
        let mut actual = id;
        loop {
            partes.push(self.nombres.obtener(actual));
            match self.padre[actual as usize] {
                SIN_PADRE => break,
                padre => actual = padre,
            }
        }
        partes.reverse();
        partes
    }

    /// Agrega a `destino` la ruta de `id`: primero la de su padre.
    fn agregar_ruta(&self, id: IdEntrada, destino: &mut String) {
        let padre = self.padre[id as usize];
        if padre != SIN_PADRE {
            self.agregar_ruta(padre, destino);
        }
        juntar(destino, self.nombres.obtener(id), self.separador);
    }
}

impl Entradas for Base {
    fn nombre(&self, id: IdEntrada) -> &str {
        self.nombres.obtener(id)
    }

    fn carpeta_de(&self, id: IdEntrada) -> u64 {
        match self.padre[id as usize] {
            SIN_PADRE => SIN_CARPETA,
            padre => u64::from(padre),
        }
    }

    fn escribir_carpeta(&self, id: IdEntrada, destino: &mut String) {
        destino.clear();
        let padre = self.padre[id as usize];
        if padre != SIN_PADRE {
            self.agregar_ruta(padre, destino);
        }
    }

    fn separador(&self) -> char {
        self.separador
    }

    fn tamano(&self, id: IdEntrada) -> u64 {
        self.tamano[id as usize]
    }

    fn modificado(&self, id: IdEntrada) -> i64 {
        self.modificado[id as usize]
    }

    fn es_carpeta(&self, id: IdEntrada) -> bool {
        self.carpeta[id as usize]
    }
}

/// `base` + separador + `nombre`, sin duplicar el separador (raíz `/`).
pub(crate) fn unir_ruta(base: &str, nombre: &str, separador: char, destino: &mut String) {
    destino.push_str(base);
    juntar(destino, nombre, separador);
}

/// Agrega `nombre` a la ruta que ya está en `destino`, con separador si hace falta.
pub(crate) fn juntar(destino: &mut String, nombre: &str, separador: char) {
    if !destino.is_empty() && !destino.ends_with(separador) {
        destino.push(separador);
    }
    destino.push_str(nombre);
}
