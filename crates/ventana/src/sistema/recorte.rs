//! Cuando ninguna ventana de FlashFind se está usando, la memoria que no hace
//! falta vuelve a Windows (skill «consumo-minimo-ram»): la barra pasa casi
//! todo el día escondida esperando el atajo.
//!
//! Se espera un momento tras perder el foco para no recortar al pasar de la
//! barra a la ventana completa. Es una sola espera, no un sondeo: si mientras
//! tanto se vuelve a usar alguna ventana, la espera ya no vale.

use std::time::Duration;

use gpui_kit::{App, Context, Global, Subscription, Window};

/// Lo que se espera sin ninguna ventana activa antes de recortar.
const ESPERA: Duration = Duration::from_secs(3);

/// Cuenta los cambios de foco: una espera solo recorta si nadie la movió.
#[derive(Default)]
struct Turno(u64);

impl Global for Turno {}

/// Para cada ventana: al perder el foco se programa el recorte; al ganarlo,
/// cualquier recorte pendiente se olvida.
pub fn vigilar<T: 'static>(window: &mut Window, cx: &mut Context<T>) -> Subscription {
    cx.observe_window_activation(window, |_, window, cx| {
        let turno = siguiente_turno(cx);
        if window.is_window_active() {
            return;
        }
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(ESPERA).await;
            cx.update(|cx| recortar_si_sigue(turno, cx));
        })
        .detach();
    })
}

/// Solo si nada ganó el foco mientras tanto (ni otra ventana de FlashFind).
fn recortar_si_sigue(turno: u64, cx: &mut App) {
    if cx.global::<Turno>().0 == turno && cx.active_window().is_none() {
        sistema::recortar();
    }
}

fn siguiente_turno(cx: &mut App) -> u64 {
    let turno = cx.default_global::<Turno>();
    turno.0 += 1;
    turno.0
}

#[cfg(windows)]
mod sistema {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

    /// Las páginas que no se usan salen de la memoria del proceso; si se
    /// vuelven a necesitar, Windows las trae de nuevo al momento.
    pub fn recortar() {
        // SAFETY: GetCurrentProcess devuelve un pseudo-identificador que no se
        // cierra, y (usize::MAX, usize::MAX) es el valor documentado para
        // soltar todo lo que se pueda del conjunto de trabajo.
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

#[cfg(not(windows))]
mod sistema {
    pub fn recortar() {}
}
