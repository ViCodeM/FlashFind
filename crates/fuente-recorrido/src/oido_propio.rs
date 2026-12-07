//! Avisos de cambios leídos por un hilo propio (`ReadDirectoryChangesW`),
//! para carpetas que solo se abren preparando el hilo antes (p. ej. una
//! carpeta de red leída como otro usuario). Los hilos de `notify` nacen sin
//! esa preparación y ahí no pueden abrir nada.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::thread::JoinHandle;
use std::time::Duration;

use notify::event::{CreateKind, Event, EventKind, Flag, ModifyKind, RemoveKind, RenameMode};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_NEW_NAME,
    FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES,
    FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, ReadDirectoryChangesW,
};
use windows_sys::Win32::System::IO::CancelIoEx;

use crate::recorrido::Preparar;

/// En la red Windows no entrega más de 64 KB de avisos por vez.
const BUFER: usize = 64 * 1024;
const QUE_VIGILAR: u32 = FILE_NOTIFY_CHANGE_FILE_NAME
    | FILE_NOTIFY_CHANGE_DIR_NAME
    | FILE_NOTIFY_CHANGE_ATTRIBUTES
    | FILE_NOTIFY_CHANGE_SIZE
    | FILE_NOTIFY_CHANGE_LAST_WRITE
    | FILE_NOTIFY_CHANGE_CREATION;
const REINTENTO_DE_CORTE: Duration = Duration::from_millis(20);

/// Mientras viva, su hilo manda los avisos; al soltarse, el hilo termina.
pub(crate) struct OidoPropio {
    carpeta: Arc<File>,
    cortado: Arc<AtomicBool>,
    hilo: Option<JoinHandle<()>>,
}

impl OidoPropio {
    /// Abre la carpeta desde su hilo, ya preparado; si no se puede, lo dice aquí.
    pub(crate) fn iniciar(
        raiz: &Path,
        preparar: Preparar,
        avisar: impl Fn(notify::Result<Event>) + Send + 'static,
    ) -> io::Result<Self> {
        let (abierta, al_abrir) = sync_channel(1);
        let cortado = Arc::new(AtomicBool::new(false));
        let (raiz, sigue) = (raiz.to_path_buf(), Arc::clone(&cortado));
        let hilo = std::thread::Builder::new().name("avisos propios".into()).spawn(move || {
            preparar();
            let carpeta = abrir(&raiz).map(Arc::new);
            let abierta_bien = carpeta.as_ref().ok().map(Arc::clone);
            let _ = abierta.send(carpeta);
            if let Some(carpeta) = abierta_bien {
                escuchar(&carpeta, &raiz, &sigue, &avisar);
            }
        })?;
        let carpeta = al_abrir.recv().map_err(|_| io::Error::other("el hilo de avisos terminó antes de abrir"))??;
        Ok(Self { carpeta, cortado, hilo: Some(hilo) })
    }
}

impl Drop for OidoPropio {
    fn drop(&mut self) {
        self.cortado.store(true, Ordering::SeqCst);
        let Some(hilo) = self.hilo.take() else { return };
        // Si el hilo justo iba a pedir otra lectura, el corte se repite hasta que salga.
        while !hilo.is_finished() {
            // SAFETY: el handle es de la carpeta abierta, que vive mientras `self.carpeta`.
            unsafe { CancelIoEx(self.carpeta.as_raw_handle(), std::ptr::null()) };
            std::thread::sleep(REINTENTO_DE_CORTE);
        }
        let _ = hilo.join();
    }
}

fn abrir(raiz: &Path) -> io::Result<File> {
    OpenOptions::new().access_mode(FILE_LIST_DIRECTORY).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(raiz)
}

/// Espera avisos hasta el corte. Un error que no sea el corte se avisa y termina.
fn escuchar(carpeta: &File, raiz: &Path, cortado: &AtomicBool, avisar: &dyn Fn(notify::Result<Event>)) {
    // u32 para que cada registro quede alineado como pide Windows.
    let mut bufer = vec![0u32; BUFER / 4];
    while !cortado.load(Ordering::SeqCst) {
        let mut largo = 0u32;
        // SAFETY: el búfer vive y no se mueve durante la llamada, que es
        // síncrona (sin OVERLAPPED); el handle es de la carpeta abierta.
        let ok = unsafe {
            ReadDirectoryChangesW(
                carpeta.as_raw_handle(),
                bufer.as_mut_ptr().cast(),
                BUFER as u32,
                1,
                QUE_VIGILAR,
                &mut largo,
                std::ptr::null_mut(),
                None,
            )
        };
        if cortado.load(Ordering::SeqCst) {
            return;
        }
        if ok == 0 {
            return avisar(Err(notify::Error::io(io::Error::last_os_error())));
        }
        if largo == 0 {
            // Se perdieron avisos: hay que volver a leer todo.
            avisar(Ok(Event::new(EventKind::Other).set_flag(Flag::Rescan)));
            continue;
        }
        let bytes: Vec<u8> = bufer.iter().flat_map(|n| n.to_ne_bytes()).take(largo as usize).collect();
        avisos_de(&bytes, raiz).into_iter().for_each(|aviso| avisar(Ok(aviso)));
    }
}

