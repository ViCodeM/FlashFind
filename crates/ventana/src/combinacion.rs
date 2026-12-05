//! Una combinación de teclas para el atajo global: se arma con la tecla que
//! pulsa el usuario, se muestra como «Ctrl+Shift+K», se guarda igual y se
//! traduce a lo que entiende Windows.

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combinacion {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Como se ve: «K», «7», «F5» o «Espacio».
    pub tecla: String,
}

/// Lo que se pulsó: el nombre de la tecla (como lo da GPUI) y los modificadores.
pub struct Pulsada<'a> {
    pub tecla: &'a str,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

pub const SIN_MODIFICADOR: &str = "Debe llevar Ctrl, Alt o Win.";
pub const TECLA_NO_SIRVE: &str = "Esa tecla no sirve: usa una letra, un número, F1 a F24 o Espacio.";

impl Combinacion {
    pub fn de_fabrica() -> Self {
        Self { ctrl: true, alt: false, shift: true, win: false, tecla: "K".into() }
    }

    /// `Ok(None)` si solo se pulsó un modificador (todavía no hay combinación).
    pub fn de_pulsada(p: &Pulsada) -> Result<Option<Self>, &'static str> {
        let nombre = p.tecla.to_lowercase();
        if matches!(nombre.as_str(), "control" | "ctrl" | "alt" | "shift" | "platform" | "win" | "meta" | "super") {
            return Ok(None);
        }
        let tecla = tecla_visible(&nombre).ok_or(TECLA_NO_SIRVE)?;
        if !(p.ctrl || p.alt || p.win) {
            return Err(SIN_MODIFICADOR);
        }
        Ok(Some(Self { ctrl: p.ctrl, alt: p.alt, shift: p.shift, win: p.win, tecla }))
    }

    /// Cada tecla por separado, para dibujarlas como teclas.
    pub fn teclas(&self) -> Vec<String> {
        let mut salida: Vec<String> =
            [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")]
                .into_iter()
                .filter(|(puesto, _)| *puesto)
                .map(|(_, nombre)| nombre.to_string())
                .collect();
        salida.push(self.tecla.clone());
        salida
    }

    /// Como la pide `global_hotkey`: «ctrl+shift+KeyK».
    pub fn para_windows(&self) -> String {
        let mut partes: Vec<String> =
            [(self.ctrl, "ctrl"), (self.alt, "alt"), (self.shift, "shift"), (self.win, "super")]
                .into_iter()
                .filter(|(puesto, _)| *puesto)
                .map(|(_, nombre)| nombre.to_string())
                .collect();
        partes.push(codigo(&self.tecla));
        partes.join("+")
    }
}

impl fmt::Display for Combinacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.teclas().join("+"))
    }
}

/// Lee lo guardado («Ctrl+Shift+K»).
impl FromStr for Combinacion {
    type Err = &'static str;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        let partes: Vec<&str> = texto.trim().split('+').map(str::trim).collect();
        let (tecla, modificadores) = partes.split_last().ok_or(TECLA_NO_SIRVE)?;
        let tiene = |m: &str| modificadores.iter().any(|x| x.eq_ignore_ascii_case(m));
        let conocido = |x: &&str| ["ctrl", "alt", "shift", "win"].iter().any(|m| x.eq_ignore_ascii_case(m));
        if !modificadores.iter().all(conocido) {
            return Err(TECLA_NO_SIRVE);
        }
        let tecla = if tecla.eq_ignore_ascii_case("espacio") { "space".to_string() } else { tecla.to_lowercase() };
        let pulsada =
            Pulsada { tecla: &tecla, ctrl: tiene("ctrl"), alt: tiene("alt"), shift: tiene("shift"), win: tiene("win") };
        Combinacion::de_pulsada(&pulsada)?.ok_or(TECLA_NO_SIRVE)
    }
}

