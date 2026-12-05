//! El servicio de FlashFind: indexa con permisos de administrador y contesta
//! por una tubería local a la ventana y a la CLI, que corren sin permisos.

pub mod atencion;
pub mod avisos;
pub mod registro;
#[cfg(windows)]
pub mod servidor;
#[cfg(windows)]
pub mod trabajo;

/// La bitácora del servicio, junto a su índice. Sin esa carpeta, a la consola.
pub fn bitacora() -> registro::Registro {
    let carpeta = flashfind_plataforma::rutas::indice_del_servicio().and_then(|i| i.parent().map(|p| p.to_path_buf()));
    match carpeta {
        Some(carpeta) => registro::Registro::en_archivo(carpeta.join("servicio.log")),
        None => registro::Registro::en_consola(),
    }
}
