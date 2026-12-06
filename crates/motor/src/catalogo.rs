//! Catálogo vivo: lo que hay en cada volumen, por clave de la fuente. Recibe
//! altas y bajas en cualquier orden; de él se arma el [`Indice`] de búsqueda.

mod cambios;
mod guardado;

use std::io::{self, Read, Write};
use std::sync::Arc;

use flashfind_dominio::{Cambio, EntradaNueva, ErrorFuente, FuenteVolumen};
use rustc_hash::FxHashMap;

use crate::indice::{Base, Capa, ConstructorIndice, HUERFANA, Indice};
use cambios::Tocado;

pub use guardado::Guardado;

pub type VolumenId = usize;

/// Lo que vale «hay un volumen entero sin guardar».
pub const TODO_SIN_GUARDAR: usize = usize::MAX;

pub struct Catalogo {
    separador: char,
    volumenes: Vec<Volumen>,
    /// Cambios desde la última vez que se guardó. Un volumen leído de cero
    /// cuenta como [`TODO_SIN_GUARDAR`].
    sin_guardar: usize,
    /// La última base armada entera y lo que cambió desde entonces.
    base: Option<Arc<Base>>,
    tocados: Vec<Tocado>,
}

/// Todo lo que entregó una fuente, listo para entrar al catálogo. Se arma
/// sin tocar el catálogo, así varias unidades se leen a la vez.
pub struct Lectura(Volumen);

impl Lectura {
    pub fn entradas(&self) -> usize {
        self.0.entradas.len()
    }

    pub fn raiz(&self) -> &str {
        &self.0.raiz
    }

    /// Hasta dónde llegaba la fuente cuando se guardó. `None` si no se puede retomar.
    pub fn marca(&self) -> Option<&[u8]> {
        self.0.marca.as_deref()
    }

    pub fn claves(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.entradas.keys().copied()
    }
}

struct Volumen {
    raiz: String,
    clave_raiz: u64,
    entradas: FxHashMap<u64, Registro>,
    /// Hasta dónde ya están aplicados los cambios de la fuente.
    marca: Option<Box<[u8]>>,
}

struct Registro {
    padre: u64,
    nombre: Box<str>,
    es_carpeta: bool,
    tamano: u64,
    modificado: i64,
    /// Dónde quedó en la última base, o [`NO_EN_BASE`].
    id_base: u32,
}

const NO_EN_BASE: u32 = u32::MAX;

impl Catalogo {
    /// `separador` es `\` en Windows y `/` en Linux.
    pub fn nuevo(separador: char) -> Self {
        Self { separador, volumenes: Vec::new(), sin_guardar: 0, base: None, tocados: Vec::new() }
    }

    /// Lee todo lo que entrega la fuente. No toca ningún catálogo.
    pub fn leer(fuente: &dyn FuenteVolumen) -> Result<Lectura, ErrorFuente> {
        let mut volumen = Volumen::nuevo(fuente.raiz(), fuente.clave_raiz());
        fuente.enumerar(&mut |entrada| {
            volumen.poner(entrada);
        })?;
        Ok(Lectura(volumen))
    }

    pub fn agregar(&mut self, lectura: Lectura) -> VolumenId {
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.olvidar_base();
        self.volumenes.push(lectura.0);
        self.volumenes.len() - 1
    }

    /// Cambia todo el contenido de un volumen por una lectura nueva.
    pub fn reemplazar(&mut self, volumen: VolumenId, lectura: Lectura) {
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.olvidar_base();
        self.volumenes[volumen] = lectura.0;
    }

