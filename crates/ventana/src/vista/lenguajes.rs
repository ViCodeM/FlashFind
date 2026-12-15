//! La insignia de cada lenguaje de programación en la lista (RS, PY, JS…),
//! con el color con que GitHub marca cada lenguaje. Windows les pone a casi
//! todos la misma hoja blanca; así se distinguen de un vistazo.

/// Abreviatura y color (`0xRRGGBB`) de un lenguaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Insignia {
    pub texto: &'static str,
    pub color: u32,
}

/// Extensiones → insignia. Varias extensiones pueden compartir lenguaje.
const TABLA: &[(&[&str], &str, u32)] = &[
    (&["rs"], "RS", 0xDEA584),
    (&["py", "pyw", "pyi", "ipynb"], "PY", 0x3572A5),
    (&["js", "mjs", "cjs"], "JS", 0xF1E05A),
    (&["jsx"], "JSX", 0xF1E05A),
    (&["ts", "mts", "cts"], "TS", 0x3178C6),
    (&["tsx"], "TSX", 0x3178C6),
    (&["go"], "GO", 0x00ADD8),
    (&["c"], "C", 0x555555),
    (&["h"], "H", 0x555555),
    (&["cpp", "cc", "cxx", "c++"], "C++", 0xF34B7D),
    (&["hpp", "hh", "hxx"], "H++", 0xF34B7D),
    (&["cs", "csx"], "C#", 0x178600),
    (&["java"], "JV", 0xB07219),
    (&["kt", "kts"], "KT", 0xA97BFF),
    (&["scala", "sc"], "SC", 0xC22D40),
    (&["groovy", "gradle"], "GR", 0x4298B8),
    (&["clj", "cljs", "cljc", "edn"], "CLJ", 0xDB5855),
    (&["php", "phtml"], "PHP", 0x4F5D95),
    (&["rb", "erb", "gemspec", "rake"], "RB", 0x701516),
    (&["swift"], "SW", 0xF05138),
    (&["m", "mm"], "OC", 0x438EFF),
    (&["dart"], "DT", 0x00B4AB),
    (&["lua"], "LUA", 0x000080),
    (&["pl", "pm"], "PL", 0x0298C3),
    (&["r", "rmd"], "R", 0x198CE7),
    (&["jl"], "JL", 0xA270BA),
    (&["hs", "lhs"], "HS", 0x5E5086),
    (&["ml", "mli"], "ML", 0xEF7A08),
    (&["fs", "fsi", "fsx"], "F#", 0xB845FC),
    (&["ex", "exs"], "EX", 0x6E4A7E),
    (&["erl", "hrl"], "ERL", 0xB83998),
    (&["elm"], "ELM", 0x60B5CC),
    (&["zig"], "ZIG", 0xEC915C),
    (&["nim"], "NIM", 0xFFC200),
    (&["v", "sv", "svh"], "V", 0xB2B7F8),
    (&["vhd", "vhdl"], "VHD", 0xADB2CB),
    (&["d"], "D", 0xBA595E),
    (&["cr"], "CR", 0x000100),
    (&["pas", "pp", "dpr"], "PAS", 0xE3F171),
    (&["f", "f90", "f95", "for"], "FTN", 0x4D41B1),
    (&["cob", "cbl"], "COB", 0x0055AA),
    (&["asm", "s"], "ASM", 0x6E4C13),
    (&["vb", "vbs", "bas"], "VB", 0x945DB7),
    (&["ps1", "psm1", "psd1"], "PS", 0x012456),
    (&["sh", "bash", "zsh", "fish", "ksh"], "SH", 0x89E051),
    (&["bat", "cmd"], "BAT", 0xC1F12E),
    (&["sql", "psql", "mysql"], "SQL", 0xE38C00),
    (&["html", "htm", "xhtml"], "HTM", 0xE34C26),
    (&["css"], "CSS", 0x663399),
    (&["scss", "sass"], "SCS", 0xC6538C),
    (&["less"], "LES", 0x1D365D),
    (&["vue"], "VUE", 0x41B883),
    (&["svelte"], "SVE", 0xFF3E00),
    (&["astro"], "AST", 0xFF5A03),
    (&["json", "jsonc", "json5"], "{ }", 0xCBCB41),
    (&["yaml", "yml"], "YML", 0xCB171E),
    (&["toml"], "TML", 0x9C4221),
    (&["xml", "xaml", "xsd", "xsl", "plist"], "XML", 0x0060AC),
    (&["csproj", "vbproj", "fsproj", "vcxproj", "props", "targets", "sln"], "NET", 0x512BD4),
    (&["md", "markdown", "mdx"], "MD", 0x083FA1),
    (&["rst"], "RST", 0x141414),
    (&["tex", "sty", "cls"], "TEX", 0x3D6117),
    (&["ini", "cfg", "conf", "properties", "env"], "CFG", 0x6D8086),
    (&["dockerfile"], "DK", 0x384D54),
    (&["tf", "hcl", "tfvars"], "TF", 0x7B42BC),
    (&["nix"], "NIX", 0x7E7EFF),
    (&["proto"], "PB", 0x4285F4),
    (&["graphql", "gql"], "GQL", 0xE10098),
    (&["cmake"], "CMK", 0x064F8C),
    (&["mk", "mak", "makefile"], "MK", 0x427819),
    (&["iss"], "ISS", 0x264B99),
    (&["ahk"], "AHK", 0x6594B9),
    (&["au3"], "AU3", 0x1C3552),
    (&["coffee"], "CF", 0x244776),
    (&["purs"], "PS", 0x1D222D),
    (&["re", "rei"], "RE", 0xFF5847),
    (&["gd"], "GD", 0x355570),
    (&["glsl", "vert", "frag", "hlsl", "wgsl"], "GLS", 0x5686A5),
    (&["sol"], "SOL", 0xAA6746),
    (&["move"], "MV", 0x4A137A),
    (&["cairo"], "CAI", 0xFF4A48),
    (&["odin"], "ODN", 0x60AFFE),
    (&["hx"], "HX", 0xDF7900),
    (&["ada", "adb", "ads"], "ADA", 0x02F88C),
    (&["lisp", "lsp", "el", "scm", "rkt"], "LSP", 0x3FB68B),
    (&["prolog", "pro"], "PRO", 0x74283C),
    (&["tcl"], "TCL", 0xE4CC98),
    (&["awk"], "AWK", 0xC30E9B),
    (&["mat"], "MAT", 0xE16737),
    (&["sas"], "SAS", 0xB34936),
    (&["abap"], "ABP", 0xE8274B),
    (&["apex", "cls-apex"], "APX", 0x1797C0),
    (&["vala"], "VAL", 0xA56DE2),
    (&["wasm", "wat"], "WSM", 0x04133B),
    (&["http", "rest"], "API", 0x005C9C),
    (&["csv", "tsv"], "CSV", 0x237346),
    (&["log"], "LOG", 0x6D8086),
    (&["lock"], "LCK", 0x6D8086),
    (&["gitignore", "gitattributes", "gitmodules"], "GIT", 0xF05032),
    (&["editorconfig"], "EC", 0xFFF1F2),
    (&["reg"], "REG", 0x0078D4),
    (&["srt", "vtt"], "SUB", 0x6D8086),
];

