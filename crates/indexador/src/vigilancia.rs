//! Un hilo por volumen: espera los cambios, los pasa al catálogo y avisa al
//! armador. Si la vigilancia se cae, sigue desde la última marca; solo si
//! la fuente no puede, vuelve a leer el volumen entero.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use flashfind_dominio::{Cambio, Corte, ErrorFuente, FuenteVolumen, VigilanteCambios};
use flashfind_motor::{Catalogo, VolumenId};

use crate::{Evento, bloquear};

/// Caídas seguidas que se toleran antes de dejar el volumen sin vigilancia.
const REINTENTOS: u32 = 3;
/// Lo que se espera, como mucho, a que el hilo suelte la unidad.
const ESPERA_AL_SOLTAR: Duration = Duration::from_secs(3);
/// Cada cuánto se vuelve a cortar mientras se espera (por si el corte llegó
/// justo antes de que empezara la espera en el disco).
const REPETIR_CORTE: Duration = Duration::from_millis(100);

/// Lo que comparten el hilo de una unidad y quien puede soltarla.
#[derive(Default)]
pub(crate) struct Control {
    soltada: AtomicBool,
    corte: Mutex<Option<Corte>>,
    termino: Mutex<bool>,
    al_terminar: Condvar,
}

impl Control {
    /// Corta la vigilancia y espera a que el hilo suelte la unidad (para que
    /// Windows pueda expulsarla). `false` si no alcanzó a soltarla a tiempo.
    pub(crate) fn soltar(&self) -> bool {
        self.soltada.store(true, Ordering::SeqCst);
        let inicio = Instant::now();
        let mut termino = self.termino.lock().unwrap_or_else(PoisonError::into_inner);
        while !*termino && inicio.elapsed() < ESPERA_AL_SOLTAR {
            if let Some(corte) = self.corte.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                corte();
            }
            termino = self.al_terminar.wait_timeout(termino, REPETIR_CORTE).unwrap_or_else(PoisonError::into_inner).0;
        }
        *termino
    }

    /// El hilo sigue vigilando (no terminó por soltarla ni por una caída sin remedio).
    pub(crate) fn vive(&self) -> bool {
        !*self.termino.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sigue(&self) -> bool {
        !self.soltada.load(Ordering::SeqCst)
    }

    fn poner_corte(&self, corte: Option<Corte>) {
        *self.corte.lock().unwrap_or_else(PoisonError::into_inner) = corte;
    }

    fn terminar(&self) {
        *self.termino.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.al_terminar.notify_all();
    }
}

/// Avisa que el hilo terminó, salga como salga (también si entra en pánico).
struct AlSalir(Arc<Control>);

impl Drop for AlSalir {
    fn drop(&mut self) {
        self.0.terminar();
    }
}

struct Vigilancia {
    volumen: VolumenId,
    fuente: Arc<dyn FuenteVolumen>,
    catalogo: Arc<Mutex<Catalogo>>,
    rearmar: Sender<usize>,
    eventos: Sender<Evento>,
    control: Arc<Control>,
}

/// Devuelve con qué soltar la unidad después.
pub(crate) fn iniciar(
    volumen: VolumenId,
    fuente: Arc<dyn FuenteVolumen>,
    catalogo: Arc<Mutex<Catalogo>>,
    rearmar: Sender<usize>,
    eventos: Sender<Evento>,
) -> Arc<Control> {
    let nombre = format!("vigilar {}", fuente.raiz());
    let control = Arc::new(Control::default());
    let vigilancia = Vigilancia { volumen, fuente, catalogo, rearmar, eventos, control: Arc::clone(&control) };
    // Sin hilo no hay vigilancia: se avisa como una caída definitiva.
    let eventos = vigilancia.eventos.clone();
    let raiz = vigilancia.fuente.raiz().to_string();
    // Se empieza aquí y no en el hilo: así la marca ya está anotada cuando
    // vuelve `Indexador::iniciar`, y guardar enseguida no la pierde.
    let primero = vigilancia.empezar();
    let al_salir = AlSalir(Arc::clone(&control));
    let lanzado = std::thread::Builder::new().name(nombre).spawn(move || {
        let _al_salir = al_salir;
        vigilancia.correr(primero);
    });
    if let Err(e) = lanzado {
        let _ = eventos.send(Evento::SinVigilancia { volumen: raiz, motivo: e.to_string() });
    }
    control
}