    /// Volumen vacío al que luego se le aplican cambios.
    pub fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) -> VolumenId {
        self.agregar(Lectura(Volumen::nuevo(raiz, clave_raiz)))
    }

    pub fn aplicar(&mut self, volumen: VolumenId, cambio: Cambio) {
        self.sin_guardar = self.sin_guardar.saturating_add(1);
        let tocado = match cambio {
            Cambio::Poner(entrada) => self.volumenes[volumen].poner(entrada),
            Cambio::Quitar(clave) => self.volumenes[volumen].quitar(clave),
        };
        if let Some(tocado) = tocado.filter(|_| self.base.is_some()) {
            self.tocados.push(Tocado { volumen, ..tocado });
        }
    }

    pub fn entradas(&self, volumen: VolumenId) -> usize {
        self.volumenes[volumen].entradas.len()
    }

    /// Anota hasta dónde quedaron aplicados los cambios del volumen. Se
    /// llama con el catálogo ya al día, así lo guardado siempre cuadra.
    pub fn marcar(&mut self, volumen: VolumenId, marca: Option<Vec<u8>>) {
        self.volumenes[volumen].marca = marca.map(Vec::into_boxed_slice);
    }

    pub fn marca(&self, volumen: VolumenId) -> Option<&[u8]> {
        self.volumenes[volumen].marca.as_deref()
    }

    pub fn claves(&self, volumen: VolumenId) -> impl Iterator<Item = u64> + '_ {
        self.volumenes[volumen].entradas.keys().copied()
    }

    /// Escribe todo el catálogo, con sus marcas, para abrir la próxima vez
    /// sin releer el disco. No cambia la cuenta de lo que falta guardar: eso
    /// lo decide quien de verdad lo deja en disco, con [`Catalogo::dar_por_guardado`].
    pub fn guardar(&self, salida: &mut dyn Write) -> io::Result<()> {
        guardado::escribir(self.separador, &self.volumenes, salida)
    }

    /// Cuántos cambios todavía no se guardaron ([`TODO_SIN_GUARDAR`] si hay
    /// un volumen recién leído). Un cambio de marca solo no cuenta: no vale
    /// una escritura.
    pub fn cambios_sin_guardar(&self) -> usize {
        self.sin_guardar
    }

    /// Lo que hay ya coincide con lo guardado.
    pub fn dar_por_guardado(&mut self) {
        self.sin_guardar = 0;
    }

    /// La escritura falló: vuelven a quedar pendientes esos cambios.
    pub fn dar_por_no_guardado(&mut self, cambios: usize) {
        self.sin_guardar = self.sin_guardar.saturating_add(cambios);
    }

    /// Lee lo que dejó `guardar`. Falla si el archivo está cortado, dañado
    /// o es de otra versión.
    pub fn leer_guardado(entrada: &mut dyn Read) -> io::Result<Guardado> {
        guardado::leer(entrada)
    }

    /// Quita lo que ya no cuelga de su raíz (el contenido de una carpeta
    /// borrada, por ejemplo) y arma un índice nuevo entero. Toma su tiempo
    /// con cientos de miles de entradas: para mostrar cambios está
    /// [`Catalogo::actualizar`].
    ///
    /// Memoria: no se arma ninguna tabla extra del tamaño del disco. La
    /// posición cruda de cada entrada se anota un momento en su `id_base`
    /// para encontrar a su padre, y lo que no quedó en la base (no cuelga de
    /// la raíz) se quita del catálogo al final.
    pub fn armar(&mut self) -> Indice {
        let entradas = self.volumenes.iter().map(|v| v.entradas.len() + 1).sum();
        let bytes = self.volumenes.iter().map(Volumen::bytes_de_nombres).sum();
        let mut constructor = ConstructorIndice::con_capacidad(self.separador, entradas, bytes);
        for volumen in &mut self.volumenes {
            volumen.pasar_al_constructor(&mut constructor);
        }
        let base = Arc::new(constructor.finalizar());
        for (volumen, &raiz) in self.volumenes.iter_mut().zip(&base.raiz_de_volumen) {
            volumen.quedarse_con_lo_de(&base, raiz);
        }
        self.tocados.clear();
        self.base = Some(Arc::clone(&base));
        Indice::nuevo(base, Capa::vacia(self.separador))
    }

    /// El índice con los cambios que llegaron desde el último
    /// [`Catalogo::armar`], puestos en una capa encima de esa base: tarda
    /// en proporción a lo que cambió, no a todo lo que hay. Si no hay base
    /// que sirva, la arma entera.
    pub fn actualizar(&mut self) -> Indice {
        match self.base.clone() {
            Some(base) => cambios::armar_capa(base, &self.volumenes, &mut self.tocados, self.separador),
            None => self.armar(),
        }
    }

    /// Un volumen nuevo o releído no tiene sus ids en la base: hay que
    /// armarla entera otra vez.
    fn olvidar_base(&mut self) {
        self.base = None;
        self.tocados.clear();
    }
}

