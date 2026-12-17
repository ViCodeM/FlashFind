//! Reparte cada señal a quien le toca: la barra, la ventana completa o lo
//! que comparten. La ventana completa se crea al pedir «Ver todos» y, si el
//! usuario la cierra, se vuelve a crear la próxima vez.

use gpui_kit::{AnyWindowHandle, App, AppContext, AsyncApp, Entity, WeakEntity};

use crate::barra::Barra;
use crate::busqueda::filtros::Filtros;
use crate::busqueda::trabajador::{self, Trabajador};
use crate::cambio_de_atajo::{self, CambioDeAtajo};
use crate::combinacion::Combinacion;
use crate::compartido::{Atajos, Compartido};
use crate::completa::{self, Completa};
use crate::configuracion::{self, Configuracion};
use crate::senal::{Canal, Destino, Senal};
use crate::sistema::atajo::Cual;

pub struct Ventanas {
    barra: (AnyWindowHandle, Entity<Barra>),
    completa: Option<(AnyWindowHandle, WeakEntity<Completa>)>,
    atajo: Option<(AnyWindowHandle, WeakEntity<CambioDeAtajo>)>,
    configuracion: Option<(AnyWindowHandle, WeakEntity<Configuracion>)>,
    compartido: Entity<Compartido>,
    canal: Canal,
}

impl Ventanas {
    pub fn nuevas(barra: (AnyWindowHandle, Entity<Barra>), compartido: Entity<Compartido>, canal: Canal) -> Self {
        Self { barra, completa: None, atajo: None, configuracion: None, compartido, canal }
    }

    /// Si la ventana completa está abierta, le pasa algo.
    fn en_la_completa(&self, cx: &mut AsyncApp, hacer: impl FnOnce(&mut Completa, &mut gpui_kit::Context<Completa>)) {
        if let Some((_, completa)) = &self.completa {
            let _ = completa.update(cx, hacer);
        }
    }

