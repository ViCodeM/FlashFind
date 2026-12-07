//! Los dos atajos globales, que funcionan aunque FlashFind esté escondido:
//! uno muestra la barra (Ctrl+Shift+K de fábrica) y otro abre la ventana
//! completa maximizada (Ctrl+Alt+Shift+K de fábrica: no choca con el de la
//! barra aunque se haya cambiado a Ctrl+Alt+K). Se cambian desde
//! «Configuración»; cada uno se guarda en `%APPDATA%\FlashFind\`.

use std::path::PathBuf;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::combinacion::Combinacion;

/// Para qué es cada atajo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cual {
    /// Muestra o esconde la barra.
    Barra,
    /// Abre la ventana completa maximizada.
    Completa,
}

impl Cual {
    pub fn de_fabrica(self) -> Combinacion {
        let alt = self == Cual::Completa;
        Combinacion { ctrl: true, alt, shift: true, win: false, tecla: "K".into() }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Cual::Barra => "la barra",
            Cual::Completa => "la ventana completa",
        }
    }

    fn indice(self) -> usize {
        self as usize
    }

    fn otro(self) -> Self {
        match self {
            Cual::Barra => Cual::Completa,
            Cual::Completa => Cual::Barra,
        }
    }

    fn archivo(self) -> &'static str {
        match self {
            Cual::Barra => "atajo.txt",
            Cual::Completa => "atajo-completa.txt",
        }
    }
}

/// Mientras exista, sus atajos quedan tomados.
pub struct Atajo {
    gestor: GlobalHotKeyManager,
    tomados: [Option<(Combinacion, HotKey)>; 2],
}

impl Atajo {
    /// Todavía sin ningún atajo tomado. `al_pulsar` recibe el número del
    /// atajo (ver `cual`) y corre en el hilo de Windows: debe solo avisar.
    pub fn nuevo(al_pulsar: impl Fn(u32) + Send + Sync + 'static) -> Result<Self, String> {
        let gestor = GlobalHotKeyManager::new().map_err(|e| format!("No se pudo preparar el atajo: {e}"))?;
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                al_pulsar(e.id);
            }
        }));
        Ok(Self { gestor, tomados: [None, None] })
    }

    pub fn actual(&self, cual: Cual) -> Option<&Combinacion> {
        self.tomados[cual.indice()].as_ref().map(|(c, _)| c)
    }

    /// Qué atajo es el que se pulsó.
    pub fn cual(&self, id: u32) -> Option<Cual> {
        [Cual::Barra, Cual::Completa]
            .into_iter()
            .find(|c| self.tomados[c.indice()].as_ref().is_some_and(|(_, t)| t.id() == id))
    }

    /// Si se puede tomar, sin quedarse con ella: para avisar en cuanto se
    /// pulsa, antes de «Guardar».
    pub fn probar(&self, cual: Cual, nueva: &Combinacion) -> Result<(), String> {
        if self.actual(cual) == Some(nueva) {
            return Ok(());
        }
        let tecla = self.registrar(cual, nueva)?;
        let _ = self.gestor.unregister(tecla);
        Ok(())
    }

    /// Toma el nuevo y, solo si se pudo, suelta el anterior: si otro
    /// programa ya lo usa, el anterior sigue funcionando.
    pub fn cambiar(&mut self, cual: Cual, nueva: Combinacion) -> Result<(), String> {
        if self.actual(cual) == Some(&nueva) {
            return Ok(());
        }
        let tecla = self.registrar(cual, &nueva)?;
        if let Some((_, anterior)) = self.tomados[cual.indice()].take() {
            let _ = self.gestor.unregister(anterior);
        }
        self.tomados[cual.indice()] = Some((nueva, tecla));
        Ok(())
    }
}

impl Atajo {
    /// La toma en Windows, o dice por qué no se puede.
    fn registrar(&self, cual: Cual, nueva: &Combinacion) -> Result<HotKey, String> {
        if self.actual(cual.otro()) == Some(nueva) {
            return Err(format!("{nueva} ya es el atajo de {}. Elige otro.", cual.otro().nombre()));
        }
        let tecla: HotKey = nueva.para_windows().parse().map_err(|e| format!("Atajo no válido «{nueva}»: {e}"))?;
        self.gestor.register(tecla).map_err(|_| format!("{nueva} ya lo usa otro programa o Windows. Elige otro."))?;
        Ok(tecla)
    }
}

