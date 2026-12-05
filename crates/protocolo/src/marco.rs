//! Cada mensaje va en un marco: su largo (4 bytes) y luego el mensaje. Hay
//! un tope por lado para que nadie pueda pedir memoria sin fin con un largo
//! falso; un marco que lo pasa o que no se entiende es un error y quien lo
//! recibe cierra esa conexión.

use std::io::{self, Read, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Lo más que puede mandar un cliente: una pregunta es corta.
pub const TOPE_DEL_CLIENTE: usize = 64 * 1024;
/// Lo más que puede mandar el servicio: una página llena de rutas largas.
pub const TOPE_DEL_SERVICIO: usize = 16 * 1024 * 1024;

/// Escribe el mensaje en un solo marco y lo despacha.
pub fn enviar<T: Serialize>(salida: &mut impl Write, mensaje: &T, tope: usize) -> io::Result<()> {
    let cuerpo = postcard::to_stdvec(mensaje).map_err(no_valido)?;
    if cuerpo.len() > tope {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "el mensaje es demasiado grande"));
    }
    let mut marco = Vec::with_capacity(4 + cuerpo.len());
    marco.extend_from_slice(&(cuerpo.len() as u32).to_le_bytes());
    marco.extend_from_slice(&cuerpo);
    // Un solo `write_all`: en una tubería, el marco llega junto.
    salida.write_all(&marco)?;
    salida.flush()
}

/// Lee un marco. Si la otra punta cerró antes de mandar nada, el error es
/// `UnexpectedEof`.
pub fn recibir<T: DeserializeOwned>(entrada: &mut impl Read, tope: usize) -> io::Result<T> {
    let mut largo = [0u8; 4];
    entrada.read_exact(&mut largo)?;
    let largo = u32::from_le_bytes(largo) as usize;
    if largo > tope {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "el mensaje pasa del tope"));
    }
    let mut cuerpo = vec![0; largo];
    entrada.read_exact(&mut cuerpo)?;
    postcard::from_bytes(&cuerpo).map_err(no_valido)
}

fn no_valido(error: postcard::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Direccion, Fila, Orden, Pagina, Pregunta, Respuesta};

    fn pregunta() -> Pregunta {
        Pregunta {
            texto: "informe ext:pdf ñandú".into(),
            distinguir_mayusculas: false,
            palabra_completa: true,
            orden: Orden::Fecha,
            direccion: Direccion::Descendente,
            desde: 40,
            cuantos: 20,
            ahora: 1_796_000_000,
            desfase_seg: -21_600,
        }
    }

    #[test]
    fn lo_enviado_llega_igual() {
        let mut tubo = Vec::new();
        enviar(&mut tubo, &pregunta(), TOPE_DEL_CLIENTE).unwrap();
        let fila =
            Fila { nombre: "a.pdf".into(), carpeta: r"C:\Dev".into(), es_carpeta: false, tamano: 7, modificado: -1 };
        let respuesta = Respuesta::Pagina(Pagina { total: 1, entradas: 9, filas: vec![fila], microsegundos: 3 });
        enviar(&mut tubo, &respuesta, TOPE_DEL_SERVICIO).unwrap();

        let mut lectura = tubo.as_slice();
        assert_eq!(recibir::<Pregunta>(&mut lectura, TOPE_DEL_CLIENTE).unwrap(), pregunta());
        assert_eq!(recibir::<Respuesta>(&mut lectura, TOPE_DEL_SERVICIO).unwrap(), respuesta);
        let fin = recibir::<Pregunta>(&mut lectura, TOPE_DEL_CLIENTE).unwrap_err();
        assert_eq!(fin.kind(), io::ErrorKind::UnexpectedEof, "la otra punta cerró");
    }

    #[test]
    fn un_largo_falso_no_pide_memoria() {
        let marco = u32::MAX.to_le_bytes();
        let error = recibir::<Pregunta>(&mut marco.as_slice(), TOPE_DEL_CLIENTE).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn no_se_manda_lo_que_pasa_del_tope() {
        let mut grande = pregunta();
        grande.texto = "x".repeat(TOPE_DEL_CLIENTE);
        assert!(enviar(&mut Vec::new(), &grande, TOPE_DEL_CLIENTE).is_err());
    }

    #[test]
    fn un_marco_cortado_o_con_basura_es_error() {
        let mut tubo = Vec::new();
        enviar(&mut tubo, &pregunta(), TOPE_DEL_CLIENTE).unwrap();
        let cortado = &tubo[..tubo.len() - 3];
        assert!(recibir::<Pregunta>(&mut &cortado[..], TOPE_DEL_CLIENTE).is_err());

        let basura = [3, 0, 0, 0, 0xff, 0xff, 0xff];
        assert_eq!(
            recibir::<Pregunta>(&mut &basura[..], TOPE_DEL_CLIENTE).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
