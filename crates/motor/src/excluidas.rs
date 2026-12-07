//! Carpetas que el usuario quitó del índice. De fábrica no hay ninguna: se
//! busca en todo el disco, `Windows` y `node_modules` incluidas. Lo que
//! cuelga de una excluida no entra a la base ni a la capa de cambios.

use crate::minusculas::en_minusculas;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Excluidas {
    /// En minúsculas y sin separador al final.
    rutas: Vec<String>,
    separador: char,
}

impl Excluidas {
    pub fn nuevas(rutas: &[String], separador: char) -> Self {
        let rutas = rutas
            .iter()
            .map(|r| en_minusculas(sin_separador_al_final(r.trim(), separador)))
            .filter(|r| !r.is_empty())
            .collect();
        Self { rutas, separador }
    }

    pub fn is_empty(&self) -> bool {
        self.rutas.is_empty()
    }

    /// ¿`ruta` es una carpeta excluida o está dentro de una?
    pub fn tapa(&self, ruta: &str) -> bool {
        if self.rutas.is_empty() {
            return false;
        }
        let ruta = en_minusculas(ruta);
        self.rutas.iter().any(|e| dentro(&ruta, e, self.separador))
    }

    /// Las excluidas de un volumen, partidas en los nombres que hay que
    /// bajar desde su raíz. La raíz misma nunca se excluye por aquí (para
    /// quitar una unidad entera se apaga la unidad).
    pub(crate) fn bajo(&self, raiz: &str) -> Vec<Vec<&str>> {
        let raiz = en_minusculas(sin_separador_al_final(raiz, self.separador));
        self.rutas
            .iter()
            .filter_map(|e| e.strip_prefix(raiz.as_str()))
            .filter(|resto| raiz.ends_with(self.separador) || resto.starts_with(self.separador))
            .map(|resto| resto.split(self.separador).filter(|p| !p.is_empty()).collect::<Vec<_>>())
            .filter(|partes| !partes.is_empty())
            .collect()
    }
}

/// `C:\Dev\` → `C:\Dev`; la raíz `/` se queda como está.
fn sin_separador_al_final(ruta: &str, separador: char) -> &str {
    let recortada = ruta.trim_end_matches(separador);
    if recortada.is_empty() { &ruta[..ruta.len().min(separador.len_utf8())] } else { recortada }
}

/// `ruta` es `carpeta` o algo dentro de ella (no basta con empezar igual:
/// `C:\Dev2` no está dentro de `C:\Dev`).
fn dentro(ruta: &str, carpeta: &str, separador: char) -> bool {
    ruta.strip_prefix(carpeta).is_some_and(|resto| resto.is_empty() || resto.starts_with(separador))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn excluidas(rutas: &[&str]) -> Excluidas {
        Excluidas::nuevas(&rutas.iter().map(|r| r.to_string()).collect::<Vec<_>>(), '\\')
    }

    #[test]
    fn tapa_la_carpeta_y_lo_de_dentro_sin_importar_mayusculas() {
        let e = excluidas(&[r"C:\Dev\node_modules\"]);
        assert!(e.tapa(r"C:\Dev\node_modules"));
        assert!(e.tapa(r"c:\DEV\Node_Modules\x\y.js"));
        assert!(!e.tapa(r"C:\Dev\node_modules2"));
        assert!(!e.tapa(r"C:\Dev"));
    }

    #[test]
    fn de_fabrica_no_tapa_nada() {
        assert!(!Excluidas::default().tapa(r"C:\Windows\System32"));
    }

    #[test]
    fn se_parte_desde_la_raiz_de_su_volumen() {
        let e = excluidas(&[r"C:\Windows\Temp", r"D:\Juegos", r"C:\", "C:"]);
        assert_eq!(e.bajo("C:"), [vec!["windows", "temp"]]);
        assert_eq!(e.bajo(r"D:\"), [vec!["juegos"]]);
        assert!(e.bajo("E:").is_empty());
    }

    #[test]
    fn la_raiz_slash_tambien() {
        let e = Excluidas::nuevas(&["/home/x/".to_string()], '/');
        assert_eq!(e.bajo("/"), [vec!["home", "x"]]);
        assert!(e.tapa("/home/x/a"));
    }
}
