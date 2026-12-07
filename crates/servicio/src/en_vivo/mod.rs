//! Unidades que se conectan o se quitan con el servicio corriendo, como en
//! Everything: una USB nueva se lee sola, y al expulsarla se suelta antes
//! de que Windows diga «está en uso». Las unidades apagadas en
//! Configuración › Índice no se tocan.

/// Qué hay que agregar y qué quitar para que lo vigilado sea lo conectado.
pub fn diferencias(conectadas: &[String], vigiladas: &[String]) -> (Vec<String>, Vec<String>) {
    let esta = |lista: &[String], u: &String| lista.iter().any(|v| v.eq_ignore_ascii_case(u));
    let agregar = conectadas.iter().filter(|u| !esta(vigiladas, u)).cloned().collect();
    let quitar = vigiladas.iter().filter(|u| !esta(conectadas, u)).cloned().collect();
    (agregar, quitar)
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
}
