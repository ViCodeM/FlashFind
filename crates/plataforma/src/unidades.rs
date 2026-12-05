//! Qué unidades hay en el equipo.

/// Discos fijos y extraíbles con letra (`C:`, `D:`…). Las unidades de red
/// y de CD quedan fuera: son lentas y cambian sin avisar.
#[cfg(windows)]
pub fn locales() -> Vec<String> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

    // SAFETY: no recibe nada; devuelve una máscara de bits.
    let mascara = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mascara & (1 << i) != 0)
        .map(|i| char::from(b'A' + i))
        .filter(|&letra| {
            let raiz: Vec<u16> = format!("{letra}:\\").encode_utf16().chain([0]).collect();
            // SAFETY: `raiz` es una cadena UTF-16 terminada en cero que vive durante la llamada.
            let tipo = unsafe { GetDriveTypeW(raiz.as_ptr()) };
            tipo == DRIVE_FIXED || tipo == DRIVE_REMOVABLE
        })
        .map(|letra| format!("{letra}:"))
        .collect()
}

/// En Linux todo cuelga de `/`.
#[cfg(not(windows))]
pub fn locales() -> Vec<String> {
    vec!["/".into()]
}
