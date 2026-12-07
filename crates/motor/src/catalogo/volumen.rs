//! Lo que hay en un volumen. Una sola copia: lo que ya está en la base se lee
//! de ella; aquí solo queda lo que cambió desde que se armó (y, antes de
//! armarla por primera vez, todo lo que entregó la fuente).

use rustc_hash::FxHashMap;

use super::cambios::Tocado;
use crate::indice::{Base, IdEntrada};

/// Lo que no está en la base.
pub(super) const NO_EN_BASE: u32 = u32::MAX;

#[derive(Clone)]
pub(super) struct Volumen {
    pub raiz: String,
    pub clave_raiz: u64,
    /// Hasta dónde ya están aplicados los cambios de la fuente.
    pub marca: Option<Box<[u8]>>,
    /// Su raíz en la base, si la base tiene este volumen al día.
    pub raiz_en_base: Option<IdEntrada>,
    /// Sus ids de la base ordenados por clave, para encontrarlos sin otra
    /// tabla del tamaño del disco (4 bytes por entrada).
    pub por_clave: Vec<IdEntrada>,
    /// Lo que cambió desde la base: `None` es que se borró.
    pub cambios: FxHashMap<u64, Option<Registro>>,
    /// La unidad se desconectó: no entra al índice ni se guarda.
    pub fuera: bool,
}

#[derive(Clone)]
pub(super) struct Registro {
    pub padre: u64,
    pub nombre: Box<str>,
    pub es_carpeta: bool,
    pub tamano: u64,
    pub modificado: i64,
    /// La entrada de la base que reemplaza, o [`NO_EN_BASE`].
    pub id_base: u32,
}

/// Una entrada como está ahora, venga de la base o de los cambios.
#[derive(Clone, Copy)]
pub(super) struct Vista<'a> {
    pub padre: u64,
    pub nombre: &'a str,
    pub es_carpeta: bool,
    /// El de la fuente: 0 en carpetas.
    pub tamano: u64,
    pub modificado: i64,
    pub id_base: u32,
}

impl<'a> Vista<'a> {
    fn de_registro(r: &'a Registro) -> Self {
        Self {
            padre: r.padre,
            nombre: &r.nombre,
            es_carpeta: r.es_carpeta,
            tamano: r.tamano,
            modificado: r.modificado,
            id_base: r.id_base,
        }
    }

    fn de_base(base: &'a Base, id: IdEntrada) -> Self {
        let i = id as usize;
        let es_carpeta = base.carpeta[i];
        Self {
            padre: base.clave[base.padre[i] as usize],
            nombre: base.nombres.obtener(id),
            es_carpeta,
            tamano: if es_carpeta { 0 } else { base.tamano[i] },
            modificado: base.modificado[i],
            id_base: id,
        }
    }
}

impl Volumen {
    pub fn nuevo(raiz: &str, clave_raiz: u64) -> Self {
        Self {
            raiz: raiz.to_string(),
            clave_raiz,
            marca: None,
            raiz_en_base: None,
            por_clave: Vec::new(),
            cambios: FxHashMap::default(),
            fuera: false,
        }
    }

    /// Su id en la base, si está ahí.
    pub fn en_base(&self, base: &Base, clave: u64) -> Option<IdEntrada> {
        let i = self.por_clave.binary_search_by_key(&clave, |&id| base.clave[id as usize]).ok()?;
        Some(self.por_clave[i])
    }

    /// La entrada como está ahora, o `None` si no existe.
    pub fn ver<'a>(&'a self, base: Option<&'a Base>, clave: u64) -> Option<Vista<'a>> {
        match self.cambios.get(&clave) {
            Some(registro) => registro.as_ref().map(Vista::de_registro),
            None => base.and_then(|base| Some(Vista::de_base(base, self.en_base(base, clave)?))),
        }
    }

    /// Devuelve qué entrada de la base deja de valer, si había una.
    pub fn poner(&mut self, base: Option<&Base>, e: flashfind_dominio::EntradaNueva) -> Option<Tocado> {
        if e.clave == self.clave_raiz {
            return None;
        }
        let previo = self.ver(base, e.clave);
        let id_base = previo.map_or(NO_EN_BASE, |p| p.id_base);
        // Si una carpeta cambia de nombre o de lugar, cambia la ruta de todo
        // lo que contiene; si solo cambió su fecha, no.
        let subarbol =
            previo.is_some_and(|p| p.es_carpeta && (p.padre != e.clave_padre || p.nombre != e.nombre || !e.es_carpeta));
        let registro = Registro {
            padre: e.clave_padre,
            nombre: e.nombre.into_boxed_str(),
            es_carpeta: e.es_carpeta,
            tamano: if e.es_carpeta { 0 } else { e.tamano },
            modificado: e.modificado,
            id_base,
        };
        self.cambios.insert(e.clave, Some(registro));
        Some(Tocado { volumen: 0, clave: e.clave, id_base, subarbol })
    }

    pub fn quitar(&mut self, base: Option<&Base>, clave: u64) -> Option<Tocado> {
        let previo = self.ver(base, clave)?;
        let tocado = Tocado { volumen: 0, clave, id_base: previo.id_base, subarbol: previo.es_carpeta };
        // Lo que está en la base se tapa; lo que solo estaba en los cambios se olvida.
        if base.is_some_and(|b| self.en_base(b, clave).is_some()) {
            self.cambios.insert(clave, None);
        } else {
            self.cambios.remove(&clave);
        }
        Some(tocado)
    }

    /// Todas las claves que existen ahora.
    pub fn claves<'a>(&'a self, base: Option<&'a Base>) -> impl Iterator<Item = u64> + 'a {
        let de_base = base
            .into_iter()
            .flat_map(|b| self.por_clave.iter().map(|&id| b.clave[id as usize]))
            .filter(|clave| !matches!(self.cambios.get(clave), Some(None)));
        let nuevas = self
            .cambios
            .iter()
            .filter(move |&(&clave, r)| r.is_some() && !base.is_some_and(|b| self.en_base(b, clave).is_some()))
            .map(|(&clave, _)| clave);
        de_base.chain(nuevas)
    }

    pub fn cuantas(&self, base: Option<&Base>) -> usize {
        self.claves(base).count()
    }

    /// Lo que la base nueva tiene de este volumen: sus ids por clave, y los
    /// cambios ya quedaron dentro.
    pub fn quedarse_con_lo_de(&mut self, base: &Base, raiz: IdEntrada) {
        let mut ids = std::mem::take(&mut self.por_clave);
        ids.clear();
        ids.extend(base.subarbol(raiz).skip(1));
        ids.sort_unstable_by_key(|&id| base.clave[id as usize]);
        ids.shrink_to_fit();
        self.por_clave = ids;
        self.raiz_en_base = Some(raiz);
        self.cambios = FxHashMap::default();
    }
}
