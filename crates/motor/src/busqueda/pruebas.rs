use flashfind_dominio::{Cambio, ContextoTiempo, EntradaNueva, ErrorConsulta, OpcionesBusqueda, leer_consulta};

use super::*;
use crate::Catalogo;

const DIA: i64 = 86_400;

fn e(clave: u64, padre: u64, nombre: &str, carpeta: bool, tamano: u64, dia: i64) -> EntradaNueva {
    EntradaNueva {
        clave,
        clave_padre: padre,
        nombre: nombre.into(),
        es_carpeta: carpeta,
        tamano,
        modificado: dia * DIA,
    }
}

fn indice() -> Indice {
    let entradas = [
        e(1, 0, "Dev", true, 0, 1),
        e(2, 1, "FlashFind", true, 0, 1),
        e(3, 2, "informe.pdf", false, 2_000_000, 10),
        e(4, 2, "Informe Final.docx", false, 30_000, 11),
        e(5, 2, "preinforme.txt", false, 10, 12),
        e(6, 1, "fotos", true, 0, 1),
        e(7, 6, "playa.JPG", false, 5_000_000, 20),
        e(8, 6, "mi informe.png", false, 900, 21),
        e(9, 0, "Año Nuevo.txt", false, 1, 22),
    ];
    let mut c = Catalogo::nuevo('\\');
    let v = c.abrir_volumen("C:", 0);
    entradas.into_iter().for_each(|x| c.aplicar(v, Cambio::Poner(x)));
    c.armar()
}

fn nombres(indice: &Indice, texto: &str, orden: Orden, direccion: Direccion) -> Vec<String> {
    let consulta = leer_consulta(texto, ContextoTiempo { ahora: 22 * DIA, desfase_seg: 0 }).unwrap();
    let peticion = Peticion {
        consulta: &consulta,
        opciones: OpcionesBusqueda::default(),
        orden,
        direccion,
        desde: 0,
        cuantos: 100,
    };
    let r = buscar(indice, &peticion).unwrap();
    assert_eq!(r.total, r.ids.len());
    r.ids.iter().map(|&id| indice.fila(id).nombre.to_string()).collect()
}

fn por_relevancia(texto: &str) -> Vec<String> {
    nombres(&indice(), texto, Orden::Relevancia, Direccion::Ascendente)
}

#[test]
fn relevancia_pone_primero_lo_exacto() {
    assert_eq!(por_relevancia("informe"), ["informe.pdf", "Informe Final.docx", "mi informe.png", "preinforme.txt"]);
}

#[test]
fn y_o_no() {
    assert_eq!(por_relevancia("informe !pre ext:pdf|png"), ["informe.pdf", "mi informe.png"]);
}

#[test]
fn sin_distinguir_mayusculas_ni_acentos_raros() {
    assert_eq!(por_relevancia("año"), ["Año Nuevo.txt"]);
    assert_eq!(por_relevancia("ext:jpg"), ["playa.JPG"]);
}

