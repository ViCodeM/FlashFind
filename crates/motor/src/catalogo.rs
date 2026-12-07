//! Catálogo vivo: lo que hay en cada volumen, por clave de la fuente. Recibe
//! altas y bajas en cualquier orden; de él se arma el [`Indice`] de búsqueda.
//!
//! Memoria: hay una sola copia de cada entrada. La base de búsqueda es esa
//! copia; el catálogo solo guarda, por volumen, sus ids ordenados por clave
//! (4 bytes por entrada) y lo que cambió desde que se armó.

mod cambios;
mod guardado;
mod origen;
mod volumen;

use std::io::{self, Read, Write};
use std::sync::Arc;

use flashfind_dominio::{Cambio, ErrorFuente, FuenteVolumen};

use crate::excluidas::Excluidas;
use crate::indice::{Base, Capa, Indice};
use cambios::Tocado;
use volumen::Volumen;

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
    /// La última base armada entera: también es donde vive lo que no cambió.
    base: Option<Arc<Base>>,
    /// Si los cambios se pueden mostrar en una capa encima de la base. Un
    /// volumen nuevo o releído no está en ella: hay que armarla entera.
    capa_vale: bool,
    tocados: Vec<Tocado>,
    excluidas: Excluidas,
}

/// Todo lo que entregó una fuente, listo para entrar al catálogo. Se arma
/// sin tocar el catálogo, así varias unidades se leen a la vez.
pub struct Lectura(Volumen);

impl Lectura {
    pub fn entradas(&self) -> usize {
        self.0.cambios.len()
    }

    pub fn raiz(&self) -> &str {
        &self.0.raiz
    }

    /// Hasta dónde llegaba la fuente cuando se guardó. `None` si no se puede retomar.
    pub fn marca(&self) -> Option<&[u8]> {
        self.0.marca.as_deref()
    }

    pub fn claves(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.claves(None)
    }
}

/// El catálogo tal como estaba en un momento, para guardarlo sin tenerlo
/// bloqueado: comparte la base y copia solo lo que cambió.
pub struct Instantanea {
    separador: char,
    base: Option<Arc<Base>>,
    volumenes: Vec<Volumen>,
}

impl Instantanea {
    /// Escribe todo, con sus marcas, para abrir la próxima vez sin releer el disco.
    pub fn guardar(&self, salida: &mut dyn Write) -> io::Result<()> {
        guardado::escribir(self.separador, self.base.as_deref(), &self.volumenes, salida)
    }
}

impl Catalogo {
    /// `separador` es `\` en Windows y `/` en Linux.
    pub fn nuevo(separador: char) -> Self {
        Self {
            separador,
            volumenes: Vec::new(),
            sin_guardar: 0,
            base: None,
            capa_vale: false,
            tocados: Vec::new(),
            excluidas: Excluidas::default(),
        }
    }

    /// Lee todo lo que entrega la fuente. No toca ningún catálogo.
    pub fn leer(fuente: &dyn FuenteVolumen) -> Result<Lectura, ErrorFuente> {
        let mut volumen = Volumen::nuevo(fuente.raiz(), fuente.clave_raiz());
        fuente.enumerar(&mut |entrada| {
            volumen.poner(None, entrada);
        })?;
        Ok(Lectura(volumen))
    }

    pub fn agregar(&mut self, lectura: Lectura) -> VolumenId {
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.olvidar_capa();
        self.volumenes.push(lectura.0);
        self.volumenes.len() - 1
    }

    /// Cambia todo el contenido de un volumen por una lectura nueva.
    pub fn reemplazar(&mut self, volumen: VolumenId, lectura: Lectura) {
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.olvidar_capa();
        self.volumenes[volumen] = lectura.0;
    }

    /// La unidad se desconectó: lo suyo sale del índice en el próximo armado
    /// y ya no se guarda. El número sigue siendo suyo: si vuelve, se usa
    /// [`Catalogo::reemplazar`] con la lectura nueva.
    pub fn quitar(&mut self, volumen: VolumenId) {
        let viejo = &self.volumenes[volumen];
        let vacio = Volumen { fuera: true, ..Volumen::nuevo(&viejo.raiz, viejo.clave_raiz) };
        self.volumenes[volumen] = vacio;
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.olvidar_capa();
    }

