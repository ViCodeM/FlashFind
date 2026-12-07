//! Qué indexa el servicio: las unidades apagadas y las carpetas excluidas.
//! Viven junto al índice, en la carpeta privada del servicio; solo él las
//! escribe. De fábrica no hay archivo y se indexa todo.

use std::io;
use std::path::PathBuf;

use flashfind_protocolo::AjustesIndice;

const ARCHIVO: &str = "indice.conf";
/// Si existe al arrancar, el índice guardado se tira y se lee el disco otra vez.
const RELEER: &str = "releer";
const SIN_UNIDAD: &str = "sin-unidad ";
const EXCLUIDA: &str = "excluida ";
const EXCLUIDAS_MAXIMAS: usize = 256;
const LARGO_MAXIMO: usize = 1_024;

pub struct ArchivoAjustes {
    carpeta: PathBuf,
}

impl ArchivoAjustes {
    pub fn en(carpeta: PathBuf) -> Self {
        Self { carpeta }
    }

    /// Lo guardado; si no hay nada (o no se entiende), lo de fábrica.
    pub fn leer(&self) -> AjustesIndice {
        let texto = std::fs::read_to_string(self.carpeta.join(ARCHIVO)).unwrap_or_default();
        let mut ajustes = AjustesIndice::default();
        for linea in texto.lines() {
            if let Some(letra) = linea.strip_prefix(SIN_UNIDAD) {
                ajustes.sin_unidades.extend(letra.chars().next());
            } else if let Some(ruta) = linea.strip_prefix(EXCLUIDA) {
                ajustes.excluidas.push(ruta.to_string());
            }
        }
        ajustes
    }

    pub fn guardar(&self, ajustes: &AjustesIndice) -> io::Result<()> {
        let unidades = ajustes.sin_unidades.iter().map(|l| format!("{SIN_UNIDAD}{l}\n"));
        let carpetas = ajustes.excluidas.iter().map(|r| format!("{EXCLUIDA}{r}\n"));
        std::fs::write(self.carpeta.join(ARCHIVO), unidades.chain(carpetas).collect::<String>())
    }

    /// Pide que al arrancar se lea el disco desde cero.
    pub fn pedir_releer(&self) -> io::Result<()> {
        std::fs::write(self.carpeta.join(RELEER), b"")
    }

    pub fn hay_que_releer(&self) -> bool {
        self.carpeta.join(RELEER).exists()
    }

    /// Si se pidió releer, lo olvida y dice que sí (una sola vez).
    pub fn tomar_releer(&self) -> bool {
        std::fs::remove_file(self.carpeta.join(RELEER)).is_ok()
    }
}

/// Deja los ajustes en limpio o dice por qué no sirven. `unidades` son las
/// del equipo: al menos una tiene que seguir prendida.
pub fn validar(ajustes: AjustesIndice, unidades: &[char]) -> Result<AjustesIndice, String> {
    let mut sin_unidades: Vec<char> = Vec::new();
    for letra in ajustes.sin_unidades {
        if !letra.is_ascii_alphabetic() {
            return Err(format!("«{letra}» no es una unidad"));
        }
        let letra = letra.to_ascii_uppercase();
        if !sin_unidades.contains(&letra) {
            sin_unidades.push(letra);
        }
    }
    if !unidades.is_empty() && unidades.iter().all(|u| sin_unidades.contains(u)) {
        return Err("Deja al menos una unidad para buscar".into());
    }
    if ajustes.excluidas.len() > EXCLUIDAS_MAXIMAS {
        return Err(format!("Son muchas carpetas excluidas (el tope es {EXCLUIDAS_MAXIMAS})"));
    }
    let mut excluidas: Vec<String> = Vec::new();
    for ruta in ajustes.excluidas {
        let ruta = carpeta_valida(&ruta)?;
        if !excluidas.iter().any(|e| e.eq_ignore_ascii_case(&ruta)) {
            excluidas.push(ruta);
        }
    }
    sin_unidades.sort_unstable();
    Ok(AjustesIndice { sin_unidades, excluidas })
}

/// `C:\Algo\` → `C:\Algo`. Tiene que ser completa, con unidad, sin `..` y
/// no la raíz (para eso se apaga la unidad).
fn carpeta_valida(ruta: &str) -> Result<String, String> {
    let ruta = ruta.trim().trim_end_matches(['\\', '/']).replace('/', "\\");
    let mut letras = ruta.chars();
    let con_unidad = matches!((letras.next(), letras.next(), letras.next()), (Some(l), Some(':'), Some('\\')) if l.is_ascii_alphabetic());
    let partes_buenas = ruta.split('\\').skip(1).all(|p| !p.is_empty() && p != "." && p != "..");
    if !con_unidad || !partes_buenas || ruta.len() > LARGO_MAXIMO || ruta.chars().any(char::is_control) {
        return Err(format!("«{ruta}» no es una carpeta completa (por ejemplo C:\\Dev\\node_modules)"));
    }
    let mut ruta = ruta;
    ruta[..1].make_ascii_uppercase();
    Ok(ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ajustes(sin: &[char], excluidas: &[&str]) -> AjustesIndice {
        AjustesIndice { sin_unidades: sin.to_vec(), excluidas: excluidas.iter().map(|e| e.to_string()).collect() }
    }

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let carpeta = tempfile::tempdir().unwrap();
        let archivo = ArchivoAjustes::en(carpeta.path().to_path_buf());
        assert_eq!(archivo.leer(), AjustesIndice::default(), "de fábrica, todo");
        let guardados = ajustes(&['D'], &[r"C:\Dev\node_modules", r"E:\Fotos viejas"]);
        archivo.guardar(&guardados).unwrap();
        assert_eq!(archivo.leer(), guardados);
    }

    #[test]
    fn releer_se_toma_una_sola_vez() {
        let carpeta = tempfile::tempdir().unwrap();
        let archivo = ArchivoAjustes::en(carpeta.path().to_path_buf());
        assert!(!archivo.tomar_releer());
        archivo.pedir_releer().unwrap();
        assert!(archivo.hay_que_releer());
        assert!(archivo.tomar_releer());
        assert!(!archivo.hay_que_releer());
    }

    #[test]
    fn deja_las_rutas_en_limpio() {
        let limpio = validar(ajustes(&['d', 'D'], &[r"c:\Dev\", "c:/Dev", r"C:\Juegos\x"]), &['C', 'D']).unwrap();
        assert_eq!(limpio, ajustes(&['D'], &[r"C:\Dev", r"C:\Juegos\x"]));
    }

    #[test]
    fn rechaza_lo_que_no_es_una_carpeta_completa() {
        for mala in [r"Dev\x", r"C:\", "C:", r"C:\a\..\Windows", r"\\servidor\x", "C:\\a\nb", r"C:\a\\b"] {
            assert!(validar(ajustes(&[], &[mala]), &['C']).is_err(), "{mala:?}");
        }
        assert!(validar(ajustes(&['1'], &[]), &['C']).is_err());
    }

    #[test]
    fn no_deja_apagar_todas_las_unidades() {
        assert!(validar(ajustes(&['C', 'D'], &[]), &['C', 'D']).is_err());
        assert!(validar(ajustes(&['C'], &[]), &['C', 'D']).is_ok());
    }
}
