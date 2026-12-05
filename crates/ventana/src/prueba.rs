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

/// `FLASHFIND_PRUEBA_FILTROS`: la barra o la ventana completa abre con el
/// panel de filtros abierto y dos filtros puestos, para verlo en la captura.
pub fn filtros() -> bool {
    sin_foco() && std::env::var_os("FLASHFIND_PRUEBA_FILTROS").is_some()
}

/// Los filtros de la captura: Unidad C: y Documentos.
pub fn poner_filtros(f: &mut crate::busqueda::filtros::Filtros) {
    f.unidad = Some('C');
    f.clase = Some(crate::busqueda::filtros::Clase::Documentos);
}

/// Lo que manda la prueba de la ventana completa, como si viniera de la barra.
pub fn filtros_de_prueba() -> crate::busqueda::filtros::Filtros {
    let mut f = crate::busqueda::filtros::Filtros::default();
    if filtros() {
        poner_filtros(&mut f);
    }
    f
}

/// En prueba el historial es otro (nunca el del usuario):
/// `FLASHFIND_PRUEBA_HISTORIAL=factura;informe` o vacío.
pub fn historial() -> Option<Vec<String>> {
    if !sin_foco() {
        return None;
    }
    let texto = std::env::var("FLASHFIND_PRUEBA_HISTORIAL").unwrap_or_default();
    Some(texto.split(';').filter(|b| !b.is_empty()).map(str::to_string).collect())
}

/// `FLASHFIND_PRUEBA_ANCHO=520`: la barra abre con ese ancho (para ver
/// cómo se acomoda angosta sin tener que estirarla con el ratón).
pub fn ancho() -> Option<f32> {
    if !sin_foco() {
        return None;
    }
    std::env::var("FLASHFIND_PRUEBA_ANCHO").ok()?.parse().ok()
}

/// `FLASHFIND_PRUEBA_CONFIGURACION=busqueda`: abre «Configuración» en esa
/// sección (`general`, `busqueda` o `acerca`).
pub fn configuracion() -> Option<crate::configuracion::Seccion> {
    if !sin_foco() {
        return None;
    }
    crate::configuracion::Seccion::de_clave(&std::env::var("FLASHFIND_PRUEBA_CONFIGURACION").ok()?)
}

/// `FLASHFIND_PRUEBA_ATAJO=Ctrl+Alt+F`: abre «Cambiar atajo» con esa
/// combinación ya puesta, como si se hubiera pulsado.
pub fn atajo() -> Option<crate::combinacion::Combinacion> {
    if !sin_foco() {
        return None;
    }
    std::env::var("FLASHFIND_PRUEBA_ATAJO").ok()?.parse().ok()
}
