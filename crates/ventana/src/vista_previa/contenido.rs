//! Qué se muestra de cada archivo y cómo se saca, sin nada de la pantalla:
//! se decide por la extensión y se lee en el hilo de la vista previa.

use std::io::Read;
use std::path::Path;

use std::cell::OnceCell;

use super::AjustesPrevia;
use super::colores::{Coloreador, Tramo};
use crate::sistema::iconos::Pixeles;

/// Del texto solo se lee el principio: lo que cabe a la vista y un poco más.
const BYTES_DE_TEXTO: usize = 48 * 1024;
/// Lo más que se pide de lado a una miniatura.
pub const LADO_MINIATURA: i32 = 768;

const IMAGENES: [&str; 13] =
    ["jpg", "jpeg", "png", "gif", "bmp", "webp", "ico", "tif", "tiff", "heic", "heif", "avif", "jfif"];
const TEXTOS: &[&str] = &[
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

/// Cómo se muestra un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Imagen,
    Texto,
    /// Lo que se le pide a Windows: su visor o su miniatura.
    Documento,
}

impl Clase {
    pub fn de(ruta: &Path) -> Self {
        let extension = extension(ruta);
        if IMAGENES.contains(&extension.as_str()) {
            Clase::Imagen
        } else if TEXTOS.contains(&extension.as_str()) {
            Clase::Texto
        } else {
            Clase::Documento
        }
    }

    pub fn permitida(self, ajustes: &AjustesPrevia) -> bool {
        match self {
            Clase::Imagen => ajustes.imagenes,
            Clase::Texto => ajustes.texto,
            Clase::Documento => ajustes.documentos,
        }
    }
}

/// Lo que se sacó del archivo.
pub enum Contenido {
    /// El texto y sus colores (vacío si no es código o no se conoce el lenguaje).
    Texto(String, Vec<Tramo>),
    /// La miniatura de Windows (o su icono grande, si no tiene).
    Imagen(Pixeles),
    /// Para PDF, Office…: se muestra con su visor de Windows en el panel.
    Visor,
    /// No se muestra (apagado, muy grande, carpeta o no se pudo): solo los detalles.
    Nada(&'static str),
}

/// Lo que el hilo de la vista previa guarda entre un archivo y otro.
#[derive(Default)]
pub struct Herramientas {
    /// Las gramáticas pesan: se cargan con el primer código que se muestra.
    coloreador: OnceCell<Coloreador>,
}

impl Herramientas {
    fn coloreador(&self) -> &Coloreador {
        self.coloreador.get_or_init(Coloreador::nuevo)
    }
}

/// Lo que se pide de un archivo.
pub struct Pedido<'a> {
    pub ruta: &'a Path,
    pub es_carpeta: bool,
    pub tamano: u64,
    pub ajustes: &'a AjustesPrevia,
    /// Para los colores del código.
    pub oscuro: bool,
}

/// Lo que se muestra del archivo. Lento (lee el disco): va en su hilo.
pub fn sacar(p: &Pedido, h: &Herramientas) -> Contenido {
    let (ruta, es_carpeta, tamano, ajustes) = (p.ruta, p.es_carpeta, p.tamano, p.ajustes);
    if es_carpeta {
        return Contenido::Nada("Carpeta");
    }
    let clase = Clase::de(ruta);
    if !clase.permitida(ajustes) {
        return Contenido::Nada("Vista previa apagada para este tipo");
    }
    if tamano > ajustes.tope_bytes() {
        return Contenido::Nada("Archivo más grande que el tope de la vista previa");
    }
    match clase {
        Clase::Texto => texto(p, h),
        Clase::Imagen => miniatura(ruta),
        Clase::Documento if crate::sistema::visor::tiene_visor(ruta) => Contenido::Visor,
        // Código de un lenguaje que no está en la lista, pero que sí se sabe colorear.
        Clase::Documento if ajustes.texto && h.coloreador().conoce(&extension(ruta)) => texto(p, h),
        Clase::Documento => miniatura(ruta),
    }
}

fn texto(p: &Pedido, h: &Herramientas) -> Contenido {
    let Some(texto) = leer_texto(p.ruta) else { return Contenido::Nada("No se pudo leer") };
    let tramos = h.coloreador().colorear(&texto, &extension(p.ruta), p.oscuro);
    Contenido::Texto(texto, tramos)
}

fn extension(ruta: &Path) -> String {
    ruta.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn miniatura(ruta: &Path) -> Contenido {
    crate::sistema::miniatura::pedir(ruta, LADO_MINIATURA)
        .map_or(Contenido::Nada("Sin vista previa"), Contenido::Imagen)
}

/// El principio del archivo como texto. `None` si parece binario.
fn leer_texto(ruta: &Path) -> Option<String> {
    let mut bytes = Vec::with_capacity(BYTES_DE_TEXTO);
    std::fs::File::open(ruta).ok()?.take(BYTES_DE_TEXTO as u64).read_to_end(&mut bytes).ok()?;
    a_texto(&bytes)
}

fn a_texto(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).replace('\t', "    "))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_tipo_por_su_extension() {
        assert_eq!(Clase::de(Path::new(r"C:\f\Playa.JPG")), Clase::Imagen);
        assert_eq!(Clase::de(Path::new("main.rs")), Clase::Texto);
        assert_eq!(Clase::de(Path::new("informe.pdf")), Clase::Documento);
        assert_eq!(Clase::de(Path::new("SIN_EXTENSION")), Clase::Documento);
    }

    fn pedir(ruta: &Path, es_carpeta: bool, tamano: u64, ajustes: &AjustesPrevia) -> Contenido {
        let p = Pedido { ruta, es_carpeta, tamano, ajustes, oscuro: true };
        sacar(&p, &Herramientas::default())
    }

    #[test]
    fn lo_apagado_y_lo_grande_no_se_lee() {
        let ajustes = AjustesPrevia { texto: false, ..Default::default() };
        assert!(matches!(pedir(Path::new("x.txt"), false, 1, &ajustes), Contenido::Nada(_)));
        let ajustes = AjustesPrevia::default();
        let grande = ajustes.tope_bytes() + 1;
        assert!(matches!(pedir(Path::new("x.txt"), false, grande, &ajustes), Contenido::Nada(_)));
        assert!(matches!(pedir(Path::new("x"), true, 0, &ajustes), Contenido::Nada("Carpeta")));
    }

    #[test]
    fn el_codigo_sale_con_color() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("main.rs");
        std::fs::write(&ruta, "fn main() { let x = 1; }\n").unwrap();
        let Contenido::Texto(_, tramos) = pedir(&ruta, false, 1, &AjustesPrevia::default()) else { panic!("texto") };
        assert!(tramos.len() > 1);
    }

    #[test]
    fn el_texto_sin_bom_y_lo_binario_no() {
        assert_eq!(a_texto(b"\xEF\xBB\xBFhola\tmundo").as_deref(), Some("hola    mundo"));
        assert_eq!(a_texto(b"MZ\0\0"), None);
    }

    #[test]
    fn lee_solo_el_principio() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("largo.txt");
        std::fs::write(&ruta, "a".repeat(BYTES_DE_TEXTO * 3)).unwrap();
        let ajustes = AjustesPrevia::default();
        let Contenido::Texto(t, _) = pedir(&ruta, false, 1, &ajustes) else { panic!("debía ser texto") };
        assert_eq!(t.len(), BYTES_DE_TEXTO);
    }
}
