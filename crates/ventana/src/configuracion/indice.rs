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

/// Las dos listas de carpetas de la sección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lista {
    /// Lo que hay dentro no se busca.
    Excluidas,
    /// Carpetas de red que sí se buscan.
    Red,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeccionIndice {
    pub carga: Carga,
    pub borrador: AjustesIndice,
    pub mensaje: Option<String>,
    /// Las unidades de red que el usuario tiene conectadas (letra y ruta),
    /// para agregarlas de un clic.
    pub conectadas: Vec<(char, String)>,
}

pub const RECONSTRUYENDO: &str =
    "El servicio se reinicia y vuelve a leer el disco; en unos segundos la búsqueda está lista otra vez.";

impl Default for SeccionIndice {
    fn default() -> Self {
        Self { carga: Carga::Pidiendo, borrador: AjustesIndice::default(), mensaje: None, conectadas: Vec::new() }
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
        self.agregar_en(Lista::Excluidas, ruta);
    }

    /// Una carpeta de red ya con su nombre en la red (`\\servidor\carpeta`).
    pub fn agregar_de_red(&mut self, ruta: String) {
        self.agregar_en(Lista::Red, ruta);
    }

    fn agregar_en(&mut self, lista: Lista, ruta: String) {
        let rutas = self.lista_mut(lista);
        if !rutas.iter().any(|e| e.eq_ignore_ascii_case(&ruta)) {
            rutas.push(ruta);
        }
    }

    pub fn quitar(&mut self, lista: Lista, cual: usize) {
        let rutas = self.lista_mut(lista);
        if cual < rutas.len() {
            rutas.remove(cual);
        }
    }

    /// Las unidades de red conectadas que aún no están en la lista.
    pub fn sugeridas(&self) -> Vec<(char, String)> {
        let ya = |ruta: &String| self.borrador.red.iter().any(|r| r.eq_ignore_ascii_case(ruta));
        self.conectadas.iter().filter(|(_, ruta)| !ya(ruta)).cloned().collect()
    }

    pub fn lista(&self, lista: Lista) -> &[String] {
        match lista {
            Lista::Excluidas => &self.borrador.excluidas,
            Lista::Red => &self.borrador.red,
        }
    }

    fn lista_mut(&mut self, lista: Lista) -> &mut Vec<String> {
        match lista {
            Lista::Excluidas => &mut self.borrador.excluidas,
            Lista::Red => &mut self.borrador.red,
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
            red: Vec::new(),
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
        seccion.quitar(Lista::Excluidas, 5);
        seccion.quitar(Lista::Excluidas, 0);
        assert!(seccion.borrador.excluidas.is_empty());
    }

    #[test]
    fn las_carpetas_de_red_van_en_su_lista() {
        let mut seccion = lista();
        seccion.agregar_de_red(r"\\srv\Datos".into());
        seccion.agregar_de_red(r"\\SRV\datos".into());
        assert_eq!(seccion.lista(Lista::Red), [r"\\srv\Datos"]);
        assert!(seccion.lista(Lista::Excluidas).is_empty() && seccion.hay_cambios());
        seccion.quitar(Lista::Red, 0);
        assert!(!seccion.hay_cambios());
        seccion.conectadas = vec![('F', r"\\srv\Datos".into()), ('J', r"\\srv\Pelis".into())];
        seccion.agregar_de_red(r"\\SRV\datos".into());
        assert_eq!(seccion.sugeridas(), [('J', r"\\srv\Pelis".to_string())]);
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
