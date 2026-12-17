//! Lo que el usuario elige en «Configuración»: el tema, las búsquedas
//! recientes y cómo abre la barra. Se guarda al momento en
//! `%APPDATA%\FlashFind\ajustes.txt`, una línea `clave=valor` por ajuste. Lo
//! que falte o no se entienda queda como viene de fábrica.

use std::path::PathBuf;

use crate::vista_previa::AjustesPrevia;

/// Las cantidades de búsquedas recientes que se ofrecen con un botón;
/// también se puede escribir cualquiera de 1 a `MAXIMO`.
pub const CUANTAS: [usize; 3] = [5, 10, 20];
pub const RECOMENDADAS: usize = 10;
pub const MAXIMO: usize = crate::historial::MAXIMO;

/// `Some(n)` si el texto es un número que se puede guardar (1 a `MAXIMO`).
pub fn cuantas_de(texto: &str) -> Option<usize> {
    texto.trim().parse().ok().filter(|n| (1..=MAXIMO).contains(n))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Apariencia {
    #[default]
    SegunWindows,
    Clara,
    Oscura,
}

impl Apariencia {
    pub const TODAS: [Apariencia; 3] = [Apariencia::SegunWindows, Apariencia::Clara, Apariencia::Oscura];

    pub fn nombre(self) -> &'static str {
        match self {
            Apariencia::SegunWindows => "Según Windows",
            Apariencia::Clara => "Claro",
            Apariencia::Oscura => "Oscuro",
        }
    }

    fn clave(self) -> &'static str {
        match self {
            Apariencia::SegunWindows => "windows",
            Apariencia::Clara => "claro",
            Apariencia::Oscura => "oscuro",
        }
    }

    fn de_clave(texto: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|a| a.clave() == texto)
    }
}

impl gpui_kit::Global for Apariencia {}

/// Qué hacer cuando sale una versión nueva.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Actualizar {
    /// Se baja, se comprueba y se instala (Windows pide permiso una vez).
    #[default]
    Instalar,
    /// Solo se avisa; se instala con un botón.
    Avisar,
    /// No se pregunta (sí con «Buscar ahora»).
    Nunca,
}

impl Actualizar {
    pub const TODAS: [Actualizar; 3] = [Actualizar::Instalar, Actualizar::Avisar, Actualizar::Nunca];

    pub fn nombre(self) -> &'static str {
        match self {
            Actualizar::Instalar => "Instalar solas",
            Actualizar::Avisar => "Solo avisar",
            Actualizar::Nunca => "No buscar",
        }
    }

    fn clave(self) -> &'static str {
        match self {
            Actualizar::Instalar => "instalar",
            Actualizar::Avisar => "avisar",
            Actualizar::Nunca => "nunca",
        }
    }

    fn de_clave(texto: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|a| a.clave() == texto)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elegido {
    pub apariencia: Apariencia,
    pub guardar_historial: bool,
    /// De 1 a `MAXIMO`.
    pub cuantas_recientes: usize,
    /// Al abrir la barra, «Aa», «ab» y los filtros vuelven a apagarse.
    pub apagar_al_abrir: bool,
    /// La ventana completa, sin nada escrito, muestra todos los archivos
    /// (en vez de las búsquedas recientes).
    pub mostrar_todo: bool,
    /// Qué hacer con las versiones nuevas.
    pub actualizar: Actualizar,
    /// El panel de vista previa de la ventana completa.
    pub previa: AjustesPrevia,
}

