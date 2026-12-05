//! Cómo se abrió el programa:
//! - sin nada (desde Inicio o con doble clic): muestra la barra;
//! - `--escondido` (al iniciar Windows): queda solo el icono junto al reloj;
//! - `--salir` (lo usa el instalador): cierra la copia abierta y espera.

pub const ESCONDIDO: &str = "--escondido";
pub const SALIR: &str = "--salir";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Abrir,
    Escondido,
    Salir,
}

impl Orden {
    pub fn de(argumentos: impl IntoIterator<Item = String>) -> Self {
        let argumentos: Vec<String> = argumentos.into_iter().collect();
        let tiene = |a: &str| argumentos.iter().any(|x| x == a);
        if tiene(SALIR) {
            Self::Salir
        } else if tiene(ESCONDIDO) {
            Self::Escondido
        } else {
            Self::Abrir
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(texto: &[&str]) -> Orden {
        Orden::de(texto.iter().map(|t| t.to_string()))
    }

    #[test]
    fn se_lee_lo_que_se_pidio() {
        assert_eq!(de(&[]), Orden::Abrir);
        assert_eq!(de(&["--escondido"]), Orden::Escondido);
        assert_eq!(de(&["--salir"]), Orden::Salir);
        assert_eq!(de(&["--escondido", "--salir"]), Orden::Salir, "salir gana");
        assert_eq!(de(&["otra-cosa"]), Orden::Abrir);
    }
}
