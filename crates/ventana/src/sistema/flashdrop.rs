//! «Enviar con FlashDrop»: si FlashDrop está instalado, cualquier resultado se
//! puede mandar a otro equipo. No se comparte código con FlashDrop: se sigue
//! su contrato (`docs/enviar-desde-otras-apps.md` de FlashDrop).
//!
//! - En `HKCU\Software\VmSofts\FlashDrop\Enviar` está su programa (`Programa`)
//!   y, en `Equipos`, un valor por equipo que recibe: `id|nombre`.
//! - Se manda con `"<Programa>" enviar-con <ids> <ruta>`; varios ids van
//!   separados por coma. FlashDrop avisa cómo le fue con su notificación.
//!
//! La lista se lee cada vez que se abre el menú: siempre al día, sin vigilar.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
};

const PUERTA: &str = r"Software\VmSofts\FlashDrop\Enviar";
const EQUIPOS: &str = r"Software\VmSofts\FlashDrop\Enviar\Equipos";
const MAX_EQUIPOS: usize = 30;
const SIN_CONSOLA: u32 = 0x0800_0000;

/// A quién se puede mandar: uno o varios equipos (sus ids juntos con coma).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destino {
    pub ids: String,
    pub nombre: String,
}

/// FlashDrop instalado, con al menos un equipo que recibe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlashDrop {
    programa: PathBuf,
    pub destinos: Vec<Destino>,
}

/// Lo que dice el registro ahora mismo; `None` si no hay FlashDrop o no tiene
/// a quién mandar.
pub fn leer() -> Option<FlashDrop> {
    let programa = PathBuf::from(super::inicio::leer(PUERTA, "Programa")?);
    let mut valores = valores(EQUIPOS);
    valores.sort();
    armar(programa, valores.into_iter().map(|(_, texto)| texto))
}

/// Con más de un equipo, primero «Todos tus equipos». Lo que no traiga un id
/// seguro no se toma: nunca entra a una línea de órdenes.
fn armar(programa: PathBuf, renglones: impl Iterator<Item = String>) -> Option<FlashDrop> {
    let equipos: Vec<Destino> = renglones.filter_map(|r| destino(&r)).take(MAX_EQUIPOS).collect();
    if equipos.is_empty() || programa.as_os_str().is_empty() {
        return None;
    }
    let mut destinos = Vec::with_capacity(equipos.len() + 1);
    if equipos.len() > 1 {
        let ids = equipos.iter().map(|e| e.ids.as_str()).collect::<Vec<_>>().join(",");
        destinos.push(Destino { ids, nombre: "Todos tus equipos".into() });
    }
    destinos.extend(equipos);
    Some(FlashDrop { programa, destinos })
}

fn destino(renglon: &str) -> Option<Destino> {
    let (id, nombre) = renglon.split_once('|')?;
    let nombre = nombre.trim();
    let seguro = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric());
    (seguro && !nombre.is_empty()).then(|| Destino { ids: id.to_owned(), nombre: nombre.to_owned() })
}

impl FlashDrop {
    /// Le pasa el encargo a FlashDrop sin esperar: él junta, cifra y manda.
    pub fn enviar(&self, destino: &Destino, ruta: &Path) -> Result<(), String> {
        std::process::Command::new(&self.programa)
            .arg("enviar-con")
            .arg(&destino.ids)
            .arg(ruta)
            .creation_flags(SIN_CONSOLA)
            .spawn()
            .map(drop)
            .map_err(|e| format!("No se pudo abrir FlashDrop: {e}"))
    }
}

/// Los valores de texto de una clave de HKCU: (nombre, texto).
fn valores(clave: &str) -> Vec<(String, String)> {
    let clave: Vec<u16> = clave.encode_utf16().chain(std::iter::once(0)).collect();
    let mut abierta: HKEY = std::ptr::null_mut();
    // SAFETY: cadena terminada en cero; `abierta` recibe la clave.
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, clave.as_ptr(), 0, KEY_READ, &mut abierta) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut lista = Vec::new();
    for indice in 0..=MAX_EQUIPOS as u32 * 2 {
        let mut nombre = [0u16; 256];
        let mut largo_nombre = nombre.len() as u32;
        let mut datos = [0u16; 512];
        let mut bytes = (datos.len() * 2) as u32;
        let mut tipo = 0u32;
        // SAFETY: los búferes y sus largos van juntos; la clave está abierta.
        let r = unsafe {
            RegEnumValueW(
                abierta,
                indice,
                nombre.as_mut_ptr(),
                &mut largo_nombre,
                std::ptr::null(),
                &mut tipo,
                datos.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if r == ERROR_NO_MORE_ITEMS {
            break;
        }
        if r != ERROR_SUCCESS || tipo != REG_SZ {
            continue;
        }
        let texto = &datos[..(bytes as usize / 2).min(datos.len())];
        let fin = texto.iter().position(|c| *c == 0).unwrap_or(texto.len());
        lista.push((
            String::from_utf16_lossy(&nombre[..largo_nombre as usize]),
            String::from_utf16_lossy(&texto[..fin]),
        ));
    }
    // SAFETY: la clave se abrió arriba y no se usa después.
    unsafe { RegCloseKey(abierta) };
    lista
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn renglones(lista: &[&str]) -> impl Iterator<Item = String> {
        lista.iter().map(|r| (*r).to_owned()).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn con_varios_equipos_sale_todos_primero() {
        let fd = armar("C:/fd.exe".into(), renglones(&["AB12|Laptop", "CD34|Celular"])).expect("hay");
        let nombres: Vec<&str> = fd.destinos.iter().map(|d| d.nombre.as_str()).collect();
        assert_eq!(nombres, ["Todos tus equipos", "Laptop", "Celular"]);
        assert_eq!(fd.destinos[0].ids, "AB12,CD34");
    }

    #[test]
    fn un_id_raro_no_entra_y_sin_equipos_no_hay_menu() {
        let fd = armar("C:/fd.exe".into(), renglones(&["AB12|Laptop", "x\" & calc|Malo", "|Sin id"])).expect("hay");
        assert_eq!(fd.destinos, [Destino { ids: "AB12".into(), nombre: "Laptop".into() }]);
        assert!(armar("C:/fd.exe".into(), renglones(&["x y|Malo"])).is_none());
        assert!(armar(PathBuf::new(), renglones(&["AB12|Laptop"])).is_none());
    }
}
