//! Solo en desarrollo, para capturar las ventanas sin teclear en el
//! escritorio de nadie: `FLASHFIND_PRUEBA_TEXTO` las abre con ese texto ya
//! buscado y sin quitarle el foco a lo que se esté usando;
//! `FLASHFIND_PRUEBA_COMPLETA` abre la ventana completa en lugar de la barra.
//! En la versión final no existe.

/// El texto de prueba, si se está probando.
pub fn texto() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("FLASHFIND_PRUEBA_TEXTO").ok() } else { None }
}

/// En prueba las ventanas se muestran sin tomar el foco.
pub fn sin_foco() -> bool {
    texto().is_some()
}

/// Probar la ventana completa en lugar de la barra.
pub fn completa() -> bool {
    sin_foco() && std::env::var_os("FLASHFIND_PRUEBA_COMPLETA").is_some()
}
