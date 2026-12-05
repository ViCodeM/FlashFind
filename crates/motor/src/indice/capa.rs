//! La capa de cambios: lo que cambió desde que se armó la base. Tapa las
//! entradas viejas de la base y trae su versión nueva, con la carpeta que las
//! contiene ya escrita. Es pequeña, así que armarla toma milisegundos.

use super::{Entradas, Fila, IdEntrada, unir_ruta};
use crate::texto_en_bloque::TextoEnBloque;

#[derive(Debug, Default)]
pub(crate) struct Capa {
    /// Un bit por entrada de la base: encendido si ya no vale.
    quitados: Vec<u64>,
    cuantos_quitados: usize,
    nombres: TextoEnBloque,
    nombres_min: TextoEnBloque,
    /// Posición en `rutas` de la carpeta que contiene cada entrada.
    carpeta_de: Vec<u32>,
    tamano: Vec<u64>,
    modificado: Vec<i64>,
    es_carpeta: Vec<bool>,
    rutas: TextoEnBloque,
    rutas_min: TextoEnBloque,
    /// Por ruta: cuánto mide la raíz del volumen, tal cual y en minúsculas.
    largo_raiz: Vec<(u32, u32)>,
    separador: char,
}

impl Capa {
    pub fn vacia(separador: char) -> Self {
        Self { separador, ..Self::default() }
    }

    pub fn len(&self) -> usize {
        self.carpeta_de.len()
    }

    pub fn cuantos_quitados(&self) -> usize {
        self.cuantos_quitados
    }

    /// ¿La entrada `id` de la base quedó tapada por un cambio?
    pub fn quitado(&self, id: IdEntrada) -> bool {
        self.quitados.get(id as usize / 64).is_some_and(|palabra| palabra & (1 << (id % 64)) != 0)
    }

    pub fn fila(&self, j: IdEntrada) -> Fila<'_> {
        let i = j as usize;
        Fila {
            nombre: self.nombres.obtener(j),
            carpeta: self.rutas.obtener(self.carpeta_de[i]),
            es_carpeta: self.es_carpeta[i],
            tamano: self.tamano[i],
            modificado: self.modificado[i],
        }
    }

    pub fn bytes_en_memoria(&self) -> usize {
        self.quitados.capacity() * size_of::<u64>()
            + self.nombres.bytes()
            + self.nombres_min.bytes()
            + self.rutas.bytes()
            + self.rutas_min.bytes()
            + self.carpeta_de.capacity() * (size_of::<u32>() + size_of::<u64>() + size_of::<i64>() + 1)
            + self.largo_raiz.capacity() * size_of::<(u32, u32)>()
    }

    /// La raíz del volumen como una sola parte y luego cada nombre.
    pub fn partes_de_ruta(&self, j: IdEntrada) -> Vec<(&str, &str)> {
        let posicion = self.carpeta_de[j as usize];
        let (raiz, raiz_min) = self.largo_raiz[posicion as usize];
        let ruta = self.rutas.obtener(posicion);
        let ruta_min = self.rutas_min.obtener(posicion);
        let mut todas = vec![(&ruta_min[..raiz_min as usize], &ruta[..raiz as usize])];
        let resto_min = partes_sin_vacias(&ruta_min[raiz_min as usize..], self.separador);
        todas.extend(resto_min.into_iter().zip(partes_sin_vacias(&ruta[raiz as usize..], self.separador)));
        todas.push((self.nombres_min.obtener(j), self.nombres.obtener(j)));
        todas
    }
}

fn partes_sin_vacias(texto: &str, separador: char) -> Vec<&str> {
    texto.split(separador).filter(|parte| !parte.is_empty()).collect()
}

impl Entradas for Capa {
    fn nombre_en(&self, j: IdEntrada, minusculas: bool) -> &str {
        if minusculas { self.nombres_min.obtener(j) } else { self.nombres.obtener(j) }
    }

    fn escribir_ruta(&self, j: IdEntrada, minusculas: bool, destino: &mut String) {
        destino.clear();
        let posicion = self.carpeta_de[j as usize];
        let carpeta = if minusculas { self.rutas_min.obtener(posicion) } else { self.rutas.obtener(posicion) };
        unir_ruta(carpeta, self.nombre_en(j, minusculas), self.separador, destino);
    }

    fn tamano(&self, j: IdEntrada) -> u64 {
        self.tamano[j as usize]
    }

    fn modificado(&self, j: IdEntrada) -> i64 {
        self.modificado[j as usize]
    }

    fn es_carpeta(&self, j: IdEntrada) -> bool {
        self.es_carpeta[j as usize]
    }
}

/// Arma una capa sobre una base de `largo_base` entradas.
pub(crate) struct ConstructorCapa {
    capa: Capa,
    ruta: String,
    ruta_min: String,
}