impl Vigilancia {
    fn correr(self, mut vigilante: Result<Box<dyn VigilanteCambios>, ErrorFuente>) {
        let mut caidas = 0;
        loop {
            let mut trabajo = false;
            let escuchado = vigilante.map(|vigilante| self.escuchar(vigilante, &mut trabajo));
            let motivo = match escuchado {
                // Se soltó la unidad (se va a expulsar): no es una caída.
                _ if !self.control.sigue() => return,
                Ok(Some(motivo)) | Err(motivo) => motivo,
                // El indexador ya no existe: no hay a quién avisar.
                Ok(None) => return,
            };
            // Solo cuentan las caídas seguidas, sin cambios entregados entre ellas.
            caidas = if trabajo { 1 } else { caidas + 1 };
            if caidas > REINTENTOS || !self.recuperar(&motivo) {
                self.avisar(Evento::SinVigilancia { volumen: self.raiz(), motivo: motivo.to_string() });
                return;
            }
            vigilante = self.empezar();
        }
    }

    /// Empieza a vigilar: aplica lo que ya estaba anotado (lo de mientras el
    /// programa estuvo cerrado o la vigilancia caída) y anota desde dónde sigue.
    fn empezar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        let mut vigilante = self.fuente.vigilar()?;
        self.control.poner_corte(vigilante.corte());
        let mut lote = Vec::new();
        vigilante.ponerse_al_dia(&mut |cambio| lote.push(cambio))?;
        let cuantos = self.aplicar(&mut lote, &*vigilante);
        if cuantos > 0 {
            // Si el indexador ya no existe, el siguiente `escuchar` lo nota.
            let _ = self.rearmar.send(cuantos);
        }
        Ok(vigilante)
    }

    /// Pasa el lote al catálogo y anota la marca en el mismo momento: lo
    /// guardado siempre cuadra. Devuelve cuántos cambios aplicó.
    fn aplicar(&self, lote: &mut Vec<Cambio>, vigilante: &dyn VigilanteCambios) -> usize {
        let cuantos = lote.len();
        let mut catalogo = bloquear(&self.catalogo);
        // Bajo el candado: una unidad ya soltada no recibe nada más.
        if !self.control.sigue() {
            lote.clear();
            return 0;
        }
        lote.drain(..).for_each(|cambio| catalogo.aplicar(self.volumen, cambio));
        catalogo.marcar(self.volumen, vigilante.marca());
        cuantos
    }

    /// Devuelve por qué dejó de escuchar, o `None` si el indexador se cerró.
    /// `trabajo` queda en `true` si alcanzó a entregar algún cambio.
    fn escuchar(&self, mut vigilante: Box<dyn VigilanteCambios>, trabajo: &mut bool) -> Option<ErrorFuente> {
        let mut lote = Vec::new();
        loop {
            if let Err(motivo) = vigilante.esperar(&mut |cambio| lote.push(cambio)) {
                return Some(motivo);
            }
            if !self.control.sigue() {
                return None;
            }
            let cuantos = self.aplicar(&mut lote, &*vigilante);
            self.rearmar.send(cuantos).ok()?;
            *trabajo = true;
        }
    }

    /// Recupera lo que cambió mientras no se vigilaba: desde la marca si se
    /// puede (casi sin tocar el disco) y, si no, leyendo todo otra vez.
    fn recuperar(&self, motivo: &ErrorFuente) -> bool {
        self.avisar(Evento::VigilanciaCaida { volumen: self.raiz(), motivo: motivo.to_string() });
        if self.retomar() {
            self.avisar(Evento::Retomado { volumen: self.raiz() });
            return true;
        }
        let Ok(lectura) = Catalogo::leer(&*self.fuente) else {
            return false;
        };
        let entradas = lectura.entradas();
        let mut catalogo = bloquear(&self.catalogo);
        if !self.control.sigue() {
            return false;
        }
        catalogo.reemplazar(self.volumen, lectura);
        drop(catalogo);
        self.avisar(Evento::Recargado { volumen: self.raiz(), entradas });
        self.rearmar.send(entradas).is_ok()
    }

    fn retomar(&self) -> bool {
        let catalogo = bloquear(&self.catalogo);
        let Some(marca) = catalogo.marca(self.volumen) else {
            return false;
        };
        self.fuente.reanudar(marca, &mut catalogo.claves(self.volumen)).is_ok()
    }

    fn raiz(&self) -> String {
        self.fuente.raiz().to_string()
    }

    fn avisar(&self, evento: Evento) {
        // Si nadie escucha eventos, el trabajo sigue igual.
        let _ = self.eventos.send(evento);
    }
}
