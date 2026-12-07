use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flashfind_dominio::{Cambio, EntradaNueva, ErrorFuente, FuenteVolumen, VigilanteCambios};

use super::*;

/// Fuente en memoria: lo que se manda por su canal llega como cambios.
/// Un lote vacío hace que la vigilancia falle (para probar la recuperación).
struct FuenteFalsa {
    entradas: Mutex<Vec<EntradaNueva>>,
    cambios: Arc<Mutex<Receiver<Vec<Cambio>>>>,
    falla_al_leer: bool,
    /// Si acepta seguir desde una marca guardada.
    retoma: bool,
    /// Cuántas veces se leyó todo el volumen.
    lecturas: AtomicUsize,
    /// Cambios que «pasaron con el programa cerrado».
    pendientes: Mutex<Vec<Cambio>>,
}

/// Su marca es cuántos lotes lleva entregados.
struct VigilanteFalso {
    cambios: Arc<Mutex<Receiver<Vec<Cambio>>>>,
    lotes: u8,
    pendientes: Vec<Cambio>,
}

impl FuenteVolumen for FuenteFalsa {
    fn raiz(&self) -> &str {
        "X:"
    }
    fn clave_raiz(&self) -> u64 {
        0
    }
    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        if self.falla_al_leer {
            return Err(ErrorFuente::SinPermiso("X:".into()));
        }
        self.lecturas.fetch_add(1, Ordering::SeqCst);
        self.entradas.lock().unwrap().iter().cloned().for_each(destino);
        Ok(())
    }
    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        let pendientes = std::mem::take(&mut *self.pendientes.lock().unwrap());
        Ok(Box::new(VigilanteFalso { cambios: Arc::clone(&self.cambios), lotes: 0, pendientes }))
    }
    fn reanudar(&self, _: &[u8], _: &mut dyn Iterator<Item = u64>) -> Result<(), ErrorFuente> {
        if self.retoma { Ok(()) } else { Err(ErrorFuente::NoSoportado("X:".into(), "sin diario".into())) }
    }
}

impl VigilanteCambios for VigilanteFalso {
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let lote = self.cambios.lock().unwrap().recv().map_err(|_| ErrorFuente::SinPermiso("cerrado".into()))?;
        if lote.is_empty() {
            return Err(ErrorFuente::SinPermiso("caída de prueba".into()));
        }
        self.lotes += 1;
        lote.into_iter().for_each(destino);
        Ok(())
    }
    fn ponerse_al_dia(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        self.pendientes.drain(..).for_each(destino);
        Ok(())
    }
    fn marca(&self) -> Option<Vec<u8>> {
        Some(vec![self.lotes])
    }
}

fn e(clave: u64, nombre: &str) -> EntradaNueva {
    EntradaNueva { clave, clave_padre: 0, nombre: nombre.into(), es_carpeta: false, tamano: 1, modificado: 0 }
}

fn fuente_con(
    entradas: Vec<EntradaNueva>,
    retoma: bool,
    falla_al_leer: bool,
) -> (Arc<FuenteFalsa>, Sender<Vec<Cambio>>) {
    let (emisor, receptor) = channel();
    let f = FuenteFalsa {
        entradas: Mutex::new(entradas),
        cambios: Arc::new(Mutex::new(receptor)),
        falla_al_leer,
        retoma,
        lecturas: AtomicUsize::new(0),
        pendientes: Mutex::new(Vec::new()),
    };
    (Arc::new(f), emisor)
}

fn fuente(entradas: Vec<EntradaNueva>) -> (Arc<FuenteFalsa>, Sender<Vec<Cambio>>) {
    fuente_con(entradas, false, false)
}

