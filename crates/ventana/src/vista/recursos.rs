//! Los iconos que usa FlashFind. GPUI Kit trae 101 de serie; los que faltan
//! (filtro, la × de las etiquetas, el reloj de las recientes, el engrane y la «i»
//! de «Configuración») se agregan aquí, solo esos, sin cargar
//! el catálogo completo.

use gpui_kit::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(Extra, [Info, ListFilter, RotateCcwClock, Settings, X]);

/// Primero los iconos agregados; si no está, los de serie.
pub struct Recursos;

impl AssetSource for Recursos {
    fn load(&self, ruta: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(bytes) = Extra.load(ruta)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(ruta)
    }

    fn list(&self, ruta: &str) -> Result<Vec<SharedString>> {
        let mut rutas = gpui_kit::assets::Assets.list(ruta)?;
        rutas.extend(Extra.list(ruta)?);
        rutas.sort();
        rutas.dedup();
        Ok(rutas)
    }
}

#[cfg(test)]
mod pruebas {
    use gpui_kit::assets::IconName;

    use super::*;

    #[test]
    fn estan_los_iconos_que_se_usan() {
        for icono in [
            IconName::ListFilter,
            IconName::RotateCcwClock,
            IconName::X,
            IconName::EllipsisVertical,
            IconName::Search,
            IconName::Settings,
            IconName::Info,
        ] {
            let ruta = icono.path();
            assert!(Recursos.load(&ruta).unwrap().is_some(), "falta {ruta}");
        }
    }
}
