//! El atajo global (Ctrl+Shift+K de fábrica) que funciona aunque FlashFind
//! esté escondido. Se puede cambiar desde el icono junto al reloj; el elegido
//! se guarda en `%APPDATA%\FlashFind\atajo.txt`.

use std::path::PathBuf;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::combinacion::Combinacion;

/// Mientras exista, el atajo queda tomado.
pub struct Atajo {
    gestor: GlobalHotKeyManager,
    actual: Option<(Combinacion, HotKey)>,
}

impl Atajo {
    /// Todavía sin ningún atajo tomado. `al_pulsar` corre en el hilo de
    /// Windows: debe solo avisar, no trabajar.
    pub fn nuevo(al_pulsar: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let gestor = GlobalHotKeyManager::new().map_err(|e| format!("No se pudo preparar el atajo: {e}"))?;
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                al_pulsar();
            }
        }));
        Ok(Self { gestor, actual: None })
    }

    pub fn actual(&self) -> Option<&Combinacion> {
        self.actual.as_ref().map(|(c, _)| c)
    }

    /// Toma el nuevo y, solo si se pudo, suelta el anterior: si otro
    /// programa ya lo usa, el anterior sigue funcionando.
    pub fn cambiar(&mut self, nueva: Combinacion) -> Result<(), String> {
        if self.actual() == Some(&nueva) {
            return Ok(());
        }
        let tecla: HotKey = nueva.para_windows().parse().map_err(|e| format!("Atajo no válido «{nueva}»: {e}"))?;
        self.gestor.register(tecla).map_err(|_| format!("{nueva} ya lo usa otro programa o Windows. Prueba otro."))?;
        if let Some((_, anterior)) = self.actual.take() {
            let _ = self.gestor.unregister(anterior);
        }
        self.actual = Some((nueva, tecla));
        Ok(())
    }
}

/// El que se eligió la última vez, si hay y se entiende.
pub fn guardado() -> Option<Combinacion> {
    std::fs::read_to_string(archivo()?).ok()?.parse().ok()
}

/// Si no se puede guardar, la próxima vez arranca con el de fábrica.
pub fn guardar(combinacion: &Combinacion) {
    let Some(archivo) = archivo() else { return };
    if let Some(carpeta) = archivo.parent() {
        let _ = std::fs::create_dir_all(carpeta);
    }
    let _ = std::fs::write(archivo, format!("{combinacion}\n"));
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join("atajo.txt"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Combinaciones que nadie usa (F23 y F24 no están en los teclados comunes).
    fn rara(tecla: &str) -> Combinacion {
        Combinacion { ctrl: true, alt: true, shift: true, win: false, tecla: tecla.into() }
    }

    #[test]
    fn cambia_y_suelta_el_anterior() {
        let mut atajo = Atajo::nuevo(|| {}).unwrap();
        atajo.cambiar(rara("F23")).unwrap();
        atajo.cambiar(rara("F24")).unwrap();
        assert_eq!(atajo.actual(), Some(&rara("F24")));
        // F23 quedó libre: otro lo puede tomar.
        let mut otro = Atajo::nuevo(|| {}).unwrap();
        otro.cambiar(rara("F23")).unwrap();
    }

    #[test]
    fn si_esta_ocupado_se_queda_el_anterior() {
        let mut dueno = Atajo::nuevo(|| {}).unwrap();
        dueno.cambiar(rara("F22")).unwrap();
        let mut atajo = Atajo::nuevo(|| {}).unwrap();
        atajo.cambiar(rara("F21")).unwrap();
        let error = atajo.cambiar(rara("F22")).unwrap_err();
        assert!(error.contains("ya lo usa"), "{error}");
        assert_eq!(atajo.actual(), Some(&rara("F21")));
    }
}
