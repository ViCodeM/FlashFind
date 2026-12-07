//! El icono junto al reloj: lo único de FlashFind que se ve mientras la
//! barra está escondida. Clic: abre la barra. Doble clic: la ventana
//! completa. Clic derecho: Abrir, Ver todos, Configuración,
//! Iniciar con Windows (con palomita), Cambiar atajo y Salir.

use std::sync::Arc;

use crate::combinacion::Combinacion;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    Abrir,
    VerTodos,
    AlternarInicio,
    CambiarAtajo,
    Configuracion,
    Salir,
}

/// Mientras exista, el icono se ve.
pub struct Bandeja {
    _icono: TrayIcon,
    abrir: MenuItem,
    ver_todos: MenuItem,
    inicio: CheckMenuItem,
}

impl Bandeja {
    /// `pedir` corre en el hilo de Windows: debe solo avisar, no trabajar.
    pub fn crear(pedir: impl Fn(Pedido) + Send + Sync + 'static) -> Result<Self, String> {
        let menu = Menu::new();
        let abrir = MenuItem::new("Abrir FlashFind", true, None);
        let ver_todos = MenuItem::new("Ver todos (ventana completa)", true, None);
        let inicio = CheckMenuItem::new("Iniciar con Windows", true, super::inicio::prendido(), None);
        let cambiar = MenuItem::new("Cambiar atajo…", true, None);
        let configuracion = MenuItem::new("Configuración…", true, None);
        let salir = MenuItem::new("Salir", true, None);
        let raya = PredefinedMenuItem::separator();
        let raya2 = PredefinedMenuItem::separator();
        menu.append_items(&[&abrir, &ver_todos, &raya, &inicio, &cambiar, &configuracion, &raya2, &salir])
            .map_err(|e| e.to_string())?;
        let icono = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("FlashFind")
            .with_icon(icono()?)
            .build()
            .map_err(|e| format!("No se pudo poner el icono junto al reloj: {e}"))?;

        let opciones = vec![
            (abrir.id().clone(), Pedido::Abrir),
            (ver_todos.id().clone(), Pedido::VerTodos),
            (inicio.id().clone(), Pedido::AlternarInicio),
            (cambiar.id().clone(), Pedido::CambiarAtajo),
            (configuracion.id().clone(), Pedido::Configuracion),
            (salir.id().clone(), Pedido::Salir),
        ];
        escuchar_clics(opciones, pedir);
        Ok(Self { _icono: icono, abrir, ver_todos, inicio })
    }

    /// El menú dice los atajos que de verdad están tomados.
    pub fn mostrar_atajos(&self, barra: Option<&Combinacion>, completa: Option<&Combinacion>) {
        self.abrir.set_text(con_atajo("Abrir FlashFind", barra));
        self.ver_todos.set_text(con_atajo("Ver todos (ventana completa)", completa));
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

/// Cada opción del menú manda su pedido. En el icono: un clic abre la barra
/// y doble clic la ventana completa (la barra se esconde sola al perder el foco).
fn escuchar_clics(opciones: Vec<(MenuId, Pedido)>, pedir: impl Fn(Pedido) + Send + Sync + 'static) {
    let pedir = Arc::new(pedir);
    let desde_menu = pedir.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        if let Some((_, pedido)) = opciones.iter().find(|(id, _)| *id == e.id) {
            desde_menu(*pedido);
        }
    })));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| match e {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
            pedir(Pedido::Abrir)
        }
        // Doble clic: la ventana completa (Victor, 2026-12-05).
        TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => pedir(Pedido::VerTodos),
        _ => {}
    }));
}

fn con_atajo(texto: &str, atajo: Option<&Combinacion>) -> String {
    atajo.map_or_else(|| texto.to_string(), |a| format!("{texto} ({a})"))
}

/// El mismo icono del programa (va dentro del .exe con el número 1).
fn icono() -> Result<tray_icon::Icon, String> {
    #[cfg(windows)]
    return tray_icon::Icon::from_resource(1, None).map_err(|e| format!("Falta el icono del programa: {e}"));
    #[cfg(not(windows))]
    Err("La bandeja llega con la Fase 4".into())
}
