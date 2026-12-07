//! Arma la capa de cambios: tapa en la base lo que dejó de valer y trae del
//! catálogo su versión de ahora. Si una carpeta cambió de nombre o de lugar,
//! todo lo que contiene cambia de ruta y también pasa a la capa.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::VolumenId;
use super::volumen::{NO_EN_BASE, Vista, Volumen};
use crate::excluidas::Excluidas;
use crate::indice::{Base, ConstructorCapa, Entradas, IdEntrada, Indice, RutaEnCapa};

/// Ninguna ruta real es tan honda: subir más que esto es un ciclo.
const PROFUNDIDAD_MAXIMA: usize = 16 * 1024;

/// Una entrada que cambió desde que se armó la base.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tocado {
    pub volumen: VolumenId,
    pub clave: u64,
    /// Lo que deja de valer en la base, o [`NO_EN_BASE`] si es nueva.
    pub id_base: IdEntrada,
    /// También cambia la ruta de todo lo que contiene.
    pub subarbol: bool,
}

pub(super) fn armar_capa(
    base: Arc<Base>,
    volumenes: &[Volumen],
    tocados: &mut Vec<Tocado>,
    excluidas: &Excluidas,
) -> Indice {
    compactar(tocados);
    let mut armador = Armador {
        base: &base,
        volumenes,
        excluidas,
        capa: ConstructorCapa::nuevo(base.len(), base.separador()),
        carpetas: FxHashMap::default(),
        ruta: String::new(),
    };
    for (volumen, clave) in armador.tapar(tocados) {
        armador.traer(volumen, clave);
    }
    let capa = armador.capa.finalizar();
    Indice::nuevo(base, capa)
}

/// Lo mismo tocado muchas veces cuenta una sola (un archivo que se escribe
/// a cada rato no hace crecer la lista sin fin).
fn compactar(tocados: &mut Vec<Tocado>) {
    tocados.sort_unstable_by_key(|t| (t.volumen, t.clave, t.id_base, !t.subarbol));
    tocados.dedup_by(|despues, antes| {
        (despues.volumen, despues.clave, despues.id_base) == (antes.volumen, antes.clave, antes.id_base)
    });
}

struct Armador<'a> {
    base: &'a Base,
    volumenes: &'a [Volumen],
    excluidas: &'a Excluidas,
    capa: ConstructorCapa,
    /// Carpetas ya resueltas: dónde quedó su ruta, o `None` si no llega a la raíz.
    carpetas: FxHashMap<(VolumenId, u64), Option<RutaEnCapa>>,
    ruta: String,
}

/// Lo que se sabe de una carpeta al subir hacia la raíz.
enum Paso {
    Llega(RutaEnCapa),
    NoLlega,
    Subir(u64),
}

impl<'a> Armador<'a> {
    /// Tapa en la base lo que cambió y devuelve qué hay que traer del catálogo.
    fn tapar(&mut self, tocados: &[Tocado]) -> Vec<(VolumenId, u64)> {
        let base = self.base;
        let mut candidatos = Vec::with_capacity(tocados.len());
        for t in tocados {
            candidatos.push((t.volumen, t.clave));
            if t.id_base == NO_EN_BASE {
                continue;
            }
            let tramo = if t.subarbol { base.subarbol(t.id_base) } else { t.id_base..t.id_base + 1 };
            for id in tramo {
                self.capa.quitar(id);
                candidatos.push((t.volumen, base.clave[id as usize]));
            }
        }
        candidatos.sort_unstable();
        candidatos.dedup();
        candidatos
    }

    fn vigente_en_base(&self, registro: &Vista) -> bool {
        registro.id_base != NO_EN_BASE && !self.capa.quitado(registro.id_base)
    }

    /// Pone en la capa la versión de ahora, si sigue colgando de la raíz.
    fn traer(&mut self, volumen: VolumenId, clave: u64) {
        let volumenes: &'a [Volumen] = self.volumenes;
        let Some(r) = volumenes[volumen].ver(Some(self.base), clave) else { return };
        if self.vigente_en_base(&r) {
            return;
        }
        let Some(carpeta) = self.carpeta(volumen, r.padre) else { return };
        if self.excluida(carpeta, r.nombre) {
            return;
        }
        // El total de una carpeta se recalcula al rearmar la base; mientras,
        // se queda con el que tenía.
        let tamano = match (r.es_carpeta, r.id_base) {
            (false, _) => r.tamano,
            (true, NO_EN_BASE) => 0,
            (true, id) => self.base.tamano[id as usize],
        };
        self.capa.agregar(r.nombre, carpeta, r.es_carpeta, tamano, r.modificado);
    }

    /// Lo que se creó o cambió dentro de una carpeta excluida no se muestra.
    fn excluida(&mut self, carpeta: RutaEnCapa, nombre: &str) -> bool {
        if self.excluidas.is_empty() {
            return false;
        }
        self.capa.escribir_ruta(carpeta, nombre, &mut self.ruta);
        self.excluidas.tapa(&self.ruta)
    }

    /// La ruta de la carpeta `clave`: sube hasta algo conocido (la raíz, una
    /// carpeta de la base que sigue igual o una ya resuelta) y baja armándola.
    fn carpeta(&mut self, volumen: VolumenId, clave: u64) -> Option<RutaEnCapa> {
        let (base, v): (&'a Base, &'a Volumen) = (self.base, &self.volumenes[volumen]);
        let mut cadena = Vec::new();
        let mut ruta = self.subir(volumen, clave, &mut cadena);
        for &abajo in cadena.iter().rev() {
            // Las de la cadena existen: se vieron al subir.
            let nombre = v.ver(Some(base), abajo).map_or("", |r| r.nombre);
            ruta = ruta.map(|padre| self.capa.ruta_dentro(padre, nombre));
            self.carpetas.insert((volumen, abajo), ruta);
        }
        ruta
    }

    /// Sube desde `actual` hasta algo resuelto; deja en `cadena` las
    /// carpetas que quedan por armar, de abajo hacia arriba.
    fn subir(&mut self, volumen: VolumenId, mut actual: u64, cadena: &mut Vec<u64>) -> Option<RutaEnCapa> {
        loop {
            if let Some(&conocida) = self.carpetas.get(&(volumen, actual)) {
                return conocida;
            }
            let paso = self.paso(volumen, actual);
            if let Paso::Subir(padre) = paso
                && cadena.len() < PROFUNDIDAD_MAXIMA
            {
                cadena.push(actual);
                actual = padre;
                continue;
            }
            let ruta = if let Paso::Llega(ruta) = paso { Some(ruta) } else { None };
            self.carpetas.insert((volumen, actual), ruta);
            return ruta;
        }
    }

    fn paso(&mut self, volumen: VolumenId, clave: u64) -> Paso {
        let v: &'a Volumen = &self.volumenes[volumen];
        if clave == v.clave_raiz {
            return Paso::Llega(self.capa.ruta_conocida(&v.raiz, &v.raiz));
        }
        let Some(r) = v.ver(Some(self.base), clave).filter(|r| r.es_carpeta) else { return Paso::NoLlega };
        if !self.vigente_en_base(&r) {
            return Paso::Subir(r.padre);
        }
        self.base.escribir_ruta(r.id_base, &mut self.ruta);
        Paso::Llega(self.capa.ruta_conocida(&self.ruta, &v.raiz))
    }
}

#[cfg(test)]
mod pruebas;
