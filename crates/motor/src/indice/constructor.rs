use super::arbol::{Crudo, armar};
use super::{Base, HUERFANA, SIN_PADRE};
use crate::texto_en_bloque::TextoEnBloque;

/// Junta las entradas de uno o varios volúmenes, en el orden que lleguen, y
/// arma la [`Base`] del índice al final. Quien agrega conoce las posiciones:
/// primero agrega todo y luego dice el padre de cada una
/// ([`ConstructorIndice::poner_padre`]); así no hace falta otra tabla de
/// claves del tamaño de todo el disco.
pub(crate) struct ConstructorIndice {
    crudo: Crudo,
    padres: Vec<u32>,
}

impl ConstructorIndice {
    /// `entradas` y `bytes_de_nombres` reservan de una vez (sin crecer al doble).
    pub fn con_capacidad(separador: char, entradas: usize, bytes_de_nombres: usize) -> Self {
        Self { crudo: Crudo::nuevo(separador, entradas, bytes_de_nombres), padres: Vec::with_capacity(entradas) }
    }

    /// La raíz de un volumen; lo que se agregue después es de él. Devuelve su posición.
    pub fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) -> u32 {
        let posicion = self.agregar(clave_raiz, raiz, true, 0, 0);
        self.padres[posicion as usize] = SIN_PADRE;
        self.crudo.raices.push(posicion);
        posicion
    }

    /// Devuelve la posición; queda huérfana hasta que se diga su padre.
    pub fn agregar(&mut self, clave: u64, nombre: &str, es_carpeta: bool, tamano: u64, modificado: i64) -> u32 {
        self.padres.push(HUERFANA);
        self.crudo.empujar(clave, nombre, es_carpeta, tamano, modificado)
    }

    /// `padre` es una posición que devolvió [`Self::agregar`], o [`HUERFANA`]
    /// si no se conoce (entonces no entra al índice).
    pub fn poner_padre(&mut self, posicion: u32, padre: u32) {
        self.padres[posicion as usize] = padre;
    }

    pub fn finalizar(self) -> Base {
        armar(self.crudo, self.padres)
    }
}

impl Crudo {
    fn nuevo(separador: char, entradas: usize, bytes: usize) -> Self {
        Self {
            separador,
            nombres: TextoEnBloque::con_capacidad(entradas, bytes),
            // Casi siempre mide lo mismo que el nombre (algunas letras cambian de largo).
            nombres_min: TextoEnBloque::con_capacidad(entradas, bytes),
            tamano: Vec::with_capacity(entradas),
            modificado: Vec::with_capacity(entradas),
            carpeta: Vec::with_capacity(entradas),
            clave: Vec::with_capacity(entradas),
            raices: Vec::new(),
        }
    }

    fn empujar(&mut self, clave: u64, nombre: &str, es_carpeta: bool, tamano: u64, modificado: i64) -> u32 {
        let posicion = self.nombres.agregar(nombre);
        self.clave.push(clave);
        self.nombres_min.agregar(&nombre.to_lowercase());
        self.carpeta.push(es_carpeta);
        self.tamano.push(if es_carpeta { 0 } else { tamano });
        self.modificado.push(modificado);
        posicion
    }
}
