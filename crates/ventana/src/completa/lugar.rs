//! Dónde y de qué tamaño dejó el usuario la ventana completa, y si la dejó
//! maximizada, para abrirla igual la próxima vez. Se guarda en
//! `%APPDATA%\FlashFind\completa.txt` como cinco números: maximizada (0 o
//! 1), x, y, ancho y alto (el tamaño normal, en píxeles lógicos).

use std::path::PathBuf;

use gpui_kit::{App, Bounds, WindowBounds, point, px, size};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LugarCompleta {
    pub maximizada: bool,
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

/// Más chica que esto no se abre (igual que el mínimo de la ventana).
const ANCHO_MINIMO: f32 = 640.;
const ALTO_MINIMO: f32 = 360.;

impl LugarCompleta {
    /// Cómo está la ventana ahora. A pantalla completa cuenta como maximizada.
    pub fn de(limites: WindowBounds) -> Self {
        let (maximizada, b) = match limites {
            WindowBounds::Windowed(b) => (false, b),
            WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (true, b),
        };
        Self {
            maximizada,
            x: f32::from(b.origin.x),
            y: f32::from(b.origin.y),
            ancho: f32::from(b.size.width),
            alto: f32::from(b.size.height),
        }
    }

    /// Lo guardado, si su esquina sigue en alguna pantalla (se pudo
    /// desconectar un monitor).
    pub fn leer(cx: &App) -> Option<Self> {
        let lugar = Self::desde_texto(&std::fs::read_to_string(archivo()?).ok()?)?;
        let esquina = point(px(lugar.x), px(lugar.y));
        cx.displays().iter().any(|d| d.bounds().contains(&esquina)).then_some(lugar)
    }

    /// Si no se puede guardar, la próxima vez abre donde siempre: no es para molestar.
    pub fn guardar(&self) {
        let Some(archivo) = archivo() else { return };
        if let Some(carpeta) = archivo.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let _ = std::fs::write(archivo, self.a_texto());
    }

    /// Para abrirla así; `maximizada` (el atajo) la maximiza aunque se haya dejado normal.
    pub fn limites(&self, maximizada: bool) -> WindowBounds {
        let b = Bounds::new(point(px(self.x), px(self.y)), size(px(self.ancho), px(self.alto)));
        if self.maximizada || maximizada { WindowBounds::Maximized(b) } else { WindowBounds::Windowed(b) }
    }

    fn a_texto(&self) -> String {
        format!("{} {:.0} {:.0} {:.0} {:.0}\n", u8::from(self.maximizada), self.x, self.y, self.ancho, self.alto)
    }

    fn desde_texto(texto: &str) -> Option<Self> {
        let numeros: Vec<f32> = texto.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
        match numeros[..] {
            [m, x, y, ancho, alto] if numeros.iter().all(|n| n.is_finite()) && (m == 0. || m == 1.) => {
                Some(Self { maximizada: m == 1., x, y, ancho: ancho.max(ANCHO_MINIMO), alto: alto.max(ALTO_MINIMO) })
            }
            _ => None,
        }
    }
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join("completa.txt"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let lugar = LugarCompleta { maximizada: true, x: -1200., y: 40., ancho: 1100., alto: 700. };
        assert_eq!(
            LugarCompleta::desde_texto(&lugar.a_texto()),
            Some(lugar),
            "x negativa: otra pantalla a la izquierda"
        );
    }

    #[test]
    fn un_archivo_roto_no_sirve_y_lo_diminuto_se_agranda() {
        assert_eq!(LugarCompleta::desde_texto("1 2 3 4"), None);
        assert_eq!(LugarCompleta::desde_texto("2 0 0 800 600"), None);
        assert_eq!(LugarCompleta::desde_texto("0 0 0 NaN 600"), None);
        let chica = LugarCompleta::desde_texto("0 10 10 5 5").unwrap();
        assert_eq!((chica.ancho, chica.alto), (ANCHO_MINIMO, ALTO_MINIMO));
    }

    #[test]
    fn el_atajo_la_maximiza_aunque_se_haya_dejado_normal() {
        let normal = LugarCompleta { maximizada: false, x: 0., y: 0., ancho: 900., alto: 600. };
        assert!(matches!(normal.limites(false), WindowBounds::Windowed(_)));
        assert!(matches!(normal.limites(true), WindowBounds::Maximized(_)));
        let lugar =
            LugarCompleta::de(WindowBounds::Maximized(Bounds::new(point(px(5.), px(6.)), size(px(900.), px(600.)))));
        assert!(lugar.maximizada && lugar.x == 5. && lugar.alto == 600.);
    }
}