    pub fn atender(&mut self, senal: Senal, cx: &mut AsyncApp) {
        match senal {
            Senal::Conexion(novedad) => self.compartido.update(cx, |c, cx| c.novedad(novedad, cx)),
            Senal::Actualizacion(paso) => self.compartido.update(cx, |c, cx| c.paso_de_actualizacion(paso, cx)),
            Senal::Icono(clave, pixeles) => self.compartido.update(cx, |c, cx| c.icono_listo(clave, pixeles, cx)),
            Senal::Contestacion(Destino::Barra, numero, respuesta) => self.en_la_barra(cx, |b, window, cx| {
                b.recibir(numero, respuesta, window);
                cx.notify();
            }),
            Senal::Contestacion(Destino::Completa, numero, respuesta) => {
                self.en_la_completa(cx, |c, cx| c.recibir(numero, respuesta, cx))
            }
            Senal::Previa(numero, contenido) => {
                self.en_la_completa(cx, |c, cx| c.recibir_previa(numero, contenido, cx))
            }
            Senal::VerTodos(texto) => self.ver_todos(texto, false, cx),
            Senal::CompletaMaximizada => self.ver_todos(None, true, cx),
            Senal::Configuracion => self.configurar(cx),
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
    fn ver_todos(&mut self, texto: Option<(String, Filtros)>, maximizada: bool, cx: &mut AsyncApp) {
        if let Some((ventana, completa)) = &self.completa
            && let Some(completa) = completa.upgrade()
        {
            let pedido = texto.clone();
            let hecho = cx.update_window(*ventana, |_, window, cx| {
                completa.update(cx, |c, cx| c.buscar(pedido, maximizada, window, cx))
            });
            if hecho.is_ok() {
                return;
            }
        }
        self.completa = self.abrir_completa(texto, maximizada, cx);
    }

    /// Trae al frente «Cambiar atajo» de ese (o la abre si no existe, se
    /// cerró o estaba abierta para el otro atajo).
    pub fn cambiar_atajo(&mut self, cual: Cual, actual: Option<Combinacion>, cx: &mut AsyncApp) {
        if let Some((ventana, cambio)) = &self.atajo
            && let Some(cambio) = cambio.upgrade()
        {
            let traida =
                cx.update_window(*ventana, |_, window, cx| cambio.update(cx, |c, cx| c.traer_si_es(cual, window, cx)));
            if matches!(traida, Ok(true)) {
                return;
            }
        }
        let canal = self.canal.clone();
        self.atajo = cx.update(|cx| abrir_cambio_de_atajo(cual, actual, canal, cx));
    }

    /// Trae al frente «Configuración» (o la abre si no existe o se cerró).
    fn configurar(&mut self, cx: &mut AsyncApp) {
        if let Some((ventana, config)) = &self.configuracion
            && let Some(config) = config.upgrade()
            && cx.update_window(*ventana, |_, window, cx| config.update(cx, |c, cx| c.al_frente(window, cx))).is_ok()
        {
            return;
        }
        let (compartido, canal) = (self.compartido.clone(), self.canal.clone());
        self.configuracion = cx.update(|cx| abrir_configuracion(compartido, canal, cx));
    }

    /// Los atajos y «Iniciar con Windows», como quedaron, para «Configuración».
    pub fn escritorio_al_dia(&self, atajos: Atajos, inicio: bool, cx: &mut AsyncApp) {
        self.compartido.update(cx, |c, cx| c.escritorio_al_dia(atajos, inicio, cx));
    }

    /// Si la que se acaba de pulsar está libre, a la ventanita.
    pub fn atajo_probado(&self, combinacion: Combinacion, resultado: Result<(), String>, cx: &mut AsyncApp) {
        if let Some((ventana, cambio)) = &self.atajo
            && let Some(cambio) = cambio.upgrade()
        {
            let _ =
                cx.update_window(*ventana, |_, _, cx| cambio.update(cx, |c, cx| c.probado(combinacion, resultado, cx)));
        }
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
        maximizada: bool,
        cx: &mut AsyncApp,
    ) -> Option<(AnyWindowHandle, WeakEntity<Completa>)> {
        let canal = self.canal.clone();
        let contestar = move |n, r| canal.mandar(Senal::Contestacion(Destino::Completa, n, r));
        let trabajador = Trabajador::lanzar(trabajador::al_servicio(), contestar).ok()?;
        let compartido = self.compartido.clone();
        let canal_de_completa = self.canal.clone();
        let (ventana, completa) =
            cx.update(|cx| abrir_ventana_completa(trabajador, compartido, canal_de_completa, maximizada, cx))?;
        let _ = cx.update_window(ventana, |_, window, cx| {
            completa.update(cx, |c, cx| c.buscar(texto, maximizada, window, cx))
        });
        Some((ventana, completa.downgrade()))
    }
}

type Abierta<T> = Option<(AnyWindowHandle, WeakEntity<T>)>;

fn abrir_cambio_de_atajo(
    cual: Cual,
    actual: Option<Combinacion>,
    canal: Canal,
    cx: &mut App,
) -> Abierta<CambioDeAtajo> {
    let opciones = cambio_de_atajo::opciones(cual, cx);
    let abierta = gpui_kit::open_window(opciones, cx, |window, cx| {
        cx.new(|cx| CambioDeAtajo::nuevo(cual, actual, canal, window, cx))
    });
    abierta.ok().map(|(ventana, cambio)| (ventana, cambio.downgrade()))
}

fn abrir_configuracion(compartido: Entity<Compartido>, canal: Canal, cx: &mut App) -> Abierta<Configuracion> {
    let opciones = configuracion::opciones(cx);
    let abierta = gpui_kit::open_window(opciones, cx, |window, cx| {
        cx.new(|cx| Configuracion::nueva(compartido, canal, window, cx))
    });
    abierta.ok().map(|(ventana, config)| (ventana, config.downgrade()))
}

fn abrir_ventana_completa(
    trabajador: Trabajador,
    compartido: Entity<Compartido>,
    canal: Canal,
    maximizada: bool,
    cx: &mut App,
) -> Option<(AnyWindowHandle, Entity<Completa>)> {
    let opciones = completa::opciones(maximizada, cx);
    let abierta = gpui_kit::open_window(opciones, cx, |window, cx| {
        cx.new(|cx| Completa::nueva(trabajador, compartido, canal, window, cx))
    });
    abierta.ok()
}
