//! Lo que Windows avisa cuando se conecta o se quita una unidad, como hace
//! Everything: al conectar una USB se lee sola, y al expulsarla FlashFind
//! la suelta antes de que Windows diga «está en uso».
//!
//! Usa `CM_Register_Notification` (no necesita ventana; sirve en el
//! servicio y en modo consola). Hay dos clases de aviso:
//! - de la clase «volumen»: llegó o se fue alguno (no dice qué letra);
//! - de una unidad concreta (por su handle): la quieren expulsar, no se
//!   pudo expulsar o ya se quitó.
//!
//! Desde un aviso no se puede dar de baja otro (Windows se trabaría): las
//! bajas se hacen en un hilo aparte.

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_NOTIFY_ACTION, CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL, CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL,
    CM_NOTIFY_ACTION_DEVICEQUERYREMOVE, CM_NOTIFY_ACTION_DEVICEQUERYREMOVEFAILED,
    CM_NOTIFY_ACTION_DEVICEREMOVECOMPLETE, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER, CM_NOTIFY_FILTER_0,
    CM_NOTIFY_FILTER_0_0, CM_NOTIFY_FILTER_0_1, CM_NOTIFY_FILTER_TYPE, CM_NOTIFY_FILTER_TYPE_DEVICEHANDLE,
    CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CM_Register_Notification, CM_Unregister_Notification, CR_SUCCESS,
    HCMNOTIFICATION,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows_sys::Win32::System::Ioctl::GUID_DEVINTERFACE_VOLUME;

/// Lo que pasó, ya en términos de letras.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Novedad {
    /// Llegó o se fue algún volumen: hay que ver qué letras hay ahora.
    Cambiaron,
    /// La quieren expulsar: hay que soltarla ya (este aviso espera).
    Expulsando(char),
    /// No se expulsó (otro programa la tenía abierta): sigue conectada.
    NoSeExpulso(char),
    /// Ya no está.
    Quitada(char),
}

type Avisar = dyn Fn(Novedad) + Send + Sync;

/// Mientras exista, llegan los avisos. Al soltarse, se dan de baja.
pub struct Vigia {
    compartido: Arc<Compartido>,
    clase: Notificacion,
}

struct Compartido {
    avisar: Box<Avisar>,
    unidades: Mutex<HashMap<char, Agarre>>,
}

/// El aviso de una unidad: su handle abierto (solo para que Windows sepa a
/// quién avisar; no lee nada) y lo que hay que soltar al darlo de baja.
struct Agarre {
    notificacion: Notificacion,
    volumen: Option<File>,
    contexto: *mut DeUnidad,
}

// SAFETY: el puntero solo se usa para liberar el contexto una vez, al dar
// de baja la notificación (después de eso Windows ya no lo usa).
unsafe impl Send for Agarre {}

/// Lo que recibe el aviso de una unidad.
struct DeUnidad {
    compartido: Arc<Compartido>,
    letra: char,
}

struct Notificacion(HCMNOTIFICATION);

// SAFETY: es un identificador opaco de Windows; se puede dar de baja desde cualquier hilo.
unsafe impl Send for Notificacion {}
// SAFETY: compartirla no la cambia; solo se usa para darla de baja.
unsafe impl Sync for Notificacion {}

impl Vigia {
    /// Empieza a escuchar los volúmenes que llegan y se van.
    pub fn nueva(avisar: impl Fn(Novedad) + Send + Sync + 'static) -> io::Result<Self> {
        let compartido = Arc::new(Compartido { avisar: Box::new(avisar), unidades: Mutex::default() });
        let filtro = filtro(
            CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
            CM_NOTIFY_FILTER_0 { DeviceInterface: CM_NOTIFY_FILTER_0_0 { ClassGuid: GUID_DEVINTERFACE_VOLUME } },
        );
        let contexto = Arc::as_ptr(&compartido).cast::<c_void>();
        // SAFETY: `contexto` apunta a `compartido`, que vive en `Vigia` hasta
        // después de dar de baja la notificación (en `drop`).
        let clase = unsafe { registrar(&filtro, contexto, Some(al_cambiar_volumenes))? };
        Ok(Self { compartido, clase })
    }

    /// Pide los avisos de expulsión de esta unidad. Si ya los tenía, los renueva.
    pub fn seguir(&self, letra: char) -> io::Result<()> {
        let letra = letra.to_ascii_uppercase();
        self.olvidar(letra);
        let volumen = abrir_sin_leer(letra)?;
        let filtro = filtro(
            CM_NOTIFY_FILTER_TYPE_DEVICEHANDLE,
            CM_NOTIFY_FILTER_0 { DeviceHandle: CM_NOTIFY_FILTER_0_1 { hTarget: volumen.as_raw_handle() } },
        );
        let contexto = Box::into_raw(Box::new(DeUnidad { compartido: Arc::clone(&self.compartido), letra }));
        // SAFETY: el contexto vive hasta que la notificación se da de baja
        // (`dar_de_baja` lo libera después).
        let notificacion = match unsafe { registrar(&filtro, contexto.cast(), Some(al_cambiar_unidad)) } {
            Ok(n) => n,
            Err(e) => {
                // SAFETY: no se registró: nadie más tiene el contexto.
                drop(unsafe { Box::from_raw(contexto) });
                return Err(e);
            }
        };
        self.compartido.lista().insert(letra, Agarre { notificacion, volumen: Some(volumen), contexto });
        Ok(())
    }

    /// Deja de pedir sus avisos y suelta el handle.
    pub fn olvidar(&self, letra: char) {
        if let Some(agarre) = self.compartido.lista().remove(&letra.to_ascii_uppercase()) {
            agarre.dar_de_baja();
        }
    }
}