/// Una carpeta ya escrita en la capa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RutaEnCapa(u32);

impl ConstructorCapa {
    pub fn nuevo(largo_base: usize, separador: char) -> Self {
        let mut capa = Capa::vacia(separador);
        capa.quitados = vec![0; largo_base.div_ceil(64)];
        Self { capa, ruta: String::new(), ruta_min: String::new() }
    }

    pub fn quitado(&self, id: IdEntrada) -> bool {
        self.capa.quitado(id)
    }

    /// Tapa la entrada `id` de la base.
    pub fn quitar(&mut self, id: IdEntrada) {
        let bit = 1 << (id % 64);
        let palabra = &mut self.capa.quitados[id as usize / 64];
        if *palabra & bit == 0 {
            *palabra |= bit;
            self.capa.cuantos_quitados += 1;
        }
    }

    /// La raíz de un volumen, o una carpeta de la base que sigue igual.
    /// `raiz` es el nombre de la raíz del volumen al que pertenece.
    pub fn ruta_conocida(&mut self, ruta: &str, ruta_min: &str, raiz: &str) -> RutaEnCapa {
        let largo = (raiz.len() as u32, raiz.to_lowercase().len() as u32);
        self.guardar_ruta(ruta.to_string(), ruta_min.to_string(), largo)
    }

    /// La carpeta `nombre` dentro de otra que ya está en la capa.
    pub fn ruta_dentro(&mut self, padre: RutaEnCapa, nombre: &str) -> RutaEnCapa {
        let capa = &self.capa;
        let (mut ruta, mut ruta_min) = (std::mem::take(&mut self.ruta), std::mem::take(&mut self.ruta_min));
        ruta.clear();
        ruta_min.clear();
        unir_ruta(capa.rutas.obtener(padre.0), nombre, capa.separador, &mut ruta);
        unir_ruta(capa.rutas_min.obtener(padre.0), &nombre.to_lowercase(), capa.separador, &mut ruta_min);
        let largo = capa.largo_raiz[padre.0 as usize];
        self.guardar_ruta(ruta, ruta_min, largo)
    }

    fn guardar_ruta(&mut self, ruta: String, ruta_min: String, largo_raiz: (u32, u32)) -> RutaEnCapa {
        let posicion = self.capa.rutas.agregar(&ruta);
        self.capa.rutas_min.agregar(&ruta_min);
        self.capa.largo_raiz.push(largo_raiz);
        (self.ruta, self.ruta_min) = (ruta, ruta_min);
        RutaEnCapa(posicion)
    }

    pub fn agregar(&mut self, nombre: &str, carpeta: RutaEnCapa, es_carpeta: bool, tamano: u64, modificado: i64) {
        self.capa.nombres.agregar(nombre);
        self.capa.nombres_min.agregar(&nombre.to_lowercase());
        self.capa.carpeta_de.push(carpeta.0);
        self.capa.es_carpeta.push(es_carpeta);
        self.capa.tamano.push(tamano);
        self.capa.modificado.push(modificado);
    }

    pub fn finalizar(self) -> Capa {
        self.capa
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quitar_cuenta_cada_entrada_una_vez() {
        let mut c = ConstructorCapa::nuevo(130, '\\');
        c.quitar(3);
        c.quitar(3);
        c.quitar(129);
        let capa = c.finalizar();
        assert_eq!(capa.cuantos_quitados(), 2);
        assert!(capa.quitado(3) && capa.quitado(129) && !capa.quitado(4));
        assert!(!Capa::vacia('\\').quitado(3), "una capa vacía no tapa nada");
    }

    #[test]
    fn arma_rutas_dentro_de_lo_conocido() {
        let mut c = ConstructorCapa::nuevo(0, '\\');
        let raiz = c.ruta_conocida("C:", "c:", "C:");
        let nueva = c.ruta_dentro(raiz, "Nueva Carpeta");
        c.agregar("Año.TXT", nueva, false, 5, 0);
        let capa = c.finalizar();
        let mut ruta = String::new();
        capa.escribir_ruta(0, true, &mut ruta);
        assert_eq!(ruta, r"c:\nueva carpeta\año.txt");
        assert_eq!(capa.fila(0).carpeta, r"C:\Nueva Carpeta");
        assert_eq!(capa.partes_de_ruta(0), [("c:", "C:"), ("nueva carpeta", "Nueva Carpeta"), ("año.txt", "Año.TXT")]);
    }

    #[test]
    fn la_raiz_slash_es_una_sola_parte() {
        let mut c = ConstructorCapa::nuevo(0, '/');
        let raiz = c.ruta_conocida("/", "/", "/");
        let home = c.ruta_dentro(raiz, "home");
        c.agregar("x", home, false, 0, 0);
        assert_eq!(c.finalizar().partes_de_ruta(0), [("/", "/"), ("home", "home"), ("x", "x")]);
    }
}
