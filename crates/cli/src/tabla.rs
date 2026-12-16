//! Cómo se ven los resultados: numerados (para `:abrir 3`), el nombre con
//! lo buscado resaltado, la carpeta tenue y recortada al ancho de la
//! terminal, el tamaño y la fecha a la derecha.

use flashfind_protocolo::Fila;

use crate::estilo::{self, pintar};
use crate::formato;

/// Lo que ocupan el número, el tamaño, la fecha y los espacios.
const FIJO: usize = 4 + 2 + 10 + 2 + 16 + 4;
/// Si no se sabe el ancho de la terminal.
const ANCHO_DE_FABRICA: usize = 120;

pub fn ancho_de_la_terminal() -> usize {
    terminal_size::terminal_size().map_or(ANCHO_DE_FABRICA, |(w, _)| usize::from(w.0)).max(60)
}

/// Una fila, ya pintada, con su número (desde 1).
pub fn fila(numero: usize, fila: &Fila, palabras: &[String], ancho: usize) -> String {
    let libre = ancho.saturating_sub(FIJO).max(30);
    let ancho_nombre = (libre * 2 / 5).clamp(16, 60);
    let ancho_carpeta = libre.saturating_sub(ancho_nombre + 2);
    let nombre = recortar_final(&fila.nombre, ancho_nombre);
    let relleno = " ".repeat(ancho_nombre.saturating_sub(nombre.chars().count()));
    let estilo = if fila.es_carpeta { estilo::CARPETA } else { estilo::ARCHIVO };
    let carpeta = recortar_en_medio(&fila.carpeta, ancho_carpeta);
    let relleno_carpeta = " ".repeat(ancho_carpeta.saturating_sub(carpeta.chars().count()));
    let tamano = if fila.es_carpeta { "carpeta".to_string() } else { formato::tamano(fila.tamano) };
    format!(
        "{} {}{relleno}  {}{relleno_carpeta}  {}  {}",
        pintar(format!("{numero:>3}"), estilo::TENUE),
        resaltar(&nombre, palabras, estilo),
        pintar(carpeta, estilo::TENUE),
        pintar(format!("{tamano:>10}"), if fila.es_carpeta { estilo::TENUE } else { estilo::TAMANO }),
        pintar(formato::fecha(fila.modificado), estilo::TENUE),
    )
}

/// Las palabras sueltas de la consulta (sin filtros como `ext:` ni `!`),
/// en minúsculas, para resaltarlas en el nombre.
pub fn palabras(consulta: &str) -> Vec<String> {
    consulta
        .split_whitespace()
        .map(|p| p.trim_matches('"'))
        .filter(|p| !p.is_empty() && !p.contains(':') && !p.starts_with('!') && *p != "|")
        .map(str::to_lowercase)
        .collect()
}

/// El nombre con cada aparición de lo buscado en otro color.
fn resaltar(nombre: &str, palabras: &[String], estilo: anstyle::Style) -> String {
    let minusculas: Vec<char> = nombre.chars().flat_map(char::to_lowercase).collect();
    let letras: Vec<char> = nombre.chars().collect();
    // Si pasar a minúsculas cambia el largo (letras raras), no se resalta.
    if minusculas.len() != letras.len() {
        return pintar(nombre, estilo);
    }
    let mut marcada = vec![false; letras.len()];
    for palabra in palabras {
        let buscada: Vec<char> = palabra.chars().collect();
        if buscada.is_empty() || buscada.len() > minusculas.len() {
            continue;
        }
        for inicio in 0..=minusculas.len() - buscada.len() {
            if minusculas[inicio..inicio + buscada.len()] == buscada[..] {
                marcada[inicio..inicio + buscada.len()].fill(true);
            }
        }
    }
    let mut salida = String::new();
    let mut i = 0;
    while i < letras.len() {
        let fin = (i..letras.len()).find(|&j| marcada[j] != marcada[i]).unwrap_or(letras.len());
        let trozo: String = letras[i..fin].iter().collect();
        salida.push_str(&pintar(trozo, if marcada[i] { estilo::COINCIDE } else { estilo }));
        i = fin;
    }
    salida
}

fn recortar_final(texto: &str, ancho: usize) -> String {
    if texto.chars().count() <= ancho {
        return texto.to_string();
    }
    let mut corto: String = texto.chars().take(ancho.saturating_sub(1)).collect();
    corto.push('…');
    corto
}

/// Las rutas largas pierden el medio: se ve la unidad y la carpeta final.
fn recortar_en_medio(texto: &str, ancho: usize) -> String {
    let largo = texto.chars().count();
    if largo <= ancho {
        return texto.to_string();
    }
    if ancho < 5 {
        return recortar_final(texto, ancho);
    }
    let inicio = (ancho - 1) / 3;
    let final_ = ancho - 1 - inicio;
    let principio: String = texto.chars().take(inicio).collect();
    let resto: String = texto.chars().skip(largo - final_).collect();
    format!("{principio}…{resto}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sin_color(texto: &str) -> String {
        let mut salida = String::new();
        let mut dentro = false;
        for c in texto.chars() {
            match (dentro, c) {
                (false, '\u{1b}') => dentro = true,
                (true, 'm') => dentro = false,
                (false, c) => salida.push(c),
                _ => {}
            }
        }
        salida
    }

    #[test]
    fn solo_las_palabras_sueltas() {
        assert_eq!(palabras(r#"Factura ext:pdf !temp "mis fotos" | x"#), ["factura", "mis", "fotos", "x"]);
    }

    #[test]
    fn resalta_sin_cambiar_el_texto() {
        let r = resaltar("MiFactura2024.pdf", &["factura".into()], estilo::ARCHIVO);
        assert_eq!(sin_color(&r), "MiFactura2024.pdf");
        assert!(r.contains(&pintar("Factura", estilo::COINCIDE)));
    }

    #[test]
    fn las_rutas_largas_pierden_el_medio() {
        assert_eq!(recortar_en_medio(r"C:\Dev", 20), r"C:\Dev");
        let r = recortar_en_medio(r"C:\Usuarios\Victor\Documentos\Proyectos\FlashFind\src", 20);
        assert_eq!(r.chars().count(), 20);
        assert!(r.starts_with(r"C:\") && r.ends_with("src") && r.contains('…'));
        assert_eq!(recortar_final("abcdef", 4), "abc…");
    }

    #[test]
    fn la_fila_cabe_en_la_terminal() {
        let f =
            Fila { nombre: "x".repeat(200), carpeta: "y".repeat(300), es_carpeta: false, tamano: 1024, modificado: 0 };
        for ancho in [60, 80, 120, 200] {
            let largo = sin_color(&fila(1, &f, &[], ancho)).chars().count();
            assert!(largo <= ancho.max(FIJO + 30 + 2), "{largo} > {ancho}");
        }
    }
}
