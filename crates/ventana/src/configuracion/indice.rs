//! La sección «Índice» sin dibujo: lo que dijo el servicio, lo que el
//! usuario va cambiando (el borrador) y el último mensaje. Los cambios se
//! mandan juntos con «Guardar y reconstruir», porque cada uno relee el disco.

use std::io;
use std::path::Path;

use flashfind_protocolo::cliente::Indice;
use flashfind_protocolo::{AjustesIndice, EstadoIndice, PedidoIndice, RespuestaIndice};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carga {
    Pidiendo,
    Lista(EstadoIndice),
    SinServicio(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeccionIndice {
    pub carga: Carga,
    pub borrador: AjustesIndice,
    pub mensaje: Option<String>,
}

pub const RECONSTRUYENDO: &str =
    "El servicio se reinicia y vuelve a leer el disco; en unos segundos la búsqueda está lista otra vez.";

impl Default for SeccionIndice {
    fn default() -> Self {
        Self { carga: Carga::Pidiendo, borrador: AjustesIndice::default(), mensaje: None }
    }
}

impl SeccionIndice {
    /// Lo que contestó el servicio a un pedido.
    pub fn recibido(&mut self, respuesta: Result<RespuestaIndice, String>) {
        match respuesta {
            Ok(RespuestaIndice::Estado(estado)) => {
                self.borrador = estado.ajustes.clone();
                self.carga = Carga::Lista(estado);
            }
            Ok(RespuestaIndice::Reconstruyendo) => {
                self.mensaje = Some(RECONSTRUYENDO.into());
                self.carga = Carga::Pidiendo;
            }
            Ok(RespuestaIndice::Rechazado(motivo)) => self.mensaje = Some(motivo),
            Err(motivo) => self.carga = Carga::SinServicio(motivo),
        }
    }

    pub fn estado(&self) -> Option<&EstadoIndice> {
        match &self.carga {
            Carga::Lista(estado) => Some(estado),
            _ => None,
        }
    }

    /// Hay algo que guardar.
    pub fn hay_cambios(&self) -> bool {
        self.estado().is_some_and(|e| e.ajustes != self.borrador)
    }

    pub fn prendida(&self, letra: char) -> bool {
        !self.borrador.sin_unidades.contains(&letra)
    }

    pub fn alternar_unidad(&mut self, letra: char) {
        let sin = &mut self.borrador.sin_unidades;
        match sin.iter().position(|&l| l == letra) {
            Some(i) => {
                sin.remove(i);
            }
            None => {
                sin.push(letra);
                sin.sort_unstable();
            }
        }
    }

    /// Una carpeta elegida en el cuadro de Windows; repetida no se agrega.
    pub fn agregar(&mut self, carpeta: &Path) {
        let ruta = carpeta.to_string_lossy().trim_end_matches('\\').to_string();
        if !self.borrador.excluidas.iter().any(|e| e.eq_ignore_ascii_case(&ruta)) {
            self.borrador.excluidas.push(ruta);
        }
    }

    pub fn quitar(&mut self, cual: usize) {
        if cual < self.borrador.excluidas.len() {
            self.borrador.excluidas.remove(cual);
        }
    }

    /// Vuelve a lo que tiene el servicio.
    pub fn descartar(&mut self) {
        if let Some(estado) = self.estado() {
            self.borrador = estado.ajustes.clone();
        }
    }
}

/// Abre una conexión, pide y la cierra. Bloquea: va en otro hilo.
pub fn pedir(pedido: &PedidoIndice) -> Result<RespuestaIndice, String> {
    let respuesta = Indice::conectar().and_then(|mut indice| indice.pedir(pedido));
    respuesta.map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => "El servicio de FlashFind no está corriendo.".into(),
        _ => format!("No se pudo hablar con el servicio: {e}"),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lista() -> SeccionIndice {
        let mut seccion = SeccionIndice::default();
        let estado = EstadoIndice {
            unidades: vec!['C', 'D'],
            ajustes: AjustesIndice::default(),
            entradas: 10,
            actualizado: 0,
            puede_cambiar: true,
        };
        seccion.recibido(Ok(RespuestaIndice::Estado(estado)));
        seccion
    }

    #[test]
    fn el_borrador_cambia_sin_tocar_lo_del_servicio() {
        let mut seccion = lista();
        assert!(!seccion.hay_cambios());
        seccion.alternar_unidad('D');
        assert!(!seccion.prendida('D') && seccion.hay_cambios());
        seccion.alternar_unidad('D');
        assert!(!seccion.hay_cambios(), "volver a prenderla deja todo igual");
        seccion.agregar(Path::new(r"C:\Dev\node_modules\"));
        seccion.agregar(Path::new(r"c:\dev\NODE_MODULES"));
        assert_eq!(seccion.borrador.excluidas, [r"C:\Dev\node_modules"]);
        seccion.descartar();
        assert!(!seccion.hay_cambios());
    }

    #[test]
    fn quitar_fuera_de_rango_no_rompe() {
        let mut seccion = lista();
        seccion.agregar(Path::new(r"C:\x"));
        seccion.quitar(5);
        seccion.quitar(0);
        assert!(seccion.borrador.excluidas.is_empty());
    }

    #[test]
    fn rechazado_deja_el_borrador_y_avisa() {
        let mut seccion = lista();
        seccion.alternar_unidad('C');
        seccion.recibido(Ok(RespuestaIndice::Rechazado("no".into())));
        assert_eq!(seccion.mensaje.as_deref(), Some("no"));
        assert!(seccion.hay_cambios(), "lo elegido no se pierde");
        seccion.recibido(Ok(RespuestaIndice::Reconstruyendo));
        assert_eq!(seccion.carga, Carga::Pidiendo);
        seccion.recibido(Err("se fue".into()));
        assert_eq!(seccion.carga, Carga::SinServicio("se fue".into()));
    }
}
