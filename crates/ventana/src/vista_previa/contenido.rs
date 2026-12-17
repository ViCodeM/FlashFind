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
/// Lo más que ocupan en memoria los cuadros de un GIF animado; si uno pasa
/// de ahí, se anima solo lo que cupo.
const BYTES_DE_ANIMACION: usize = 160 * 1024 * 1024;
/// Los cuadros de un GIF se reducen a este lado: el panel no es más grande.
const LADO_ANIMACION: u32 = 560;
/// Lo más que se pide de lado a una miniatura.
pub const LADO_MINIATURA: i32 = 768;

const IMAGENES: [&str; 13] =
    ["jpg", "jpeg", "png", "gif", "bmp", "webp", "ico", "tif", "tiff", "heic", "heif", "avif", "jfif"];
/// Los que se intentan reproducir. Si Windows no sabe leer alguno (le falta
/// el códec), se muestra su miniatura.
const VIDEOS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "qt", "avi", "wmv", "asf", "mpg", "mpeg", "mpe", "m2v", "m1v", "mp2v", "ts",
    "mts", "m2ts", "m2t", "tts", "3gp", "3gpp", "3g2", "3gp2", "ogv", "flv", "f4v", "vob", "divx", "xvid", "dv", "mxf",
    "rm", "rmvb", "hevc", "h264", "h265", "264", "265", "avc", "y4m", "mjpg", "mjpeg", "amv", "nut",
];
/// Los audios se tocan igual que un video (con mpv): se ve su portada si la
/// trae, y los mismos controles.
const AUDIOS: &[&str] = &[
    "mp3", "wav", "flac", "m4a", "aac", "ogg", "oga", "opus", "wma", "aiff", "aif", "alac", "ape", "wv", "mka", "ac3",
    "dts", "amr", "m4b", "caf",
];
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
    /// Se reproduce en el panel (video o audio).
    Video,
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
        } else if VIDEOS.contains(&extension.as_str()) || AUDIOS.contains(&extension.as_str()) {
            Clase::Video
        } else {
            Clase::Documento
        }
    }

    pub fn permitida(self, ajustes: &AjustesPrevia) -> bool {
        match self {
            Clase::Imagen => ajustes.imagenes,
            Clase::Texto => ajustes.texto,
            // Con los videos apagados se ven como antes: su miniatura.
            Clase::Video => ajustes.videos || ajustes.documentos,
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
    /// Un GIF con todos sus cuadros (ya en BGRA), para verlo animado.
    Animacion(Vec<image::Frame>),
    /// Para PDF, Office…: se muestra con su visor de Windows en el panel.
    Visor,
    /// Un video que Windows sabe reproducir: se reproduce en el panel.
    Video,
    /// Un audio: se toca en el panel, con su portada y sus etiquetas.
    Audio(Box<super::audio::Etiquetas>),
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
    /// Muestra algo antes de terminar (el primer cuadro de un GIF).
    pub adelanto: &'a dyn Fn(Contenido),
    /// Ya se pidió otro archivo: lo lento se deja a medias.
    pub cancelado: &'a dyn Fn() -> bool,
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
    // Un video no se lee entero: se va leyendo al reproducir, sea del tamaño que sea.
    if clase == Clase::Video && ajustes.videos {
        return match crate::sistema::reproductor::se_puede_abrir(ruta) {
            true if es_audio(ruta) => Contenido::Audio(Box::new(super::audio::leer(ruta))),
            true => Contenido::Video,
            false => miniatura(ruta),
        };
    }
    if tamano > ajustes.tope_bytes() {
        return Contenido::Nada("Archivo más grande que el tope de la vista previa");
    }
    match clase {
        Clase::Texto => texto(p, h),
        Clase::Imagen if extension(ruta) == "gif" => animacion(p).unwrap_or_else(|| miniatura(ruta)),
        Clase::Imagen | Clase::Video => miniatura(ruta),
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

/// Si es un audio (se toca igual que un video, pero se muestra su portada).
pub fn es_audio(ruta: &Path) -> bool {
    AUDIOS.contains(&extension(ruta).as_str())
}

fn miniatura(ruta: &Path) -> Contenido {
    crate::sistema::miniatura::pedir(ruta, LADO_MINIATURA)
        .map_or(Contenido::Nada("Sin vista previa"), Contenido::Imagen)
}

/// Todos los cuadros de un GIF, si tiene más de uno. El primero se manda
/// enseguida para no esperar a que se lean los demás.
fn animacion(p: &Pedido) -> Option<Contenido> {
    use image::AnimationDecoder;
    let archivo = std::io::BufReader::new(std::fs::File::open(p.ruta).ok()?);
    let decodificador = image::codecs::gif::GifDecoder::new(archivo).ok()?;
    let mut cuadros = Vec::new();
    let mut bytes = 0;
    for cuadro in decodificador.into_frames() {
        if (p.cancelado)() {
            return Some(Contenido::Nada(""));
        }
        let mut cuadro = achicar(cuadro.ok()?);
        // La pantalla los quiere en BGRA.
        cuadro.buffer_mut().as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        bytes += cuadro.buffer().len();
        if bytes > BYTES_DE_ANIMACION {
            break;
        }
        if cuadros.is_empty() {
            let (ancho, alto) = cuadro.buffer().dimensions();
            (p.adelanto)(Contenido::Imagen(Pixeles { ancho, alto, bgra: cuadro.buffer().as_raw().clone() }));
        }
        cuadros.push(cuadro);
    }
    (cuadros.len() > 1).then_some(Contenido::Animacion(cuadros))
}

/// Un cuadro más grande que el panel se reduce: ocupa mucho menos.
fn achicar(cuadro: image::Frame) -> image::Frame {
    let lado = LADO_ANIMACION;
    let (ancho, alto) = cuadro.buffer().dimensions();
    if ancho <= lado && alto <= lado {
        return cuadro;
    }
    let escala = lado as f32 / ancho.max(alto) as f32;
    let (nuevo_ancho, nuevo_alto) = (((ancho as f32 * escala) as u32).max(1), ((alto as f32 * escala) as u32).max(1));
    let (izquierda, arriba, espera) = (cuadro.left(), cuadro.top(), cuadro.delay());
    let buffer =
        image::imageops::resize(cuadro.buffer(), nuevo_ancho, nuevo_alto, image::imageops::FilterType::Triangle);
    image::Frame::from_parts(buffer, izquierda, arriba, espera)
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
        assert_eq!(Clase::de(Path::new(r"D:\Peliculas\Viaje.MKV")), Clase::Video);
        assert_eq!(Clase::de(Path::new("clip.webm")), Clase::Video);
        assert_eq!(Clase::de(Path::new(r"C:\Musica\Cancion.MP3")), Clase::Video, "los audios se tocan igual");
        assert_eq!(Clase::de(Path::new("voz.opus")), Clase::Video);
        assert_eq!(Clase::de(Path::new("SIN_EXTENSION")), Clase::Documento);
        assert!(es_audio(Path::new(r"C:\Musica\Cancion.MP3")) && !es_audio(Path::new("clip.mp4")));
    }

    fn pedir(ruta: &Path, es_carpeta: bool, tamano: u64, ajustes: &AjustesPrevia) -> Contenido {
        let p = Pedido { ruta, es_carpeta, tamano, ajustes, oscuro: true, adelanto: &|_| {}, cancelado: &|| false };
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
        let sin_tope = AjustesPrevia { tope_mb: super::super::ajustes::SIN_TOPE, texto: true, ..Default::default() };
        assert!(
            !matches!(pedir(Path::new("x.txt"), false, u64::MAX - 1, &sin_tope), Contenido::Nada(m) if m.contains("tope"))
        );
    }

    #[test]
    fn los_videos_apagados_ya_no_se_reproducen() {
        assert!(Clase::Video.permitida(&AjustesPrevia { videos: false, ..Default::default() }));
        let nada = AjustesPrevia { videos: false, documentos: false, ..Default::default() };
        assert!(!Clase::Video.permitida(&nada));
        // Un video que no existe no se abre: queda su miniatura o nada, nunca el reproductor.
        let p = pedir(Path::new(r"C:\no\existe.mp4"), false, u64::MAX, &AjustesPrevia::default());
        assert!(!matches!(p, Contenido::Video));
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
    fn un_gif_animado_trae_sus_cuadros() {
        use image::codecs::gif::GifEncoder;
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("anima.gif");
        {
            let mut gif = GifEncoder::new(std::fs::File::create(&ruta).unwrap());
            for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                let buffer = image::RgbaImage::from_pixel(4, 4, image::Rgba(color));
                gif.encode_frame(image::Frame::new(buffer)).unwrap();
            }
        }
        let primero = std::cell::Cell::new(false);
        let p = Pedido {
            ruta: &ruta,
            es_carpeta: false,
            tamano: 1,
            ajustes: &AjustesPrevia::default(),
            oscuro: true,
            adelanto: &|c| primero.set(matches!(c, Contenido::Imagen(_))),
            cancelado: &|| false,
        };
        let Some(Contenido::Animacion(cuadros)) = animacion(&p) else { panic!("debía ser animación") };
        assert!(primero.get(), "el primer cuadro sale antes");
        let cancelado = Pedido { cancelado: &|| true, ..p };
        assert!(matches!(animacion(&cancelado), Some(Contenido::Nada(_))));
        assert_eq!(cuadros.len(), 2);
        // Rojo en BGRA: el azul primero.
        assert_eq!(&cuadros[0].buffer().as_raw()[..4], &[0, 0, 255, 255]);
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
