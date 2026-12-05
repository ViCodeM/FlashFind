//! Dónde y de qué tamaño dejó el usuario la barra, para abrirla ahí la
//! próxima vez. Se guarda en `%APPDATA%\FlashFind\barra.txt` como cuatro
//! números: x, y, ancho y alto máximo (en píxeles lógicos).

use std::path::PathBuf;

use crate::vista::medidas;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lugar {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    /// La barra crece con los resultados hasta este alto.
    pub alto_maximo: f32,
}

impl Lugar {
    /// Lo deja dentro de lo razonable: ni minúscula ni más grande que la pantalla.
    pub fn ajustado(self, pantalla_ancho: f32, pantalla_alto: f32) -> Self {
        Self {
            ancho: self.ancho.clamp(medidas::ANCHO_MINIMO, pantalla_ancho.max(medidas::ANCHO_MINIMO)),
            alto_maximo: self.alto_maximo.clamp(medidas::alto_minimo(), pantalla_alto.max(medidas::alto_minimo())),
            ..self
        }
    }

    /// Cuántas filas caben con este alto.
    pub fn filas(&self) -> u32 {
        medidas::filas_que_caben(self.alto_maximo)
    }

    pub fn leer() -> Option<Self> {
        Self::desde_texto(&std::fs::read_to_string(archivo()?).ok()?)
    }

    /// Si no se puede guardar, la próxima vez abre donde siempre: no es para molestar.
    pub fn guardar(&self) {
        let Some(archivo) = archivo() else { return };
        if let Some(carpeta) = archivo.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let _ = std::fs::write(archivo, self.a_texto());
    }

    fn a_texto(&self) -> String {
        format!("{:.0} {:.0} {:.0} {:.0}\n", self.x, self.y, self.ancho, self.alto_maximo)
    }

    fn desde_texto(texto: &str) -> Option<Self> {
        let numeros: Vec<f32> = texto.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
        match numeros[..] {
            [x, y, ancho, alto_maximo] if numeros.iter().all(|n| n.is_finite()) => {
                Some(Self { x, y, ancho, alto_maximo })
            }
            _ => None,
        }
    }
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join("barra.txt"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let lugar = Lugar { x: 120., y: -40., ancho: 900., alto_maximo: 600. };
        assert_eq!(Lugar::desde_texto(&lugar.a_texto()), Some(lugar), "y negativa: otra pantalla arriba");
    }

    #[test]
    fn un_archivo_roto_no_sirve() {
        assert_eq!(Lugar::desde_texto(""), None);
        assert_eq!(Lugar::desde_texto("1 2 3"), None);
        assert_eq!(Lugar::desde_texto("1 2 tres 4"), None);
        assert_eq!(Lugar::desde_texto("1 2 NaN 4"), None);
    }

    #[test]
    fn no_queda_minuscula_ni_mas_grande_que_la_pantalla() {
        let chica = Lugar { x: 0., y: 0., ancho: 10., alto_maximo: 10. }.ajustado(1920., 1080.);
        assert_eq!(chica.ancho, medidas::ANCHO_MINIMO);
        assert_eq!(chica.alto_maximo, medidas::alto_minimo());
        let enorme = Lugar { x: 0., y: 0., ancho: 5000., alto_maximo: 5000. }.ajustado(1920., 1080.);
        assert_eq!((enorme.ancho, enorme.alto_maximo), (1920., 1080.));
    }
}
