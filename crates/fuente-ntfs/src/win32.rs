//! Las llamadas al sistema que necesita la vigilancia de NTFS. Es el
//! único lugar con `unsafe` de este crate.

use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;

use windows_sys::Win32::System::IO::{CancelIoEx, DeviceIoControl};
use windows_sys::Win32::System::Ioctl::{FSCTL_GET_NTFS_FILE_RECORD, FSCTL_QUERY_USN_JOURNAL, FSCTL_READ_USN_JOURNAL};

use crate::bytes::{u32_en, u64_en};
use crate::marca::{EstadoDiario, PosicionDiario};

const MASCARA_REGISTRO: u64 = 0x0000_FFFF_FFFF_FFFF;
const TODOS_LOS_MOTIVOS: u32 = 0xFFFF_FFFF;

/// Hace volver con error la lectura que esté esperando en este volumen,
/// la haya empezado el hilo que sea.
pub fn cancelar_lecturas(volumen: &File) {
    // SAFETY: el handle es del volumen abierto (vive mientras `volumen`); sin
    // OVERLAPPED (nulo) se cancela todo lo pendiente de ese handle.
    unsafe { CancelIoEx(volumen.as_raw_handle(), std::ptr::null()) };
}

fn control(volumen: &File, codigo: u32, entrada: &[u8], salida: &mut [u8]) -> io::Result<usize> {
    let mut devueltos = 0u32;
    // SAFETY: los punteros y largos salen de slices vivos durante toda la
    // llamada, que es síncrona (sin OVERLAPPED), y el handle es del volumen abierto.
    let ok = unsafe {
        DeviceIoControl(
            volumen.as_raw_handle(),
            codigo,
            entrada.as_ptr().cast(),
            entrada.len() as u32,
            salida.as_mut_ptr().cast(),
            salida.len() as u32,
            &mut devueltos,
            null_mut(),
        )
    };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(devueltos as usize) }
}

pub fn consultar_diario(volumen: &File) -> io::Result<EstadoDiario> {
    let mut salida = [0u8; 64];
    let n = control(volumen, FSCTL_QUERY_USN_JOURNAL, &[], &mut salida)?;
    let datos = &salida[..n];
    let invalido = || io::Error::new(io::ErrorKind::InvalidData, "respuesta corta del diario USN");
    // USN_JOURNAL_DATA: UsnJournalID (0), FirstUsn (8), NextUsn (16).
    Ok(EstadoDiario {
        actual: PosicionDiario {
            diario: u64_en(datos, 0).ok_or_else(invalido)?,
            siguiente: u64_en(datos, 16).ok_or_else(invalido)? as i64,
        },
        primero: u64_en(datos, 8).ok_or_else(invalido)? as i64,
    })
}

/// Lee cambios del diario desde `posicion` y devuelve cuántos bytes dejó en
/// `salida`. Con `esperar`, si no hay nada nuevo se queda bloqueado (sin
/// gastar CPU) hasta que lo haya; sin él, vuelve al momento.
pub fn leer_diario(volumen: &File, posicion: PosicionDiario, salida: &mut [u8], esperar: bool) -> io::Result<usize> {
    let mut entrada = [0u8; 40];
    entrada[0..8].copy_from_slice(&posicion.siguiente.to_le_bytes());
    entrada[8..12].copy_from_slice(&TODOS_LOS_MOTIVOS.to_le_bytes());
    // Timeout 0 y esperar 1 byte: vuelve en cuanto Windows anota algo.
    // Esperar 0 bytes: devuelve lo que haya, aunque sea nada.
    entrada[24..32].copy_from_slice(&u64::from(esperar).to_le_bytes());
    entrada[32..40].copy_from_slice(&posicion.diario.to_le_bytes());
    control(volumen, FSCTL_READ_USN_JOURNAL, &entrada, salida)
}

/// Registro de la MFT tal como está ahora. `None` si ese número ya no está en uso.
pub fn leer_registro_mft(volumen: &File, registro: u64, bytes_por_registro: usize) -> io::Result<Option<Vec<u8>>> {
    let mut salida = vec![0u8; 12 + bytes_por_registro];
    let n = control(volumen, FSCTL_GET_NTFS_FILE_RECORD, &registro.to_le_bytes(), &mut salida)?;
    // Windows devuelve el registro en uso más cercano por debajo: si no es el
    // pedido, el que se pidió ya no existe.
    let devuelto = u64_en(&salida, 0).map(|r| r & MASCARA_REGISTRO);
    let largo = u32_en(&salida, 8).map(|l| l as usize).unwrap_or(0);
    if devuelto != Some(registro & MASCARA_REGISTRO) || 12 + largo > n {
        return Ok(None);
    }
    salida.truncate(12 + largo);
    salida.drain(..12);
    Ok(Some(salida))
}
