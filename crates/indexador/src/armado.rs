//! Publica los cambios en cuanto llegan. Cada cambio entra en una capa
//! pequeña encima de la base (milisegundos); la base entera se rearma solo
//! cuando hay calma, cuando la capa ya creció mucho o cuando ya es vieja.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use flashfind_motor::{Catalogo, Indice};

use crate::{Evento, Publicado, bloquear};

/// Los cambios que llegan con menos de esto entre sí se muestran juntos
/// (copiar mil archivos no publica mil veces).
const QUIETUD: Duration = Duration::from_millis(15);
/// Aunque sigan llegando cambios, no se espera más que esto para mostrarlos.
const ESPERA_MAXIMA: Duration = Duration::from_millis(200);
/// Tras este tiempo sin cambios, la capa se funde en una base nueva.
const CALMA: Duration = Duration::from_secs(30);
/// Con tantas entradas en la capa, buscar ya cuesta más que rearmar.
const CAPA_MAXIMA: usize = 50_000;
/// Un disco de sistema casi nunca está en calma: pasado esto se rearma igual,
/// para que el total de las carpetas no quede atrasado.
const EDAD_MAXIMA: Duration = Duration::from_secs(10 * 60);

struct Armado {
    catalogo: Arc<Mutex<Catalogo>>,
    publicado: Arc<Publicado>,
    eventos: Sender<Evento>,
    calma: Duration,
    capa_maxima: usize,
    edad_maxima: Duration,
}

/// Devuelve por dónde avisarle cuántos cambios se aplicaron al catálogo.
pub(crate) fn iniciar(
    catalogo: Arc<Mutex<Catalogo>>,
    publicado: Arc<Publicado>,
    eventos: Sender<Evento>,
) -> Sender<usize> {
    let (emisor, avisos) = channel();
    let armado =
        Armado { catalogo, publicado, eventos, calma: CALMA, capa_maxima: CAPA_MAXIMA, edad_maxima: EDAD_MAXIMA };
    let hilo = std::thread::Builder::new().name("rearmar índice".into());
    let lanzado = hilo.spawn(move || armado.correr(&avisos));
    // Sin este hilo el índice no se actualizaría: es un fallo del sistema, no del usuario.
    lanzado.expect("no se pudo crear el hilo que rearma el índice");
    emisor
}

impl Armado {
    fn correr(&self, avisos: &Receiver<usize>) {
        // Desde cuándo hay cambios en la capa sin fundir en la base.
        let mut capa_desde: Option<Instant> = None;
        loop {
            let espera = capa_desde.map_or(Duration::MAX, |desde| self.hasta_rearmar(desde));
            capa_desde = match avisos.recv_timeout(espera) {
                Ok(primero) => self.mostrar_cambios(primero + juntar_seguidos(avisos), capa_desde),
                Err(RecvTimeoutError::Timeout) => self.rearmar_base(),
                Err(RecvTimeoutError::Disconnected) => return,
            };
        }
    }

    /// Publica los cambios en la capa y dice desde cuándo hay capa pendiente.
    fn mostrar_cambios(&self, cambios: usize, capa_desde: Option<Instant>) -> Option<Instant> {
        let inicio = Instant::now();
        let indice = bloquear(&self.catalogo).actualizar();
        let encima = indice.cambios_encima();
        let entradas = indice.len();
        self.publicar(indice);
        let _ = self.eventos.send(Evento::Actualizado { entradas, cambios, duracion: inicio.elapsed() });
        let vieja = capa_desde.is_some_and(|desde| desde.elapsed() >= self.edad_maxima);
        if encima > self.capa_maxima || vieja {
            return self.rearmar_base();
        }
        (encima > 0).then(|| capa_desde.unwrap_or_else(Instant::now))
    }

    /// Lo que falta para la calma o, si llega antes, para que la capa sea vieja.
    fn hasta_rearmar(&self, capa_desde: Instant) -> Duration {
        self.calma.min(self.edad_maxima.saturating_sub(capa_desde.elapsed()))
    }

