//! Buscar texto dentro de los archivos, sin índice: se lee cada archivo en
//! el momento, con los permisos de quien busca (nunca los del servicio).
//!
//! - Texto y código: el archivo tal cual (UTF-8, o UTF-16 si trae su marca).
//! - Office moderno y OpenDocument (docx, xlsx, pptx, odt, ods, odp): por
//!   dentro son un zip con XML; se lee solo el texto de las partes que lo tienen.
//! - PDF: el texto de sus páginas (los escaneados, que son imágenes, no).
//!
//! Sin pantalla: la ventana decide qué archivos revisar y cómo mostrarlo.

mod office;
mod pdf;
mod texto;

use std::path::Path;

/// Las extensiones que son texto (también las usa la vista previa).
pub const TEXTOS: &[&str] = &[
    "txt",
    "md",
    "log",
    "csv",
    "tsv",
    "ini",
    "cfg",
    "conf",
    "toml",
    "yaml",
    "yml",
    "json",
    "jsonc",
    "xml",
    "html",
    "htm",
    "css",
    "scss",
    "sass",
    "less",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "vue",
    "svelte",
    "rs",
    "py",
    "go",
    "c",
    "h",
    "cpp",
    "hpp",
    "cc",
    "cs",
    "java",
    "kt",
    "kts",
    "php",
    "rb",
    "sql",
    "sh",
    "bash",
    "zsh",
    "fish",
    "ps1",
    "psm1",
    "psd1",
    "bat",
    "cmd",
    "iss",
    "env",
    "gitignore",
    "lock",
    "svg",
    "srt",
    "lua",
    "swift",
    "dart",
    "r",
    "pl",
    "scala",
    "hs",
    "ex",
    "exs",
    "erl",
    "fs",
    "vb",
    "zig",
    "nim",
    "proto",
    "gradle",
    "dockerfile",
    "makefile",
    "cmake",
    "tf",
    "hcl",
    "graphql",
    "properties",
    "xaml",
    "csproj",
    "sln",
    "vcxproj",
    "props",
    "reg",
    "nix",
    "tex",
];

/// Office moderno y OpenDocument: un zip con el texto en XML.
pub const OFFICE: &[&str] = &["docx", "docm", "xlsx", "xlsm", "pptx", "pptm", "odt", "ods", "odp"];

/// Lo que se busca dentro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buscado {
    texto: String,
    mayusculas: bool,
}

impl Buscado {
    /// `None` si no hay nada que buscar.
    pub fn nuevo(texto: &str, mayusculas: bool) -> Option<Self> {
        let texto = texto.trim();
        if texto.is_empty() {
            return None;
        }
        let texto = if mayusculas { texto.to_string() } else { texto.to_lowercase() };
        Some(Self { texto, mayusculas })
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    /// Si `pedazo` lo contiene.
    fn en(&self, pedazo: &str) -> bool {
        if self.mayusculas { pedazo.contains(&self.texto) } else { pedazo.to_lowercase().contains(&self.texto) }
    }
}

/// Cómo le fue a un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lectura {
    Esta,
    NoEsta,
    /// No se revisó (binario, más grande que el tope, protegido, no se pudo abrir).
    Saltado,
}

/// Si el archivo lo contiene, con lo que se sabe leer según su extensión.
/// `tope` es lo más que se lee de un archivo (en bytes).
pub fn buscar(ruta: &Path, buscado: &Buscado, tope: u64) -> Lectura {
    let extension = ruta.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let tamano = std::fs::metadata(ruta).map(|m| m.len()).unwrap_or(u64::MAX);
    if tamano > tope {
        return Lectura::Saltado;
    }
    let hallado = if extension == "pdf" {
        pdf::contiene(ruta, buscado)
    } else if OFFICE.contains(&extension.as_str()) {
        office::contiene(ruta, buscado, tope)
    } else if TEXTOS.contains(&extension.as_str()) {
        texto::contiene(ruta, buscado)
    } else {
        None
    };
    match hallado {
        Some(true) => Lectura::Esta,
        Some(false) => Lectura::NoEsta,
        None => Lectura::Saltado,
    }
}

/// Si sabe leer esa extensión.
pub fn sabe_leer(extension: &str) -> bool {
    let extension = extension.to_lowercase();
    TEXTOS.contains(&extension.as_str()) || OFFICE.contains(&extension.as_str()) || extension == "pdf"
}

/// Todas las que sabe leer, como las pide la consulta (`txt;md;docx…`).
pub fn extensiones_para_consulta() -> String {
    TEXTOS.iter().chain(OFFICE).chain(&["pdf"]).copied().collect::<Vec<_>>().join(";")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_mayusculas_da_igual_como_se_escriba() {
        let b = Buscado::nuevo("  Factura ", false).unwrap();
        assert!(b.en("la FACTURA de enero"));
        let exacto = Buscado::nuevo("Factura", true).unwrap();
        assert!(!exacto.en("la factura"));
        assert!(Buscado::nuevo("   ", false).is_none());
    }

    #[test]
    fn lo_grande_y_lo_desconocido_se_salta() {
        let carpeta = tempfile::tempdir().unwrap();
        let b = Buscado::nuevo("hola", false).unwrap();
        let nota = carpeta.path().join("nota.txt");
        std::fs::write(&nota, "hola mundo").unwrap();
        assert_eq!(buscar(&nota, &b, 1024), Lectura::Esta);
        assert_eq!(buscar(&nota, &b, 3), Lectura::Saltado, "más grande que el tope");
        let foto = carpeta.path().join("foto.jpg");
        std::fs::write(&foto, "hola").unwrap();
        assert_eq!(buscar(&foto, &b, 1024), Lectura::Saltado);
        assert!(sabe_leer("XLSX") && sabe_leer("rs") && !sabe_leer("exe"));
        assert!(extensiones_para_consulta().contains(";docx;"));
    }
}
