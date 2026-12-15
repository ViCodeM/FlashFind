//! El color del código en la vista previa, como en un editor (591 lenguajes): cada lenguaje
//! por su extensión (o por su primera línea, `#!/bin/bash`). Corre en el
//! hilo de la vista previa; las gramáticas se cargan la primera vez que se
//! colorea algo y se quedan mientras la ventana completa siga abierta.

use std::ops::Range;

use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Style, Theme};
use syntect::parsing::{SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;
use two_face::theme::EmbeddedThemeName;

/// Las gramáticas de `bat` más las de pysyntect (PowerShell, VB.NET, Ada…),
/// juntas por `herramientas/sintaxis`.
static SINTAXIS: &[u8] = include_bytes!("../../sintaxis/sintaxis.packdump");

/// Extensiones que la gramática no anota pero que son de un lenguaje que sí
/// conoce: se colorean como ese.
const PARECIDAS: &[(&str, &str)] = &[
    ("jsx", "js"),
    ("mjs", "js"),
    ("cjs", "js"),
    ("mts", "ts"),
    ("cts", "ts"),
    ("astro", "html"),
    ("jsonc", "json"),
    ("json5", "json"),
    ("props", "xml"),
    ("targets", "xml"),
    ("csproj", "xml"),
    ("vbproj", "xml"),
    ("fsproj", "xml"),
    ("vcxproj", "xml"),
    ("xaml", "xml"),
    ("svg", "xml"),
    ("ada", "adb"),
    // Sin gramática propia: el lenguaje en que se basan.
    ("vbs", "vb"),
    ("cshtml", "html"),
    ("razor", "html"),
    ("blade", "html"),
    ("mdx", "md"),
    ("mojo", "py"),
    ("gleam", "rs"),
    ("cairo", "rs"),
];

/// Más líneas no se colorean (se ven igual, en el color del texto).
const MAXIMO_DE_LINEAS: usize = 3_000;

/// Un pedazo del texto con su estilo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tramo {
    pub rango: Range<usize>,
    /// `0xRRGGBB`.
    pub color: u32,
    pub negrita: bool,
    pub cursiva: bool,
}

pub struct Coloreador {
    sintaxis: SyntaxSet,
    oscuro: Theme,
    claro: Theme,
}

impl Coloreador {
    pub fn nuevo() -> Self {
        let temas = two_face::theme::extra();
        Self {
            sintaxis: syntect::dumps::from_binary(SINTAXIS),
            oscuro: temas.get(EmbeddedThemeName::OneHalfDark).clone(),
            claro: temas.get(EmbeddedThemeName::OneHalfLight).clone(),
        }
    }

    /// Si se conoce el lenguaje de este archivo.
    pub fn conoce(&self, extension: &str) -> bool {
        self.por_extension(extension).is_some()
    }

    fn por_extension(&self, extension: &str) -> Option<&SyntaxReference> {
        let s = &self.sintaxis;
        s.find_syntax_by_extension(extension).or_else(|| {
            let (_, base) = PARECIDAS.iter().find(|(e, _)| *e == extension)?;
            s.find_syntax_by_extension(base)
        })
    }

    /// Los tramos con color. Vacío si no se conoce el lenguaje.
    pub fn colorear(&self, texto: &str, extension: &str, oscuro: bool) -> Vec<Tramo> {
        let Some(sintaxis) = self.lenguaje(texto, extension) else { return Vec::new() };
        let tema = if oscuro { &self.oscuro } else { &self.claro };
        let mut resaltador = HighlightLines::new(sintaxis, tema);
        let mut tramos: Vec<Tramo> = Vec::new();
        let mut inicio = 0;
        for linea in LinesWithEndings::from(texto).take(MAXIMO_DE_LINEAS) {
            let Ok(pedazos) = resaltador.highlight_line(linea, &self.sintaxis) else { break };
            for (estilo, pedazo) in pedazos {
                juntar(&mut tramos, tramo(estilo, inicio..inicio + pedazo.len()));
                inicio += pedazo.len();
            }
        }
        tramos
    }

