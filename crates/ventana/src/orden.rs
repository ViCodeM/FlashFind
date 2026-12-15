//! Cómo se abrió el programa:
//! - sin nada (desde Inicio o con doble clic): muestra la ventana completa;
//! - `--escondido` (al iniciar Windows): queda solo el icono junto al reloj;
//! - `--salir` (lo usa el instalador): cierra la copia abierta y espera;
//! - desde el clic derecho del Explorador, con una ruta: `--buscar-en`
//!   (carpeta), `--su-carpeta`, `--mismo-nombre`, `--mismo-tipo` y
//!   `--duplicados` (archivo). Abren la ventana completa con esa búsqueda.

use std::path::Path;

pub const ESCONDIDO: &str = "--escondido";
pub const SALIR: &str = "--salir";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orden {
    Abrir,
    Escondido,
    Salir,
    /// Abrir la ventana completa buscando este texto.
    Buscar(String),
}

/// Lo que se pide desde el clic derecho sobre una ruta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pedido {
    BuscarEn,
    SuCarpeta,
    MismoNombre,
    MismoTipo,
    Duplicados,
}

const PEDIDOS: [(&str, Pedido); 5] = [
    ("--buscar-en", Pedido::BuscarEn),
    ("--su-carpeta", Pedido::SuCarpeta),
    ("--mismo-nombre", Pedido::MismoNombre),
    ("--mismo-tipo", Pedido::MismoTipo),
    ("--duplicados", Pedido::Duplicados),
];

impl Orden {
    pub fn de(argumentos: impl IntoIterator<Item = String>) -> Self {
        let argumentos: Vec<String> = argumentos.into_iter().collect();
        let tiene = |a: &str| argumentos.iter().any(|x| x == a);
        if tiene(SALIR) {
            return Self::Salir;
        }
        if tiene(ESCONDIDO) {
            return Self::Escondido;
        }
        Self::de_un_pedido(&argumentos).unwrap_or(Self::Abrir)
    }

    fn de_un_pedido(argumentos: &[String]) -> Option<Self> {
        let (i, pedido) = argumentos
            .iter()
            .enumerate()
            .find_map(|(i, a)| PEDIDOS.iter().find(|(n, _)| n == a).map(|(_, p)| (i, *p)))?;
        let ruta = argumentos.get(i + 1).filter(|r| !r.trim().is_empty())?;
        let tamano = || std::fs::metadata(ruta).map(|m| m.len()).unwrap_or(0);
        let tamano = if pedido == Pedido::Duplicados { tamano() } else { 0 };
        Some(Self::Buscar(consulta(pedido, Path::new(ruta.trim_matches('"')), tamano)))
    }
}

/// El texto de búsqueda para cada pedido. `tamano` solo cuenta en duplicados.
fn consulta(pedido: Pedido, ruta: &Path, tamano: u64) -> String {
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let padre = ruta.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    match pedido {
        Pedido::BuscarEn => dentro(&ruta.to_string_lossy()),
        Pedido::SuCarpeta => dentro(&padre),
        Pedido::MismoNombre => {
            let base = nombre.split_once('.').map_or(nombre.as_str(), |(b, _)| b);
            format!(r#"regex:"^{}(\..*)?$""#, escapar(base))
        }
        Pedido::MismoTipo => match nombre.rsplit_once('.') {
            Some((_, ext)) if !ext.is_empty() => format!("ext:{ext}"),
            _ => r#"archivo: regex:"^[^.]*$""#.to_string(),
        },
        Pedido::Duplicados => format!(r#"regex:"^{}$" tamano:{tamano}"#, escapar(&nombre)),
    }
}

/// Con un espacio al final, listo para seguir escribiendo.
fn dentro(carpeta: &str) -> String {
    format!(r#"dentro:"{carpeta}" "#)
}

/// Lo que en una expresión regular tiene otro sentido va escapado.
fn escapar(texto: &str) -> String {
    let mut fuera = String::with_capacity(texto.len());
    for c in texto.chars() {
        if r"\.+*?()|[]{}^$#&-~".contains(c) {
            fuera.push('\\');
        }
        fuera.push(c);
    }
    fuera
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
        assert_eq!(de(&["--buscar-en"]), Orden::Abrir, "sin ruta no hay búsqueda");
    }

    #[test]
    fn el_clic_derecho_arma_la_busqueda() {
        assert_eq!(de(&["--buscar-en", r"C:\mis fotos"]), Orden::Buscar(r#"dentro:"C:\mis fotos" "#.into()));
        let foto = Path::new(r"C:\fotos\playa (1).v2.jpg");
        assert_eq!(consulta(Pedido::SuCarpeta, foto, 0), r#"dentro:"C:\fotos" "#);
        assert_eq!(consulta(Pedido::MismoNombre, foto, 0), r#"regex:"^playa \(1\)(\..*)?$""#);
        assert_eq!(consulta(Pedido::MismoTipo, foto, 0), "ext:jpg");
        assert_eq!(consulta(Pedido::Duplicados, foto, 42), r#"regex:"^playa \(1\)\.v2\.jpg$" tamano:42"#);
        assert_eq!(consulta(Pedido::MismoTipo, Path::new(r"C:\LEEME"), 0), r#"archivo: regex:"^[^.]*$""#);
    }

    #[test]
    fn la_busqueda_se_entiende() {
        let ctx = flashfind_dominio::ContextoTiempo { ahora: 0, desfase_seg: 0 };
        let foto = Path::new(r"C:\fotos\a+b (1).jpg");
        for pedido in PEDIDOS.map(|(_, p)| p) {
            let texto = consulta(pedido, foto, 7);
            assert!(flashfind_dominio::leer_consulta(&texto, ctx).is_ok(), "{texto}");
        }
    }
}
