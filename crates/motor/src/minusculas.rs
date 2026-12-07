//! Mayúsculas y minúsculas al vuelo: el índice guarda cada nombre una sola
//! vez, tal cual, y aquí se pasa a minúsculas solo lo que se está mirando.
//! Todo usa la misma regla (letra por letra), así buscar, ordenar al armar y
//! ordenar al mezclar coinciden siempre.

use std::cmp::Ordering;

/// Deja en `destino` el texto en minúsculas.
pub(crate) fn minusculas(texto: &str, destino: &mut String) {
    destino.clear();
    agregar_minusculas(texto, destino);
}

/// Agrega a `destino` el texto en minúsculas. Como va letra por letra, pasar
/// por partes da lo mismo que pasar todo junto.
pub(crate) fn agregar_minusculas(texto: &str, destino: &mut String) {
    if texto.is_ascii() {
        let desde = destino.len();
        destino.push_str(texto);
        destino[desde..].make_ascii_lowercase();
    } else {
        destino.extend(letras(texto));
    }
}

pub(crate) fn en_minusculas(texto: &str) -> String {
    let mut destino = String::with_capacity(texto.len());
    minusculas(texto, &mut destino);
    destino
}

/// Orden de nombres: sin importar mayúsculas y, si empatan, tal cual (así
/// «a» y «A» siempre quedan en el mismo orden).
pub(crate) fn comparar_nombres(a: &str, b: &str) -> Ordering {
    sin_mayusculas(a, b).then_with(|| a.cmp(b))
}

fn sin_mayusculas(a: &str, b: &str) -> Ordering {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    // Lo común es ASCII: se compara byte a byte hasta el primer carácter que no lo es.
    let mut i = 0;
    while i < x.len() && i < y.len() && x[i].is_ascii() && y[i].is_ascii() {
        match x[i].to_ascii_lowercase().cmp(&y[i].to_ascii_lowercase()) {
            Ordering::Equal => i += 1,
            distinto => return distinto,
        }
    }
    // `i` cae en un borde de carácter: lo anterior es ASCII en los dos.
    letras(&a[i..]).cmp(letras(&b[i..]))
}

fn letras(texto: &str) -> impl Iterator<Item = char> + '_ {
    texto.chars().flat_map(char::to_lowercase)
}

/// Un nombre que se ordena con [`comparar_nombres`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Nombre<'a>(pub &'a str);

impl PartialOrd for Nombre<'_> {
    fn partial_cmp(&self, otro: &Self) -> Option<Ordering> {
        Some(self.cmp(otro))
    }
}

impl Ord for Nombre<'_> {
    fn cmp(&self, otro: &Self) -> Ordering {
        comparar_nombres(self.0, otro.0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn igual_que_comparar_los_textos_en_minusculas() {
        let nombres =
            ["a", "A", "ab", "aB", "Año", "año", "anzuelo", "Ñu", "nu", "Z", "z.txt", "", "É", "e", "ÉL", "Él"];
        for a in nombres {
            for b in nombres {
                let esperado = en_minusculas(a).cmp(&en_minusculas(b)).then_with(|| a.cmp(b));
                assert_eq!(comparar_nombres(a, b), esperado, "{a} contra {b}");
            }
        }
    }

    #[test]
    fn pasa_a_minusculas() {
        let mut destino = String::from("basura");
        minusculas("Año NUEVO.TXT", &mut destino);
        assert_eq!(destino, "año nuevo.txt");
        minusculas("ABC", &mut destino);
        assert_eq!(destino, "abc");
    }
}
