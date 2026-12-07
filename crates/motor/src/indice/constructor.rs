//! Para las pruebas: junta entradas sueltas, en el orden que lleguen, y arma
//! la [`Base`] con ellas. El catálogo no lo usa: le pasa lo suyo a
//! [`armar`] sin copiarlo.

use super::arbol::{Crudas, armar};
use super::{Base, HUERFANA, SIN_PADRE};
use crate::texto_en_bloque::TextoEnBloque;

#[derive(Default)]
pub(crate) struct ConstructorIndice {
    separador: char,
    nombres: TextoEnBloque,
    tamano: Vec<u64>,
    modificado: Vec<i64>,
    carpeta: Vec<bool>,
    clave: Vec<u64>,
    padres: Vec<u32>,
    raices: Vec<u32>,
}

impl ConstructorIndice {
    pub fn nuevo(separador: char) -> Self {
        Self { separador, ..Self::default() }
    }

    /// La raíz de un volumen. Devuelve su posición.
    pub fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) -> u32 {
        let posicion = self.agregar(clave_raiz, raiz, true, 0, 0);
        self.padres[posicion as usize] = SIN_PADRE;
        self.raices.push(posicion);
        posicion
    }

    /// Devuelve la posición; queda huérfana hasta que se diga su padre.
    pub fn agregar(&mut self, clave: u64, nombre: &str, es_carpeta: bool, tamano: u64, modificado: i64) -> u32 {
        self.padres.push(HUERFANA);
        self.clave.push(clave);
        self.carpeta.push(es_carpeta);
        self.tamano.push(tamano);
        self.modificado.push(modificado);
        self.nombres.agregar(nombre)
    }

    pub fn poner_padre(&mut self, posicion: u32, padre: u32) {
        self.padres[posicion as usize] = padre;
    }

    pub fn finalizar(self) -> Base {
        armar(&self, &self.padres, &self.raices, self.separador, &Default::default())
    }
}

impl Crudas for ConstructorIndice {
    fn cuantas(&self) -> usize {
        self.padres.len()
    }

    fn nombre(&self, i: u32) -> &str {
        self.nombres.obtener(i)
    }

    fn tamano(&self, i: u32) -> u64 {
        self.tamano[i as usize]
    }

    fn modificado(&self, i: u32) -> i64 {
        self.modificado[i as usize]
    }

    fn carpeta(&self, i: u32) -> bool {
        self.carpeta[i as usize]
    }

    fn clave(&self, i: u32) -> u64 {
        self.clave[i as usize]
    }
}