/// «k» → «K», «f5» → «F5», «space» → «Espacio». Las demás no sirven.
fn tecla_visible(nombre: &str) -> Option<String> {
    let mut letras = nombre.chars();
    if let (Some(c), None) = (letras.next(), letras.next())
        && c.is_ascii_alphanumeric()
    {
        return Some(c.to_ascii_uppercase().to_string());
    }
    if nombre == "space" {
        return Some("Espacio".into());
    }
    let numero: u8 = nombre.strip_prefix('f')?.parse().ok()?;
    (1..=24).contains(&numero).then(|| format!("F{numero}"))
}

fn codigo(tecla: &str) -> String {
    match tecla {
        "Espacio" => "Space".into(),
        t if t.len() == 1 && t.chars().all(|c| c.is_ascii_digit()) => format!("Digit{t}"),
        t if t.len() == 1 => format!("Key{t}"),
        t => t.to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pulsada(tecla: &str, ctrl: bool, alt: bool, shift: bool, win: bool) -> Pulsada<'_> {
        Pulsada { tecla, ctrl, alt, shift, win }
    }

    #[test]
    fn la_de_fabrica_es_ctrl_shift_k() {
        let c = Combinacion::de_fabrica();
        assert_eq!(c.to_string(), "Ctrl+Shift+K");
        assert_eq!(c.para_windows(), "ctrl+shift+KeyK");
        assert!(c.para_windows().parse::<global_hotkey::hotkey::HotKey>().is_ok());
    }

    #[test]
    fn se_arma_con_lo_que_se_pulsa() {
        let c = Combinacion::de_pulsada(&pulsada("f", false, true, false, false)).unwrap().unwrap();
        assert_eq!(c.to_string(), "Alt+F");
        let c = Combinacion::de_pulsada(&pulsada("f5", true, false, false, true)).unwrap().unwrap();
        assert_eq!((c.to_string(), c.para_windows()), ("Ctrl+Win+F5".into(), "ctrl+super+F5".into()));
        let c = Combinacion::de_pulsada(&pulsada("space", true, true, false, false)).unwrap().unwrap();
        assert_eq!((c.to_string(), c.para_windows()), ("Ctrl+Alt+Espacio".into(), "ctrl+alt+Space".into()));
        let c = Combinacion::de_pulsada(&pulsada("7", true, false, false, false)).unwrap().unwrap();
        assert_eq!(c.para_windows(), "ctrl+Digit7");
    }

    #[test]
    fn todas_las_que_se_arman_las_entiende_windows() {
        for tecla in ["a", "z", "0", "9", "f1", "f24", "space"] {
            let c = Combinacion::de_pulsada(&pulsada(tecla, true, false, true, false)).unwrap().unwrap();
            assert!(c.para_windows().parse::<global_hotkey::hotkey::HotKey>().is_ok(), "{}", c.para_windows());
        }
    }

    #[test]
    fn sin_ctrl_alt_ni_win_no_vale() {
        assert_eq!(Combinacion::de_pulsada(&pulsada("k", false, false, true, false)), Err(SIN_MODIFICADOR));
        assert_eq!(Combinacion::de_pulsada(&pulsada("k", false, false, false, false)), Err(SIN_MODIFICADOR));
    }

    #[test]
    fn solo_un_modificador_todavia_no_es_nada() {
        assert_eq!(Combinacion::de_pulsada(&pulsada("control", true, false, false, false)), Ok(None));
        assert_eq!(Combinacion::de_pulsada(&pulsada("shift", true, false, true, false)), Ok(None));
    }

    #[test]
    fn teclas_raras_no_sirven() {
        for tecla in ["enter", "escape", "tab", "f25", "f0", "backspace"] {
            assert_eq!(Combinacion::de_pulsada(&pulsada(tecla, true, false, false, false)), Err(TECLA_NO_SIRVE));
        }
    }

    #[test]
    fn lo_guardado_se_lee_igual() {
        for texto in ["Ctrl+Shift+K", "Alt+F", "Ctrl+Win+F5", "Ctrl+Alt+Espacio", "Ctrl+7"] {
            assert_eq!(texto.parse::<Combinacion>().unwrap().to_string(), texto);
        }
        assert!("Shift+K".parse::<Combinacion>().is_err());
        assert!("Hiper+K".parse::<Combinacion>().is_err());
        assert!("".parse::<Combinacion>().is_err());
    }
}