    /// Funde la capa en una base nueva; ya no queda capa pendiente.
    fn rearmar_base(&self) -> Option<Instant> {
        let inicio = Instant::now();
        let indice = bloquear(&self.catalogo).armar();
        let entradas = indice.len();
        self.publicar(indice);
        let _ = self.eventos.send(Evento::BaseRearmada { entradas, duracion: inicio.elapsed() });
        None
    }

    fn publicar(&self, indice: Indice) {
        *self.publicado.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(indice);
    }
}

fn juntar_seguidos(avisos: &Receiver<usize>) -> usize {
    let inicio = Instant::now();
    let mut cambios = 0;
    while inicio.elapsed() < ESPERA_MAXIMA {
        match avisos.recv_timeout(QUIETUD) {
            Ok(n) => cambios += n,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        }
    }
    cambios
}

#[cfg(test)]
mod pruebas {
    use std::sync::RwLock;

    use flashfind_dominio::{Cambio, EntradaNueva};

    use super::*;

    const HORA: Duration = Duration::from_secs(3600);

    fn armado(
        calma: Duration,
        capa_maxima: usize,
        edad_maxima: Duration,
    ) -> (Sender<usize>, Receiver<Evento>, Arc<Mutex<Catalogo>>) {
        let mut catalogo = Catalogo::nuevo('\\');
        catalogo.abrir_volumen("C:", 5);
        let indice = catalogo.armar();
        let catalogo = Arc::new(Mutex::new(catalogo));
        let publicado = Arc::new(RwLock::new(Arc::new(indice)));
        let (eventos, recibidos) = channel();
        let (avisar, avisos) = channel();
        let armado = Armado { catalogo: Arc::clone(&catalogo), publicado, eventos, calma, capa_maxima, edad_maxima };
        std::thread::spawn(move || armado.correr(&avisos));
        (avisar, recibidos, catalogo)
    }

    fn poner(catalogo: &Mutex<Catalogo>, clave: u64) {
        let entrada = EntradaNueva {
            clave,
            clave_padre: 5,
            nombre: format!("{clave}.txt"),
            es_carpeta: false,
            tamano: 1,
            modificado: 0,
        };
        bloquear(catalogo).aplicar(0, Cambio::Poner(entrada));
    }

    fn siguiente(eventos: &Receiver<Evento>) -> Evento {
        eventos.recv_timeout(Duration::from_secs(10)).expect("no llegó el evento")
    }

    #[test]
    fn muestra_el_cambio_y_en_calma_rearma_la_base() {
        let (avisar, eventos, catalogo) = armado(Duration::from_millis(50), 1_000, HORA);
        poner(&catalogo, 10);
        avisar.send(1).unwrap();
        assert!(matches!(siguiente(&eventos), Evento::Actualizado { entradas: 2, cambios: 1, .. }));
        assert!(matches!(siguiente(&eventos), Evento::BaseRearmada { entradas: 2, .. }));
    }

    #[test]
    fn una_capa_grande_se_rearma_sin_esperar_la_calma() {
        let (avisar, eventos, catalogo) = armado(HORA, 2, HORA);
        (10..14).for_each(|clave| poner(&catalogo, clave));
        avisar.send(4).unwrap();
        assert!(matches!(siguiente(&eventos), Evento::Actualizado { entradas: 5, .. }));
        assert!(matches!(siguiente(&eventos), Evento::BaseRearmada { entradas: 5, .. }));
    }

    #[test]
    fn una_capa_vieja_se_rearma_aunque_no_haya_calma() {
        let (avisar, eventos, catalogo) = armado(HORA, 1_000, Duration::ZERO);
        poner(&catalogo, 10);
        avisar.send(1).unwrap();
        assert!(matches!(siguiente(&eventos), Evento::Actualizado { .. }));
        assert!(matches!(siguiente(&eventos), Evento::BaseRearmada { entradas: 2, .. }));
    }
}
