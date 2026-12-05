//! Claves y entradas a partir de rutas: lo comparten el recorrido y la vigilancia.

use std::fs::Metadata;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::time::UNIX_EPOCH;

use flashfind_dominio::EntradaNueva;

/// La clave es un hash de la ruta completa: un aviso del sistema trae la
/// ruta y con ella se sabe qué entrada es y quién es su carpeta.
pub(crate) fn clave_de(ruta: &Path) -> u64 {
    let mut hash = DefaultHasher::new();
    ruta.as_os_str().hash(&mut hash);
    hash.finish()
}

/// Los enlaces simbólicos se listan pero no se siguen (evita ciclos).
pub(crate) fn entrada_de(ruta: &Path, metadatos: &Metadata) -> Option<EntradaNueva> {
    let es_carpeta = metadatos.is_dir() && !metadatos.file_type().is_symlink();
    let modificado = metadatos
        .modified()
        .ok()
        .map(|t| match t.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        })
        .unwrap_or(0);
    Some(EntradaNueva {
        clave: clave_de(ruta),
        clave_padre: clave_de(ruta.parent()?),
        nombre: ruta.file_name()?.to_string_lossy().into_owned(),
        es_carpeta,
        tamano: if es_carpeta { 0 } else { metadatos.len() },
        modificado,
    })
}
