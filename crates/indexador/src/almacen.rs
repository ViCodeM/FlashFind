//! El archivo donde se guarda el catálogo entre una sesión y otra.
//!
//! Se escribe poco y de una vez: primero a un archivo temporal y luego se
//! cambia de nombre, así un corte de luz nunca deja un índice a medias.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use flashfind_motor::{Catalogo, Guardado, Instantanea};

use crate::bloquear;

/// Lo guardado, o `None` si todavía no hay archivo.
pub(crate) fn leer(ruta: &Path) -> io::Result<Option<Guardado>> {
    let archivo = match File::open(ruta) {
        Ok(archivo) => archivo,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    Catalogo::leer_guardado(&mut BufReader::new(archivo)).map(Some)
}

/// Escribe el catálogo si tiene al menos `minimo` cambios sin guardar (y
/// siempre que haya alguno). Devuelve cuántos bytes ocupó, o `None` si no
/// hacía falta escribir.
pub(crate) fn escribir(ruta: &Path, catalogo: &Mutex<Catalogo>, minimo: usize) -> io::Result<Option<u64>> {
    // Con el catálogo bloqueado solo se toma una instantánea (comparte la
    // base: no copia el disco entero); se escribe sin bloquearlo, para no
    // frenar los cambios en vivo, y directo al archivo, sin otro búfer.
    let (instantanea, pendientes) = {
        let mut catalogo = bloquear(catalogo);
        let pendientes = catalogo.cambios_sin_guardar();
        if pendientes == 0 || pendientes < minimo {
            return Ok(None);
        }
        let instantanea = catalogo.instantanea();
        catalogo.dar_por_guardado();
        (instantanea, pendientes)
    };
    match escribir_de_una_vez(ruta, &instantanea) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) => {
            bloquear(catalogo).dar_por_no_guardado(pendientes);
            Err(e)
        }
    }
}

/// Devuelve cuántos bytes ocupó.
fn escribir_de_una_vez(ruta: &Path, instantanea: &Instantanea) -> io::Result<u64> {
    if let Some(carpeta) = ruta.parent() {
        fs::create_dir_all(carpeta)?;
    }
    let temporal = temporal_de(ruta);
    let mut salida = BufWriter::with_capacity(1 << 20, File::create(&temporal)?);
    instantanea.guardar(&mut salida)?;
    salida.flush()?;
    let archivo = salida.into_inner().map_err(io::IntoInnerError::into_error)?;
    archivo.sync_all()?;
    let bytes = archivo.metadata()?.len();
    drop(archivo);
    fs::rename(&temporal, ruta)?;
    Ok(bytes)
}

fn temporal_de(ruta: &Path) -> PathBuf {
    let mut nombre = ruta.file_name().unwrap_or_default().to_os_string();
    nombre.push(".nuevo");
    ruta.with_file_name(nombre)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_archivo_no_hay_nada_guardado() {
        let carpeta = tempfile::tempdir().unwrap();
        assert!(leer(&carpeta.path().join("no-existe.ffidx")).unwrap().is_none());
    }

    #[test]
    fn escribe_de_una_vez_y_se_vuelve_a_leer() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("sub").join("indice.ffidx");
        let mut catalogo = Catalogo::nuevo('/');
        let v = catalogo.abrir_volumen("/", 1);
        catalogo.marcar(v, Some(vec![9]));
        let catalogo = Mutex::new(catalogo);

        let bytes = escribir(&ruta, &catalogo, 1).unwrap().expect("tenía algo sin guardar");
        assert_eq!(bytes, fs::metadata(&ruta).unwrap().len());
        assert_eq!(escribir(&ruta, &catalogo, 1).unwrap(), None, "sin cambios no se escribe otra vez");
        assert!(!temporal_de(&ruta).exists(), "no queda el temporal");
        let guardado = leer(&ruta).unwrap().unwrap();
        assert_eq!(guardado.volumenes[0].marca(), Some(&[9u8][..]));
    }

    #[test]
    fn pocos_cambios_no_valen_una_escritura_pero_un_volumen_nuevo_si() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("indice.ffidx");
        let mut catalogo = Catalogo::nuevo('/');
        let v = catalogo.abrir_volumen("/", 1);
        let catalogo = Mutex::new(catalogo);
        assert!(escribir(&ruta, &catalogo, 1_000).unwrap().is_some(), "volumen recién leído: siempre");

        for clave in 2..5 {
            let entrada = flashfind_dominio::EntradaNueva {
                clave,
                clave_padre: 1,
                nombre: format!("{clave}.txt"),
                es_carpeta: false,
                tamano: 0,
                modificado: 0,
            };
            bloquear(&catalogo).aplicar(v, flashfind_dominio::Cambio::Poner(entrada));
        }
        assert_eq!(escribir(&ruta, &catalogo, 4).unwrap(), None, "3 cambios no alcanzan");
        assert!(escribir(&ruta, &catalogo, 3).unwrap().is_some(), "se acumularon, no se perdieron");
    }

    #[test]
    fn un_archivo_danado_es_un_error_y_no_un_indice_vacio() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("indice.ffidx");
        fs::write(&ruta, b"basura").unwrap();
        assert!(leer(&ruta).is_err());
    }
}
