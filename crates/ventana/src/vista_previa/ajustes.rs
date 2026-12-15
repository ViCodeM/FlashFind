//! Cómo quiere el usuario el panel de vista previa de la ventana completa.
//! Se guarda con los demás ajustes, en líneas `previa_*=valor`.

/// Lo más angosto y lo más ancho que se deja el panel al arrastrar su borde.
pub const ANCHO_MINIMO: u32 = 220;
pub const ANCHO_MAXIMO: u32 = 900;
/// Los topes de tamaño que se ofrecen, en MB: un archivo más grande no se lee.
pub const TOPES: [u32; 4] = [10, 50, 200, 1000];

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
            tope_mb: 50,
        }
    }
}

impl AjustesPrevia {
    pub fn ancho_valido(ancho: f32) -> u32 {
        (ancho.round().max(0.) as u32).clamp(ANCHO_MINIMO, ANCHO_MAXIMO)
    }

    pub fn tope_bytes(&self) -> u64 {
        u64::from(self.tope_mb) * 1024 * 1024
    }

    pub fn a_texto(&self) -> String {
        format!(
            "previa_abierta={}\nprevia_ancho={}\nprevia_detalles={}\nprevia_imagenes={}\nprevia_texto={}\nprevia_documentos={}\nprevia_markdown={}\nprevia_tope_mb={}\n",
            si_no(self.abierta),
            self.ancho,
            si_no(self.detalles),
            si_no(self.imagenes),
            si_no(self.texto),
            si_no(self.documentos),
            si_no(self.markdown),
            self.tope_mb,
        )
    }

    /// `false` si la clave no es de la vista previa.
    pub fn leer(&mut self, clave: &str, valor: &str) -> bool {
        match clave {
            "previa_ancho" => {
                self.ancho = valor.parse::<u32>().map_or(self.ancho, |n| n.clamp(ANCHO_MINIMO, ANCHO_MAXIMO))
            }
            "previa_tope_mb" => self.tope_mb = valor.parse().ok().filter(|n| TOPES.contains(n)).unwrap_or(self.tope_mb),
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
            tope_mb: 200,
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
        a.leer("previa_tope_mb", "7");
        a.leer("previa_abierta", "quiza");
        assert_eq!((a.tope_mb, a.abierta), (50, true));
        assert!(!a.leer("tema", "oscuro"));
        assert_eq!(AjustesPrevia::ancho_valido(5000.), ANCHO_MAXIMO);
    }
}