impl Volumen {
    fn nuevo(raiz: &str, clave_raiz: u64) -> Self {
        Self { raiz: raiz.to_string(), clave_raiz, entradas: FxHashMap::default(), marca: None }
    }

    /// Devuelve qué entrada de la base deja de valer, si había una.
    fn poner(&mut self, e: EntradaNueva) -> Option<Tocado> {
        if e.clave == self.clave_raiz {
            return None;
        }
        let previo = self.entradas.get(&e.clave);
        let id_base = previo.map_or(NO_EN_BASE, |p| p.id_base);
        // Si una carpeta cambia de nombre o de lugar, cambia la ruta de todo
        // lo que contiene; si solo cambió su fecha, no.
        let subarbol = previo
            .is_some_and(|p| p.es_carpeta && (p.padre != e.clave_padre || *p.nombre != *e.nombre || !e.es_carpeta));
        let registro = Registro {
            padre: e.clave_padre,
            nombre: e.nombre.into_boxed_str(),
            es_carpeta: e.es_carpeta,
            tamano: if e.es_carpeta { 0 } else { e.tamano },
            modificado: e.modificado,
            id_base,
        };
        self.entradas.insert(e.clave, registro);
        Some(Tocado { volumen: 0, clave: e.clave, id_base, subarbol })
    }

    fn quitar(&mut self, clave: u64) -> Option<Tocado> {
        let previo = self.entradas.remove(&clave)?;
        Some(Tocado { volumen: 0, clave, id_base: previo.id_base, subarbol: previo.es_carpeta })
    }

    fn bytes_de_nombres(&self) -> usize {
        self.raiz.len() + self.entradas.values().map(|r| r.nombre.len()).sum::<usize>()
    }

    /// Dos pasadas: cada entrada recibe su posición (anotada en `id_base`) y
    /// luego se le dice al constructor quién es su padre.
    fn pasar_al_constructor(&mut self, constructor: &mut ConstructorIndice) {
        let raiz = constructor.abrir_volumen(&self.raiz, self.clave_raiz);
        for (&clave, r) in &mut self.entradas {
            r.id_base = constructor.agregar(clave, &r.nombre, r.es_carpeta, r.tamano, r.modificado);
        }
        for r in self.entradas.values() {
            let padre = if r.padre == self.clave_raiz {
                raiz
            } else {
                self.entradas.get(&r.padre).map_or(HUERFANA, |p| p.id_base)
            };
            constructor.poner_padre(r.id_base, padre);
        }
    }

    /// Cada registro anota dónde quedó en la base recién armada; lo que no
    /// quedó (huérfanas, lo de una carpeta borrada, ciclos de un disco
    /// dañado) se quita.
    fn quedarse_con_lo_de(&mut self, base: &Base, raiz: u32) {
        for registro in self.entradas.values_mut() {
            registro.id_base = NO_EN_BASE;
        }
        for id in base.subarbol(raiz) {
            if let Some(registro) = self.entradas.get_mut(&base.clave[id as usize]) {
                registro.id_base = id;
            }
        }
        self.entradas.retain(|_, registro| registro.id_base != NO_EN_BASE);
    }
}

#[cfg(test)]
mod pruebas;