#[test]
fn rutas_con_cualquier_separador() {
    // Sin texto en el nombre, la relevancia cae al orden por nombre (" " va antes que ".").
    assert_eq!(por_relevancia("flashfind/inf"), ["Informe Final.docx", "informe.pdf"]);
    assert_eq!(por_relevancia(r"dev\fotos\"), ["mi informe.png", "playa.JPG"]);
}

#[test]
fn la_ruta_se_arma_bien_al_cambiar_de_carpeta() {
    // Cada hilo recuerda la última carpeta armada: al pasar a otra debe armar la nueva.
    let mut c = Catalogo::nuevo('\\');
    let v = c.abrir_volumen("C:", 0);
    for x in [e(1, 0, "ÁRBOL", true, 0, 1), e(2, 1, "x.txt", false, 1, 1), e(3, 0, "Otra", true, 0, 1)] {
        c.aplicar(v, Cambio::Poner(x));
    }
    c.aplicar(v, Cambio::Poner(e(4, 3, "x.txt", false, 1, 1)));
    let ix = c.armar();
    let buscar = |texto| nombres(&ix, texto, Orden::Ruta, Direccion::Ascendente);
    assert_eq!(buscar(r"árbol\x"), ["x.txt"]);
    assert_eq!(buscar(r"otra\x"), ["x.txt"]);
    assert_eq!(buscar(r"c:\*\x.txt"), ["x.txt", "x.txt"]);
    let carpetas: Vec<String> = ix.ids().map(|id| ix.fila(id).carpeta).collect();
    assert_eq!(carpetas, ["", "C:", r"C:\Otra", "C:", r"C:\ÁRBOL"]);
}

#[test]
fn comodines_tamano_fecha_y_tipo() {
    assert_eq!(por_relevancia("*.txt"), ["Año Nuevo.txt", "preinforme.txt"]);
    assert_eq!(por_relevancia("tamano:>1mb archivo:"), ["informe.pdf", "playa.JPG"]);
    assert_eq!(por_relevancia("fecha:hoy"), ["Año Nuevo.txt"]);
    // Las dos empiezan con «f»: gana el nombre más corto.
    assert_eq!(por_relevancia("carpeta:f"), ["fotos", "FlashFind"]);
}

#[test]
fn ordenes() {
    let ix = indice();
    let por = |orden, dir| nombres(&ix, "ext:pdf;png;jpg", orden, dir);
    assert_eq!(por(Orden::Nombre, Direccion::Ascendente), ["informe.pdf", "mi informe.png", "playa.JPG"]);
    assert_eq!(por(Orden::Tamano, Direccion::Descendente), ["playa.JPG", "informe.pdf", "mi informe.png"]);
    assert_eq!(por(Orden::Fecha, Direccion::Descendente), ["mi informe.png", "playa.JPG", "informe.pdf"]);
    assert_eq!(por(Orden::Ruta, Direccion::Ascendente), ["informe.pdf", "mi informe.png", "playa.JPG"]);
}

#[test]
fn paginas() {
    let ix = indice();
    let consulta = leer_consulta("", ContextoTiempo { ahora: 0, desfase_seg: 0 }).unwrap();
    let mut peticion = Peticion {
        consulta: &consulta,
        opciones: OpcionesBusqueda::default(),
        orden: Orden::Ruta,
        direccion: Direccion::Ascendente,
        desde: 2,
        cuantos: 3,
    };
    let r = buscar(&ix, &peticion).unwrap();
    assert_eq!(r.total, ix.len());
    assert_eq!(r.ids, [2, 3, 4]);
    peticion.desde = 50;
    assert!(buscar(&ix, &peticion).unwrap().ids.is_empty());
}

#[test]
fn distinguir_mayusculas_y_palabra_completa() {
    let ix = indice();
    let consulta = leer_consulta("Informe", ContextoTiempo { ahora: 0, desfase_seg: 0 }).unwrap();
    let opciones = OpcionesBusqueda { distinguir_mayusculas: true, palabra_completa: true };
    let peticion = Peticion {
        consulta: &consulta,
        opciones,
        orden: Orden::Nombre,
        direccion: Direccion::Ascendente,
        desde: 0,
        cuantos: 10,
    };
    let r = buscar(&ix, &peticion).unwrap();
    let nombres: Vec<&str> = r.ids.iter().map(|&id| ix.fila(id).nombre).collect();
    assert_eq!(nombres, ["Informe Final.docx"]);
}

#[test]
fn regex_mala_avisa() {
    let ix = indice();
    let consulta = leer_consulta("regex:(abc", ContextoTiempo { ahora: 0, desfase_seg: 0 }).unwrap();
    let peticion = Peticion {
        consulta: &consulta,
        opciones: OpcionesBusqueda::default(),
        orden: Orden::Nombre,
        direccion: Direccion::Ascendente,
        desde: 0,
        cuantos: 10,
    };
    assert!(matches!(buscar(&ix, &peticion), Err(ErrorConsulta::RegexInvalida { .. })));
}

/// Con muchos resultados cada hilo recorta mientras recorre: las páginas
/// tienen que salir igual que ordenando todo.
#[test]
fn con_muchos_resultados_la_pagina_sale_exacta() {
    let mut c = Catalogo::nuevo('\\');
    let v = c.abrir_volumen("C:", 0);
    let n: u64 = 5_000;
    for i in 1..=n {
        // Tamaños revueltos y sin repetir.
        let tamano = (i * 7_919) % 100_003;
        c.aplicar(v, Cambio::Poner(e(i, 0, &format!("f{i}.txt"), false, tamano, 1)));
    }
    let indice = c.armar();
    let mut esperado: Vec<(u64, String)> = (1..=n).map(|i| ((i * 7_919) % 100_003, format!("f{i}.txt"))).collect();
    esperado.sort_by_key(|e| std::cmp::Reverse(e.0));
    let consulta = leer_consulta("f", ContextoTiempo { ahora: 0, desfase_seg: 0 }).unwrap();
    for desde in [0, 37, 4_990] {
        let peticion = Peticion {
            consulta: &consulta,
            opciones: OpcionesBusqueda::default(),
            orden: Orden::Tamano,
            direccion: Direccion::Descendente,
            desde,
            cuantos: 10,
        };
        let r = buscar(&indice, &peticion).unwrap();
        assert_eq!(r.total, n as usize);
        let nombres: Vec<String> = r.ids.iter().map(|&id| indice.fila(id).nombre.to_string()).collect();
        let fin = (desde + 10).min(n as usize);
        let deberian: Vec<String> = esperado[desde..fin].iter().map(|(_, nombre)| nombre.clone()).collect();
        assert_eq!(nombres, deberian, "desde {desde}");
    }
}

#[test]
fn dentro_solo_lo_de_esa_carpeta_y_sus_subcarpetas() {
    let por_nombre = |t: &str| nombres(&indice(), t, Orden::Nombre, Direccion::Ascendente);
    assert_eq!(por_nombre(r"dentro:c:\dev\FOTOS"), ["mi informe.png", "playa.JPG"]);
    assert_eq!(
        por_nombre(r"informe dentro:C:\Dev\"),
        ["Informe Final.docx", "informe.pdf", "mi informe.png", "preinforme.txt"]
    );
    assert!(por_nombre(r"dentro:C:\Dev\Flash").is_empty(), "una carpeta a medias no cuenta");
    assert_eq!(por_nombre(r"dentro:C:/Dev/FlashFind"), ["Informe Final.docx", "informe.pdf", "preinforme.txt"]);
}
