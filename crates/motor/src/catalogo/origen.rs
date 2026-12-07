//! De dónde sale la base nueva: lo que no cambió se lee de la base anterior
//! y lo que cambió, del catálogo. Nada se copia antes a otras columnas: la
//! base nueva es la única copia que se agrega mientras se arma.

use rustc_hash::FxHashMap;

use super::volumen::{Registro, Volumen};
use crate::excluidas::Excluidas;
use crate::indice::{Base, Crudas, HUERFANA, IdEntrada, SIN_PADRE, armar};

/// En `piezas`, estos bits dicen de dónde sale (el resto es su número); sin
/// ninguno, es un id de la base anterior.
const CAMBIO: u32 = 1 << 31;
const RAIZ: u32 = 1 << 30;
const NUMERO: u32 = RAIZ - 1;

/// Cada posición es una pieza de 4 bytes que apunta a donde ya está la entrada.
struct Origen<'a> {
    vieja: Option<&'a Base>,
    piezas: Vec<u32>,
    padres: Vec<u32>,
    cambios: Vec<(u64, &'a Registro)>,
    raices: Vec<(&'a str, u64)>,
}

enum Pieza<'a> {
    Base(&'a Base, IdEntrada),
    Cambio(u64, &'a Registro),
    Raiz(&'a str, u64),
}

/// Arma la base con lo que hay ahora en los volúmenes.
pub(super) fn armar_base(vieja: Option<&Base>, volumenes: &[Volumen], separador: char, excluidas: &Excluidas) -> Base {
    let mut origen = Origen { vieja, piezas: Vec::new(), padres: Vec::new(), cambios: Vec::new(), raices: Vec::new() };
    // Para cada id de la base anterior que sigue igual, su posición aquí.
    let mut posicion_de = vieja.map_or_else(Vec::new, |b| vec![HUERFANA; b.len()]);
    let raices: Vec<u32> = volumenes.iter().map(|v| origen.poner_volumen(v, &mut posicion_de)).collect();
    drop(posicion_de);
    let padres = std::mem::take(&mut origen.padres);
    armar(&origen, &padres, &raices, separador, excluidas)
}

impl<'a> Origen<'a> {
    fn agregar(&mut self, pieza: u32, padre: u32) -> u32 {
        self.piezas.push(pieza);
        self.padres.push(padre);
        (self.piezas.len() - 1) as u32
    }

    /// Pone la raíz, lo que sigue igual en la base anterior y los cambios;
    /// luego dice el padre de cada uno. Devuelve la posición de la raíz.
    fn poner_volumen(&mut self, v: &'a Volumen, posicion_de: &mut [u32]) -> u32 {
        self.raices.push((&v.raiz, v.clave_raiz));
        // Una unidad desconectada deja su raíz huérfana: no entra, y las
        // demás conservan su lugar.
        let padre = if v.fuera { HUERFANA } else { SIN_PADRE };
        let raiz = self.agregar((self.raices.len() - 1) as u32 | RAIZ, padre);
        if v.fuera {
            return raiz;
        }
        let desde = self.piezas.len();
        self.poner_lo_que_sigue_igual(v, posicion_de);
        let de_cambios = self.poner_cambios(v);
        let ubicar = Ubicar { v, raiz, base: self.vieja.zip(v.raiz_en_base), de_cambios, posicion_de };
        for posicion in desde..self.piezas.len() {
            self.padres[posicion] = ubicar.padre_de(self.pieza(posicion as u32));
        }
        raiz
    }

    fn poner_lo_que_sigue_igual(&mut self, v: &Volumen, posicion_de: &mut [u32]) {
        let Some((b, raiz_vieja)) = self.vieja.zip(v.raiz_en_base) else { return };
        for id in b.subarbol(raiz_vieja).skip(1) {
            if !v.cambios.contains_key(&b.clave[id as usize]) {
                posicion_de[id as usize] = self.agregar(id, HUERFANA);
            }
        }
    }

    /// Devuelve la posición de cada cambio por su clave.
    fn poner_cambios(&mut self, v: &'a Volumen) -> FxHashMap<u64, u32> {
        let mut de_cambios = FxHashMap::default();
        for (&clave, registro) in &v.cambios {
            let Some(r) = registro else { continue };
            self.cambios.push((clave, r));
            de_cambios.insert(clave, self.agregar((self.cambios.len() - 1) as u32 | CAMBIO, HUERFANA));
        }
        de_cambios
    }

    fn pieza(&self, i: u32) -> Pieza<'a> {
        let pieza = self.piezas[i as usize];
        let numero = (pieza & NUMERO) as usize;
        if pieza & CAMBIO != 0 {
            let (clave, r) = self.cambios[numero];
            Pieza::Cambio(clave, r)
        } else if pieza & RAIZ != 0 {
            let (raiz, clave) = self.raices[numero];
            Pieza::Raiz(raiz, clave)
        } else {
            let base = self.vieja.expect("una pieza sin marca viene de la base anterior");
            Pieza::Base(base, pieza)
        }
    }
}

/// Lo que hace falta para decir dónde quedó el padre de cada pieza de un volumen.
struct Ubicar<'v> {
    v: &'v Volumen,
    raiz: u32,
    base: Option<(&'v Base, IdEntrada)>,
    de_cambios: FxHashMap<u64, u32>,
    posicion_de: &'v [u32],
}

impl Ubicar<'_> {
    fn padre_de(&self, pieza: Pieza) -> u32 {
        match pieza {
            Pieza::Base(b, id) => self.padre_en_base(b, b.padre[id as usize]),
            Pieza::Cambio(_, r) => self.por_clave(r.padre),
            Pieza::Raiz(..) => SIN_PADRE,
        }
    }

    /// `p` es el padre en la base anterior: si siguió igual, está en `posicion_de`.
    fn padre_en_base(&self, b: &Base, p: IdEntrada) -> u32 {
        if Some(p) == self.v.raiz_en_base {
            return self.raiz;
        }
        match self.posicion_de[p as usize] {
            HUERFANA => self.por_clave(b.clave[p as usize]),
            directo => directo,
        }
    }

    /// Dónde quedó la carpeta `clave`, o HUERFANA si ya no existe.
    fn por_clave(&self, clave: u64) -> u32 {
        if clave == self.v.clave_raiz {
            return self.raiz;
        }
        if let Some(&p) = self.de_cambios.get(&clave) {
            return p;
        }
        if self.v.cambios.contains_key(&clave) {
            return HUERFANA; // se borró
        }
        self.base.and_then(|(b, _)| self.v.en_base(b, clave)).map_or(HUERFANA, |id| self.posicion_de[id as usize])
    }
}

impl Crudas for Origen<'_> {
    fn cuantas(&self) -> usize {
        self.piezas.len()
    }

    fn nombre(&self, i: u32) -> &str {
        match self.pieza(i) {
            Pieza::Base(b, id) => b.nombres.obtener(id),
            Pieza::Cambio(_, r) => &r.nombre,
            Pieza::Raiz(raiz, _) => raiz,
        }
    }

    fn tamano(&self, i: u32) -> u64 {
        match self.pieza(i) {
            Pieza::Base(b, id) => b.tamano[id as usize],
            Pieza::Cambio(_, r) => r.tamano,
            Pieza::Raiz(..) => 0,
        }
    }

    fn modificado(&self, i: u32) -> i64 {
        match self.pieza(i) {
            Pieza::Base(b, id) => b.modificado[id as usize],
            Pieza::Cambio(_, r) => r.modificado,
            Pieza::Raiz(..) => 0,
        }
    }

    fn carpeta(&self, i: u32) -> bool {
        match self.pieza(i) {
            Pieza::Base(b, id) => b.carpeta[id as usize],
            Pieza::Cambio(_, r) => r.es_carpeta,
            Pieza::Raiz(..) => true,
        }
    }

    fn clave(&self, i: u32) -> u64 {
        match self.pieza(i) {
            Pieza::Base(b, id) => b.clave[id as usize],
            Pieza::Cambio(clave, _) | Pieza::Raiz(_, clave) => clave,
        }
    }
}
