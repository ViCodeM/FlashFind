use std::collections::HashMap;
use std::fs;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use flashfind_dominio::Cambio;

use super::*;

#[test]
fn entrega_todo_con_padres_correctos() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    fs::write(dir.path().join("a/b/hoja.txt"), b"12345").unwrap();
    fs::write(dir.path().join("raiz.txt"), b"").unwrap();

    let fuente = FuenteRecorrido::nueva(dir.path());
    let mut entradas = Vec::new();
    fuente.enumerar(&mut |e| entradas.push(e)).unwrap();

    let por_nombre: HashMap<_, _> = entradas.iter().map(|e| (e.nombre.as_str(), e)).collect();
    assert_eq!(entradas.len(), 4);
    assert_eq!(por_nombre["a"].clave_padre, fuente.clave_raiz());
    assert_eq!(por_nombre["raiz.txt"].clave_padre, fuente.clave_raiz());
    assert_eq!(por_nombre["b"].clave_padre, por_nombre["a"].clave);
    assert_eq!(por_nombre["hoja.txt"].clave_padre, por_nombre["b"].clave);
    assert_eq!(por_nombre["hoja.txt"].tamano, 5);
    assert!(por_nombre["b"].es_carpeta && !por_nombre["hoja.txt"].es_carpeta);
    assert!(por_nombre["hoja.txt"].modificado > 1_700_000_000);
    assert_eq!(fuente.carpetas_sin_acceso(), 0);
}

#[test]
fn la_barra_final_no_cambia_la_raiz() {
    let dir = tempfile::tempdir().unwrap();
    let con_barra = format!("{}{}", dir.path().display(), std::path::MAIN_SEPARATOR);
    assert_eq!(FuenteRecorrido::nueva(&con_barra).clave_raiz(), FuenteRecorrido::nueva(dir.path()).clave_raiz());
}

#[test]
fn carpeta_que_no_existe_es_error() {
    let fuente = FuenteRecorrido::nueva("Z:/no/existe/flashfind");
    assert!(fuente.enumerar(&mut |_| {}).is_err());
}

#[test]
fn texto_de_la_raiz() {
    assert_eq!(texto_de_raiz(Path::new("C:\\")), "C:");
    assert_eq!(texto_de_raiz(Path::new("/")), "/");
    assert_eq!(texto_de_raiz(Path::new("/home/")), "/home");
}

/// Corre el vigilante en otro hilo y pasa cada cambio por un canal.
fn vigilar(fuente: &FuenteRecorrido) -> Receiver<Cambio> {
    let mut vigilante = fuente.vigilar().unwrap();
    let (emisor, receptor) = channel();
    std::thread::spawn(move || while vigilante.esperar(&mut |c| emisor.send(c).unwrap_or_default()).is_ok() {});
    receptor
}

/// Espera (con tope, solo en pruebas) hasta ver un cambio que cumpla.
fn esperar_cambio(cambios: &Receiver<Cambio>, cumple: impl Fn(&Cambio) -> bool) -> bool {
    while let Ok(cambio) = cambios.recv_timeout(Duration::from_secs(10)) {
        if cumple(&cambio) {
            return true;
        }
    }
    false
}

fn es_poner(nombre: &'static str) -> impl Fn(&Cambio) -> bool {
    move |c| matches!(c, Cambio::Poner(e) if e.nombre == nombre)
}

#[test]
fn avisa_altas_renombres_y_bajas() {
    let dir = tempfile::tempdir().unwrap();
    let fuente = FuenteRecorrido::nueva(dir.path());
    fuente.enumerar(&mut |_| {}).unwrap();
    let cambios = vigilar(&fuente);

    let nuevo = dir.path().join("nuevo.txt");
    fs::write(&nuevo, b"hola").unwrap();
    assert!(esperar_cambio(&cambios, es_poner("nuevo.txt")), "no llegó el alta");

    let renombrado = dir.path().join("renombrado.txt");
    fs::rename(&nuevo, &renombrado).unwrap();
    assert!(esperar_cambio(&cambios, es_poner("renombrado.txt")), "no llegó el renombre");

    let clave = clave_de(&renombrado);
    fs::remove_file(&renombrado).unwrap();
    assert!(esperar_cambio(&cambios, |c| *c == Cambio::Quitar(clave)), "no llegó la baja");
}

#[test]
fn una_carpeta_movida_llega_con_su_contenido() {
    let afuera = tempfile::tempdir().unwrap();
    fs::create_dir_all(afuera.path().join("paquete/sub")).unwrap();
    fs::write(afuera.path().join("paquete/sub/dentro.txt"), b"x").unwrap();

    let dir = tempfile::tempdir_in(afuera.path().parent().unwrap()).unwrap();
    let fuente = FuenteRecorrido::nueva(dir.path());
    fuente.enumerar(&mut |_| {}).unwrap();
    let cambios = vigilar(&fuente);

    fs::rename(afuera.path().join("paquete"), dir.path().join("paquete")).unwrap();
    assert!(esperar_cambio(&cambios, es_poner("dentro.txt")), "no llegó el contenido de la carpeta movida");
}

#[test]
fn el_corte_despierta_a_esperar_desde_otro_hilo() {
    let dir = tempfile::tempdir().unwrap();
    let fuente = FuenteRecorrido::nueva(dir.path());
    let mut vigilante = fuente.vigilar().unwrap();
    let corte = vigilante.corte().expect("se puede cortar");
    let (listo, fin) = channel();
    let hilo = std::thread::spawn(move || {
        let resultado = vigilante.esperar(&mut |_| {});
        listo.send(resultado.is_err()).unwrap();
    });
    corte();
    assert_eq!(fin.recv_timeout(Duration::from_secs(10)), Ok(true), "esperar vuelve con error");
    hilo.join().unwrap();
    corte(); // Ya suelto: cortar otra vez no hace nada.
}

#[test]
fn cada_hilo_que_lee_se_prepara_antes() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..20 {
        fs::create_dir_all(dir.path().join(format!("c{i}/d"))).unwrap();
    }
    let preparados = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let contar = Arc::clone(&preparados);
    let fuente = FuenteRecorrido::nueva(dir.path()).con_hilos_preparados(Arc::new(move || {
        contar.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    let mut entradas = 0;
    fuente.enumerar(&mut |_| entradas += 1).unwrap();
    assert_eq!(entradas, 40);
    assert!(preparados.load(std::sync::atomic::Ordering::SeqCst) > 0, "los hilos propios se prepararon");
}
