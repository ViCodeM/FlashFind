//! Cómo quiere el usuario el panel de vista previa de la ventana completa.
//! Se guarda con los demás ajustes, en líneas `previa_*=valor`.

/// Lo más angosto y lo más ancho que se deja el panel al arrastrar su borde.
pub const ANCHO_MINIMO: u32 = 220;
pub const ANCHO_MAXIMO: u32 = 900;
/// Los topes de tamaño que se ofrecen, en MB: un archivo más grande no se lee.
pub const TOPES: [u32; 4] = [10, 50, 200, 1000];
/// El volumen más alto del video (el del sistema, sin pasarse).
pub const VOLUMEN_MAXIMO: u8 = 100;
/// `tope_mb` en cero: sin límite.
pub const SIN_TOPE: u32 = 0;
/// Lo más que se deja escribir a mano: 100 GB.
pub const TOPE_MAXIMO_MB: u32 = 102_400;

/// Un tope escrito a mano: de 1 a 100 GB en MB, o 0 (sin límite).
pub fn tope_de(texto: &str) -> Option<u32> {
    texto.trim().parse().ok().filter(|n| *n <= TOPE_MAXIMO_MB)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AjustesPrevia {
    /// El panel se ve (si no, la tabla ocupa todo el ancho).
    pub abierta: bool,
    /// En píxeles, de `ANCHO_MINIMO` a `ANCHO_MAXIMO`.
    pub ancho: u32,
    /// Tipo, tamaño, fechas y ruta debajo de la vista.
    pub detalles: bool,
    pub imagenes: bool,
    pub texto: bool,
    /// PDF, Office y lo demás que Windows sabe mostrar.
    pub documentos: bool,
    /// Markdown con formato (títulos, listas, tablas); apagado, como código.
    pub markdown: bool,
    /// Videos con su reproductor dentro del panel.
    pub videos: bool,
    /// El video empieza a sonar al elegirlo.
    pub video_solo: bool,
    /// El audio empieza a sonar al elegirlo.
    pub audio_solo: bool,
    /// Al terminar, el video vuelve a empezar.
    pub video_repetir: bool,
    /// De 0 a 100.
    pub video_volumen: u8,
    /// En MB; `SIN_TOPE` para no poner límite. Los videos no cuentan: no se leen enteros.
    pub tope_mb: u32,
}

impl Default for AjustesPrevia {
    fn default() -> Self {
        Self {
            abierta: true,
            ancho: 360,
            detalles: true,
            imagenes: true,
            texto: true,
            documentos: true,
            markdown: true,
            videos: true,
            video_solo: true,
            audio_solo: true,
            video_repetir: false,
            video_volumen: 100,
            tope_mb: 50,
        }
    }
}

impl AjustesPrevia {
    pub fn ancho_valido(ancho: f32) -> u32 {
        (ancho.round().max(0.) as u32).clamp(ANCHO_MINIMO, ANCHO_MAXIMO)
    }

    /// Lo que cambia lo que se muestra; el ancho y los detalles no
    /// (así un video no vuelve a empezar al arrastrar el borde).
    pub fn mismo_contenido(&self, otro: &Self) -> bool {
        let clave = |a: &Self| (a.imagenes, a.texto, a.documentos, a.markdown, a.videos, a.tope_mb);
        clave(self) == clave(otro)
    }

    pub fn tope_bytes(&self) -> u64 {
        if self.tope_mb == SIN_TOPE { u64::MAX } else { u64::from(self.tope_mb) * 1024 * 1024 }
    }

    pub fn a_texto(&self) -> String {
        format!(
            "previa_abierta={}\nprevia_ancho={}\nprevia_detalles={}\nprevia_imagenes={}\nprevia_texto={}\nprevia_documentos={}\nprevia_markdown={}\nprevia_videos={}\nprevia_video_solo={}\nprevia_audio_solo={}\nprevia_video_repetir={}\nprevia_video_volumen={}\nprevia_tope_mb={}\n",
            si_no(self.abierta),
            self.ancho,
            si_no(self.detalles),
            si_no(self.imagenes),
            si_no(self.texto),
            si_no(self.documentos),
            si_no(self.markdown),
            si_no(self.videos),
            si_no(self.video_solo),
            si_no(self.audio_solo),
            si_no(self.video_repetir),
            self.video_volumen,
            self.tope_mb,
        )
    }

    /// `false` si la clave no es de la vista previa.
    pub fn leer(&mut self, clave: &str, valor: &str) -> bool {
        match clave {
            "previa_ancho" => {
                self.ancho = valor.parse::<u32>().map_or(self.ancho, |n| n.clamp(ANCHO_MINIMO, ANCHO_MAXIMO))
            }
            "previa_tope_mb" => self.tope_mb = tope_de(valor).unwrap_or(self.tope_mb),
            "previa_video_volumen" => {
                self.video_volumen = valor.parse::<u8>().map_or(self.video_volumen, |n| n.min(VOLUMEN_MAXIMO))
            }
            _ => return self.leer_interruptor(clave, valor),
        }
        true
    }

    fn leer_interruptor(&mut self, clave: &str, valor: &str) -> bool {
        let interruptor = match clave {
            "previa_abierta" => &mut self.abierta,
            "previa_detalles" => &mut self.detalles,
            "previa_imagenes" => &mut self.imagenes,
            "previa_texto" => &mut self.texto,
            "previa_documentos" => &mut self.documentos,
            "previa_markdown" => &mut self.markdown,
            "previa_videos" => &mut self.videos,
            "previa_video_solo" => &mut self.video_solo,
            "previa_audio_solo" => &mut self.audio_solo,
            "previa_video_repetir" => &mut self.video_repetir,
            _ => return false,
        };
        *interruptor = match valor {
            "si" => true,
            "no" => false,
            _ => *interruptor,
        };
        true
    }
}

fn si_no(valor: bool) -> &'static str {
    if valor { "si" } else { "no" }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_escribe_y_se_vuelve_a_leer() {
        let a = AjustesPrevia {
            abierta: false,
            ancho: 500,
            detalles: false,
            imagenes: false,
            texto: true,
            documentos: false,
            markdown: false,
            videos: false,
            video_solo: false,
            audio_solo: false,
            video_repetir: true,
            video_volumen: 35,
            tope_mb: 750,
        };
        let mut b = AjustesPrevia::default();
        for (clave, valor) in a.a_texto().lines().filter_map(|l| l.split_once('=')) {
            assert!(b.leer(clave, valor));
        }
        assert_eq!(a, b);
    }

    #[test]
    fn lo_raro_no_se_acepta() {
        let mut a = AjustesPrevia::default();
        a.leer("previa_ancho", "5");
        assert_eq!(a.ancho, ANCHO_MINIMO);
        a.leer("previa_tope_mb", "mucho");
        a.leer("previa_tope_mb", "999999");
        a.leer("previa_abierta", "quiza");
        assert_eq!((a.tope_mb, a.abierta), (50, true));
        a.leer("previa_tope_mb", "7");
        assert_eq!(a.tope_mb, 7);
        a.leer("previa_video_volumen", "250");
        assert_eq!(a.video_volumen, 100);
        a.leer("previa_video_volumen", "300");
        a.leer("previa_video_volumen", "alto");
        assert_eq!(a.video_volumen, 100);
        assert!(!a.leer("tema", "oscuro"));
        assert_eq!(AjustesPrevia::ancho_valido(5000.), ANCHO_MAXIMO);
    }

    #[test]
    fn el_ancho_no_cambia_lo_que_se_muestra() {
        let a = AjustesPrevia::default();
        assert!(a.mismo_contenido(&AjustesPrevia { ancho: 700, detalles: false, video_volumen: 10, ..a.clone() }));
        assert!(!a.mismo_contenido(&AjustesPrevia { videos: false, ..a.clone() }));
    }

    #[test]
    fn sin_tope_no_hay_limite() {
        let a = AjustesPrevia { tope_mb: SIN_TOPE, ..Default::default() };
        assert_eq!(a.tope_bytes(), u64::MAX);
        assert_eq!(tope_de(" 0 "), Some(SIN_TOPE));
        assert_eq!(tope_de("2048"), Some(2048));
        assert_eq!(tope_de("-1"), None);
    }
}