/// El que se eligió la última vez, si hay y se entiende.
pub fn guardado(cual: Cual) -> Option<Combinacion> {
    std::fs::read_to_string(archivo(cual)?).ok()?.parse().ok()
}

/// Si no se puede guardar, la próxima vez arranca con el de fábrica.
pub fn guardar(cual: Cual, combinacion: &Combinacion) {
    let Some(archivo) = archivo(cual) else { return };
    if let Some(carpeta) = archivo.parent() {
        let _ = std::fs::create_dir_all(carpeta);
    }
    let _ = std::fs::write(archivo, format!("{combinacion}\n"));
}

fn archivo(cual: Cual) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join(cual.archivo()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Combinaciones que nadie usa (F21 a F24 no están en los teclados comunes).
    fn rara(tecla: &str) -> Combinacion {
        Combinacion { ctrl: true, alt: true, shift: true, win: false, tecla: tecla.into() }
    }

    #[test]
    fn los_de_fabrica() {
        assert_eq!(Cual::Barra.de_fabrica().to_string(), "Ctrl+Shift+K");
        assert_eq!(Cual::Completa.de_fabrica().to_string(), "Ctrl+Alt+Shift+K");
    }

    #[test]
    fn cambia_y_suelta_el_anterior() {
        let mut atajo = Atajo::nuevo(|_| {}).unwrap();
        atajo.cambiar(Cual::Barra, rara("F23")).unwrap();
        atajo.cambiar(Cual::Barra, rara("F24")).unwrap();
        assert_eq!(atajo.actual(Cual::Barra), Some(&rara("F24")));
        // F23 quedó libre: otro lo puede tomar.
        let mut otro = Atajo::nuevo(|_| {}).unwrap();
        otro.cambiar(Cual::Barra, rara("F23")).unwrap();
    }

    #[test]
    fn si_esta_ocupado_se_queda_el_anterior() {
        let mut dueno = Atajo::nuevo(|_| {}).unwrap();
        dueno.cambiar(Cual::Barra, rara("F22")).unwrap();
        let mut atajo = Atajo::nuevo(|_| {}).unwrap();
        atajo.cambiar(Cual::Barra, rara("F21")).unwrap();
        let error = atajo.cambiar(Cual::Barra, rara("F22")).unwrap_err();
        assert!(error.contains("ya lo usa"), "{error}");
        assert_eq!(atajo.actual(Cual::Barra), Some(&rara("F21")));
    }

    #[test]
    fn cada_uno_se_reconoce_y_no_repiten() {
        let mut atajo = Atajo::nuevo(|_| {}).unwrap();
        atajo.cambiar(Cual::Barra, rara("F20")).unwrap();
        atajo.cambiar(Cual::Completa, rara("F19")).unwrap();
        let id = |t: &str| rara(t).para_windows().parse::<HotKey>().unwrap().id();
        assert_eq!(atajo.cual(id("F20")), Some(Cual::Barra));
        assert_eq!(atajo.cual(id("F19")), Some(Cual::Completa));
        assert_eq!(atajo.cual(id("F18")), None);
        let error = atajo.cambiar(Cual::Completa, rara("F20")).unwrap_err();
        assert!(error.contains("la barra"), "{error}");
    }

    #[test]
    fn probar_avisa_sin_quedarse_con_ella() {
        let mut dueno = Atajo::nuevo(|_| {}).unwrap();
        dueno.cambiar(Cual::Barra, rara("F17")).unwrap();
        let atajo = Atajo::nuevo(|_| {}).unwrap();
        let error = atajo.probar(Cual::Completa, &rara("F17")).unwrap_err();
        assert!(error.contains("ya lo usa"), "{error}");
        atajo.probar(Cual::Completa, &rara("F16")).unwrap();
        assert_eq!(atajo.actual(Cual::Completa), None);
        // Quedó libre: otro la puede tomar.
        let mut otro = Atajo::nuevo(|_| {}).unwrap();
        otro.cambiar(Cual::Barra, rara("F16")).unwrap();
    }
}