fn mala() -> Arc<FuenteFalsa> {
    fuente_con(Vec::new(), false, true).0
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

fn sin_guardar() -> Opciones {
    Opciones { separador: '\\', archivo: None, cambios_para_guardar: 1, excluidas: Vec::new() }
}

fn guardando_en(ruta: &Path) -> Opciones {
    Opciones { separador: '\\', archivo: Some(ruta.to_path_buf()), cambios_para_guardar: 1, excluidas: Vec::new() }
}

fn nombres(indexador: &Indexador) -> Vec<String> {
    let indice = indexador.indice();
    indice.ids().filter(|&id| id != 0).map(|id| indice.fila(id).nombre.to_string()).collect()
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
    let Arranque { indexador, eventos, cargas, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", f)])], sin_guardar());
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
    let cargas = Indexador::iniciar(vec![destino(vec![("mft", mala()), ("recorrido", buena)])], sin_guardar()).cargas;
    assert_eq!(cargas[0].fuente, Some("recorrido"));
    assert_eq!(cargas[0].avisos.len(), 1);
    assert!(cargas[0].avisos[0].starts_with("mft:"));
}

#[test]
fn sin_ninguna_fuente_avisa_y_sigue_con_las_demas() {
    let (buena, _cambios) = fuente(vec![e(1, "a.txt")]);
    let Arranque { indexador, cargas, .. } =
        Indexador::iniciar(vec![destino(vec![("mft", mala())]), destino(vec![("recorrido", buena)])], sin_guardar());
    assert_eq!(cargas[0].fuente, None);
    assert_eq!(nombres(&indexador), ["a.txt"]);
}

#[test]
fn si_la_vigilancia_cae_y_no_puede_retomar_relee_el_volumen() {
    let (f, cambios) = fuente(vec![e(1, "a.txt")]);
    let Arranque { indexador, eventos, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", Arc::clone(&f))])], sin_guardar());
    f.entradas.lock().unwrap().push(e(2, "perdido.txt"));
    cambios.send(Vec::new()).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::VigilanciaCaida { .. }));
    esperar(&eventos, |ev| matches!(ev, Evento::Recargado { entradas: 2, .. }));
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert_eq!(nombres(&indexador), ["a.txt", "perdido.txt"]);
}

#[test]
fn si_la_vigilancia_cae_y_puede_retomar_no_relee_el_disco() {
    let (f, cambios) = fuente_con(vec![e(1, "a.txt")], true, false);
    let Arranque { indexador, eventos, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", Arc::clone(&f))])], sin_guardar());
    cambios.send(vec![Cambio::Poner(e(2, "b.txt"))]).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    cambios.send(Vec::new()).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::Retomado { .. }));
    // Lo que llega después de retomar se aplica igual.
    cambios.send(vec![Cambio::Poner(e(3, "c.txt"))]).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert_eq!(nombres(&indexador), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(f.lecturas.load(Ordering::SeqCst), 1, "solo la lectura inicial");
}

#[test]
fn guarda_al_cerrar_y_la_siguiente_vez_retoma_sin_leer_el_disco() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("indice.ffidx");

    let (f, cambios) = fuente_con(vec![e(1, "a.txt")], true, false);
    let Arranque { indexador, eventos, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", f)])], guardando_en(&ruta));
    cambios.send(vec![Cambio::Poner(e(2, "nuevo.txt"))]).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert!(matches!(indexador.guardar(), Ok(Some(bytes)) if bytes > 0));
    assert_eq!(indexador.guardar(), Ok(None), "sin cambios nuevos no se vuelve a escribir");

    // Segunda sesión: el disco ya no tiene lo de antes, pero no hace falta leerlo.
    let (otra, _cambios) = fuente_con(Vec::new(), true, false);
    let Arranque { indexador, cargas, avisos, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", Arc::clone(&otra))])], guardando_en(&ruta));
    assert!(avisos.is_empty(), "{avisos:?}");
    assert!(cargas[0].retomada);
    assert_eq!(otra.lecturas.load(Ordering::SeqCst), 0);
    assert_eq!(nombres(&indexador), ["a.txt", "nuevo.txt"]);
    assert_eq!(indexador.guardar(), Ok(None), "retomado y sin cambios: no se escribe");
}

#[test]
fn si_no_puede_retomar_lee_el_disco_y_lo_dice() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("indice.ffidx");
    let (f, cambios) = fuente_con(vec![e(1, "viejo.txt")], true, false);
    let primera = Indexador::iniciar(vec![destino(vec![("falsa", f)])], guardando_en(&ruta));
    cambios.send(vec![Cambio::Poner(e(2, "otro.txt"))]).unwrap();
    esperar(&primera.eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert!(matches!(primera.indexador.guardar(), Ok(Some(_))));

    let (sin_diario, _cambios) = fuente_con(vec![e(9, "actual.txt")], false, false);
    let Arranque { indexador, cargas, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", Arc::clone(&sin_diario))])], guardando_en(&ruta));
    assert!(!cargas[0].retomada);
    assert!(cargas[0].avisos[0].contains("no se retomó"), "{:?}", cargas[0].avisos);
    assert_eq!(sin_diario.lecturas.load(Ordering::SeqCst), 1);
    assert_eq!(nombres(&indexador), ["actual.txt"], "lo guardado se descarta");
}

#[test]
fn un_indice_guardado_danado_se_avisa_y_se_lee_el_disco() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("indice.ffidx");
    std::fs::write(&ruta, b"basura").unwrap();
    let (f, _cambios) = fuente_con(vec![e(1, "a.txt")], true, false);
    let Arranque { indexador, avisos, cargas, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", f)])], guardando_en(&ruta));
    assert_eq!(avisos.len(), 1);
    assert!(!cargas[0].retomada);
    assert_eq!(nombres(&indexador), ["a.txt"]);
}

#[test]
fn guardar_justo_al_arrancar_tambien_se_puede_retomar() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("indice.ffidx");
    let (f, _cambios) = fuente_con(vec![e(1, "a.txt")], true, false);
    let primera = Indexador::iniciar(vec![destino(vec![("falsa", f)])], guardando_en(&ruta));
    assert!(matches!(primera.indexador.guardar(), Ok(Some(_))));

    let (otra, _cambios) = fuente_con(Vec::new(), true, false);
    let segunda = Indexador::iniciar(vec![destino(vec![("falsa", Arc::clone(&otra))])], guardando_en(&ruta));
    assert!(segunda.cargas[0].retomada, "{:?}", segunda.cargas[0].avisos);
    assert_eq!(otra.lecturas.load(Ordering::SeqCst), 0);
}

#[test]
fn lo_que_cambio_con_el_programa_cerrado_ya_esta_en_el_primer_indice() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("indice.ffidx");
    let (f, _cambios) = fuente_con(vec![e(1, "a.txt"), e(2, "borrado.txt")], true, false);
    let primera = Indexador::iniciar(vec![destino(vec![("falsa", f)])], guardando_en(&ruta));
    primera.indexador.guardar().unwrap();

    let (otra, _cambios) = fuente_con(Vec::new(), true, false);
    *otra.pendientes.lock().unwrap() = vec![Cambio::Quitar(2), Cambio::Poner(e(3, "creado.txt"))];
    let Arranque { indexador, cargas, .. } =
        Indexador::iniciar(vec![destino(vec![("falsa", otra)])], guardando_en(&ruta));
    assert!(cargas[0].retomada);
    // Sin esperar ningún evento: el primer índice ya trae lo pendiente.
    assert_eq!(nombres(&indexador), ["a.txt", "creado.txt"]);
    assert!(matches!(indexador.guardar(), Ok(Some(_))), "hubo cambios: hay que guardar");
}

/// Una USB de prueba: su vigilante solo despierta con el corte, y cuenta
/// cuántos hay abiertos (uno abierto es la unidad tomada).
struct Usb {
    raiz: &'static str,
    nombres: Vec<&'static str>,
    abiertos: Arc<AtomicUsize>,
}

struct VigilanteUsb {
    despertar: Receiver<()>,
    emisor: Sender<()>,
    abiertos: Arc<AtomicUsize>,
}

impl FuenteVolumen for Usb {
    fn raiz(&self) -> &str {
        self.raiz
    }
    fn clave_raiz(&self) -> u64 {
        0
    }
    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        self.nombres.iter().zip(100..).for_each(|(n, clave)| destino(e(clave, n)));
        Ok(())
    }
    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        self.abiertos.fetch_add(1, Ordering::SeqCst);
        let (emisor, despertar) = channel();
        Ok(Box::new(VigilanteUsb { despertar, emisor, abiertos: Arc::clone(&self.abiertos) }))
    }
}

