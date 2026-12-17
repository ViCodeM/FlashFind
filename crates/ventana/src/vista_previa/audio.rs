//! Lo que trae dentro un audio: título, artista, álbum, año, la portada y
//! cómo está grabado. Se lee en el hilo de la vista previa; si el archivo
//! no trae etiquetas, queda todo vacío y el panel muestra solo el nombre.

use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::Accessor;

use crate::sistema::iconos::Pixeles;

/// Lado más grande con que se guarda la portada (sobra para el panel).
const LADO_PORTADA: u32 = 640;

#[derive(Default)]
pub struct Etiquetas {
    pub titulo: Option<String>,
    pub artista: Option<String>,
    pub album: Option<String>,
    pub anio: Option<u16>,
    pub genero: Option<String>,
    pub pista: Option<u32>,
    pub kbps: Option<u32>,
    pub hz: Option<u32>,
    pub canales: Option<u8>,
    pub portada: Option<Pixeles>,
}

/// Lee las etiquetas y la portada. Si no se pudo leer, todo queda vacío.
pub fn leer(ruta: &Path) -> Etiquetas {
    let Ok(archivo) = lofty::read_from_path(ruta) else { return Etiquetas::default() };
    let propiedades = archivo.properties();
    let mut e = Etiquetas {
        kbps: propiedades.audio_bitrate().filter(|k| *k > 0),
        hz: propiedades.sample_rate().filter(|h| *h > 0),
        canales: propiedades.channels(),
        ..Etiquetas::default()
    };
    let Some(tag) = archivo.primary_tag().or_else(|| archivo.first_tag()) else { return e };
    let limpio = |t: Option<std::borrow::Cow<'_, str>>| t.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    e.titulo = limpio(tag.title());
    e.artista = limpio(tag.artist());
    e.album = limpio(tag.album());
    e.genero = limpio(tag.genre());
    e.anio = tag.date().map(|d| d.year).filter(|a| *a > 0);
    e.pista = tag.track();
    let imagenes = tag.pictures();
    let portada = imagenes.iter().find(|p| p.pic_type() == PictureType::CoverFront).or(imagenes.first());
    e.portada = portada.and_then(|p| a_pixeles(p.data()));
    e
}

/// La imagen de la portada (JPEG o PNG), achicada y en BGRA.
fn a_pixeles(datos: &[u8]) -> Option<Pixeles> {
    let imagen = image::load_from_memory(datos).ok()?;
    let imagen = if imagen.width() > LADO_PORTADA || imagen.height() > LADO_PORTADA {
        imagen.thumbnail(LADO_PORTADA, LADO_PORTADA)
    } else {
        imagen
    };
    let mut rgba = imagen.to_rgba8();
    rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
    let (ancho, alto) = rgba.dimensions();
    Some(Pixeles { ancho, alto, bgra: rgba.into_raw() })
}

impl Etiquetas {
    /// «Artista · Álbum · Año», con lo que haya.
    pub fn quien(&self) -> String {
        let anio = self.anio.map(|a| a.to_string());
        [self.artista.as_deref(), self.album.as_deref(), anio.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// «Rock · Pista 3».
    pub fn extra(&self) -> String {
        let pista = self.pista.map(|p| format!("Pista {p}"));
        [self.genero.as_deref(), pista.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    /// «320 kbps · 44.1 kHz · Estéreo».
    pub fn calidad(&self) -> String {
        let kbps = self.kbps.map(|k| format!("{k} kbps"));
        let hz = self.hz.map(|h| {
            let khz = format!("{:.1}", f64::from(h) / 1000.);
            format!("{} kHz", khz.trim_end_matches(".0"))
        });
        let canales = self.canales.map(|c| match c {
            1 => "Mono".to_owned(),
            2 => "Estéreo".to_owned(),
            n => format!("{n} canales"),
        });
        [kbps, hz, canales].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn junta_solo_lo_que_hay() {
        let e = Etiquetas {
            artista: Some("Los Ángeles Azules".into()),
            anio: Some(2018),
            pista: Some(3),
            kbps: Some(320),
            hz: Some(44_100),
            canales: Some(2),
            ..Etiquetas::default()
        };
        assert_eq!(e.quien(), "Los Ángeles Azules · 2018");
        assert_eq!(e.extra(), "Pista 3");
        assert_eq!(e.calidad(), "320 kbps · 44.1 kHz · Estéreo");
        let e = Etiquetas { hz: Some(48_000), canales: Some(1), ..Etiquetas::default() };
        assert_eq!(e.calidad(), "48 kHz · Mono");
        assert_eq!(Etiquetas::default().quien(), "");
    }

    #[test]
    fn un_archivo_que_no_es_audio_queda_vacio() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("falso.mp3");
        std::fs::write(&ruta, b"no soy un mp3").unwrap();
        let e = leer(&ruta);
        assert!(e.titulo.is_none() && e.portada.is_none());
    }

    #[test]
    fn la_portada_queda_en_bgra_y_chica() {
        let mut png = Vec::new();
        let grande = image::RgbaImage::from_pixel(1200, 800, image::Rgba([255, 0, 0, 255]));
        grande.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let p = a_pixeles(&png).unwrap();
        assert_eq!((p.ancho, p.alto), (640, 427));
        assert_eq!(&p.bgra[..4], &[0, 0, 255, 255], "el rojo queda en el tercer byte");
    }
}
