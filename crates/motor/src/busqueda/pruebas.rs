use flashfind_dominio::{
    ContextoTiempo, EntradaNueva, ErrorConsulta, ErrorFuente, FuenteVolumen, OpcionesBusqueda, leer_consulta,
};

use super::*;
use crate::ConstructorIndice;

struct FuenteFija(Vec<EntradaNueva>);

impl FuenteVolumen for FuenteFija {
    fn raiz(&self) -> &str {
        "C:"
    }
    fn clave_raiz(&self) -> u64 {
        0
    }
    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        self.0.iter().cloned().for_each(destino);
        Ok(())
    }
}

const DIA: i64 = 86_400;

fn e(clave: u64, padre: u64, nombre: &str, carpeta: bool, tamano: u64, dia: i64) -> EntradaNueva {
    EntradaNueva { clave, clave_padre: padre, nombre: nombre.into(), es_carpeta: carpeta, tamano, modificado: dia * DIA }
}

fn indice() -> Indice {
    let fuente = FuenteFija(vec![
        e(1, 0, "Dev", true, 0, 1),
        e(2, 1, "FlashFind", true, 0, 1),
        e(3, 2, "informe.pdf", false, 2_000_000, 10),
        e(4, 2, "Informe Final.docx", false, 30_000, 11),
        e(5, 2, "preinforme.txt", false, 10, 12),
        e(6, 1, "fotos", true, 0, 1),
        e(7, 6, "playa.JPG", false, 5_000_000, 20),
        e(8, 6, "mi informe.png", false, 900, 21),
        e(9, 0, "Año Nuevo.txt", false, 1, 22),
    ]);
    let mut c = ConstructorIndice::nuevo('\\');
    c.cargar(&fuente).unwrap();
    c.finalizar()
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
    assert_eq!(
        por_relevancia("informe"),
        ["informe.pdf", "Informe Final.docx", "mi informe.png", "preinforme.txt"]
    );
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
    let peticion =
        Peticion { consulta: &consulta, opciones, orden: Orden::Nombre, direccion: Direccion::Ascendente, desde: 0, cuantos: 10 };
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
