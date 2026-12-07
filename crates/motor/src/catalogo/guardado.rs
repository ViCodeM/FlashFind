//! Formato con el que se guarda el catálogo para abrir sin releer el disco.
//! Binario y sencillo: se escribe de corrido (una sola escritura grande, lo
//! que menos desgasta un SSD) y termina con una suma que delata un archivo
//! cortado o dañado. No sabe de rutas ni archivos: lee y escribe flujos.

use std::io::{self, Read, Write};

use rustc_hash::FxHashMap;

use super::Lectura;
use super::volumen::{NO_EN_BASE, Registro, Vista, Volumen};
use crate::indice::Base;

const MAGIA: &[u8; 5] = b"FFCAT";
/// Cambia si cambia el formato: un archivo de otra versión se ignora.
const VERSION: u8 = 1;
const SIN_MARCA: u32 = u32::MAX;
/// Topes para que un archivo dañado no pida memoria sin fin.
const MAXIMO_TEXTO: u32 = 64 * 1024;
const RESERVA_MAXIMA: u64 = 1 << 20;

/// Lo que trae un archivo guardado.
pub struct Guardado {
    pub separador: char,
    pub volumenes: Vec<Lectura>,
}

pub(super) fn escribir(
    separador: char,
    base: Option<&Base>,
    volumenes: &[Volumen],
    salida: &mut dyn Write,
) -> io::Result<()> {
    let mut w = ConSuma { interno: salida, suma: Fnv::default() };
    w.write_all(MAGIA)?;
    w.write_all(&[VERSION])?;
    w.write_all(&u32::from(separador).to_le_bytes())?;
    let conectados = || volumenes.iter().filter(|v| !v.fuera);
    w.write_all(&(conectados().count() as u32).to_le_bytes())?;
    for volumen in conectados() {
        escribir_volumen(base, volumen, &mut w)?;
    }
    let suma = w.suma.0;
    w.interno.write_all(&suma.to_le_bytes())
}

fn escribir_volumen(base: Option<&Base>, v: &Volumen, w: &mut impl Write) -> io::Result<()> {
    escribir_texto(w, &v.raiz)?;
    w.write_all(&v.clave_raiz.to_le_bytes())?;
    match &v.marca {
        Some(marca) => {
            w.write_all(&(marca.len() as u32).to_le_bytes())?;
            w.write_all(marca)?;
        }
        None => w.write_all(&SIN_MARCA.to_le_bytes())?,
    }
    w.write_all(&(v.cuantas(base) as u64).to_le_bytes())?;
    for clave in v.claves(base) {
        if let Some(r) = v.ver(base, clave) {
            escribir_entrada(w, clave, &r)?;
        }
    }
    Ok(())
}

fn escribir_entrada(w: &mut impl Write, clave: u64, r: &Vista) -> io::Result<()> {
    w.write_all(&clave.to_le_bytes())?;
    w.write_all(&r.padre.to_le_bytes())?;
    w.write_all(&[u8::from(r.es_carpeta)])?;
    w.write_all(&r.tamano.to_le_bytes())?;
    w.write_all(&r.modificado.to_le_bytes())?;
    w.write_all(&(r.nombre.len() as u16).to_le_bytes())?;
    w.write_all(r.nombre.as_bytes())
}

fn escribir_texto(w: &mut impl Write, texto: &str) -> io::Result<()> {
    w.write_all(&(texto.len() as u32).to_le_bytes())?;
    w.write_all(texto.as_bytes())
}

pub(super) fn leer(entrada: &mut dyn Read) -> io::Result<Guardado> {
    let mut r = ConSuma { interno: entrada, suma: Fnv::default() };
    let mut magia = [0u8; 5];
    r.read_exact(&mut magia)?;
    if &magia != MAGIA || leer_u8(&mut r)? != VERSION {
        return Err(invalido("no es un índice de FlashFind o es de otra versión"));
    }
    let separador = char::from_u32(leer_u32(&mut r)?).ok_or_else(|| invalido("separador dañado"))?;
    let cuantos = leer_u32(&mut r)?;
    let volumenes = (0..cuantos).map(|_| leer_volumen(&mut r).map(Lectura)).collect::<io::Result<_>>()?;
    let calculada = r.suma.0;
    let mut guardada = [0u8; 8];
    r.interno.read_exact(&mut guardada)?;
    if u64::from_le_bytes(guardada) != calculada {
        return Err(invalido("el archivo está dañado (no coincide su suma)"));
    }
    Ok(Guardado { separador, volumenes })
}

fn leer_volumen(r: &mut impl Read) -> io::Result<Volumen> {
    let raiz = leer_texto(r)?;
    let clave_raiz = leer_u64(r)?;
    let marca = match leer_u32(r)? {
        SIN_MARCA => None,
        largo => Some(leer_bytes(r, largo)?.into_boxed_slice()),
    };
    let cuantas = leer_u64(r)?;
    let mut cambios = FxHashMap::with_capacity_and_hasher(cuantas.min(RESERVA_MAXIMA) as usize, Default::default());
    for _ in 0..cuantas {
        let clave = leer_u64(r)?;
        let registro = Registro {
            padre: leer_u64(r)?,
            es_carpeta: leer_u8(r)? != 0,
            tamano: leer_u64(r)?,
            modificado: leer_u64(r)? as i64,
            nombre: {
                let largo = u16::from_le_bytes(leer_arreglo(r)?);
                texto_de(leer_bytes(r, u32::from(largo))?)?.into_boxed_str()
            },
            id_base: NO_EN_BASE,
        };
        cambios.insert(clave, Some(registro));
    }
    let mut volumen = Volumen::nuevo(&raiz, clave_raiz);
    (volumen.cambios, volumen.marca) = (cambios, marca);
    Ok(volumen)
}

fn leer_texto(r: &mut impl Read) -> io::Result<String> {
    let largo = leer_u32(r)?;
    texto_de(leer_bytes(r, largo)?)
}

fn texto_de(bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes).map_err(|_| invalido("texto dañado"))
}

fn leer_bytes(r: &mut impl Read, largo: u32) -> io::Result<Vec<u8>> {
    if largo > MAXIMO_TEXTO {
        return Err(invalido("dato demasiado largo"));
    }
    let mut bytes = vec![0u8; largo as usize];
    r.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn leer_arreglo<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0u8; N];
    r.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn leer_u8(r: &mut impl Read) -> io::Result<u8> {
    Ok(leer_arreglo::<1>(r)?[0])
}

fn leer_u32(r: &mut impl Read) -> io::Result<u32> {
    Ok(u32::from_le_bytes(leer_arreglo(r)?))
}

fn leer_u64(r: &mut impl Read) -> io::Result<u64> {
    Ok(u64::from_le_bytes(leer_arreglo(r)?))
}

fn invalido(motivo: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, motivo.to_string())
}

/// FNV-1a de 64 bits: rápida y suficiente para notar un archivo dañado
/// (no protege contra quien lo altere a propósito).
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn sumar(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Lleva la suma de todo lo que pasa por él, en cualquiera de los dos sentidos.
struct ConSuma<T> {
    interno: T,
    suma: Fnv,
}

impl<W: Write + ?Sized> Write for ConSuma<&mut W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.interno.write(bytes)?;
        self.suma.sumar(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.interno.flush()
    }
}

impl<R: Read + ?Sized> Read for ConSuma<&mut R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let n = self.interno.read(bytes)?;
        self.suma.sumar(&bytes[..n]);
        Ok(n)
    }
}
