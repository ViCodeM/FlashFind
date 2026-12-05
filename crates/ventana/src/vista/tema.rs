//! Colores de la barra, claro y oscuro: los de Nucleo.VM. Sigue al tema
//! de Windows o al que se eligió en «Configuración».

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{App, Rgba, Window, WindowAppearance, rgb, rgba};

use crate::ajustes::Apariencia;

/// El tema que eligió el usuario en «Configuración» o, de fábrica, el de
/// Windows para esa ventana (y los controles lo siguen).
pub fn seguir(window: &mut Window, cx: &mut App) -> Tema {
    let tema = match cx.try_global::<Apariencia>().copied().unwrap_or_default() {
        Apariencia::SegunWindows => Tema::de(window.appearance()),
        Apariencia::Clara => Tema::claro(),
        Apariencia::Oscura => Tema::oscuro(),
    };
    let modo = if tema.oscuro { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(modo, Some(window), cx);
    tema
}

#[derive(Debug, Clone, Copy)]
pub struct Tema {
    pub oscuro: bool,
    /// Detrás de las tarjetas, en la ventana completa (`--fondo` de Nucleo).
    pub pagina: Rgba,
    /// Las tarjetas: la barra entera y la tabla (`--superficie`).
    pub fondo: Rgba,
    pub borde: Rgba,
    pub separador: Rgba,
    pub texto: Rgba,
    pub tenue: Rgba,
    pub seleccion: Rgba,
    pub marca_fondo: Rgba,
    pub marca_texto: Rgba,
    pub pie: Rgba,
    pub en_vivo: Rgba,
    pub sin_servicio: Rgba,
    pub error: Rgba,
    pub acento: Rgba,
    pub acento_fondo: Rgba,
}

impl Tema {
    pub fn de(apariencia: WindowAppearance) -> Self {
        match apariencia {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::oscuro(),
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::claro(),
        }
    }

    // Los colores son los de Nucleo.VM (`:root` y `:root[data-tema="claro"]`
    // de su `web/index.html`): la barra es una tarjeta (`--superficie`)
    // con borde `--borde`, la fila elegida se marca como su buscador
    // (borde `--acento`) y el pie usa `--fondo-suave`.
    fn claro() -> Self {
        Self {
            oscuro: false,
            pagina: rgb(0xF8FAFC),
            fondo: rgb(0xFFFFFF),
            borde: rgb(0xCBD5E1),
            separador: rgb(0xCBD5E1),
            texto: rgb(0x0F172A),
            tenue: rgb(0x64748B),
            seleccion: rgb(0xF1F5F9),
            marca_fondo: rgba(0x00000000),
            marca_texto: rgb(0x1D4ED8),
            pie: rgb(0xF1F5F9),
            en_vivo: rgb(0x16A34A),
            sin_servicio: rgb(0xD97706),
            error: rgb(0xDC2626),
            acento: rgb(0x2563EB),
            acento_fondo: rgb(0xE2E8F0),
        }
    }

    fn oscuro() -> Self {
        Self {
            oscuro: true,
            pagina: rgb(0x0E1014),
            fondo: rgb(0x181C24),
            borde: rgb(0x262C38),
            separador: rgb(0x262C38),
            texto: rgb(0xE5E7EB),
            tenue: rgb(0x9CA3AF),
            seleccion: rgb(0x202530),
            marca_fondo: rgba(0x00000000),
            marca_texto: rgb(0x93C5FD),
            pie: rgb(0x12151B),
            en_vivo: rgb(0x16A34A),
            sin_servicio: rgb(0xD97706),
            error: rgb(0xF87171),
            acento: rgb(0x2563EB),
            acento_fondo: rgb(0x202530),
        }
    }
}
