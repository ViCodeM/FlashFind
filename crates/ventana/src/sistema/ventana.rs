//! Mostrar y esconder la barra sin cerrarla (así aparece al instante) y
//! ponerla al frente aunque otro programa tenga el teclado.

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// El borde que se tomó para cambiar el tamaño (arriba no: ahí está el buscador
/// y la barra crece hacia abajo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Borde {
    Izquierda,
    Derecha,
    Abajo,
    AbajoIzquierda,
    AbajoDerecha,
}

impl Borde {
    /// Si al soltarlo cambia el alto máximo (los de abajo) o solo el ancho.
    pub fn cambia_alto(self) -> bool {
        matches!(self, Borde::Abajo | Borde::AbajoIzquierda | Borde::AbajoDerecha)
    }

    fn mueve_izquierda(self) -> bool {
        matches!(self, Borde::Izquierda | Borde::AbajoIzquierda)
    }

    fn mueve_derecha(self) -> bool {
        matches!(self, Borde::Derecha | Borde::AbajoDerecha)
    }
}

/// Un rectángulo de pantalla en píxeles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub izq: i32,
    pub arriba: i32,
    pub der: i32,
    pub abajo: i32,
}

/// Un estirón en curso: de dónde partieron el cursor y la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estiron {
    pub borde: Borde,
    cursor: (i32, i32),
    rect: Rect,
    /// Ancho y alto mínimos, en píxeles de pantalla.
    minimo: (i32, i32),
}

impl Estiron {
    /// El rectángulo después de mover el cursor `dx`, `dy` desde el principio.
    /// El lado contrario no se mueve y nunca baja de los mínimos.
    fn nuevo_rect(&self, dx: i32, dy: i32) -> Rect {
        let mut r = self.rect;
        if self.borde.mueve_izquierda() {
            r.izq = (r.izq + dx).min(r.der - self.minimo.0);
        }
        if self.borde.mueve_derecha() {
            r.der = (r.der + dx).max(r.izq + self.minimo.0);
        }
        if self.borde.cambia_alto() {
            r.abajo = (r.abajo + dy).max(r.arriba + self.minimo.1);
        }
        r
    }
}

#[cfg(windows)]
fn cursor() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: `p` es nuestro.
    (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
}

/// La ventana nativa detrás de una ventana de GPUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nativa(isize);