impl VigilanteCambios for VigilanteUsb {
    fn esperar(&mut self, _: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let _ = self.despertar.recv();
        Err(ErrorFuente::SinPermiso("cortado".into()))
    }
    fn corte(&self) -> Option<flashfind_dominio::Corte> {
        let emisor = Mutex::new(self.emisor.clone());
        Some(Arc::new(move || {
            let _ = emisor.lock().unwrap().send(());
        }))
    }
}

impl Drop for VigilanteUsb {
    fn drop(&mut self) {
        self.abiertos.fetch_sub(1, Ordering::SeqCst);
    }
}

fn usb(raiz: &'static str, nombres: Vec<&'static str>, abiertos: &Arc<AtomicUsize>) -> Destino {
    let fuente = Usb { raiz, nombres, abiertos: Arc::clone(abiertos) };
    Destino { nombre: raiz.into(), candidatas: vec![Candidata { tipo: "falsa", fuente: Arc::new(fuente) }] }
}

#[test]
fn una_usb_conectada_en_vivo_se_lee_y_se_vigila_una_vez() {
    let (f, _cambios) = fuente(vec![e(1, "a.txt")]);
    let Arranque { indexador, eventos, .. } = Indexador::iniciar(vec![destino(vec![("falsa", f)])], sin_guardar());
    let abiertos = Arc::new(AtomicUsize::new(0));
    let carga = indexador.agregar(usb("E:", vec!["foto.jpg"], &abiertos)).expect("se agrega");
    assert_eq!(carga.entradas, 1);
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert!(nombres(&indexador).contains(&"foto.jpg".to_string()));
    assert!(indexador.agregar(usb("e:\\", vec!["otra.jpg"], &abiertos)).is_none(), "ya se vigila");
    assert_eq!(abiertos.load(Ordering::SeqCst), 1);
}

