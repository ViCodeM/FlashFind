//! La ventana hija, del tamaño del hueco del panel, donde se dibuja el
//! video. Es negra; si lleva un jugador de Media Foundation, al repintarse
//! le pide el cuadro actual (así no queda en blanco en pausa). mpv dibuja
//! en su propia ventana, dentro de esta.

use std::sync::Once;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, BeginPaint, EndPaint, FillRect, GetStockObject, HBRUSH, PAINTSTRUCT};
use windows::Win32::Media::MediaFoundation::IMFPMediaPlayer;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GW_CHILD, GWLP_USERDATA, GetWindow, GetWindowLongPtrW, MoveWindow,
    PostMessageW, RegisterClassW, SW_HIDE, SW_SHOWNA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    ShowWindow, WINDOW_EX_STYLE, WM_CLOSE, WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_VISIBLE,
};
use windows::core::{Interface, PCWSTR, w};

use super::Lugar;

const CLASE: PCWSTR = w!("FlashFindVideo");

/// Una ventana hija en negro dentro de `padre`.
pub fn crear(padre: HWND, l: Lugar) -> Option<HWND> {
    static REGISTRADA: Once = Once::new();
    // SAFETY: la clase se registra una vez, con su procedimiento estático.
    unsafe {
        REGISTRADA.call_once(|| {
            let clase = WNDCLASSW {
                lpfnWndProc: Some(procedimiento),
                lpszClassName: CLASE,
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            };
            RegisterClassW(&clase);
        });
        let estilo = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASE,
            None,
            estilo,
            l.x,
            l.y,
            l.ancho,
            l.alto,
            Some(padre),
            None,
            None,
            None,
        )
        .ok()
    }
}

/// La mueve y estira también la ventana que tenga dentro (la de mpv).
/// La de adentro es de otro programa: se le pide sin esperar respuesta
/// (si mpv está ocupado abriendo un video pesado, la ventana no se traba).
pub fn mover(hueco: HWND, l: Lugar) {
    // SAFETY: la ventana vive mientras su dueño la tenga; la de adentro,
    // si ya se cerró, no se encuentra.
    unsafe {
        let _ = MoveWindow(hueco, l.x, l.y, l.ancho, l.alto, true);
        if let Ok(adentro) = GetWindow(hueco, GW_CHILD) {
            let sin_esperar = SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(adentro, None, 0, 0, l.ancho, l.alto, sin_esperar);
        }
    }
}

/// La cierra ya (desde el hilo de la ventana).
pub fn cerrar(hueco: HWND) {
    // SAFETY: la ventana es nuestra y nadie más la usa.
    unsafe {
        let _ = DestroyWindow(hueco);
    }
}

/// Le pide que se cierre desde otro hilo: la cierra el hilo de la ventana
/// al leer el aviso (una ventana solo la puede cerrar el hilo que la creó).
pub fn cerrar_desde_otro_hilo(hueco: HWND) {
    // SAFETY: si la ventana ya no existe, el aviso no llega a nadie.
    unsafe {
        let _ = PostMessageW(Some(hueco), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

pub fn mostrar(hueco: HWND, visible: bool) {
    // SAFETY: la ventana vive mientras su dueño la tenga.
    unsafe {
        let _ = ShowWindow(hueco, if visible { SW_SHOWNA } else { SW_HIDE });
    }
}

unsafe extern "system" fn procedimiento(hwnd: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: si hay puntero guardado es el del jugador, que vive mientras
    // la ventana lo tenga (su Drop lo borra antes de soltarlo).
    unsafe {
        match mensaje {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut pintura = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut pintura);
                let crudo = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut core::ffi::c_void;
                match IMFPMediaPlayer::from_raw_borrowed(&crudo) {
                    Some(jugador) => {
                        let _ = jugador.UpdateVideo();
                    }
                    None => {
                        FillRect(dc, &pintura.rcPaint, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                    }
                }
                let _ = EndPaint(hwnd, &pintura);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, mensaje, w, l),
        }
    }
}