impl Nativa {
    pub fn de(window: &Window) -> Option<Self> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(Self(h.hwnd.get())),
            _ => None,
        }
    }

    #[cfg(windows)]
    /// El HWND, para colgarle ventanas hijas (el visor de la vista previa).
    pub fn crudo(self) -> isize {
        self.0
    }

    fn hwnd(self) -> windows_sys::Win32::Foundation::HWND {
        self.0 as _
    }

    #[cfg(windows)]
    pub fn visible(self) -> bool {
        // SAFETY: solo consulta; un HWND que ya no existe devuelve 0.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.hwnd()) != 0 }
    }

    #[cfg(windows)]
    pub fn esconder(self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
        // SAFETY: la ventana es de este proceso y sigue viva.
        unsafe { ShowWindow(self.hwnd(), SW_HIDE) };
    }

    /// Windows solo deja pasar al frente a quien comparte la entrada con la
    /// ventana que está al frente: se une un momento a su hilo.
    #[cfg(windows)]
    pub fn mostrar_al_frente(self) {
        use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SW_SHOW, SetForegroundWindow, ShowWindow,
        };
        if crate::prueba::sin_foco() {
            use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
            // SAFETY: la ventana es de este proceso.
            unsafe { ShowWindow(self.hwnd(), SW_SHOWNOACTIVATE) };
            return;
        }
        // SAFETY: llamadas sobre una ventana de este proceso; la unión de
        // hilos se deshace antes de salir.
        unsafe {
            let otro = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
            let yo = GetCurrentThreadId();
            let unido = otro != 0 && otro != yo && AttachThreadInput(yo, otro, 1) != 0;
            ShowWindow(self.hwnd(), SW_SHOW);
            BringWindowToTop(self.hwnd());
            SetForegroundWindow(self.hwnd());
            if unido {
                AttachThreadInput(yo, otro, 0);
            }
        }
    }

    /// La agranda a toda la pantalla (también si estaba minimizada).
    #[cfg(windows)]
    pub fn maximizar(self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_MAXIMIZE, ShowWindow};
        // SAFETY: la ventana es de este proceso y sigue viva.
        unsafe { ShowWindow(self.hwnd(), SW_MAXIMIZE) };
    }

    /// Empieza a estirar desde ese borde: anota dónde están el cursor y la
    /// ventana (en píxeles de pantalla). Los mínimos llegan en píxeles lógicos.
    #[cfg(windows)]
    pub fn empezar_a_estirar(self, borde: Borde, minimo: (f32, f32), escala: f32) -> Option<Estiron> {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: `r` es nuestro y la ventana es de este proceso.
        if unsafe { GetWindowRect(self.hwnd(), &mut r) } == 0 {
            return None;
        }
        Some(Estiron {
            borde,
            cursor: cursor()?,
            rect: Rect { izq: r.left, arriba: r.top, der: r.right, abajo: r.bottom },
            minimo: ((minimo.0 * escala).round() as i32, (minimo.1 * escala).round() as i32),
        })
    }

    /// El rectángulo con el borde donde está el cursor ahora. Si es un borde
    /// izquierdo, aquí ya se mueve la ventana; el tamaño lo pone quien llama
    /// con GPUI (si se cambia por fuera, GPUI sigue dibujando con el tamaño
    /// viejo: se corta al achicar y queda un hueco blanco al agrandar).
    #[cfg(windows)]
    pub fn estirar(self, estiron: &Estiron) -> Option<Rect> {
        let (x, y) = cursor()?;
        let r = estiron.nuevo_rect(x - estiron.cursor.0, y - estiron.cursor.1);
        if estiron.borde.mueve_izquierda() {
            self.colocar(r.izq, r.arriba);
        }
        Some(r)
    }

    /// La pone en `x`, `y` (píxeles de pantalla) sin cambiar su tamaño. GPUI
    /// solo aplica la posición inicial al activarla por su cuenta; la barra
    /// se muestra directo, así que se coloca aquí antes de mostrarla.
    #[cfg(windows)]
    pub fn colocar(self, x: i32, y: i32) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos};
        // SAFETY: ventana de este proceso; sin punteros.
        unsafe {
            SetWindowPos(self.hwnd(), std::ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)
        };
    }

    #[cfg(not(windows))]
    pub fn colocar(self, _: i32, _: i32) {}

    #[cfg(not(windows))]
    pub fn empezar_a_estirar(self, _: Borde, _: (f32, f32), _: f32) -> Option<Estiron> {
        None
    }

    #[cfg(not(windows))]
    pub fn estirar(self, _: &Estiron) -> Option<Rect> {
        None
    }

    #[cfg(not(windows))]
    pub fn visible(self) -> bool {
        true
    }

    #[cfg(not(windows))]
    pub fn esconder(self) {}

    #[cfg(not(windows))]
    pub fn mostrar_al_frente(self) {}

    #[cfg(not(windows))]
    pub fn maximizar(self) {}
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn estiron(borde: Borde) -> Estiron {
        Estiron { borde, cursor: (0, 0), rect: Rect { izq: 100, arriba: 100, der: 900, abajo: 500 }, minimo: (480, 90) }
    }

    #[test]
    fn cada_borde_mueve_solo_su_lado() {
        assert_eq!(estiron(Borde::Derecha).nuevo_rect(50, 70), Rect { izq: 100, arriba: 100, der: 950, abajo: 500 });
        assert_eq!(estiron(Borde::Izquierda).nuevo_rect(-30, 0), Rect { izq: 70, arriba: 100, der: 900, abajo: 500 });
        assert_eq!(estiron(Borde::Abajo).nuevo_rect(40, 60), Rect { izq: 100, arriba: 100, der: 900, abajo: 560 });
        assert_eq!(
            estiron(Borde::AbajoIzquierda).nuevo_rect(10, 10),
            Rect { izq: 110, arriba: 100, der: 900, abajo: 510 }
        );
    }

    #[test]
    fn no_baja_de_los_minimos() {
        assert_eq!(estiron(Borde::Derecha).nuevo_rect(-9999, 0).der, 100 + 480);
        assert_eq!(estiron(Borde::Izquierda).nuevo_rect(9999, 0).izq, 900 - 480);
        assert_eq!(estiron(Borde::Abajo).nuevo_rect(0, -9999).abajo, 100 + 90);
    }
}
