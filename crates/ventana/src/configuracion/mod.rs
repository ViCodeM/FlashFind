//! La ventana «Configuración», desde el icono junto al reloj o el engrane de
//! la ventana completa. Cada cambio se guarda y se aplica al momento: no hay
//! botón «Guardar». Lo del escritorio (el atajo, «Iniciar con Windows») lo
//! hace `Escritorio` por el canal; lo demás, `Compartido`. Cómo se ve está en
//! `dibujo`.

mod dibujo;

use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Subscription, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, px, size,
};

use crate::ajustes::{Apariencia, Elegido};
use crate::compartido::{AjustesCambiados, Compartido};
use crate::senal::{Canal, Senal};
use crate::vista::tema::{self, Tema};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seccion {
    #[default]
    General,
    Busqueda,
    AcercaDe,
}

impl Seccion {
    pub const TODAS: [Seccion; 3] = [Seccion::General, Seccion::Busqueda, Seccion::AcercaDe];

    pub fn nombre(self) -> &'static str {
        match self {
            Seccion::General => "General",
            Seccion::Busqueda => "Búsqueda",
            Seccion::AcercaDe => "Acerca de",
        }
    }

    /// Para las pruebas: `general`, `busqueda` o `acerca`.
    pub fn de_clave(texto: &str) -> Option<Self> {
        match texto {
            "general" => Some(Seccion::General),
            "busqueda" => Some(Seccion::Busqueda),
            "acerca" => Some(Seccion::AcercaDe),
            _ => None,
        }
    }
}

pub struct Configuracion {
    seccion: Seccion,
    compartido: Entity<Compartido>,
    canal: Canal,
    tema: Tema,
    foco: FocusHandle,
    _avisos: Vec<Subscription>,
}

pub fn opciones(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(700.), px(460.)), cx))),
        titlebar: Some(TitlebarOptions { title: Some("Configuración — FlashFind".into()), ..Default::default() }),
        kind: WindowKind::Normal,
        is_resizable: false,
        is_minimizable: false,
        focus: !crate::prueba::sin_foco(),
        ..Default::default()
    }
}

impl Configuracion {
    pub fn nueva(compartido: Entity<Compartido>, canal: Canal, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        window.focus(&foco, cx);
        let avisos = vec![
            cx.observe_window_appearance(window, |c, window, cx| c.tema = tema::seguir(window, cx)),
            cx.observe(&compartido, |_, _, cx| cx.notify()),
            cx.subscribe_in(&compartido, window, |c, _, _: &AjustesCambiados, window, cx| {
                c.tema = tema::seguir(window, cx);
                cx.notify();
            }),
        ];
        Self {
            seccion: crate::prueba::configuracion().unwrap_or_default(),
            compartido,
            canal,
            tema: tema::seguir(window, cx),
            foco,
            _avisos: avisos,
        }
    }

    /// La trae al frente si ya estaba abierta.
    pub fn al_frente(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.activate_window();
        window.focus(&self.foco, cx);
    }

    fn elegir_seccion(&mut self, seccion: Seccion, cx: &mut Context<Self>) {
        self.seccion = seccion;
        cx.notify();
    }

    fn ajustar(&mut self, cambio: impl FnOnce(&mut Elegido), cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.ajustar(cambio, cx));
    }

    fn elegir_apariencia(&mut self, apariencia: Apariencia, cx: &mut Context<Self>) {
        self.ajustar(|e| e.apariencia = apariencia, cx);
    }

    fn elegir_cuantas(&mut self, cuantas: usize, cx: &mut Context<Self>) {
        self.ajustar(|e| e.cuantas_recientes = cuantas, cx);
    }

    fn alternar_historial(&mut self, cx: &mut Context<Self>) {
        self.ajustar(|e| e.guardar_historial = !e.guardar_historial, cx);
    }

    fn alternar_apagar_al_abrir(&mut self, cx: &mut Context<Self>) {
        self.ajustar(|e| e.apagar_al_abrir = !e.apagar_al_abrir, cx);
    }

    fn borrar_historial(&mut self, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.olvidar_todo(cx));
    }

    /// Lo hace `Escritorio`; la palomita se ve cuando de verdad cambió.
    fn alternar_inicio(&mut self) {
        self.canal.mandar(Senal::AlternarInicio);
    }

    fn cambiar_atajo(&mut self) {
        self.canal.mandar(Senal::CambiarAtajo);
    }

    fn tecla(&mut self, evento: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let golpe = &evento.keystroke;
        let m = &golpe.modifiers;
        if golpe.key == "escape" && !(m.control || m.alt || m.platform || m.shift) {
            cx.stop_propagation();
            window.remove_window();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_seccion_por_su_clave() {
        assert_eq!(Seccion::de_clave("busqueda"), Some(Seccion::Busqueda));
        assert_eq!(Seccion::de_clave("acerca"), Some(Seccion::AcercaDe));
        assert_eq!(Seccion::de_clave("otra"), None);
        assert_eq!(Seccion::default(), Seccion::General);
    }
}
