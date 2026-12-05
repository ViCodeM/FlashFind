//! Convierte registros de la MFT en entradas. Los archivos con lista de
//! atributos tienen nombres o tamaño en registros de extensión: esos se
//! guardan aparte y se entregan al final, ya completos.

use std::collections::HashMap;

use flashfind_dominio::EntradaNueva;

use crate::registro::{NombreMft, RegistroMft};

/// Registro de la carpeta raíz del volumen.
pub const REGISTRO_RAIZ: u64 = 5;
/// Antes de este número están los archivos internos de NTFS ($MFT, $Bitmap…).
const PRIMER_REGISTRO_DE_USUARIO: u64 = 16;
/// Para el segundo nombre de un archivo con enlaces duros: no choca con un
/// número de registro real (que usa 48 bits).
pub(crate) const DESPLAZAMIENTO_ENLACE: u32 = 48;

/// Cuántos nombres tiene cada archivo con enlaces duros (los de un solo
/// nombre no se anotan): al borrarlo hay que quitar todos.
pub type Enlaces = HashMap<u64, usize>;

#[derive(Default)]
pub struct Ensamblador {
    con_lista: HashMap<u64, RegistroMft>,
    extensiones: HashMap<u64, Extension>,
    enlaces: Enlaces,
}

#[derive(Default)]
struct Extension {
    nombres: Vec<NombreMft>,
    tamano: Option<u64>,
}

impl Ensamblador {
    pub fn recibir(&mut self, numero: u64, registro: RegistroMft, destino: &mut dyn FnMut(EntradaNueva)) {
        if es_interno(numero) {
            return;
        }
        if registro.base != 0 {
            let extension = self.extensiones.entry(registro.base).or_default();
            extension.nombres.extend(registro.nombres);
            extension.tamano = extension.tamano.or(registro.tamano);
        } else if registro.con_lista {
            self.con_lista.insert(numero, registro);
        } else {
            self.entregar(numero, registro, destino);
        }
    }

    /// Entrega lo que esperaba a sus extensiones y devuelve los enlaces duros.
    pub fn terminar(mut self, destino: &mut dyn FnMut(EntradaNueva)) -> Enlaces {
        for (numero, mut registro) in std::mem::take(&mut self.con_lista) {
            if let Some(extension) = self.extensiones.remove(&numero) {
                registro.nombres.extend(extension.nombres);
                registro.tamano = registro.tamano.or(extension.tamano);
            }
            self.entregar(numero, registro, destino);
        }
        self.enlaces
    }

    fn entregar(&mut self, numero: u64, registro: RegistroMft, destino: &mut dyn FnMut(EntradaNueva)) {
        let entradas = entradas_de(numero, registro);
        if entradas.len() > 1 {
            self.enlaces.insert(numero, entradas.len());
        }
        entradas.into_iter().for_each(destino);
    }
}

/// Una entrada por cada nombre del registro (más de una si tiene enlaces duros).
pub fn entradas_de(numero: u64, registro: RegistroMft) -> Vec<EntradaNueva> {
    let tamano_nombre = registro.nombres.first().map(|n| n.tamano);
    let tamano = if registro.es_carpeta { 0 } else { registro.tamano.or(tamano_nombre).unwrap_or(0) };
    let modificado = registro.modificado.unwrap_or(0);
    registro
        .nombres
        .into_iter()
        .enumerate()
        .map(|(i, nombre)| EntradaNueva {
            clave: clave_de_enlace(numero, i),
            clave_padre: nombre.padre,
            nombre: nombre.nombre,
            es_carpeta: registro.es_carpeta,
            tamano,
            modificado,
        })
        .collect()
}

/// Clave del nombre número `i` de un registro: el primero es el registro mismo.
pub fn clave_de_enlace(numero: u64, i: usize) -> u64 {
    numero | ((i as u64) << DESPLAZAMIENTO_ENLACE)
}

/// Los registros por debajo de 16 son archivos internos de NTFS.
pub fn es_interno(numero: u64) -> bool {
    numero < PRIMER_REGISTRO_DE_USUARIO
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nombre(padre: u64, texto: &str) -> NombreMft {
        NombreMft { padre, nombre: texto.into(), tamano: 9 }
    }

    fn juntar(registros: Vec<(u64, RegistroMft)>) -> Vec<EntradaNueva> {
        let mut salida = Vec::new();
        let mut ensamblador = Ensamblador::default();
        for (n, r) in registros {
            ensamblador.recibir(n, r, &mut |e| salida.push(e));
        }
        let _ = ensamblador.terminar(&mut |e| salida.push(e));
        salida
    }

    #[test]
    fn ignora_archivos_internos_y_la_raiz() {
        let r = RegistroMft { nombres: vec![nombre(5, "$MFT")], ..Default::default() };
        let raiz = RegistroMft { es_carpeta: true, nombres: vec![nombre(5, ".")], ..Default::default() };
        assert!(juntar(vec![(0, r), (REGISTRO_RAIZ, raiz)]).is_empty());
    }

    #[test]
    fn une_extensiones_con_su_base() {
        let base = RegistroMft { con_lista: true, modificado: Some(10), ..Default::default() };
        let extension =
            RegistroMft { base: 40, nombres: vec![nombre(5, "grande.iso")], tamano: Some(9_000), ..Default::default() };
        let salida = juntar(vec![(41, extension), (40, base)]);
        assert_eq!(
            salida,
            [EntradaNueva {
                clave: 40,
                clave_padre: 5,
                nombre: "grande.iso".into(),
                es_carpeta: false,
                tamano: 9_000,
                modificado: 10
            }]
        );
    }

    #[test]
    fn enlaces_duros_con_claves_distintas() {
        let r = RegistroMft { nombres: vec![nombre(5, "a"), nombre(30, "b")], tamano: Some(1), ..Default::default() };
        let salida = juntar(vec![(20, r)]);
        assert_eq!(salida.len(), 2);
        assert_eq!(salida[0].clave, 20);
        assert_eq!(salida[1].clave, 20 | (1 << 48));
        assert_eq!(salida[1].clave_padre, 30);
    }

    #[test]
    fn anota_los_enlaces_duros() {
        let mut ensamblador = Ensamblador::default();
        let doble = RegistroMft { nombres: vec![nombre(5, "a"), nombre(30, "b")], ..Default::default() };
        let simple = RegistroMft { nombres: vec![nombre(5, "c")], ..Default::default() };
        ensamblador.recibir(20, doble, &mut |_| {});
        ensamblador.recibir(21, simple, &mut |_| {});
        assert_eq!(ensamblador.terminar(&mut |_| {}), Enlaces::from([(20, 2)]));
    }

    #[test]
    fn sin_atributo_de_datos_usa_el_tamano_del_nombre() {
        let r = RegistroMft { nombres: vec![nombre(5, "a")], ..Default::default() };
        assert_eq!(juntar(vec![(20, r)])[0].tamano, 9);
    }
}
