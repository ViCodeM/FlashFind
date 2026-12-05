use flashfind_dominio::{EntradaNueva, ErrorFuente, FuenteVolumen};
use rustc_hash::FxHashMap;

use super::arbol::{Crudo, armar};
use super::{HUERFANA, Indice, SIN_PADRE};
use crate::texto_en_bloque::TextoEnBloque;

/// Junta las entradas de una o varias fuentes, en el orden que lleguen, y
/// arma el [`Indice`] al final.
pub struct ConstructorIndice {
    crudo: Crudo,
    clave_padre: Vec<u64>,
    volumen_de: Vec<u16>,
    /// Por volumen: clave de la fuente → posición cruda.
    claves: Vec<FxHashMap<u64, u32>>,
    claves_raiz: Vec<u64>,
}

impl ConstructorIndice {
    /// `separador` es `\` en Windows y `/` en Linux.
    pub fn nuevo(separador: char) -> Self {
        Self {
            crudo: Crudo::nuevo(separador),
            clave_padre: Vec::new(),
            volumen_de: Vec::new(),
            claves: Vec::new(),
            claves_raiz: Vec::new(),
        }
    }

    /// Agrega todo lo que entrega la fuente como un volumen más.
    /// Si la fuente falla, el volumen se descarta entero y el constructor queda
    /// como estaba, listo para probar con otra fuente.
    pub fn cargar(&mut self, fuente: &dyn FuenteVolumen) -> Result<(), ErrorFuente> {
        let antes = self.len();
        self.abrir_volumen(fuente.raiz(), fuente.clave_raiz());
        let resultado = fuente.enumerar(&mut |entrada| self.agregar(entrada));
        if resultado.is_err() {
            self.descartar_volumen(antes);
        }
        resultado
    }

    /// Cantidad de entradas recibidas hasta ahora (raíces incluidas).
    pub fn len(&self) -> usize {
        self.clave_padre.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clave_padre.is_empty()
    }

    pub fn finalizar(self) -> Indice {
        let padres = self.resolver_padres();
        armar(self.crudo, padres)
    }

    fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) {
        let volumen = self.claves.len() as u16;
        let posicion = self.crudo.empujar(raiz, true, 0, 0);
        self.clave_padre.push(clave_raiz);
        self.volumen_de.push(volumen);
        self.crudo.raices.push(posicion);
        let mut claves = FxHashMap::default();
        claves.insert(clave_raiz, posicion);
        self.claves.push(claves);
        self.claves_raiz.push(clave_raiz);
    }

    fn descartar_volumen(&mut self, largo: usize) {
        self.crudo.recortar(largo);
        self.clave_padre.truncate(largo);
        self.volumen_de.truncate(largo);
        self.claves.pop();
        self.claves_raiz.pop();
    }

    fn agregar(&mut self, e: EntradaNueva) {
        let volumen = self.claves.len() - 1;
        if e.clave == self.claves_raiz[volumen] {
            return;
        }
        let posicion = self.crudo.empujar(&e.nombre, e.es_carpeta, e.tamano, e.modificado);
        self.clave_padre.push(e.clave_padre);
        self.volumen_de.push(volumen as u16);
        self.claves[volumen].insert(e.clave, posicion);
    }

    /// Traduce la clave del padre a posición cruda. Sin padre conocido queda
    /// huérfana y no entra al índice.
    fn resolver_padres(&self) -> Vec<u32> {
        let mut padres: Vec<u32> = (0..self.len())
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
            raices: Vec::new(),
        }
    }

    fn empujar(&mut self, nombre: &str, es_carpeta: bool, tamano: u64, modificado: i64) -> u32 {
        let posicion = self.nombres.agregar(nombre);
        self.nombres_min.agregar(&nombre.to_lowercase());
        self.carpeta.push(es_carpeta);
        self.tamano.push(if es_carpeta { 0 } else { tamano });
        self.modificado.push(modificado);
        posicion
    }

    fn recortar(&mut self, largo: usize) {
        self.nombres.recortar(largo);
        self.nombres_min.recortar(largo);
        self.carpeta.truncate(largo);
        self.tamano.truncate(largo);
        self.modificado.truncate(largo);
        self.raices.retain(|&r| (r as usize) < largo);
    }
}
