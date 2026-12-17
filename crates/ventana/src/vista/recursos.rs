//! Los iconos que usa FlashFind. GPUI Kit trae 101 de serie; los que faltan
//! (filtro, la × de las etiquetas, el reloj de las recientes, el engrane y la «i»
//! de «Configuración», y los del panel de vista previa y sus botones) se
//! agregan aquí, solo esos, sin cargar el catálogo completo.

use gpui_kit::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(
    Extra,
    [
        Info,
        ListFilter,
        RotateCcwClock,
        Settings,
        X,
        Link,
        PencilLine,
        Trash,
        PanelRight,
        PanelRightOpen,
        PanelRightClose,
        ChevronDown,
        ChevronRight,
        ExternalLink,
        FolderOpen,
        Copy,
        Volume2,
        VolumeX,
        Repeat,
        Maximize,
        Music
    ]
);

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
            IconName::Link,
            IconName::PencilLine,
            IconName::Trash,
            IconName::PanelRight,
            IconName::PanelRightOpen,
            IconName::PanelRightClose,
            IconName::ChevronDown,
            IconName::ChevronRight,
            IconName::ExternalLink,
            IconName::FolderOpen,
            IconName::Copy,
            IconName::Play,
            IconName::Pause,
            IconName::Volume2,
            IconName::VolumeX,
            IconName::Repeat,
            IconName::Maximize,
            IconName::CircleCheck,
            IconName::CircleAlert,
            IconName::RefreshCw,
            IconName::Music,
        ] {
            let ruta = icono.path();
            assert!(Recursos.load(&ruta).unwrap().is_some(), "falta {ruta}");
        }
    }
}
