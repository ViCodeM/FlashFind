//! Lo usan los `build.rs` de los programas: en Windows le pone a cada `.exe`
//! el icono de FlashFind y lo que se ve en Propiedades → Detalles. En otros
//! sistemas no hace nada.
//!
//! El icono va con el número 1 porque ahí lo busca GPUI para la ventana, y la
//! bandeja lo toma del mismo lugar: un solo dibujo para todo.

use std::path::Path;

/// Número del icono dentro del `.exe`.
pub const ID_DEL_ICONO: u16 = 1;
const AUTOR: &str = "Ing. Víctor Maldonado";

/// `descripcion`: lo que hace este programa, en una línea.
pub fn poner(descripcion: &str) {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icono = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../recursos/icono/flashfind.ico");
    println!("cargo:rerun-if-changed={}", icono.display());
    // La versión de Propiedades → Detalles sale del Cargo.toml del espacio de trabajo.
    let espacio = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    println!("cargo:rerun-if-changed={}", espacio.display());
    let mut recursos = winresource::WindowsResource::new();
    recursos
        .set_icon_with_id(&icono.to_string_lossy(), &ID_DEL_ICONO.to_string())
        .set("ProductName", "FlashFind")
        .set("FileDescription", descripcion)
        .set("CompanyName", AUTOR)
        .set("LegalCopyright", &format!("© 2026 {AUTOR}. Desarrollado por {AUTOR}."));
    if let Err(e) = recursos.compile() {
        // Sin icono el programa funciona igual, pero no debe salir así sin que se note.
        panic!("No se pudo poner el icono y los datos al .exe: {e}");
    }
}
