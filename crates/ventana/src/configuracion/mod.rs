//! La ventana «Configuración», desde el icono junto al reloj o el engrane de
//! la ventana completa. Cada cambio se guarda y se aplica al momento: no hay
//! botón «Guardar». Lo del escritorio (el atajo, «Iniciar con Windows») lo
//! hace `Escritorio` por el canal; lo demás, `Compartido`. Cómo se ve está en
//! `dibujo`.

mod dibujo;
mod indice;
mod indice_vista;
mod previa_vista;

use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Subscription, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, px, size,
};

use gpui_kit::AppContext;
use gpui_kit::component::input::{InputEvent, InputState};

use crate::ajustes::{self, Apariencia, Elegido};
use crate::compartido::{AjustesCambiados, Compartido, IndiceAlDia};
use crate::senal::{Canal, Senal};
use crate::sistema::atajo::Cual;
use crate::vista::tema::{self, Tema};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seccion {
    #[default]
    General,
    Busqueda,
    Indice,
    VistaPrevia,
    AcercaDe,
}

impl Seccion {
    pub const TODAS: [Seccion; 5] =
        [Seccion::General, Seccion::Busqueda, Seccion::Indice, Seccion::VistaPrevia, Seccion::AcercaDe];

    pub fn nombre(self) -> &'static str {
        match self {
            Seccion::General => "General",
            Seccion::Busqueda => "Búsqueda",
            Seccion::Indice => "Índice",
            Seccion::VistaPrevia => "Vista previa",
            Seccion::AcercaDe => "Acerca de",
        }
    }

    /// Para las pruebas: `general`, `busqueda`, `indice`, `previa` o `acerca`.
    pub fn de_clave(texto: &str) -> Option<Self> {
        match texto {
            "general" => Some(Seccion::General),
            "busqueda" => Some(Seccion::Busqueda),
            "indice" => Some(Seccion::Indice),
            "previa" => Some(Seccion::VistaPrevia),
            "acerca" => Some(Seccion::AcercaDe),
            _ => None,
        }
    }
}

pub struct Configuracion {
    seccion: Seccion,
    compartido: Entity<Compartido>,
    canal: Canal,
    /// Para escribir cuántas búsquedas recientes guardar.
    cuantas: Entity<InputState>,
    /// Lo escrito no es un número de 1 a 100.
    cuantas_mal: bool,
    /// Para escribir el tamaño máximo de la vista previa, en MB.
    tope: Entity<InputState>,
    /// Lo escrito no es un tope válido.
    tope_mal: bool,
    /// Qué indexa el servicio y lo que se va cambiando.
    indice: indice::SeccionIndice,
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
    fn al_cambiar_cuantas(&mut self, evento: &InputEvent, cx: &mut Context<Self>) {
        if matches!(evento, InputEvent::Change) {
            self.escribir_cuantas(cx);
        }
    }

    pub fn nueva(compartido: Entity<Compartido>, canal: Canal, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let foco = cx.focus_handle();
        window.focus(&foco, cx);
        let actuales = compartido.read(cx).ajustes.elegido().cuantas_recientes.to_string();
        let cuantas = cx.new(|cx| InputState::new(window, cx).placeholder("1–100").default_value(actuales));
        let tope_actual = compartido.read(cx).ajustes.elegido().previa.tope_mb.to_string();
        let tope = cx.new(|cx| InputState::new(window, cx).placeholder("MB").default_value(tope_actual));
        let avisos = vec![
            crate::sistema::recorte::vigilar(window, cx),
            cx.subscribe_in(&cuantas, window, |c, _, evento: &InputEvent, _, cx| c.al_cambiar_cuantas(evento, cx)),
            cx.subscribe_in(&tope, window, |c, _, evento: &InputEvent, _, cx| {
                if matches!(evento, InputEvent::Change) {
                    c.escribir_tope(cx);
                }
            }),
            cx.observe_window_appearance(window, |c, window, cx| c.tema = tema::seguir(window, cx)),
            cx.observe(&compartido, |_, _, cx| cx.notify()),
            cx.subscribe(&compartido, |c, _, _: &IndiceAlDia, cx| c.indice_al_dia(cx)),
            cx.subscribe_in(&compartido, window, |c, _, _: &AjustesCambiados, window, cx| {
                c.tema = tema::seguir(window, cx);
                cx.notify();
            }),
        ];
        let seccion = crate::prueba::configuracion().unwrap_or_default();
        let mut configuracion = Self {
            seccion,
            compartido,
            canal,
            cuantas,
            cuantas_mal: false,
            tope,
            tope_mal: false,
            indice: Default::default(),
            tema: tema::seguir(window, cx),
            foco,
            _avisos: avisos,
        };
        configuracion.elegir_seccion(seccion, cx);
        configuracion
    }

    /// La trae al frente si ya estaba abierta.
    pub fn al_frente(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.activate_window();
        window.focus(&self.foco, cx);
    }

    fn elegir_seccion(&mut self, seccion: Seccion, cx: &mut Context<Self>) {
        self.seccion = seccion;
        if seccion == Seccion::Indice {
            self.pedir_estado(cx);
        }
        cx.notify();
    }

    fn ajustar(&mut self, cambio: impl FnOnce(&mut Elegido), cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.ajustar(cambio, cx));
    }

    fn elegir_apariencia(&mut self, apariencia: Apariencia, cx: &mut Context<Self>) {
        self.ajustar(|e| e.apariencia = apariencia, cx);
    }

    /// Un botón (5, 10 o 20): también queda escrito en la caja.
    fn elegir_cuantas(&mut self, cuantas: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.cuantas_mal = false;
        self.cuantas.update(cx, |caja, cx| caja.set_value(cuantas.to_string(), window, cx));
        self.ajustar(|e| e.cuantas_recientes = cuantas, cx);
    }

    /// Lo que se escribe en la caja vale al momento si es de 1 a 100; si
    /// no, se avisa y queda lo anterior.
    fn escribir_cuantas(&mut self, cx: &mut Context<Self>) {
        let texto = self.cuantas.read(cx).value().to_string();
        match ajustes::cuantas_de(&texto) {
            Some(n) => {
                self.cuantas_mal = false;
                self.ajustar(|e| e.cuantas_recientes = n, cx);
            }
            None => self.cuantas_mal = !texto.trim().is_empty(),
        }
        cx.notify();
    }

    fn alternar_historial(&mut self, cx: &mut Context<Self>) {
        self.ajustar(|e| e.guardar_historial = !e.guardar_historial, cx);
    }

    fn alternar_apagar_al_abrir(&mut self, cx: &mut Context<Self>) {
        self.ajustar(|e| e.apagar_al_abrir = !e.apagar_al_abrir, cx);
    }

    fn alternar_mostrar_todo(&mut self, cx: &mut Context<Self>) {
        self.ajustar(|e| e.mostrar_todo = !e.mostrar_todo, cx);
    }

    fn borrar_historial(&mut self, cx: &mut Context<Self>) {
        self.compartido.update(cx, |c, cx| c.olvidar_todo(cx));
    }

    /// Lo hace `Escritorio`; la palomita se ve cuando de verdad cambió.
    fn alternar_inicio(&mut self) {
        self.canal.mandar(Senal::AlternarInicio);
    }

    fn cambiar_atajo(&mut self, cual: Cual) {
        self.canal.mandar(Senal::CambiarAtajo(cual));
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
        assert_eq!(Seccion::de_clave("indice"), Some(Seccion::Indice));
        assert_eq!(Seccion::de_clave("otra"), None);
        assert_eq!(Seccion::default(), Seccion::General);
    }
}
