//! La tubería con nombre de Windows por la que se habla con el servicio.
//!
//! - Solo desde esta máquina: rechaza clientes de red.
//! - Cualquier usuario con sesión puede leer y escribir, pero no crear otra
//!   instancia: nadie más puede ponerse a escuchar con el mismo nombre.
//! - El servicio reserva el nombre con la primera instancia; si ya lo tiene
//!   otro proceso, no arranca.
//! - El cliente comprueba que la tubería sea del sistema antes de creerle.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_GENERIC_READ, FILE_WRITE_DATA, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, WaitNamedPipeW,
};

use windows_sys::Win32::System::Pipes::GetNamedPipeClientSessionId;
use windows_sys::Win32::System::RemoteDesktop::WTSGetActiveConsoleSessionId;

use crate::seguridad::{DescriptorSeguridad, es_del_sistema};

/// OW (quien la creó: el servicio), SY y BA: todo. AU (usuarios con
/// sesión): leer y escribir datos, nada más; sin `FILE_APPEND_DATA`, que en
/// una tubería es «crear otra instancia».
const PERMISOS: &str = "D:P(A;;GA;;;OW)(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12008b;;;AU)";
const BUFER: u32 = 64 * 1024;
/// Si todas las instancias están ocupadas, cuánto se espera una libre.
const ESPERA_OCUPADA_MS: u32 = 2_000;

/// El lado del servicio: espera clientes.
pub struct Escucha {
    nombre: Vec<u16>,
    permisos: DescriptorSeguridad,
    /// Una instancia siempre lista: mantiene el nombre reservado.
    siguiente: Option<OwnedHandle>,
}

impl Escucha {
    /// Reserva el nombre. Falla si otro proceso ya lo tiene.
    pub fn nueva(nombre: &str) -> io::Result<Self> {
        let mut escucha =
            Self { nombre: utf16(nombre), permisos: DescriptorSeguridad::de_sddl(PERMISOS)?, siguiente: None };
        escucha.siguiente = Some(escucha.crear(true)?);
        Ok(escucha)
    }

    /// Espera a que se conecte un cliente y devuelve su conexión.
    pub fn aceptar(&mut self) -> io::Result<File> {
        let instancia = match self.siguiente.take() {
            Some(instancia) => instancia,
            None => self.crear(false)?,
        };
        // Antes de atender a este, la siguiente ya queda lista.
        self.siguiente = Some(self.crear(false)?);
        esperar_cliente(&instancia)?;
        Ok(File::from(instancia))
    }

    fn crear(&self, primera: bool) -> io::Result<OwnedHandle> {
        let atributos = self.permisos.atributos();
        let apertura = PIPE_ACCESS_DUPLEX | if primera { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        let modo = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        // SAFETY: el nombre termina en cero y los atributos (con el descriptor
        // que apuntan) viven durante la llamada.
        let handle = unsafe {
            CreateNamedPipeW(
                self.nombre.as_ptr(),
                apertura,
                modo,
                PIPE_UNLIMITED_INSTANCES,
                BUFER,
                BUFER,
                0,
                &atributos,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: el handle es nuevo y válido; desde aquí lo cierra `OwnedHandle`.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }
}

fn esperar_cliente(instancia: &OwnedHandle) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    // SAFETY: la instancia es válida; sin `OVERLAPPED`, la llamada bloquea.
    let ok = unsafe { ConnectNamedPipe(instancia.as_raw_handle(), std::ptr::null_mut()) };
    let error = io::Error::last_os_error();
    // Si el cliente llegó entre crear y esperar, ya está conectado: no es error.
    if ok != 0 || error.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32) {
        return Ok(());
    }
    Err(error)
}

/// ¿Quien se conectó está sentado frente al equipo (la sesión de la
/// consola)? Solo así puede cambiar lo que indexa el servicio: otro usuario
/// conectado por escritorio remoto, o un programa en otra sesión, no.
pub fn es_de_la_consola(conexion: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    let mut sesion = 0u32;
    // SAFETY: el handle es una instancia de tubería abierta mientras dure el
    // préstamo de `conexion`; `sesion` vive durante la llamada.
    let ok = unsafe { GetNamedPipeClientSessionId(conexion.as_raw_handle(), &mut sesion) };
    // SAFETY: no recibe nada; devuelve un número.
    let consola = unsafe { WTSGetActiveConsoleSessionId() };
    ok != 0 && consola != u32::MAX && sesion == consola
}

/// El lado del cliente. Con `solo_del_sistema`, rechaza una tubería que no
/// haya creado el sistema o un administrador.
pub fn conectar(nombre: &str, solo_del_sistema: bool) -> io::Result<File> {
    let conexion = abrir(nombre)?;
    if solo_del_sistema && !es_del_sistema(conexion.as_handle())? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "la tubería no es del servicio de FlashFind (no la creó el sistema)",
        ));
    }
    Ok(conexion)
}

fn abrir(nombre: &str) -> io::Result<File> {
    let mut opciones = OpenOptions::new();
    // Solo leer y escribir datos (lo que el servicio permite) y sin dejar
    // que el otro lado actúe en nombre de este usuario.
    opciones.access_mode(FILE_GENERIC_READ | FILE_WRITE_DATA).security_qos_flags(SECURITY_IDENTIFICATION);
    match opciones.open(nombre) {
        Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
            let ancho = utf16(nombre);
            // SAFETY: el nombre termina en cero y vive durante la llamada.
            unsafe { WaitNamedPipeW(ancho.as_ptr(), ESPERA_OCUPADA_MS) };
            opciones.open(nombre)
        }
        otro => otro,
    }
}

fn utf16(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod pruebas {
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use super::*;

    fn nombre_unico() -> String {
        static CUENTA: AtomicUsize = AtomicUsize::new(0);
        format!(r"\\.\pipe\FlashFind-prueba-{}-{}", std::process::id(), CUENTA.fetch_add(1, Ordering::Relaxed))
    }

    #[test]
    fn habla_en_los_dos_sentidos_con_varios_clientes() {
        let nombre = nombre_unico();
        let mut escucha = Escucha::nueva(&nombre).unwrap();
        let servidor = thread::spawn(move || {
            for _ in 0..2 {
                let mut conexion = escucha.aceptar().unwrap();
                let mut pedido = [0u8; 4];
                conexion.read_exact(&mut pedido).unwrap();
                pedido.reverse();
                conexion.write_all(&pedido).unwrap();
            }
        });
        for _ in 0..2 {
            let mut cliente = conectar(&nombre, false).unwrap();
            cliente.write_all(b"hola").unwrap();
            let mut respuesta = [0u8; 4];
            cliente.read_exact(&mut respuesta).unwrap();
            assert_eq!(&respuesta, b"aloh");
        }
        servidor.join().unwrap();
    }

    #[test]
    fn nadie_mas_puede_escuchar_con_el_mismo_nombre() {
        let nombre = nombre_unico();
        let _escucha = Escucha::nueva(&nombre).unwrap();
        assert!(Escucha::nueva(&nombre).is_err());
    }

    #[test]
    fn sin_servicio_no_hay_conexion() {
        let error = conectar(&nombre_unico(), false).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    /// Las pruebas no corren como administrador: su tubería es de un usuario
    /// cualquiera y el cliente exigente no debe creerle.
    #[test]
    fn el_cliente_no_le_cree_a_una_tuberia_de_un_usuario() {
        let nombre = nombre_unico();
        let _escucha = Escucha::nueva(&nombre).unwrap();
        let error = conectar(&nombre, true).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }
}
