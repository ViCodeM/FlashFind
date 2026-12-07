//! Las unidades que se vigilan, y cómo agregar o soltar una en vivo: una USB
//! que se conecta o se expulsa con el servicio corriendo. Las demás siguen
//! igual; solo se rearma el índice.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use flashfind_dominio::FuenteVolumen;
use flashfind_motor::{Catalogo, Lectura, VolumenId};

use crate::carga::{self, Carga, Destino};
use crate::vigilancia::{self, Control};
use crate::{Evento, bloquear};

pub(crate) struct Unidades {
    catalogo: Arc<Mutex<Catalogo>>,
    rearmar: Sender<usize>,
    eventos: Sender<Evento>,
    vigiladas: Mutex<Vec<Vigilada>>,
    /// Agregar y quitar van de una en una: nunca se cruzan con la misma unidad.
    turno: Mutex<()>,
}

struct Vigilada {
    volumen: VolumenId,
    raiz: String,
    control: Arc<Control>,
}

impl Unidades {
    pub(crate) fn nuevas(catalogo: Arc<Mutex<Catalogo>>, rearmar: Sender<usize>, eventos: Sender<Evento>) -> Self {
        Self { catalogo, rearmar, eventos, vigiladas: Mutex::default(), turno: Mutex::default() }
    }

    /// Deja un hilo vigilando una unidad que ya está en el catálogo.
    pub(crate) fn vigilar(&self, volumen: VolumenId, fuente: Arc<dyn FuenteVolumen>) {
        let raiz = fuente.raiz().to_string();
        let (catalogo, rearmar, eventos) = (Arc::clone(&self.catalogo), self.rearmar.clone(), self.eventos.clone());
        let control = vigilancia::iniciar(volumen, fuente, catalogo, rearmar, eventos);
        self.lista().push(Vigilada { volumen, raiz, control });
    }

    /// Lee la unidad y la vigila. Si vuelve una que ya estuvo, ocupa su lugar.
    /// `None` si ya se estaba vigilando.
    pub(crate) fn agregar(&self, destino: Destino) -> Option<Carga> {
        let _turno = self.turno.lock().unwrap_or_else(PoisonError::into_inner);
        if self.lista().iter().any(|v| misma(&v.raiz, &destino.nombre) && v.control.vive()) {
            return None;
        }
        // Una que dejó de vigilarse sola (p. ej. se desconectó de golpe) se suelta antes.
        self.lista().retain(|v| !misma(&v.raiz, &destino.nombre));
        let (leidos, mut cargas) = carga::leer_todos(vec![destino], Vec::new());
        let carga = cargas.pop()?;
        if let Some((fuente, lectura)) = leidos.into_iter().next() {
            let volumen = self.poner(lectura);
            self.vigilar(volumen, fuente);
            let _ = self.rearmar.send(carga.entradas.max(1));
        }
        Some(carga)
    }

    /// En su lugar de antes si ya estuvo; si no, al final.
    fn poner(&self, lectura: Lectura) -> VolumenId {
        let mut catalogo = bloquear(&self.catalogo);
        let Some(volumen) = catalogo.volumen_de(lectura.raiz()) else {
            return catalogo.agregar(lectura);
        };
        catalogo.reemplazar(volumen, lectura);
        volumen
    }

    /// Corta su vigilancia, espera a que suelte la unidad y quita lo suyo.
    pub(crate) fn quitar(&self, raiz: &str) -> bool {
        let _turno = self.turno.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(vigilada) = self.sacar(raiz) else {
            return false;
        };
        vigilada.control.soltar();
        bloquear(&self.catalogo).quitar(vigilada.volumen);
        let _ = self.rearmar.send(1);
        true
    }

    pub(crate) fn vigiladas(&self) -> Vec<String> {
        self.lista().iter().map(|v| v.raiz.clone()).collect()
    }

    fn sacar(&self, raiz: &str) -> Option<Vigilada> {
        let mut lista = self.lista();
        let posicion = lista.iter().position(|v| misma(&v.raiz, raiz))?;
        Some(lista.remove(posicion))
    }

    fn lista(&self) -> MutexGuard<'_, Vec<Vigilada>> {
        self.vigiladas.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `E:`, `e:` y `E:\` son la misma unidad.
fn misma(a: &str, b: &str) -> bool {
    let limpia = |r: &str| r.trim_end_matches(['\\', '/']).to_ascii_uppercase();
    limpia(a) == limpia(b)
}