impl Drop for Vigia {
    fn drop(&mut self) {
        // SAFETY: se da de baja fuera de cualquier aviso; después ya nadie usa el contexto.
        unsafe { CM_Unregister_Notification(self.clase.0) };
        let agarres: Vec<Agarre> = self.compartido.lista().drain().map(|(_, a)| a).collect();
        agarres.into_iter().for_each(Agarre::dar_de_baja);
    }
}

impl Compartido {
    fn lista(&self) -> MutexGuard<'_, HashMap<char, Agarre>> {
        self.unidades.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cierra el handle que FlashFind tenía de la unidad (sin dar de baja).
    fn soltar_handle(&self, letra: char) {
        if let Some(agarre) = self.lista().get_mut(&letra) {
            agarre.volumen = None;
        }
    }
}

impl Agarre {
    /// En otro hilo: puede venir de dentro de un aviso.
    fn dar_de_baja(self) {
        let Agarre { notificacion, volumen, contexto } = self;
        drop(volumen);
        let contexto = Contexto(contexto);
        let baja = move || {
            // Enteros, no por campo: así viajan como `Send`.
            let (contexto, notificacion) = (contexto, notificacion);
            // SAFETY: al volver, Windows ya no llama al aviso con este contexto.
            unsafe { CM_Unregister_Notification(notificacion.0) };
            // SAFETY: salió de `Box::into_raw` en `seguir` y se libera una sola vez.
            drop(unsafe { Box::from_raw(contexto.0) });
        };
        if std::thread::Builder::new().name("baja de aviso".into()).spawn(baja).is_err() {
            // Sin hilo no se puede dar de baja con seguridad: se deja (es poca memoria).
        }
    }
}

struct Contexto(*mut DeUnidad);

// SAFETY: se mueve al hilo de la baja, el único que lo usa después.
unsafe impl Send for Contexto {}

fn filtro(tipo: CM_NOTIFY_FILTER_TYPE, u: CM_NOTIFY_FILTER_0) -> CM_NOTIFY_FILTER {
    CM_NOTIFY_FILTER { cbSize: size_of::<CM_NOTIFY_FILTER>() as u32, Flags: 0, FilterType: tipo, Reserved: 0, u }
}

type Aviso = unsafe extern "system" fn(
    HCMNOTIFICATION,
    *const c_void,
    CM_NOTIFY_ACTION,
    *const CM_NOTIFY_EVENT_DATA,
    u32,
) -> u32;

/// # Safety
/// `contexto` debe seguir vivo hasta que la notificación se dé de baja.
unsafe fn registrar(
    filtro: &CM_NOTIFY_FILTER,
    contexto: *const c_void,
    aviso: Option<Aviso>,
) -> io::Result<Notificacion> {
    let mut notificacion: HCMNOTIFICATION = std::ptr::null_mut();
    // SAFETY: el filtro vive durante la llamada; lo demás lo garantiza quien llama.
    let resultado = unsafe { CM_Register_Notification(filtro, contexto, aviso, &mut notificacion) };
    if resultado != CR_SUCCESS {
        return Err(io::Error::other(format!("Windows no dio los avisos de unidades (código {resultado})")));
    }
    Ok(Notificacion(notificacion))
}

/// `\\.\E:` sin pedir lectura ni escritura: no estorba a nadie y basta
/// para que Windows avise a quién tiene que soltarla.
fn abrir_sin_leer(letra: char) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(format!(r"\\.\{letra}:"))
}

unsafe extern "system" fn al_cambiar_volumenes(
    _: HCMNOTIFICATION,
    contexto: *const c_void,
    accion: CM_NOTIFY_ACTION,
    _: *const CM_NOTIFY_EVENT_DATA,
    _: u32,
) -> u32 {
    // SAFETY: es el `Compartido` que registró `Vigia::nueva`, vivo mientras haya avisos.
    let compartido = unsafe { &*contexto.cast::<Compartido>() };
    if accion == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL || accion == CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL {
        (compartido.avisar)(Novedad::Cambiaron);
    }
    0
}

unsafe extern "system" fn al_cambiar_unidad(
    _: HCMNOTIFICATION,
    contexto: *const c_void,
    accion: CM_NOTIFY_ACTION,
    _: *const CM_NOTIFY_EVENT_DATA,
    _: u32,
) -> u32 {
    // SAFETY: es el `DeUnidad` de `Vigia::seguir`, vivo hasta la baja.
    let DeUnidad { compartido, letra } = unsafe { &*contexto.cast::<DeUnidad>() };
    match accion {
        CM_NOTIFY_ACTION_DEVICEQUERYREMOVE => {
            // Primero se suelta todo lo de FlashFind; al volver, Windows sigue.
            (compartido.avisar)(Novedad::Expulsando(*letra));
            compartido.soltar_handle(*letra);
        }
        CM_NOTIFY_ACTION_DEVICEQUERYREMOVEFAILED => (compartido.avisar)(Novedad::NoSeExpulso(*letra)),
        CM_NOTIFY_ACTION_DEVICEREMOVECOMPLETE => (compartido.avisar)(Novedad::Quitada(*letra)),
        _ => {}
    }
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que se puede probar sin conectar nada: pedir y soltar los avisos.
    #[test]
    fn pide_y_suelta_los_avisos_de_una_unidad() {
        let vigia = Vigia::nueva(|_| {}).expect("Windows da los avisos de volúmenes");
        let sistema = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let letra = sistema.chars().next().unwrap();
        vigia.seguir(letra).unwrap();
        vigia.seguir(letra).unwrap(); // renovar no deja dos
        assert_eq!(vigia.compartido.lista().len(), 1);
        vigia.olvidar(letra);
        assert!(vigia.compartido.lista().is_empty());
        assert!(vigia.seguir('?').is_err(), "una letra que no existe no se abre");
    }
}
