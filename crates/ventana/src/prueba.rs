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
/// sección (`general`, `busqueda`, `indice` o `acerca`).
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

/// `FLASHFIND_PRUEBA_AVISOS`: la ventana completa abre con un aviso de cada
/// tipo, para verlos en la captura (nunca toca el registro de fallos real).
pub fn avisos() -> bool {
    sin_foco() && std::env::var_os("FLASHFIND_PRUEBA_AVISOS").is_some()
}

pub fn poner_avisos(avisos: &mut crate::vista::avisos::Avisos) {
    use crate::vista::avisos::{Accion, Clave, Tipo};
    avisos.mostrar(Tipo::Exito, "Ruta copiada.", None);
    avisos.mostrar(Tipo::Error, "No se pudo abrir informe.pdf: el archivo ya no existe.", None);
    let copiar = Accion { verbo: "Copiar detalle".into(), clave: Clave::Copiar("detalle de prueba".into()) };
    avisos.mostrar(Tipo::Error, "La última vez FlashFind se cerró por un error.", Some(copiar));
}

/// `FLASHFIND_PRUEBA_INDICE`: la sección «Índice» muestra un estado de
/// ejemplo en lugar de preguntarle al servicio.
pub fn indice() -> Option<flashfind_protocolo::EstadoIndice> {
    if !sin_foco() || std::env::var_os("FLASHFIND_PRUEBA_INDICE").is_none() {
        return None;
    }
    let ajustes = flashfind_protocolo::AjustesIndice {
        sin_unidades: vec!['E'],
        excluidas: vec![r"C:\Dev\node_modules".into(), r"D:\Juegos\Capturas".into()],
        red: vec![r"\\10.10.10.30\Familiar".into(), r"\\10.10.10.30\Peliculas".into()],
    };
    use flashfind_protocolo::{CarpetaRed, EstadoRed};
    let red = vec![
        CarpetaRed { ruta: r"\\10.10.10.30\Familiar".into(), estado: EstadoRed::Leida(48_210) },
        CarpetaRed {
            ruta: r"\\10.10.10.30\Peliculas".into(),
            estado: EstadoRed::NoSePudo("El servidor no aceptó tu usuario o contraseña.".into()),
        },
    ];
    Some(flashfind_protocolo::EstadoIndice {
        unidades: vec!['C', 'D', 'E'],
        ajustes,
        entradas: 792_345,
        actualizado: chrono::Utc::now().timestamp(),
        puede_cambiar: true,
        red,
    })
}
