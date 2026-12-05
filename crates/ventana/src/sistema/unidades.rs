//! Las unidades que hay ahora (C:, D:, una USB…), para el filtro «Unidad».
//! Se leen cada vez que se abre el panel: así aparece la USB recién puesta.

/// Las letras de las unidades presentes, en orden.
pub fn presentes() -> Vec<char> {
    // SAFETY: GetLogicalDrives no recibe nada; devuelve un bit por letra.
    let bits = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    letras(bits)
}

fn letras(bits: u32) -> Vec<char> {
    (0..26u8).filter(|i| bits & (1 << i) != 0).map(|i| char::from(b'A' + i)).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_bit_es_una_letra() {
        assert_eq!(letras(0b1100), ['C', 'D']);
        assert_eq!(letras(0), Vec::<char>::new());
    }

    #[test]
    fn la_unidad_del_sistema_esta() {
        assert!(presentes().contains(&'C'));
    }
}
