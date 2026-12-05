//! Las búsquedas recientes: las últimas (10 de fábrica, se elige en
//! «Configuración») que llevaron a algo (se abrió un
//! resultado o se pidió «Ver todos»), sin repetir. No se anota cada letra que
//! se escribe. Se guardan solo en este equipo, en
//! `%APPDATA%\FlashFind\historial.txt`, una por línea, la más nueva arriba.

use std::path::PathBuf;

/// Lo más que se puede elegir guardar.
pub const MAXIMO: usize = 100;
const DE_FABRICA: usize = 10;
/// Una búsqueda más larga que esto no se anota (no es algo que se repita).
const LARGO_MAXIMO: usize = 260;

#[derive(Debug)]
pub struct Historial {
    busquedas: Vec<String>,
    /// Cuántas se guardan.
    limite: usize,
    /// `None`: no se guarda (en las pruebas).
    archivo: Option<PathBuf>,
}

impl Default for Historial {
    fn default() -> Self {
        Self { busquedas: Vec::new(), limite: DE_FABRICA, archivo: None }
    }
}

impl Historial {
    /// El de este usuario, o vacío si todavía no hay.
    pub fn del_usuario(limite: usize) -> Self {
        let archivo = archivo();
        let mut busquedas: Vec<String> = archivo
            .as_ref()
            .and_then(|a| std::fs::read_to_string(a).ok())
            .map(|texto| desde_texto(&texto))
            .unwrap_or_default();
        busquedas.truncate(limite);
        Self { busquedas, limite, archivo }
    }

    /// Sin archivo: para las pruebas y las capturas.
    pub fn en_memoria(busquedas: Vec<String>) -> Self {
        let mut historial = Self::default();
        for busqueda in busquedas.iter().rev() {
            historial.agregar(busqueda);
        }
        historial
    }

    pub fn busquedas(&self) -> &[String] {
        &self.busquedas
    }

    /// La pone arriba (si ya estaba, sube). `false` si no cambió nada.
    pub fn agregar(&mut self, texto: &str) -> bool {
        let texto = texto.trim();
        if texto.is_empty() || texto.chars().count() > LARGO_MAXIMO {
            return false;
        }
        if self.busquedas.first().is_some_and(|b| b == texto) {
            return false;
        }
        let minusculas = texto.to_lowercase();
        self.busquedas.retain(|b| b.to_lowercase() != minusculas);
        self.busquedas.insert(0, texto.to_string());
        self.busquedas.truncate(self.limite);
        self.guardar();
        true
    }

    /// Cuántas se guardan; si son menos que las que hay, se quitan las más viejas.
    pub fn poner_limite(&mut self, limite: usize) -> bool {
        let limite = limite.clamp(1, MAXIMO);
        if limite == self.limite {
            return false;
        }
        self.limite = limite;
        if self.busquedas.len() > limite {
            self.busquedas.truncate(limite);
            self.guardar();
        }
        true
    }

    pub fn quitar(&mut self, indice: usize) -> bool {
        if indice >= self.busquedas.len() {
            return false;
        }
        self.busquedas.remove(indice);
        self.guardar();
        true
    }

    pub fn borrar_todo(&mut self) {
        self.busquedas.clear();
        self.guardar();
    }

    /// Si no se puede guardar, solo se pierde el historial: no es para molestar.
    fn guardar(&self) {
        let Some(archivo) = &self.archivo else { return };
        if let Some(carpeta) = archivo.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let _ = std::fs::write(archivo, self.busquedas.iter().map(|b| format!("{b}\n")).collect::<String>());
    }
}

fn desde_texto(texto: &str) -> Vec<String> {
    let mut vistas: Vec<String> = Vec::new();
    for linea in texto.lines().map(str::trim).filter(|l| !l.is_empty() && l.chars().count() <= LARGO_MAXIMO) {
        if !vistas.iter().any(|v| v.to_lowercase() == linea.to_lowercase()) {
            vistas.push(linea.to_string());
        }
    }
    vistas.truncate(MAXIMO);
    vistas
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join("historial.txt"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_mas_nueva_va_arriba_y_no_se_repite() {
        let mut h = Historial::default();
        h.agregar("factura");
        h.agregar("informe");
        h.agregar("Factura");
        assert_eq!(h.busquedas(), ["Factura", "informe"], "sube y queda como se escribió la última vez");
        assert!(!h.agregar("Factura"), "la misma arriba: nada cambia");
    }

    #[test]
    fn solo_las_ultimas_diez() {
        let mut h = Historial::default();
        for i in 0..15 {
            h.agregar(&format!("busqueda {i}"));
        }
        assert_eq!(h.busquedas().len(), DE_FABRICA);
        assert_eq!(h.busquedas()[0], "busqueda 14");
        assert_eq!(h.busquedas()[9], "busqueda 5");
    }

    #[test]
    fn al_bajar_el_limite_se_van_las_mas_viejas() {
        let mut h = Historial::default();
        for i in 0..10 {
            h.agregar(&format!("b{i}"));
        }
        assert!(h.poner_limite(5));
        assert_eq!(h.busquedas(), ["b9", "b8", "b7", "b6", "b5"]);
        assert!(h.poner_limite(20));
        for i in 10..30 {
            h.agregar(&format!("b{i}"));
        }
        assert_eq!(h.busquedas().len(), 20);
        assert!(!h.poner_limite(20));
    }

    #[test]
    fn vacias_y_enormes_no_se_anotan() {
        let mut h = Historial::default();
        assert!(!h.agregar("   "));
        assert!(!h.agregar(&"a".repeat(LARGO_MAXIMO + 1)));
        assert!(h.agregar("  con espacios  "));
        assert_eq!(h.busquedas(), ["con espacios"]);
    }

    #[test]
    fn se_quita_una_o_todas() {
        let mut h = Historial::en_memoria(vec!["a".into(), "b".into(), "c".into()]);
        assert_eq!(h.busquedas(), ["a", "b", "c"]);
        assert!(h.quitar(1));
        assert!(!h.quitar(9));
        assert_eq!(h.busquedas(), ["a", "c"]);
        h.borrar_todo();
        assert!(h.busquedas().is_empty());
    }

    #[test]
    fn el_archivo_se_lee_limpio() {
        let texto = "uno\n\n  dos  \nUNO\ntres\n";
        assert_eq!(desde_texto(texto), ["uno", "dos", "tres"]);
    }

    #[test]
    fn se_guarda_y_se_vuelve_a_leer() {
        let carpeta = tempfile::tempdir().unwrap();
        let archivo = carpeta.path().join("historial.txt");
        let mut h = Historial { archivo: Some(archivo.clone()), ..Default::default() };
        h.agregar("informe");
        h.agregar("factura");
        let leido = desde_texto(&std::fs::read_to_string(&archivo).unwrap());
        assert_eq!(leido, ["factura", "informe"]);
    }
}
