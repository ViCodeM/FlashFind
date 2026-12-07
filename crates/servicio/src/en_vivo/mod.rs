//! Unidades que se conectan o se quitan con el servicio corriendo, como en
//! Everything: una USB nueva se lee sola, y al expulsarla se suelta antes
//! de que Windows diga «está en uso». Las unidades apagadas en
//! Configuración › Índice no se tocan.

/// Qué hay que agregar y qué quitar para que lo vigilado sea lo conectado.
/// Solo cuentan las unidades con letra: las carpetas de red van aparte.
pub fn diferencias(conectadas: &[String], vigiladas: &[String]) -> (Vec<String>, Vec<String>) {
    let esta = |lista: &[String], u: &String| lista.iter().any(|v| v.eq_ignore_ascii_case(u));
    let agregar = conectadas.iter().filter(|u| !esta(vigiladas, u)).cloned().collect();
    let quitar = vigiladas.iter().filter(|u| es_unidad(u) && !esta(conectadas, u)).cloned().collect();
    (agregar, quitar)
}

/// `E:` sí; una carpeta de red no.
fn es_unidad(raiz: &str) -> bool {
    let mut letras = raiz.chars();
    matches!((letras.next(), letras.next(), letras.next()), (Some(l), Some(':'), None) if l.is_ascii_alphabetic())
}

#[cfg(windows)]
pub use windows::{prendidas, seguir_unidades};

#[cfg(windows)]
mod windows;

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista(u: &[&str]) -> Vec<String> {
        u.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn agrega_lo_nuevo_y_quita_lo_que_se_fue() {
        let (agregar, quitar) = diferencias(&lista(&["C:", "E:"]), &lista(&["C:", "d:"]));
        assert_eq!((agregar, quitar), (lista(&["E:"]), lista(&["d:"])));
    }

    #[test]
    fn sin_cambios_no_hace_nada() {
        let (agregar, quitar) = diferencias(&lista(&["C:", "E:"]), &lista(&["e:", "C:"]));
        assert!(agregar.is_empty() && quitar.is_empty());
    }

    #[test]
    fn las_carpetas_de_red_no_se_quitan() {
        let (_, quitar) = diferencias(&lista(&["C:"]), &lista(&["C:", "srv-datos", "D:"]));
        assert_eq!(quitar, lista(&["D:"]));
    }
}
