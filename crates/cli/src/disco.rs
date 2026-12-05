//! Cuánto leyó y escribió este proceso en disco, para comprobar con números
//! que FlashFind cuida el disco. Y dónde guarda su índice.

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default)]
pub struct Uso {
    pub leidos: u64,
    pub escritos: u64,
}

/// Bytes leídos y escritos por el proceso desde que arrancó. `None` si el
/// sistema no lo dice.
#[cfg(windows)]
pub fn uso() -> Option<Uso> {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessIoCounters, IO_COUNTERS};

    let mut contadores = IO_COUNTERS {
        ReadOperationCount: 0,
        WriteOperationCount: 0,
        OtherOperationCount: 0,
        ReadTransferCount: 0,
        WriteTransferCount: 0,
        OtherTransferCount: 0,
    };
    // SAFETY: `GetCurrentProcess` devuelve un pseudo-handle siempre válido y
    // `contadores` vive durante toda la llamada.
    let ok = unsafe { GetProcessIoCounters(GetCurrentProcess(), &mut contadores) };
    (ok != 0).then_some(Uso { leidos: contadores.ReadTransferCount, escritos: contadores.WriteTransferCount })
}

/// En Linux, `/proc/self/io` dice lo que de verdad llegó al disco.
#[cfg(not(windows))]
pub fn uso() -> Option<Uso> {
    let texto = std::fs::read_to_string("/proc/self/io").ok()?;
    let valor =
        |clave: &str| texto.lines().find_map(|l| l.strip_prefix(clave)).and_then(|v| v.trim().parse::<u64>().ok());
    Some(Uso { leidos: valor("read_bytes:")?, escritos: valor("write_bytes:")? })
}

/// Dónde se guarda el índice si no se pide otro lugar: en la carpeta de
/// datos locales del usuario, nunca junto a sus documentos.
pub fn archivo_por_defecto() -> Option<PathBuf> {
    let carpeta = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?
    };
    Some(carpeta.join("FlashFind").join("indice.ffidx"))
}
