//! Tamaños de la barra. Su alto sigue a lo que muestra: sin texto es solo
//! el buscador y el pie; con resultados crece hacia abajo hasta el alto que
//! eligió el usuario.

pub const ANCHO: f32 = 760.;
pub const ANCHO_MINIMO: f32 = 480.;
pub const ALTO_CABEZA: f32 = 52.;
pub const ALTO_FILA: f32 = 46.;
pub const ALTO_PIE: f32 = 38.;
/// Los títulos que ordenan, sobre los resultados de la barra.
pub const ALTO_ORDEN: f32 = 28.;
/// La ventana completa: filas de una línea, como una tabla.
pub const ALTO_FILA_TABLA: f32 = 34.;
pub const ALTO_ENCABEZADO: f32 = 34.;
pub const ANCHO_TAMANO: f32 = 96.;
pub const ANCHO_FECHA: f32 = 140.;
/// Grosor de los bordes que se toman para cambiar el tamaño.
pub const BORDE: f32 = 6.;
/// Margen arriba y abajo de la lista.
const MARGEN_LISTA: f32 = 12.;
const FILAS_MINIMAS: u32 = 3;
const FILAS_MAXIMAS: u32 = 40;
use crate::busqueda::estado::FILAS_DE_FABRICA;

/// Alto con `filas` resultados (o un mensaje, que ocupa una fila). Con
/// resultados van encima los títulos que ordenan.
pub fn alto(filas: usize, hay_mensaje: bool) -> f32 {
    let lista = match (filas, hay_mensaje) {
        (_, true) => ALTO_FILA + MARGEN_LISTA,
        (0, false) => 0.,
        (n, false) => ALTO_ORDEN + n as f32 * ALTO_FILA + MARGEN_LISTA,
    };
    ALTO_CABEZA + lista + ALTO_PIE
}

/// El alto máximo más chico que se deja elegir.
pub fn alto_minimo() -> f32 {
    alto(FILAS_MINIMAS as usize, false)
}

pub fn alto_de_fabrica() -> f32 {
    alto(FILAS_DE_FABRICA as usize, false)
}

/// Cuántas filas caben en un alto máximo.
pub fn filas_que_caben(alto_maximo: f32) -> u32 {
    let lista = alto_maximo - ALTO_CABEZA - ALTO_ORDEN - ALTO_PIE - MARGEN_LISTA;
    ((lista / ALTO_FILA).floor().max(0.) as u32).clamp(FILAS_MINIMAS, FILAS_MAXIMAS)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crece_con_los_resultados() {
        assert_eq!(alto(0, false), 90.);
        assert_eq!(alto(0, true), 90. + 46. + 12.);
        assert_eq!(alto(8, false), 90. + 28. + 8. * 46. + 12.);
    }

    #[test]
    fn el_alto_elegido_dice_cuantas_filas_caben() {
        assert_eq!(filas_que_caben(alto_de_fabrica()), FILAS_DE_FABRICA);
        assert_eq!(filas_que_caben(alto(12, false) + 20.), 12, "lo que sobra no alcanza otra fila");
        assert_eq!(filas_que_caben(50.), FILAS_MINIMAS);
        assert_eq!(filas_que_caben(99_999.), FILAS_MAXIMAS);
    }
}
