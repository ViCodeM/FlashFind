//! Una sola copia de FlashFind por sesión de Windows. Si se abre otra (doble
//! clic en el programa, o el inicio de Windows con una ya abierta), le pide a
//! la primera que muestre la barra y se cierra.
//!
//! La primera copia espera ese pedido con un evento de Windows: no pregunta
//! cada tanto, se despierta al momento.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
};

/// El nombre de fábrica. `Local\` = solo la sesión de este usuario.
pub const NOMBRE: &str = r"Local\FlashFind-Ventana";

pub enum Arranque {
    /// Esta es la copia que se queda.
    Primera(Unica),
    /// Ya había otra abierta.
    YaAbierta,
}

/// Mientras exista, esta copia es la única.
pub struct Unica {
    candado: usize,
    evento: usize,
}

/// Intenta ser la copia única con ese nombre.
pub fn tomar(nombre: &str) -> Result<Arranque, String> {
    let texto = ancho(nombre);
    // SAFETY: nombre terminado en cero; sin seguridad especial; el handle se cierra en Drop.
    let candado = unsafe { CreateMutexW(std::ptr::null(), 0, texto.as_ptr()) };
    // SAFETY: se lee justo después de la llamada que lo pudo poner.
    let ya_estaba = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if candado.is_null() {
        return Err("No se pudo comprobar si FlashFind ya está abierto".into());
    }
    if ya_estaba {
        // SAFETY: handle válido devuelto arriba y que nadie más usa.
        unsafe { CloseHandle(candado) };
        return Ok(Arranque::YaAbierta);
    }
    let evento_texto = ancho(&nombre_del_evento(nombre));
    // SAFETY: igual que arriba; reinicio automático y empieza apagado.
    let evento = unsafe { CreateEventW(std::ptr::null(), 0, 0, evento_texto.as_ptr()) };
    if evento.is_null() {
        // SAFETY: el candado es nuestro y no se usó.
        unsafe { CloseHandle(candado) };
        return Err("No se pudo preparar el aviso entre copias".into());
    }
    Ok(Arranque::Primera(Unica { candado: candado as usize, evento: evento as usize }))
}

/// Desde la segunda copia: pide a la primera que muestre la barra.
pub fn pedir_que_se_muestre(nombre: &str) -> bool {
    let texto = ancho(&nombre_del_evento(nombre));
    // SAFETY: nombre terminado en cero; solo se pide permiso para prenderlo.
    let evento = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, texto.as_ptr()) };
    if evento.is_null() {
        return false;
    }
    // SAFETY: handle recién abierto; se cierra enseguida.
    unsafe {
        let hecho = SetEvent(evento) != 0;
        CloseHandle(evento);
        hecho
    }
}

impl Unica {
    /// `al_pedir` corre en un hilo aparte cada vez que otra copia lo pide:
    /// debe solo avisar, no trabajar.
    pub fn escuchar(&self, al_pedir: impl Fn() + Send + 'static) {
        let evento = self.evento;
        let hilo = std::thread::Builder::new().name("flashfind-unica".into());
        let _ = hilo.spawn(move || {
            // SAFETY: el evento vive lo que vive el programa (Unica se guarda hasta salir).
            while unsafe { WaitForSingleObject(evento as HANDLE, INFINITE) } == 0 {
                al_pedir();
            }
        });
    }
}

impl Drop for Unica {
    fn drop(&mut self) {
        // SAFETY: handles propios, abiertos en `tomar`.
        unsafe {
            CloseHandle(self.candado as HANDLE);
            CloseHandle(self.evento as HANDLE);
        }
    }
}

fn nombre_del_evento(nombre: &str) -> String {
    format!("{nombre}-Mostrar")
}

fn ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod pruebas {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// Un nombre propio de la prueba: nunca toca la copia real de FlashFind.
    fn nombre(cual: &str) -> String {
        format!(r"Local\FlashFind-Prueba-{cual}-{}", std::process::id())
    }

    #[test]
    fn la_segunda_ve_que_ya_hay_una() {
        let n = nombre("dos");
        let primera = tomar(&n).unwrap();
        assert!(matches!(primera, Arranque::Primera(_)));
        assert!(matches!(tomar(&n).unwrap(), Arranque::YaAbierta));
        drop(primera);
        assert!(matches!(tomar(&n).unwrap(), Arranque::Primera(_)), "al cerrar la primera, se libera");
    }

    #[test]
    fn la_segunda_despierta_a_la_primera() {
        let n = nombre("aviso");
        let Arranque::Primera(unica) = tomar(&n).unwrap() else { panic!("debía ser la primera") };
        let (enviar, recibir) = mpsc::channel();
        unica.escuchar(move || enviar.send(()).unwrap());
        assert!(pedir_que_se_muestre(&n));
        assert!(recibir.recv_timeout(Duration::from_secs(5)).is_ok());
    }

    #[test]
    fn sin_primera_no_hay_a_quien_pedir() {
        assert!(!pedir_que_se_muestre(&nombre("nadie")));
    }
}