#[test]
fn al_quitar_una_usb_se_suelta_y_sale_del_indice_y_puede_volver() {
    let (f, _cambios) = fuente(vec![e(1, "a.txt")]);
    let Arranque { indexador, eventos, .. } = Indexador::iniciar(vec![destino(vec![("falsa", f)])], sin_guardar());
    let abiertos = Arc::new(AtomicUsize::new(0));
    indexador.agregar(usb("E:", vec!["foto.jpg"], &abiertos)).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));

    assert!(indexador.quitar("E:"));
    assert_eq!(abiertos.load(Ordering::SeqCst), 0, "la unidad quedó libre al volver");
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert_eq!(nombres(&indexador), ["a.txt"]);
    assert!(!indexador.quitar("E:"), "ya no estaba");
    assert!(
        !eventos.try_iter().any(|ev| matches!(ev, Evento::VigilanciaCaida { .. } | Evento::SinVigilancia { .. })),
        "soltarla no es una caída"
    );

    indexador.agregar(usb("E:", vec!["vuelta.jpg"], &abiertos)).unwrap();
    esperar(&eventos, |ev| matches!(ev, Evento::Actualizado { .. }));
    assert!(nombres(&indexador).contains(&"vuelta.jpg".to_string()));
    assert_eq!(indexador.vigiladas(), ["X:", "E:"]);
}