impl Default for Elegido {
    fn default() -> Self {
        Self {
            apariencia: Apariencia::SegunWindows,
            guardar_historial: true,
            cuantas_recientes: RECOMENDADAS,
            apagar_al_abrir: true,
            mostrar_todo: false,
            actualizar: Actualizar::Instalar,
            previa: AjustesPrevia::default(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Ajustes {
    elegido: Elegido,
    /// `None`: no se guarda (en las pruebas).
    archivo: Option<PathBuf>,
}

impl Ajustes {
    pub fn del_usuario() -> Self {
        let archivo = archivo();
        let elegido =
            archivo.as_ref().and_then(|a| std::fs::read_to_string(a).ok()).map(|t| desde_texto(&t)).unwrap_or_default();
        Self { elegido, archivo }
    }

    pub fn en_memoria() -> Self {
        Self::default()
    }

    pub fn elegido(&self) -> &Elegido {
        &self.elegido
    }

    /// Cambia lo que haga falta y lo guarda. `false` si quedó igual.
    pub fn cambiar(&mut self, cambio: impl FnOnce(&mut Elegido)) -> bool {
        let antes = self.elegido.clone();
        cambio(&mut self.elegido);
        if !(1..=MAXIMO).contains(&self.elegido.cuantas_recientes) {
            self.elegido.cuantas_recientes = antes.cuantas_recientes;
        }
        if self.elegido == antes {
            return false;
        }
        self.guardar();
        true
    }

    /// Si no se puede guardar, el ajuste vale mientras FlashFind siga abierto.
    fn guardar(&self) {
        let Some(archivo) = &self.archivo else { return };
        if let Some(carpeta) = archivo.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let _ = std::fs::write(archivo, a_texto(&self.elegido));
    }
}

fn a_texto(e: &Elegido) -> String {
    format!(
        "tema={}\nguardar_historial={}\ncuantas_recientes={}\napagar_al_abrir={}\nmostrar_todo={}\nactualizar={}\n{}",
        e.apariencia.clave(),
        si_no(e.guardar_historial),
        e.cuantas_recientes,
        si_no(e.apagar_al_abrir),
        si_no(e.mostrar_todo),
        e.actualizar.clave(),
        e.previa.a_texto(),
    )
}

fn desde_texto(texto: &str) -> Elegido {
    let mut e = Elegido::default();
    for (clave, valor) in texto.lines().filter_map(|l| l.split_once('=')) {
        let valor = valor.trim();
        match clave.trim() {
            "tema" => e.apariencia = Apariencia::de_clave(valor).unwrap_or(e.apariencia),
            "guardar_historial" => e.guardar_historial = de_si_no(valor).unwrap_or(e.guardar_historial),
            "cuantas_recientes" => e.cuantas_recientes = cuantas_de(valor).unwrap_or(e.cuantas_recientes),
            "apagar_al_abrir" => e.apagar_al_abrir = de_si_no(valor).unwrap_or(e.apagar_al_abrir),
            "actualizar" => e.actualizar = Actualizar::de_clave(valor).unwrap_or(e.actualizar),
            "mostrar_todo" => e.mostrar_todo = de_si_no(valor).unwrap_or(e.mostrar_todo),
            otra => {
                e.previa.leer(otra, valor);
            }
        }
    }
    e
}

fn si_no(valor: bool) -> &'static str {
    if valor { "si" } else { "no" }
}

fn de_si_no(texto: &str) -> Option<bool> {
    match texto {
        "si" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join("ajustes.txt"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_fabrica() {
        let e = Elegido::default();
        assert_eq!(e.apariencia, Apariencia::SegunWindows);
        assert!(e.guardar_historial && e.apagar_al_abrir);
        assert_eq!(e.cuantas_recientes, 10);
    }

    #[test]
    fn se_escribe_y_se_vuelve_a_leer() {
        let e = Elegido {
            apariencia: Apariencia::Oscura,
            guardar_historial: false,
            cuantas_recientes: 20,
            apagar_al_abrir: false,
            mostrar_todo: true,
            actualizar: Actualizar::Avisar,
            previa: AjustesPrevia { abierta: false, ancho: 400, ..Default::default() },
        };
        assert_eq!(desde_texto(&a_texto(&e)), e);
    }

    #[test]
    fn lo_que_no_se_entiende_queda_de_fabrica() {
        let e = desde_texto("tema=morado\ncuantas_recientes=500\nguardar_historial=quiza\nbasura\notra=1\n");
        assert_eq!(e, Elegido::default());
    }

    #[test]
    fn se_puede_escribir_de_uno_a_cien() {
        assert_eq!(cuantas_de(" 7 "), Some(7));
        assert_eq!(cuantas_de("100"), Some(100));
        assert_eq!(cuantas_de("0"), None);
        assert_eq!(cuantas_de("101"), None);
        assert_eq!(cuantas_de("diez"), None);
        assert_eq!(cuantas_de(""), None);
    }

    #[test]
    fn un_numero_fuera_de_rango_no_se_acepta() {
        let mut a = Ajustes::en_memoria();
        assert!(!a.cambiar(|e| e.cuantas_recientes = 1000));
        assert!(!a.cambiar(|e| e.cuantas_recientes = 0));
        assert_eq!(a.elegido().cuantas_recientes, RECOMENDADAS);
        assert!(a.cambiar(|e| e.cuantas_recientes = 37));
        assert!(!a.cambiar(|e| e.cuantas_recientes = 37), "igual que antes: no se guarda otra vez");
    }

    #[test]
    fn se_guarda_al_momento() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("ajustes.txt");
        let mut a = Ajustes { elegido: Elegido::default(), archivo: Some(ruta.clone()) };
        a.cambiar(|e| e.apariencia = Apariencia::Clara);
        let leido = desde_texto(&std::fs::read_to_string(&ruta).unwrap());
        assert_eq!(leido.apariencia, Apariencia::Clara);
    }
}
