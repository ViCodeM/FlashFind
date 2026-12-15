//! El texto que una copia de FlashFind le deja a la que ya está abierta (la
//! búsqueda pedida desde el clic derecho del Explorador). Los eventos de
//! `unica` solo despiertan; lo que se busca viaja en este archivo, en los
//! datos del usuario, y se borra al leerlo.

use std::path::{Path, PathBuf};

const ARCHIVO: &str = "encargo.txt";

/// La carpeta de fábrica: `%LOCALAPPDATA%\FlashFind`.
pub fn carpeta() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("FlashFind"))
}

pub fn dejar(carpeta: &Path, texto: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(carpeta)?;
    std::fs::write(carpeta.join(ARCHIVO), texto)
}

/// Lo lee y lo borra: cada encargo se atiende una sola vez.
pub fn tomar(carpeta: &Path) -> Option<String> {
    let ruta = carpeta.join(ARCHIVO);
    let texto = std::fs::read_to_string(&ruta).ok()?;
    let _ = std::fs::remove_file(&ruta);
    Some(texto)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_deja_y_se_toma_una_vez() {
        let carpeta = std::env::temp_dir().join(format!("flashfind-encargo-{}", std::process::id()));
        dejar(&carpeta, r#"dentro:"C:\fotos" "#).unwrap();
        assert_eq!(tomar(&carpeta).as_deref(), Some(r#"dentro:"C:\fotos" "#));
        assert_eq!(tomar(&carpeta), None);
        let _ = std::fs::remove_dir_all(carpeta);
    }
}