    /// El número de la unidad con esta raíz, esté conectada o no.
    pub fn volumen_de(&self, raiz: &str) -> Option<VolumenId> {
        self.volumenes.iter().position(|v| v.raiz.eq_ignore_ascii_case(raiz))
    }

    /// Volumen vacío al que luego se le aplican cambios.
    pub fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) -> VolumenId {
        self.agregar(Lectura(Volumen::nuevo(raiz, clave_raiz)))
    }

    pub fn aplicar(&mut self, volumen: VolumenId, cambio: Cambio) {
        if self.volumenes[volumen].fuera {
            return;
        }
        self.sin_guardar = self.sin_guardar.saturating_add(1);
        let base = self.base.as_deref();
        let tocado = match cambio {
            Cambio::Poner(entrada) => self.volumenes[volumen].poner(base, entrada),
            Cambio::Quitar(clave) => self.volumenes[volumen].quitar(base, clave),
        };
        if let Some(tocado) = tocado.filter(|_| self.capa_vale) {
            self.tocados.push(Tocado { volumen, ..tocado });
        }
    }

    pub fn entradas(&self, volumen: VolumenId) -> usize {
        self.volumenes[volumen].cuantas(self.base.as_deref())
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
        self.volumenes[volumen].claves(self.base.as_deref())
    }

    /// Para guardar sin bloquear: comparte la base y copia lo que cambió
    /// (poco, porque la base se rearma seguido). No cambia la cuenta de lo
    /// que falta guardar: eso lo decide quien de verdad lo deja en disco,
    /// con [`Catalogo::dar_por_guardado`].
    pub fn instantanea(&self) -> Instantanea {
        Instantanea { separador: self.separador, base: self.base.clone(), volumenes: self.volumenes.clone() }
    }

    /// Escribe todo el catálogo, con sus marcas (ver [`Instantanea::guardar`]).
    pub fn guardar(&self, salida: &mut dyn Write) -> io::Result<()> {
        guardado::escribir(self.separador, self.base.as_deref(), &self.volumenes, salida)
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
    /// Memoria: la base nueva se arma leyendo la anterior y los cambios, sin
    /// otra copia en medio. Al terminar, los cambios quedan dentro de ella.
    pub fn armar(&mut self) -> Indice {
        let base = Arc::new(origen::armar_base(self.base.as_deref(), &self.volumenes, self.separador, &self.excluidas));
        let conectados = self.volumenes.iter_mut().zip(&base.raiz_de_volumen).filter(|(v, _)| !v.fuera);
        for (volumen, &raiz) in conectados {
            volumen.quedarse_con_lo_de(&base, raiz);
        }
        self.tocados = Vec::new();
        self.capa_vale = true;
        self.base = Some(Arc::clone(&base));
        Indice::nuevo(base, Capa::vacia(self.separador))
    }

    /// El índice con los cambios que llegaron desde el último
    /// [`Catalogo::armar`], puestos en una capa encima de esa base: tarda
    /// en proporción a lo que cambió, no a todo lo que hay. Si no hay base
    /// que sirva, la arma entera.
    pub fn actualizar(&mut self) -> Indice {
        match self.base.clone().filter(|_| self.capa_vale) {
            Some(base) => cambios::armar_capa(base, &self.volumenes, &mut self.tocados, &self.excluidas),
            None => self.armar(),
        }
    }

    /// Las carpetas que no deben entrar al índice. Vale desde el próximo
    /// armado: lo que ya estaba dentro de ellas sale en ese momento.
    pub fn excluir(&mut self, carpetas: &[String]) {
        self.excluidas = Excluidas::nuevas(carpetas, self.separador);
    }

    /// Un volumen nuevo o releído no tiene sus ids en la base: hay que
    /// armarla entera otra vez.
    fn olvidar_capa(&mut self) {
        self.capa_vale = false;
        self.tocados = Vec::new();
    }
}

#[cfg(test)]
mod pruebas;
