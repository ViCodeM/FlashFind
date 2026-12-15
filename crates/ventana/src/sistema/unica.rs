//! Una sola copia de FlashFind por sesión de Windows. Si se abre otra (doble
//! clic en el programa, o el inicio de Windows con una ya abierta), le pide a
//! la primera que muestre la barra y se cierra. El instalador, con
//! `--salir`, le pide en cambio que se cierre (guardando su lugar).
//!
//! La primera copia espera esos pedidos con eventos de Windows: no pregunta
//! cada tanto, se despierta al momento.

use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};

use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenMutexW, ReleaseMutex,
    SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};

/// El nombre de fábrica. `Local\` = solo la sesión de este usuario.
pub const NOMBRE: &str = r"Local\FlashFind-Ventana";

pub enum Arranque {
    /// Esta es la copia que se queda.
    Primera(Unica),
    /// Ya había otra abierta.
    YaAbierta,
}

/// Lo que una copia le puede pedir a la que ya está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    /// Abrir la ventana completa (el programa se abrió desde su icono).
    AbrirCompleta,
    /// Abrir la ventana completa con la búsqueda que dejó en `encargo`.
    Buscar,
    Salir,
}

const PEDIDOS: [Pedido; 3] = [Pedido::AbrirCompleta, Pedido::Buscar, Pedido::Salir];

/// Mientras exista, esta copia es la única.
pub struct Unica {
    candado: usize,
    /// Un evento por pedido, en el orden de `PEDIDOS`.
    eventos: [usize; 3],
}

/// Intenta ser la copia única con ese nombre.
pub fn tomar(nombre: &str) -> Result<Arranque, String> {
    let texto = ancho(nombre);
    // La primera queda dueña del candado hasta que termina: así `pedir_que_salga`
    // sabe, sin preguntar cada tanto, cuándo se cerró de verdad.
    // SAFETY: nombre terminado en cero; sin seguridad especial; el handle se cierra en Drop.
    let candado = unsafe { CreateMutexW(std::ptr::null(), 1, texto.as_ptr()) };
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
    // Desde aquí, si algo falla, Drop cierra lo que ya se abrió.
    let mut unica = Unica { candado: candado as usize, eventos: [0; 3] };
    for (i, pedido) in PEDIDOS.iter().enumerate() {
        let texto = ancho(&nombre_del_evento(nombre, *pedido));
        // SAFETY: igual que arriba; reinicio automático y empieza apagado.
        let evento = unsafe { CreateEventW(std::ptr::null(), 0, 0, texto.as_ptr()) };
        if evento.is_null() {
            return Err("No se pudo preparar el aviso entre copias".into());
        }
        unica.eventos[i] = evento as usize;
    }
    Ok(Arranque::Primera(unica))
}

/// Desde otra copia: le pide algo a la que ya está. `false` si no hay.
pub fn pedir(nombre: &str, pedido: Pedido) -> bool {
    let texto = ancho(&nombre_del_evento(nombre, pedido));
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

/// Para el instalador: le pide a la abierta que se cierre y espera a que
/// termine (hasta `espera`). `true` si ya no queda ninguna abierta.
pub fn pedir_que_salga(nombre: &str, espera: Duration) -> bool {
    let texto = ancho(nombre);
    // SAFETY: nombre terminado en cero; solo se pide poder esperarlo.
    let candado = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, texto.as_ptr()) };
    if candado.is_null() {
        return true;
    }
    let pedido = pedir(nombre, Pedido::Salir);
    let tope = u32::try_from(espera.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: handle recién abierto. Al cerrarse la otra copia, Windows suelta
    // el candado (abandonado) y esto despierta; luego se suelta y se cierra.
    unsafe {
        let r = WaitForSingleObject(candado, tope);
        let termino = pedido && (r == WAIT_OBJECT_0 || r == WAIT_ABANDONED);
        if termino {
            ReleaseMutex(candado);
        }
        CloseHandle(candado);
        termino
    }
}

impl Unica {
    /// Deja el pedido hecho para cuando se empiece a escuchar (así la barra
    /// se muestra al abrir el programa a mano, por el mismo camino).
    pub fn pedir_al_arrancar(&self, pedido: Pedido) {
        let i = PEDIDOS.iter().position(|p| *p == pedido).unwrap_or(0);
        // SAFETY: evento propio, abierto en `tomar`.
        unsafe { SetEvent(self.eventos[i] as HANDLE) };
    }

    /// `al_pedir` corre en un hilo aparte cada vez que otra copia pide algo:
    /// debe solo avisar, no trabajar.
    pub fn escuchar(&self, al_pedir: impl Fn(Pedido) + Send + 'static) {
        let eventos = self.eventos;
        let hilo = std::thread::Builder::new().name("flashfind-unica".into());
        let _ = hilo.spawn(move || {
            let handles = eventos.map(|e| e as HANDLE);
            loop {
                // SAFETY: los eventos viven lo que vive el programa (Unica se guarda hasta salir).
                let cual =
                    unsafe { WaitForMultipleObjects(PEDIDOS.len() as u32, handles.as_ptr(), 0, INFINITE) } as usize;
                let Some(pedido) = PEDIDOS.get(cual) else { return };
                al_pedir(*pedido);
            }
        });
    }
}

impl Drop for Unica {
    fn drop(&mut self) {
        // SAFETY: handles propios, abiertos en `tomar` (0 = no se llegó a abrir).
        for handle in std::iter::once(self.candado).chain(self.eventos).filter(|h| *h != 0) {
            unsafe { CloseHandle(handle as HANDLE) };
        }
    }
}

fn nombre_del_evento(nombre: &str, pedido: Pedido) -> String {
    format!("{nombre}-{pedido:?}")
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
        unica.escuchar(move |pedido| enviar.send(pedido).unwrap());
        for pedido in [Pedido::AbrirCompleta, Pedido::Buscar, Pedido::Salir, Pedido::AbrirCompleta] {
            assert!(pedir(&n, pedido));
            assert_eq!(recibir.recv_timeout(Duration::from_secs(5)), Ok(pedido));
        }
    }

    #[test]
    fn salir_espera_a_que_la_otra_termine() {
        let n = nombre("salir");
        let (lista, esta_lista) = mpsc::channel();
        let de_la_otra = n.clone();
        // La «otra copia»: un hilo dueño del candado que termina al pedírselo.
        let otra = std::thread::spawn(move || {
            let Arranque::Primera(unica) = tomar(&de_la_otra).unwrap() else { panic!("debía ser la primera") };
            let (enviar, recibir) = mpsc::channel();
            unica.escuchar(move |pedido| enviar.send(pedido).unwrap());
            lista.send(()).unwrap();
            assert_eq!(recibir.recv_timeout(Duration::from_secs(5)), Ok(Pedido::Salir));
        });
        esta_lista.recv().unwrap();
        assert!(pedir_que_salga(&n, Duration::from_secs(5)));
        otra.join().unwrap();
        assert!(pedir_que_salga(&n, Duration::from_secs(1)), "ya no hay ninguna abierta");
    }

    #[test]
    fn sin_primera_no_hay_a_quien_pedir() {
        assert!(!pedir(&nombre("nadie"), Pedido::AbrirCompleta));
        assert!(!pedir(&nombre("nadie"), Pedido::Salir));
    }
}