/// Recorre los registros `FILE_NOTIFY_INFORMATION`: siguiente (4 bytes),
/// acción (4), largo del nombre en bytes (4) y el nombre en UTF-16.
fn avisos_de(bytes: &[u8], raiz: &Path) -> Vec<Event> {
    let numero = |en: usize| bytes.get(en..en + 4).map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]));
    let mut avisos = Vec::new();
    let mut en = 0usize;
    while let (Some(siguiente), Some(accion), Some(largo)) = (numero(en), numero(en + 4), numero(en + 8)) {
        let Some(nombre) = bytes.get(en + 12..en + 12 + largo as usize) else { break };
        let unidades: Vec<u16> = nombre.as_chunks::<2>().0.iter().map(|p| u16::from_ne_bytes(*p)).collect();
        let ruta: PathBuf = raiz.join(std::ffi::OsString::from_wide(&unidades));
        if let Some(tipo) = tipo_de(accion) {
            avisos.push(Event::new(tipo).add_path(ruta));
        }
        if siguiente == 0 {
            break;
        }
        en += siguiente as usize;
    }
    avisos
}

fn tipo_de(accion: u32) -> Option<EventKind> {
    Some(match accion {
        FILE_ACTION_ADDED => EventKind::Create(CreateKind::Any),
        FILE_ACTION_REMOVED => EventKind::Remove(RemoveKind::Any),
        FILE_ACTION_MODIFIED => EventKind::Modify(ModifyKind::Any),
        FILE_ACTION_RENAMED_OLD_NAME => EventKind::Modify(ModifyKind::Name(RenameMode::From)),
        FILE_ACTION_RENAMED_NEW_NAME => EventKind::Modify(ModifyKind::Name(RenameMode::To)),
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn registro(siguiente: u32, accion: u32, nombre: &str) -> Vec<u8> {
        let nombre: Vec<u8> = nombre.encode_utf16().flat_map(u16::to_ne_bytes).collect();
        let mut r = Vec::new();
        r.extend(siguiente.to_ne_bytes());
        r.extend(accion.to_ne_bytes());
        r.extend((nombre.len() as u32).to_ne_bytes());
        r.extend(nombre);
        r.resize(r.len().next_multiple_of(4), 0);
        r
    }

    #[test]
    fn lee_cada_registro_con_su_ruta() {
        let mut bytes = registro(0, FILE_ACTION_RENAMED_OLD_NAME, "viejo");
        let salto = bytes.len() as u32;
        bytes = registro(salto, FILE_ACTION_RENAMED_OLD_NAME, "viejo");
        bytes.extend(registro(0, FILE_ACTION_ADDED, r"fotos\año.jpg"));
        let avisos = avisos_de(&bytes, Path::new(r"\\srv\datos"));
        assert_eq!(avisos.len(), 2);
        assert_eq!(avisos[0].kind, EventKind::Modify(ModifyKind::Name(RenameMode::From)));
        assert_eq!(avisos[1].paths, vec![PathBuf::from(r"\\srv\datos\fotos\año.jpg")]);
    }

    #[test]
    fn avisa_lo_que_cambia_y_se_corta_al_soltarse() {
        let carpeta = tempfile::tempdir().unwrap();
        let (enviar, recibir) = std::sync::mpsc::channel();
        let oido = OidoPropio::iniciar(carpeta.path(), Arc::new(|| {}), move |aviso| {
            let _ = enviar.send(aviso);
        })
        .unwrap();
        std::fs::write(carpeta.path().join("nuevo.txt"), b"x").unwrap();
        let aviso = recibir.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(aviso.paths, vec![carpeta.path().join("nuevo.txt")]);
        drop(oido);
        assert!(OidoPropio::iniciar(&carpeta.path().join("no-existe"), Arc::new(|| {}), |_| {}).is_err());
    }
}
