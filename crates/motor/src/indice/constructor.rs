use rustc_hash::FxHashMap;

use super::arbol::{Crudo, armar};
use super::{Base, HUERFANA, SIN_PADRE};
use crate::texto_en_bloque::TextoEnBloque;

/// Junta las entradas de uno o varios volúmenes, en el orden que lleguen, y
/// arma la [`Base`] del índice al final.
pub(crate) struct ConstructorIndice {
    crudo: Crudo,
    clave_padre: Vec<u64>,
    volumen_de: Vec<u16>,
    /// Por volumen: clave de la fuente → posición cruda.
    claves: Vec<FxHashMap<u64, u32>>,
}

impl ConstructorIndice {
    pub fn nuevo(separador: char) -> Self {
        Self { crudo: Crudo::nuevo(separador), clave_padre: Vec::new(), volumen_de: Vec::new(), claves: Vec::new() }
    }

    /// Lo que se agregue después pertenece a este volumen.
    pub fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) {
        let volumen = self.claves.len() as u16;
        let posicion = self.crudo.empujar(clave_raiz, raiz, true, 0, 0);
        self.clave_padre.push(clave_raiz);
        self.volumen_de.push(volumen);
        self.crudo.raices.push(posicion);
        let mut claves = FxHashMap::default();
        claves.insert(clave_raiz, posicion);
        self.claves.push(claves);
    }

    pub fn agregar(
        &mut self,
        clave: u64,
        clave_padre: u64,
        nombre: &str,
        es_carpeta: bool,
        tamano: u64,
        modificado: i64,
    ) {
        let volumen = self.claves.len() - 1;
        let posicion = self.crudo.empujar(clave, nombre, es_carpeta, tamano, modificado);
        self.clave_padre.push(clave_padre);
        self.volumen_de.push(volumen as u16);
        self.claves[volumen].insert(clave, posicion);
    }

    pub fn finalizar(self) -> Base {
        let padres = self.resolver_padres();
        armar(self.crudo, padres)
    }

    /// Traduce la clave del padre a posición cruda. Sin padre conocido queda
    /// huérfana y no entra al índice.
    fn resolver_padres(&self) -> Vec<u32> {
        let mut padres: Vec<u32> = (0..self.clave_padre.len())
            .map(|i| {
                let volumen = self.volumen_de[i] as usize;
                self.claves[volumen].get(&self.clave_padre[i]).copied().unwrap_or(HUERFANA)
            })
            .collect();
        for &raiz in &self.crudo.raices {
            padres[raiz as usize] = SIN_PADRE;
        }
        padres
    }
}

impl Crudo {
    fn nuevo(separador: char) -> Self {
        Self {
            separador,
            nombres: TextoEnBloque::default(),
            nombres_min: TextoEnBloque::default(),
            tamano: Vec::new(),
            modificado: Vec::new(),
            carpeta: Vec::new(),
            clave: Vec::new(),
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
