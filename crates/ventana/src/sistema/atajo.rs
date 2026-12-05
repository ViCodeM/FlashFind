//! El atajo global (Ctrl+Shift+K de fábrica) que funciona aunque FlashFind
//! esté escondido.

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

pub const DE_FABRICA: &str = "ctrl+shift+KeyK";

/// Mientras exista, el atajo queda tomado.
pub struct Atajo {
    _gestor: GlobalHotKeyManager,
}

impl Atajo {
    /// `al_pulsar` corre en el hilo de Windows: debe solo avisar, no trabajar.
    pub fn registrar(texto: &str, al_pulsar: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let atajo: HotKey = texto.parse().map_err(|e| format!("Atajo no válido «{texto}»: {e}"))?;
        let gestor = GlobalHotKeyManager::new().map_err(|e| format!("No se pudo preparar el atajo: {e}"))?;
        gestor.register(atajo).map_err(|e| format!("El atajo {texto} ya lo usa otro programa: {e}"))?;
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                al_pulsar();
            }
        }));
        Ok(Self { _gestor: gestor })
    }
}