    fn lenguaje(&self, texto: &str, extension: &str) -> Option<&SyntaxReference> {
        let s = &self.sintaxis;
        self.por_extension(extension)
            .or_else(|| s.find_syntax_by_first_line(texto.lines().next().unwrap_or_default()))
            .filter(|l| l.name != "Plain Text")
    }
}

fn tramo(estilo: Style, rango: Range<usize>) -> Tramo {
    let c = estilo.foreground;
    Tramo {
        rango,
        color: u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b),
        negrita: estilo.font_style.contains(FontStyle::BOLD),
        cursiva: estilo.font_style.contains(FontStyle::ITALIC),
    }
}

/// Dos tramos seguidos con el mismo estilo son uno: menos piezas que dibujar.
fn juntar(tramos: &mut Vec<Tramo>, tramo: Tramo) {
    match tramos.last_mut() {
        Some(ultimo)
            if ultimo.rango.end == tramo.rango.start
                && (ultimo.color, ultimo.negrita, ultimo.cursiva) == (tramo.color, tramo.negrita, tramo.cursiva) =>
        {
            ultimo.rango.end = tramo.rango.end;
        }
        _ => tramos.push(tramo),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn colorea_varios_lenguajes_y_cubre_todo_el_texto() {
        let c = Coloreador::nuevo();
        let ejemplos = [
            ("rs", "fn main() {\n    let x = \"hola\";\n}\n"),
            ("py", "def f(x):\n    return 'a'  # nota\n"),
            ("ts", "const a: number = 1;\n"),
            ("toml", "[paquete]\nnombre = \"x\"\n"),
            ("cs", "class A { int x = 1; }\n"),
            ("json", "{\"a\": [1, true]}\n"),
        ];
        for (ext, texto) in ejemplos {
            let tramos = c.colorear(texto, ext, true);
            assert!(tramos.len() > 1, "{ext}: debía tener varios colores");
            assert_eq!(tramos.last().unwrap().rango.end, texto.len(), "{ext}");
            assert!(tramos.windows(2).all(|p| p[0].rango.end == p[1].rango.start), "{ext}: sin huecos");
        }
    }

    #[test]
    fn las_parecidas_se_colorean_como_su_lenguaje() {
        let c = Coloreador::nuevo();
        let texto = "const a = <div>{x}</div>;\n";
        for ext in ["jsx", "mjs", "cjs", "mts", "astro", "jsonc", "csproj"] {
            assert!(c.conoce(ext), "{ext}");
        }
        assert!(c.colorear(texto, "jsx", true).len() > 1);
    }

    #[test]
    fn por_la_primera_linea_y_sin_lenguaje_no_colorea() {
        let c = Coloreador::nuevo();
        assert!(!c.colorear("#!/bin/bash\necho hola\n", "", true).is_empty());
        assert!(c.colorear("solo texto\n", "txt", true).is_empty());
        assert!(c.conoce("rs") && !c.conoce("zzz"));
    }

    #[test]
    fn tambien_los_que_no_trae_bat() {
        let c = Coloreador::nuevo();
        let faltan: Vec<_> = [
            "ps1", "psm1", "vb", "vbs", "ada", "hx", "abap", "ahk", "au3", "hbs", "pug", "prisma", "nu", "hlsl",
            "cshtml", "razor", "blade", "mdx", "mojo", "gleam", "cairo", "cob", "php", "dart", "kt", "vue", "cmd",
            "bat", "sh",
        ]
        .into_iter()
        .filter(|e| !c.conoce(e))
        .collect();
        assert!(faltan.is_empty(), "sin colores: {faltan:?}");
        assert!(c.colorear("$a = Get-Item 'x' # nota\n", "ps1", true).len() > 1, "PowerShell con color");
    }

    #[test]
    fn claro_y_oscuro_dan_colores_distintos() {
        let c = Coloreador::nuevo();
        let texto = "let x = 1;\n";
        assert_ne!(c.colorear(texto, "rs", true), c.colorear(texto, "rs", false));
    }
}
