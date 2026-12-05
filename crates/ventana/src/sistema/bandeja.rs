//! El icono junto al reloj: lo único de FlashFind que se ve mientras la
//! barra está escondida. Clic: abre la barra. Clic derecho: Abrir, Ver todos,
//! Iniciar con Windows (con palomita) y Salir.

use std::sync::Arc;

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    Abrir,
    VerTodos,
    AlternarInicio,
    Salir,
}

/// Mientras exista, el icono se ve.
pub struct Bandeja {
    _icono: TrayIcon,
    inicio: CheckMenuItem,
}

impl Bandeja {
    /// `pedir` corre en el hilo de Windows: debe solo avisar, no trabajar.
    pub fn crear(pedir: impl Fn(Pedido) + Send + Sync + 'static) -> Result<Self, String> {
        let menu = Menu::new();
        let abrir = MenuItem::new("Abrir FlashFind (Ctrl+Shift+K)", true, None);
        let ver_todos = MenuItem::new("Ver todos (ventana completa)", true, None);
        let inicio = CheckMenuItem::new("Iniciar con Windows", true, super::inicio::prendido(), None);
        let salir = MenuItem::new("Salir", true, None);
        let raya = PredefinedMenuItem::separator();
        menu.append_items(&[&abrir, &ver_todos, &raya, &inicio, &salir]).map_err(|e| e.to_string())?;
        let icono = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("FlashFind")
            .with_icon(icono()?)
            .build()
            .map_err(|e| format!("No se pudo poner el icono junto al reloj: {e}"))?;

        let pedir = Arc::new(pedir);
        let opciones = [
            (abrir.id().clone(), Pedido::Abrir),
            (ver_todos.id().clone(), Pedido::VerTodos),
            (inicio.id().clone(), Pedido::AlternarInicio),
            (salir.id().clone(), Pedido::Salir),
        ];
        let desde_menu = pedir.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            if let Some((_, pedido)) = opciones.iter().find(|(id, _)| *id == e.id) {
                desde_menu(*pedido);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                pedir(Pedido::Abrir);
            }
        }));
        Ok(Self { _icono: icono, inicio })
    }

    /// Prende o apaga «Iniciar con Windows»; la palomita queda como quedó
    /// de verdad en Windows, aunque falle.
    pub fn alternar_inicio(&self) {
        if let Err(motivo) = super::inicio::poner(!super::inicio::prendido()) {
            eprintln!("{motivo}");
        }
        self.inicio.set_checked(super::inicio::prendido());
    }
}

/// El mismo icono del programa (va dentro del .exe con el número 1).
fn icono() -> Result<tray_icon::Icon, String> {
    #[cfg(windows)]
    return tray_icon::Icon::from_resource(1, None).map_err(|e| format!("Falta el icono del programa: {e}"));
    #[cfg(not(windows))]
    Err("La bandeja llega con la Fase 4".into())
}
