//! Abrir un resultado o su carpeta desde la terminal, como en el Explorador.

use std::io;
use std::path::Path;
use std::process::Command;

/// Con el programa que tenga asignado (o la carpeta, si es una).
pub fn abrir(ruta: &Path) -> io::Result<()> {
    existe(ruta)?;
    if cfg!(windows) { Command::new("explorer").arg(ruta).spawn() } else { Command::new("xdg-open").arg(ruta).spawn() }
        .map(|_| ())
}

/// La carpeta donde está, con el archivo elegido.
pub fn mostrar_en_carpeta(ruta: &Path) -> io::Result<()> {
    existe(ruta)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer quiere la ruta entre comillas después de la coma.
        Command::new("explorer").raw_arg(format!("/select,\"{}\"", ruta.display())).spawn().map(|_| ())
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open").arg(ruta.parent().unwrap_or(ruta)).spawn().map(|_| ())
    }
}

fn existe(ruta: &Path) -> io::Result<()> {
    if ruta.exists() { Ok(()) } else { Err(io::Error::new(io::ErrorKind::NotFound, "ya no existe")) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_no_existe_no_se_abre() {
        let ruta = Path::new(r"C:\no\existe\nada.txt");
        assert_eq!(abrir(ruta).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(mostrar_en_carpeta(ruta).unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