impl Insignia {
    /// La insignia de un archivo por su extensión, si es código.
    pub fn de(nombre: &str) -> Option<Self> {
        let extension = extension(nombre)?;
        TABLA
            .iter()
            .find(|(exts, _, _)| exts.contains(&extension.as_str()))
            .map(|&(_, texto, color)| Insignia { texto, color })
    }

    /// Texto blanco o negro, el que se lea mejor sobre ese color.
    pub fn texto_oscuro(self) -> bool {
        let (r, g, b) = ((self.color >> 16) & 0xFF, (self.color >> 8) & 0xFF, self.color & 0xFF);
        r * 299 + g * 587 + b * 114 > 150_000
    }
}

/// `Dockerfile` y `Makefile` no tienen punto: cuenta el nombre entero.
fn extension(nombre: &str) -> Option<String> {
    let minusculas = nombre.to_lowercase();
    match minusculas.rsplit_once('.') {
        Some((base, ext)) if !ext.is_empty() && !base.is_empty() => Some(ext.to_string()),
        Some((_, ext)) if !ext.is_empty() => Some(ext.to_string()),
        _ if matches!(minusculas.as_str(), "dockerfile" | "makefile") => Some(minusculas),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_lenguaje_con_su_insignia() {
        assert_eq!(Insignia::de("main.rs").map(|i| i.texto), Some("RS"));
        assert_eq!(Insignia::de("App.TSX").map(|i| i.texto), Some("TSX"));
        assert_eq!(Insignia::de("Program.cs").map(|i| i.texto), Some("C#"));
        assert_eq!(Insignia::de(".gitignore").map(|i| i.texto), Some("GIT"));
        assert_eq!(Insignia::de("Dockerfile").map(|i| i.texto), Some("DK"));
        assert_eq!(Insignia::de("foto.jpg"), None);
        assert_eq!(Insignia::de("LEEME"), None);
    }

    #[test]
    fn ninguna_extension_repetida() {
        let mut vistas = std::collections::HashSet::new();
        for (exts, _, _) in TABLA {
            for e in *exts {
                assert!(vistas.insert(*e), "repetida: {e}");
            }
        }
        assert!(vistas.len() > 150, "solo {}", vistas.len());
    }

    #[test]
    fn el_texto_se_lee_sobre_su_color() {
        assert!(Insignia::de("a.js").unwrap().texto_oscuro(), "amarillo: letra oscura");
        assert!(!Insignia::de("a.cs").unwrap().texto_oscuro(), "verde oscuro: letra blanca");
    }
}
