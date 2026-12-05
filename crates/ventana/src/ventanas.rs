//! Reparte cada señal a quien le toca: la barra, la ventana completa o lo
//! que comparten. La ventana completa se crea al pedir «Ver todos» y, si el
//! usuario la cierra, se vuelve a crear la próxima vez.

use gpui_kit::{AnyWindowHandle, AppContext, AsyncApp, Entity, WeakEntity};

use crate::barra::Barra;
use crate::busqueda::filtros::Filtros;
use crate::busqueda::trabajador::{self, Trabajador};
use crate::cambio_de_atajo::{self, CambioDeAtajo};
use crate::combinacion::Combinacion;
use crate::compartido::Compartido;
use crate::completa::{self, Completa};
use crate::senal::{Canal, Destino, Senal};

pub struct Ventanas {
    barra: (AnyWindowHandle, Entity<Barra>),
    completa: Option<(AnyWindowHandle, WeakEntity<Completa>)>,
    atajo: Option<(AnyWindowHandle, WeakEntity<CambioDeAtajo>)>,
    compartido: Entity<Compartido>,
    canal: Canal,
}

impl Ventanas {
    pub fn nuevas(barra: (AnyWindowHandle, Entity<Barra>), compartido: Entity<Compartido>, canal: Canal) -> Self {
        Self { barra, completa: None, atajo: None, compartido, canal }
    }

    pub fn atender(&mut self, senal: Senal, cx: &mut AsyncApp) {
        match senal {
            Senal::Conexion(novedad) => self.compartido.update(cx, |c, cx| c.novedad(novedad, cx)),
            Senal::Icono(clave, pixeles) => self.compartido.update(cx, |c, cx| c.icono_listo(clave, pixeles, cx)),
            Senal::Contestacion(Destino::Barra, numero, respuesta) => {
                self.en_la_barra(cx, |b, window, cx| {
                    b.recibir(numero, respuesta, window);
                    cx.notify();
                });
            }
            Senal::Contestacion(Destino::Completa, numero, respuesta) => {
                if let Some((_, completa)) = &self.completa {
                    let _ = completa.update(cx, |c, cx| c.recibir(numero, respuesta, cx));
                }
            }
            Senal::VerTodos(texto) => self.ver_todos(texto, cx),
            otra => self.en_la_barra(cx, |b, window, cx| b.atender(otra, window, cx)),
        }
    }

    fn en_la_barra(
        &self,
        cx: &mut AsyncApp,
        hacer: impl FnOnce(&mut Barra, &mut gpui_kit::Window, &mut gpui_kit::Context<Barra>),
    ) {
        let (ventana, barra) = &self.barra;
        let _ = cx.update_window(*ventana, |_, window, cx| barra.update(cx, |b, cx| hacer(b, window, cx)));
    }

    /// Trae al frente la ventana completa (o la abre si no existe o se cerró).
    fn ver_todos(&mut self, texto: Option<(String, Filtros)>, cx: &mut AsyncApp) {
        if let Some((ventana, completa)) = &self.completa
            && let Some(completa) = completa.upgrade()
        {
            let pedido = texto.clone();
            let hecho =
                cx.update_window(*ventana, |_, window, cx| completa.update(cx, |c, cx| c.buscar(pedido, window, cx)));
            if hecho.is_ok() {
                return;
            }
        }
        self.completa = self.abrir_completa(texto, cx);
    }

    /// Trae al frente «Cambiar atajo» (o la abre si no existe o se cerró).
    pub fn cambiar_atajo(&mut self, actual: Option<Combinacion>, cx: &mut AsyncApp) {
        if let Some((ventana, cambio)) = &self.atajo
            && let Some(cambio) = cambio.upgrade()
            && cx.update_window(*ventana, |_, window, cx| cambio.update(cx, |c, cx| c.al_frente(window, cx))).is_ok()
        {
            return;
        }
        let canal = self.canal.clone();
        self.atajo = cx
            .update(|cx| {
                gpui_kit::open_window(cambio_de_atajo::opciones(cx), cx, |window, cx| {
                    cx.new(|cx| CambioDeAtajo::nuevo(actual, canal, window, cx))
                })
            })
            .ok()
            .map(|(ventana, cambio)| (ventana, cambio.downgrade()));
    }

    /// Lo que pasó al intentar tomar el atajo nuevo, a la ventanita.
    pub fn atajo_guardado(&self, resultado: Result<(), String>, cx: &mut AsyncApp) {
        if let Some((ventana, cambio)) = &self.atajo
            && let Some(cambio) = cambio.upgrade()
        {
            let _ = cx
                .update_window(*ventana, |_, window, cx| cambio.update(cx, |c, cx| c.guardado(resultado, window, cx)));
        }
    }

    fn abrir_completa(
        &self,
        texto: Option<(String, Filtros)>,
        cx: &mut AsyncApp,
    ) -> Option<(AnyWindowHandle, WeakEntity<Completa>)> {
        let canal = self.canal.clone();
        let contestar = move |n, r| canal.mandar(Senal::Contestacion(Destino::Completa, n, r));
        let trabajador = Trabajador::lanzar(trabajador::al_servicio(), contestar).ok()?;
        let compartido = self.compartido.clone();
        let (ventana, completa) = cx
            .update(|cx| {
                gpui_kit::open_window(completa::opciones(cx), cx, |window, cx| {
                    cx.new(|cx| Completa::nueva(trabajador, compartido, window, cx))
                })
            })
            .ok()?;
        let _ = cx.update_window(ventana, |_, window, cx| completa.update(cx, |c, cx| c.buscar(texto, window, cx)));
        Some((ventana, completa.downgrade()))
    }
}
