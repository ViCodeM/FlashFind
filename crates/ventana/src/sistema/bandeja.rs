//! El icono junto al reloj: lo único de FlashFind que se ve mientras la
//! barra está escondida. Clic: abre la barra. Clic derecho: Abrir, Ver todos y Salir.

use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    Abrir,
    VerTodos,
    Salir,
}

/// Mientras exista, el icono se ve.
pub struct Bandeja {
    _icono: TrayIcon,
}

impl Bandeja {
    /// `pedir` corre en el hilo de Windows: debe solo avisar, no trabajar.
    pub fn crear(pedir: impl Fn(Pedido) + Send + Sync + 'static) -> Result<Self, String> {
        let menu = Menu::new();
        let abrir = MenuItem::new("Abrir FlashFind (Ctrl+Shift+K)", true, None);
        let ver_todos = MenuItem::new("Ver todos (ventana completa)", true, None);
        let salir = MenuItem::new("Salir", true, None);
        menu.append_items(&[&abrir, &ver_todos, &salir]).map_err(|e| e.to_string())?;
        let icono = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("FlashFind")
            .with_icon(icono()?)
            .build()
            .map_err(|e| format!("No se pudo poner el icono junto al reloj: {e}"))?;

        let pedir = Arc::new(pedir);
        let (id_abrir, id_ver, id_salir) = (abrir.id().clone(), ver_todos.id().clone(), salir.id().clone());
        let desde_menu = pedir.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            if e.id == id_abrir {
                desde_menu(Pedido::Abrir);
            } else if e.id == id_ver {
                desde_menu(Pedido::VerTodos);
            } else if e.id == id_salir {
                desde_menu(Pedido::Salir);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                pedir(Pedido::Abrir);
            }
        }));
        Ok(Self { _icono: icono })
    }
}

/// El mismo icono del programa (va dentro del .exe con el número 1).
fn icono() -> Result<tray_icon::Icon, String> {
    #[cfg(windows)]
    return tray_icon::Icon::from_resource(1, None).map_err(|e| format!("Falta el icono del programa: {e}"));
    #[cfg(not(windows))]
    Err("La bandeja llega con la Fase 4".into())
}
