//! Los avisos cortos de la ventana completa (skill #144 «avisos-propios»,
//! escritorio): abajo a la derecha, dentro de la ventana, 360 px como
//! máximo, icono de trazo de 16 px del color del estado y texto de 13 px.
//! Se van solos (éxito 4 s, error 9 s) y se detienen
//! con el puntero encima. Como mucho 3 a la vez: entra uno nuevo y se va el
//! más viejo.

use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{AnyElement, Div, InteractiveElement, IntoElement, ParentElement, Rgba, SharedString, Styled, div, px};

use super::tema::Tema;

/// Lo más que se ven a la vez.
const MAXIMO: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Exito,
    Error,
}

impl Tipo {
    fn dura(self) -> Duration {
        Duration::from_secs(match self {
            Tipo::Exito => 4,
            Tipo::Error => 9,
        })
    }

    fn icono(self) -> IconName {
        match self {
            Tipo::Exito => IconName::CircleCheck,
            Tipo::Error => IconName::CircleAlert,
        }
    }

    fn color(self, tema: Tema) -> Rgba {
        match self {
            Tipo::Exito => tema.en_vivo,
            Tipo::Error => tema.error,
        }
    }
}

/// Un botón dentro del aviso («Copiar detalle», «Reintentar»).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accion {
    pub verbo: SharedString,
    /// Lo que se hace al tocarlo; quien dibuja decide qué significa.
    pub clave: Clave,
}

/// Lo que pide cada botón. Pocas y conocidas: así el aviso no guarda
/// funciones y se puede probar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clave {
    /// Pone el texto en el portapapeles.
    Copiar(String),
}

#[derive(Debug, Clone)]
pub struct Aviso {
    pub numero: u64,
    pub tipo: Tipo,
    pub texto: SharedString,
    pub accion: Option<Accion>,
    /// Cuánto le queda; se detiene con el puntero encima.
    queda: Duration,
    desde: Instant,
    detenido: bool,
}

impl Aviso {
    fn quedan(&self, ahora: Instant) -> Duration {
        if self.detenido { self.queda } else { self.queda.saturating_sub(ahora - self.desde) }
    }
}

#[derive(Default)]
pub struct Avisos {
    lista: Vec<Aviso>,
    cuenta: u64,
}

impl Avisos {
    /// Lo agrega; si ya hay tres, se va el más viejo. Devuelve su número.
    pub fn mostrar(&mut self, tipo: Tipo, texto: impl Into<SharedString>, accion: Option<Accion>) -> u64 {
        self.cuenta += 1;
        let texto = texto.into();
        // El mismo aviso dos veces seguidas no se apila: se renueva.
        self.lista.retain(|a| a.texto != texto);
        if self.lista.len() >= MAXIMO {
            self.lista.remove(0);
        }
        let aviso = Aviso {
            numero: self.cuenta,
            tipo,
            texto,
            accion,
            queda: tipo.dura(),
            desde: Instant::now(),
            detenido: false,
        };
        self.lista.push(aviso);
        self.cuenta
    }

    pub fn error(&mut self, texto: impl Into<SharedString>) -> u64 {
        self.mostrar(Tipo::Error, texto, None)
    }

    pub fn quitar(&mut self, numero: u64) {
        self.lista.retain(|a| a.numero != numero);
    }

    /// Quita los que ya cumplieron. Devuelve cuánto falta para el próximo
    /// (para pedir un solo repintado a esa hora, sin sondear).
    pub fn vencer(&mut self, ahora: Instant) -> Option<Duration> {
        self.lista.retain(|a| !a.quedan(ahora).is_zero());
        self.lista.iter().filter(|a| !a.detenido).map(|a| a.quedan(ahora)).min()
    }

    /// El puntero entró (`true`) o salió de un aviso.
    pub fn detener(&mut self, numero: u64, detenido: bool, ahora: Instant) {
        if let Some(a) = self.lista.iter_mut().find(|a| a.numero == numero) {
            if detenido && !a.detenido {
                a.queda = a.quedan(ahora);
            }
            if !detenido && a.detenido {
                a.desde = ahora;
            }
            a.detenido = detenido;
        }
    }

    pub fn lista(&self) -> &[Aviso] {
        &self.lista
    }
}

/// Un aviso dibujado, sin sus eventos (quien lo pone le agrega el clic de
/// la acción, la × y el puntero encima).
pub fn tarjeta(aviso: &Aviso, tema: Tema) -> Div {
    div()
        .max_w(px(360.))
        .flex()
        .items_start()
        .gap(px(8.))
        .px(px(12.))
        .py(px(10.))
        .rounded(px(6.))
        .border_1()
        .border_color(tema.borde)
        .bg(tema.fondo)
        .text_size(px(13.))
        .text_color(tema.texto)
        .child(div().pt(px(1.)).text_color(aviso.tipo.color(tema)).child(Icon::new(aviso.tipo.icono()).size(px(16.))))
        .child(div().flex_1().min_w_0().child(aviso.texto.clone()))
}

/// El botón de la acción, como enlace del acento.
pub fn boton_accion(numero: u64, verbo: SharedString, tema: Tema) -> gpui_kit::Stateful<Div> {
    div()
        .id(("aviso-accion", numero))
        .flex_none()
        .text_color(tema.acento)
        .cursor_pointer()
        .hover(|d| d.underline())
        .child(verbo)
}

/// La × que lo cierra antes de tiempo.
pub fn boton_cerrar(numero: u64, tema: Tema) -> gpui_kit::Stateful<Div> {
    div()
        .id(("aviso-cerrar", numero))
        .flex_none()
        .text_color(tema.tenue)
        .cursor_pointer()
        .hover(|d| d.text_color(tema.texto))
        .child(Icon::new(IconName::X).size(px(14.)))
}

/// La columna de avisos en la esquina, encima de todo.
pub fn columna(avisos: Vec<AnyElement>) -> impl IntoElement {
    div().absolute().right(px(16.)).bottom(px(40.)).flex().flex_col().items_end().gap(px(8.)).children(avisos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn como_mucho_tres_y_sin_repetir() {
        let mut a = Avisos::default();
        for texto in ["uno", "dos", "tres", "cuatro"] {
            a.error(texto);
        }
        let textos: Vec<_> = a.lista().iter().map(|x| x.texto.to_string()).collect();
        assert_eq!(textos, ["dos", "tres", "cuatro"]);
        a.error("tres");
        assert_eq!(a.lista().len(), 3, "el repetido se renueva, no se apila");
        assert_eq!(a.lista().last().unwrap().texto.as_ref(), "tres");
    }

    #[test]
    fn se_van_solos_y_se_detienen_con_el_puntero() {
        let mut a = Avisos::default();
        let ahora = Instant::now();
        let exito = a.mostrar(Tipo::Exito, "listo", None);
        let error = a.error("falló");
        let proximo = a.vencer(ahora).unwrap();
        assert!(proximo <= Duration::from_secs(4), "el próximo es el de éxito: {proximo:?}");
        a.detener(error, true, ahora);
        let despues = ahora + Duration::from_secs(20);
        a.vencer(despues);
        assert!(a.lista().iter().all(|x| x.numero != exito), "el de éxito ya se fue");
        assert!(a.lista().iter().any(|x| x.numero == error), "el detenido sigue");
        a.detener(error, false, despues);
        a.vencer(despues + Duration::from_secs(10));
        assert!(a.lista().is_empty());
    }
}
