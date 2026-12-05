//! Contesta una pregunta del protocolo con el índice vigente. Es lo mismo
//! venga de la tubería o de la CLI que indexa por su cuenta.

use std::time::Instant;

use flashfind_dominio::{ContextoTiempo, OpcionesBusqueda, leer_consulta};
use flashfind_motor::{Direccion, Indice, Orden, Peticion, buscar};
use flashfind_protocolo::{self as protocolo, FILAS_POR_PAGINA_MAXIMO, Fila, Pagina, Pregunta, Respuesta};

pub fn responder(indice: &Indice, pregunta: &Pregunta) -> Respuesta {
    let inicio = Instant::now();
    let contexto = ContextoTiempo { ahora: pregunta.ahora, desfase_seg: pregunta.desfase_seg };
    let consulta = match leer_consulta(&pregunta.texto, contexto) {
        Ok(consulta) => consulta,
        Err(e) => return Respuesta::ConsultaInvalida(e.to_string()),
    };
    let peticion = Peticion {
        consulta: &consulta,
        opciones: OpcionesBusqueda {
            distinguir_mayusculas: pregunta.distinguir_mayusculas,
            palabra_completa: pregunta.palabra_completa,
        },
        orden: orden(pregunta.orden),
        direccion: direccion(pregunta.direccion),
        desde: pregunta.desde as usize,
        cuantos: pregunta.cuantos.min(FILAS_POR_PAGINA_MAXIMO) as usize,
    };
    let resultados = match buscar(indice, &peticion) {
        Ok(resultados) => resultados,
        Err(e) => return Respuesta::ConsultaInvalida(e.to_string()),
    };
    let filas = resultados.ids.iter().map(|&id| fila(indice, id)).collect();
    Respuesta::Pagina(Pagina {
        total: resultados.total as u64,
        entradas: indice.len() as u64,
        filas,
        microsegundos: inicio.elapsed().as_micros() as u64,
    })
}

fn fila(indice: &Indice, id: flashfind_motor::IdEntrada) -> Fila {
    let fila = indice.fila(id);
    Fila {
        nombre: fila.nombre.to_string(),
        carpeta: fila.carpeta.to_string(),
        es_carpeta: fila.es_carpeta,
        tamano: fila.tamano,
        modificado: fila.modificado,
    }
}

fn orden(orden: protocolo::Orden) -> Orden {
    match orden {
        protocolo::Orden::Relevancia => Orden::Relevancia,
        protocolo::Orden::Nombre => Orden::Nombre,
        protocolo::Orden::Ruta => Orden::Ruta,
        protocolo::Orden::Tamano => Orden::Tamano,
        protocolo::Orden::Fecha => Orden::Fecha,
    }
}

fn direccion(direccion: protocolo::Direccion) -> Direccion {
    match direccion {
        protocolo::Direccion::Ascendente => Direccion::Ascendente,
        protocolo::Direccion::Descendente => Direccion::Descendente,
    }
}

#[cfg(test)]
mod pruebas {
    use flashfind_dominio::{Cambio, EntradaNueva};
    use flashfind_motor::Catalogo;

    use super::*;

    fn indice() -> Indice {
        let mut c = Catalogo::nuevo('\\');
        let v = c.abrir_volumen("C:", 5);
        for (clave, nombre) in [(10, "informe.pdf"), (11, "b.txt"), (12, "Informe 2.pdf")] {
            let entrada = EntradaNueva {
                clave,
                clave_padre: 5,
                nombre: nombre.into(),
                es_carpeta: false,
                tamano: clave,
                modificado: 0,
            };
            c.aplicar(v, Cambio::Poner(entrada));
        }
        c.armar()
    }

    fn pregunta(texto: &str) -> Pregunta {
        Pregunta {
            texto: texto.into(),
            distinguir_mayusculas: false,
            palabra_completa: false,
            orden: protocolo::Orden::Tamano,
            direccion: protocolo::Direccion::Descendente,
            desde: 0,
            cuantos: u32::MAX,
            ahora: 0,
            desfase_seg: 0,
        }
    }

    #[test]
    fn contesta_la_pagina_con_sus_filas() {
        let Respuesta::Pagina(pagina) = responder(&indice(), &pregunta("informe")) else { panic!("era válida") };
        assert_eq!((pagina.total, pagina.entradas), (2, 4));
        let nombres: Vec<_> = pagina.filas.iter().map(|f| (f.nombre.as_str(), f.carpeta.as_str(), f.tamano)).collect();
        assert_eq!(nombres, [("Informe 2.pdf", "C:", 12), ("informe.pdf", "C:", 10)]);
    }

    #[test]
    fn una_consulta_mala_se_explica() {
        assert!(matches!(responder(&indice(), &pregunta("regex:(")), Respuesta::ConsultaInvalida(_)));
        assert!(matches!(responder(&indice(), &pregunta("\"sin cerrar")), Respuesta::ConsultaInvalida(_)));
    }
}
