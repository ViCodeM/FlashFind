//! Si algo del programa falla de golpe (un «pánico» de Rust), se anota en
//! `%APPDATA%\FlashFind\fallos.txt` qué pasó y en qué línea.
//!
//! - Si falló un trabajo de fondo que se puede atrapar (`atrapar`), el
//!   programa sigue y el renglón dice «atrapado».
//! - Si no, la ventana se cierra; al volver a abrirla, `cierre_sin_avisar`
//!   lo devuelve una vez para decirlo con un aviso.

use std::cell::Cell;
use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

/// Lo más que crece el archivo: al pasarse, se empieza de nuevo.
const TOPE_BYTES: u64 = 64 * 1024;
const ATRAPADO: &str = "atrapado";

thread_local! {
    /// Este hilo corre algo dentro de `atrapar`: si falla, no se cierra nada.
    static ATRAPANDO: Cell<bool> = const { Cell::new(false) };
}

/// Pone el registro antes de abrir cualquier ventana.
pub fn vigilar() {
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(ruta) = archivo() {
            let _ = anotar(&ruta, &renglon(info, ATRAPANDO.get()));
        }
        anterior(info);
    }));
}

/// Corre `trabajo`; si falla de golpe, devuelve `None` en lugar de cerrar
/// el programa (el detalle queda en el archivo).
pub fn atrapar<T>(trabajo: impl FnOnce() -> T) -> Option<T> {
    let antes = ATRAPANDO.replace(true);
    let hecho = std::panic::catch_unwind(AssertUnwindSafe(trabajo));
    ATRAPANDO.set(antes);
    hecho.ok()
}

/// El último cierre por error que todavía no se avisó, si lo hay; después
/// de devolverlo queda como avisado.
pub fn cierre_sin_avisar() -> Option<String> {
    let ruta = archivo()?;
    let texto = std::fs::read_to_string(&ruta).unwrap_or_default();
    let marca = ruta.with_extension("visto");
    // La primera vez con avisos, lo de antes ya se sabía: se empieza desde aquí.
    let Some(visto) = visto(&marca) else {
        let _ = std::fs::write(&marca, texto.len().to_string());
        return None;
    };
    let (cierre, hasta) = ultimo_cierre(&texto, visto)?;
    let _ = std::fs::write(&marca, hasta.to_string());
    Some(cierre)
}

/// El último renglón no atrapado escrito después de `visto` bytes, y hasta
/// dónde se leyó. Si el archivo empezó de nuevo (es más corto), se lee todo.
fn ultimo_cierre(texto: &str, visto: usize) -> Option<(String, usize)> {
    let desde = if visto <= texto.len() && texto.is_char_boundary(visto) { visto } else { 0 };
    let cierre = texto[desde..].lines().rev().find(|l| !l.is_empty() && !es_atrapado(l))?;
    Some((cierre.to_string(), texto.len()))
}

fn es_atrapado(renglon: &str) -> bool {
    renglon.split(" hilo ").next().is_some_and(|cabeza| cabeza.ends_with(ATRAPADO))
}

fn visto(marca: &Path) -> Option<usize> {
    std::fs::read_to_string(marca).ok().and_then(|t| t.trim().parse().ok())
}

/// Fecha, versión, si se atrapó, hilo, el mensaje y dónde fue.
fn renglon(info: &std::panic::PanicHookInfo, atrapado: bool) -> String {
    let mensaje = info
        .payload()
        .downcast_ref::<&str>()
        .map(|m| (*m).to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(sin mensaje)".into());
    let lugar = info.location().map_or_else(|| "?".into(), |l| format!("{}:{}", l.file(), l.line()));
    let hilo = std::thread::current().name().unwrap_or("sin nombre").to_string();
    format!(
        "{} v{}{} hilo «{hilo}» en {lugar}: {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        env!("CARGO_PKG_VERSION"),
        if atrapado { format!(" {ATRAPADO}") } else { String::new() },
        mensaje.replace('\n', " "),
    )
}

fn anotar(ruta: &Path, renglon: &str) -> std::io::Result<()> {
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let grande = std::fs::metadata(ruta).is_ok_and(|m| m.len() > TOPE_BYTES);
    let mut archivo =
        std::fs::OpenOptions::new().create(true).write(true).append(!grande).truncate(grande).open(ruta)?;
    archivo.write_all(renglon.as_bytes())
}

fn archivo() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FlashFind").join("fallos.txt"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn anota_y_no_crece_sin_fin() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("sub").join("fallos.txt");
        anotar(&ruta, "uno\n").unwrap();
        anotar(&ruta, "dos\n").unwrap();
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "uno\ndos\n");
        std::fs::write(&ruta, "x".repeat(TOPE_BYTES as usize + 1)).unwrap();
        anotar(&ruta, "nuevo\n").unwrap();
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "nuevo\n");
    }

    #[test]
    fn lo_atrapado_no_cierra_ni_se_avisa_como_cierre() {
        assert_eq!(atrapar(|| 7), Some(7));
        assert_eq!(atrapar(|| -> u8 { panic!("de prueba") }), None);
        let texto = "2026-12-17 00:26:11 v0.3.1 hilo «main» en x.rs:1: cayó\n\
                     2026-12-17 00:30:00 v0.3.4 atrapado hilo «vista-previa» en y.rs:2: no\n";
        let (cierre, hasta) = ultimo_cierre(texto, 0).unwrap();
        assert!(cierre.contains("cayó"));
        assert_eq!(hasta, texto.len());
        assert!(ultimo_cierre(texto, hasta).is_none(), "ya se avisó");
        assert!(ultimo_cierre(texto, texto.len() + 50).is_some(), "el archivo empezó de nuevo");
    }
}
