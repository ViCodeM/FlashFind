//! Bitácora del servicio: arranque, paro y problemas. Nunca cada cambio de
//! archivos (eso sería escribir en disco sin parar). Sin consola, va a un
//! archivo pequeño junto al índice; si crece, el anterior se descarta.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use chrono::Local;
use flashfind_protocolo::Aviso;

const TAMANO_MAXIMO: u64 = 1024 * 1024;

pub struct Registro {
    /// `None`: a la consola.
    archivo: Option<PathBuf>,
}

impl Registro {
    pub fn en_consola() -> Self {
        Self { archivo: None }
    }

    pub fn en_archivo(archivo: PathBuf) -> Self {
        Self { archivo: Some(archivo) }
    }

    pub fn anotar(&self, texto: &str) {
        let linea = format!("{} {texto}", Local::now().format("%Y-%m-%d %H:%M:%S"));
        let Some(archivo) = &self.archivo else {
            eprintln!("{linea}");
            return;
        };
        if fs::metadata(archivo).is_ok_and(|m| m.len() > TAMANO_MAXIMO) {
            let _ = fs::rename(archivo, archivo.with_extension("log.anterior"));
        }
        // Si no se puede escribir la bitácora no hay a quién decírselo: se sigue.
        if let Ok(mut salida) = OpenOptions::new().create(true).append(true).open(archivo) {
            let _ = writeln!(salida, "{linea}");
        }
    }

    /// Anota cada problema que reparta el servicio, en su propio hilo.
    pub fn escuchar_problemas(self, avisos: Receiver<Aviso>) {
        let hilo = std::thread::Builder::new().name("bitácora".into());
        let problemas = avisos.into_iter().filter_map(|aviso| match aviso {
            Aviso::Problema(texto) => Some(texto),
            Aviso::IndiceAlDia { .. } => None,
        });
        let _ = hilo.spawn(move || problemas.for_each(|texto| self.anotar(&texto)));
    }

    pub fn copia(&self) -> Self {
        Self { archivo: self.archivo.clone() }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn anota_y_no_crece_sin_fin() {
        let carpeta = tempfile::tempdir().unwrap();
        let archivo = carpeta.path().join("servicio.log");
        let registro = Registro::en_archivo(archivo.clone());
        registro.anotar("arrancó");
        assert!(fs::read_to_string(&archivo).unwrap().ends_with(" arrancó\n"));

        fs::write(&archivo, vec![b'x'; TAMANO_MAXIMO as usize + 1]).unwrap();
        registro.anotar("otra");
        assert!(fs::metadata(&archivo).unwrap().len() < 100, "empezó uno nuevo");
        assert!(archivo.with_extension("log.anterior").exists());
    }
}
