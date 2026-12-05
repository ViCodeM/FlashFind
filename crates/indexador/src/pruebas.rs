use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flashfind_dominio::{Cambio, EntradaNueva, ErrorFuente, FuenteVolumen, VigilanteCambios};

use super::*;

/// Fuente en memoria: lo que se manda por su canal llega como cambios.
/// Un lote vacío hace que la vigilancia falle (para probar la recarga).
struct FuenteFalsa {
    raiz: &'static str,
    entradas: Mutex<Vec<EntradaNueva>>,
    cambios: Mutex<Option<Receiver<Vec<Cambio>>>>,
    falla_al_leer: bool,
}

struct VigilanteFalso(Receiver<Vec<Cambio>>);

impl FuenteVolumen for FuenteFalsa {
    fn raiz(&self) -> &str {
        self.raiz
    }
    fn clave_raiz(&self) -> u64 {
        0
    }
    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        if self.falla_al_leer {
            return Err(ErrorFuente::SinPermiso(self.raiz.into()));
        }
        self.entradas.lock().unwrap().iter().cloned().for_each(destino);
        Ok(())
    }
    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        let receptor = self.cambios.lock().unwrap().take().ok_or(ErrorFuente::SinPermiso("ya vigilado".into()))?;
        Ok(Box::new(VigilanteFalso(receptor)))
    }
}

impl VigilanteCambios for VigilanteFalso {
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let lote = self.0.recv().map_err(|_| ErrorFuente::SinPermiso("cerrado".into()))?;
        if lote.is_empty() {
            return Err(ErrorFuente::SinPermiso("caída de prueba".into()));
        }
        lote.into_iter().for_each(destino);
        Ok(())
    }
}

impl FuenteFalsa {
    fn vacia(raiz: &'static str) -> Self {
        Self { raiz, entradas: Mutex::new(Vec::new()), cambios: Mutex::new(None), falla_al_leer: false }
    }
}

fn e(clave: u64, nombre: &str) -> EntradaNueva {
    EntradaNueva { clave, clave_padre: 0, nombre: nombre.into(), es_carpeta: false, tamano: 1, modificado: 0 }
}

fn fuente(entradas: Vec<EntradaNueva>) -> (Arc<FuenteFalsa>, Sender<Vec<Cambio>>) {
    let (emisor, receptor) = channel();
    let f = FuenteFalsa {
        raiz: "X:",
        entradas: Mutex::new(entradas),
        cambios: Mutex::new(Some(receptor)),
        falla_al_leer: false,
    };
    (Arc::new(f), emisor)
}

fn destino(candidatas: Vec<(&'static str, Arc<FuenteFalsa>)>) -> Destino {
    Destino {
        nombre: "X:".into(),
        candidatas: candidatas
            .into_iter()
            .map(|(tipo, f)| Candidata { tipo, fuente: f as Arc<dyn FuenteVolumen> })
            .collect(),
    }
}

fn nombres(indexador: &Indexador) -> Vec<String> {
    let indice = indexador.indice();
    (1..indice.len() as u32).map(|id| indice.fila(id).nombre.to_string()).collect()
}

/// Espera (con tope, solo en pruebas) el siguiente evento que cumpla.
fn esperar(eventos: &Receiver<Evento>, cumple: impl Fn(&Evento) -> bool) -> Evento {
    loop {
        let evento = eventos.recv_timeout(Duration::from_secs(10)).expect("no llegó el evento");
        if cumple(&evento) {
            return evento;
        }
    }
}

#[test]
fn publica_lo_leido_y_luego_los_cambios() {
    let (f, cambios) = fuente(vec![e(1, "a.txt"), e(2, "b.txt")]);
    let Arranque { indexador, eventos, cargas } = Indexador::iniciar(vec![destino(vec![("falsa", f)])], '\\');
    assert_eq!(cargas[0].entradas, 2);
    assert_eq!(nombres(&indexador), ["a.txt", "b.txt"]);

    let antes = indexador.indice();
    cambios.send(vec![Cambio::Quitar(1), Cambio::Poner(e(3, "c.txt"))]).unwrap();
    let evento = esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert!(matches!(evento, Evento::Actualizado { entradas: 3, cambios: 2, .. }));
    assert_eq!(nombres(&indexador), ["b.txt", "c.txt"]);
    // Quien ya tenía el índice anterior lo sigue usando sin sobresaltos.
    assert_eq!(antes.len(), 3);
}

#[test]
fn prueba_la_siguiente_fuente_si_una_falla() {
    let (buena, _cambios) = fuente(vec![e(1, "a.txt")]);
    let mala = Arc::new(FuenteFalsa { falla_al_leer: true, ..FuenteFalsa::vacia("X:") });
    let cargas = Indexador::iniciar(vec![destino(vec![("mft", mala), ("recorrido", buena)])], '\\').cargas;
    assert_eq!(cargas[0].fuente, Some("recorrido"));
    assert_eq!(cargas[0].avisos.len(), 1);
    assert!(cargas[0].avisos[0].starts_with("mft:"));
}

#[test]
fn sin_ninguna_fuente_avisa_y_sigue_con_las_demas() {
    let mala = Arc::new(FuenteFalsa { falla_al_leer: true, ..FuenteFalsa::vacia("X:") });
    let (buena, _cambios) = fuente(vec![e(1, "a.txt")]);
    let Arranque { indexador, cargas, .. } =
        Indexador::iniciar(vec![destino(vec![("mft", mala)]), destino(vec![("recorrido", buena)])], '\\');
    assert_eq!(cargas[0].fuente, None);
    assert_eq!(nombres(&indexador), ["a.txt"]);
}

#[test]
fn si_la_vigilancia_cae_relee_el_volumen() {
    let (f, cambios) = fuente(vec![e(1, "a.txt")]);
    let Arranque { indexador, eventos, .. } = Indexador::iniciar(vec![destino(vec![("falsa", Arc::clone(&f))])], '\\');
    f.entradas.lock().unwrap().push(e(2, "perdido.txt"));
    cambios.send(Vec::new()).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::VigilanciaCaida { .. }));
    esperar(&eventos, |ev| matches!(ev, Evento::Recargado { entradas: 2, .. }));
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert_eq!(nombres(&indexador), ["a.txt", "perdido.txt"]);
}
