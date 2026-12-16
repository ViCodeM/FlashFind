//! El modo de siempre: esta CLI indexa por su cuenta, sin servicio.

use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use flashfind_indexador::{Arranque, CAMBIOS_PARA_GUARDAR, Carga, Evento, Indexador, Opciones};
use flashfind_plataforma::disco;
use flashfind_protocolo::{Pregunta, Respuesta};

use crate::argumentos::Argumentos;
use crate::consola::{self, Buscador};
use crate::{estilo, formato};

impl Buscador for Indexador {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String> {
        Ok(self.responder(pregunta))
    }
}

pub fn correr(argumentos: &Argumentos) -> ExitCode {
    let Some((mut indexador, eventos)) = indexar(argumentos) else {
        estilo::error("No se pudo leer ningún destino.");
        return ExitCode::FAILURE;
    };
    let salida = match &argumentos.buscar {
        Some(texto) => consola::buscar_una_vez(&mut indexador, texto, argumentos.sesion()),
        None => {
            avisar_en_segundo_plano(eventos);
            let entradas = indexador.indice().len() as u64;
            consola::modo_interactivo(&mut indexador, argumentos.sesion(), entradas)
        }
    };
    guardar_al_salir(&indexador);
    salida
}

/// Lo último se guarda al cerrar: la próxima vez abre sin leer el disco.
fn guardar_al_salir(indexador: &Indexador) {
    match indexador.guardar() {
        Ok(Some(bytes)) => estilo::bien(format!("Índice guardado ({}).", formato::tamano(bytes))),
        Ok(None) => {}
        Err(motivo) => estilo::aviso(motivo),
    }
    mostrar_uso_del_disco("En total");
}

fn mostrar_uso_del_disco(cuando: &str) {
    if let Some(uso) = disco::uso() {
        estilo::info(format!(
            "{cuando}, FlashFind leyó {} y escribió {} en disco.",
            formato::tamano(uso.leidos),
            formato::tamano(uso.escritos)
        ));
    }
}

fn indexar(argumentos: &Argumentos) -> Option<(Indexador, Receiver<Evento>)> {
    let inicio = Instant::now();
    let pedidos = if argumentos.destinos.is_empty() {
        flashfind_plataforma::todas_las_unidades()
    } else {
        argumentos.destinos.clone()
    };
    let destinos = pedidos.iter().map(|d| flashfind_plataforma::destino(d, argumentos.fuente.into())).collect();
    let opciones = Opciones {
        separador: std::path::MAIN_SEPARATOR,
        archivo: argumentos.archivo_del_indice(),
        cambios_para_guardar: CAMBIOS_PARA_GUARDAR,
        excluidas: Vec::new(),
    };
    let Arranque { indexador, eventos, cargas, avisos } = Indexador::iniciar(destinos, opciones);
    avisos.iter().for_each(estilo::aviso);
    cargas.iter().for_each(mostrar_carga);
    if cargas.iter().all(|c| c.fuente.is_none()) {
        return None;
    }
    let indice = indexador.indice();
    estilo::bien(format!(
        "Índice listo: {} entradas en {}, memoria {}. Se actualiza solo.",
        formato::miles(indice.len() as u64),
        formato::duracion(inicio.elapsed()),
        formato::tamano(indice.bytes_en_memoria() as u64),
    ));
    mostrar_uso_del_disco("Al arrancar");
    Some((indexador, eventos))
}

fn mostrar_carga(carga: &Carga) {
    let avisos = carga.avisos.iter().map(|a| format!(" ({a})")).collect::<String>();
    match carga.fuente {
        Some(fuente) => estilo::info(format!(
            "{}: {} entradas {} {fuente} en {}{avisos}",
            carga.destino,
            formato::miles(carga.entradas as u64),
            if carga.retomada { "retomadas del índice guardado con" } else { "leídas por" },
            formato::duracion(carga.duracion),
        )),
        None => estilo::aviso(format!("{}: no se pudo leer{avisos}", carga.destino)),
    }
}

/// Los cambios se anuncian al momento, sin esperar a la siguiente búsqueda.
fn avisar_en_segundo_plano(eventos: Receiver<Evento>) {
    let hilo = std::thread::Builder::new().name("avisos".into());
    let lanzado = hilo.spawn(move || eventos.iter().for_each(|evento| estilo::info(describir(&evento))));
    if let Err(e) = lanzado {
        estilo::aviso(format!("Los avisos de cambios no se mostrarán: {e}"));
    }
}

fn describir(evento: &Evento) -> String {
    match evento {
        Evento::Actualizado { entradas, cambios, duracion } => format!(
            "{} cambios aplicados; {} entradas (visible en {})",
            formato::miles(*cambios as u64),
            formato::miles(*entradas as u64),
            formato::duracion(*duracion)
        ),
        Evento::BaseRearmada { entradas, duracion } => {
            format!(
                "índice reorganizado: {} entradas en {}",
                formato::miles(*entradas as u64),
                formato::duracion(*duracion)
            )
        }
        Evento::VigilanciaCaida { volumen, motivo } => {
            format!("{volumen}: se perdió la vigilancia ({motivo}); recuperando")
        }
        Evento::Retomado { volumen } => format!("{volumen}: vigilancia retomada sin releer el disco"),
        Evento::Recargado { volumen, entradas } => {
            format!("{volumen}: releído, {} entradas", formato::miles(*entradas as u64))
        }
        Evento::SinVigilancia { volumen, motivo } => {
            format!("{volumen}: ya no se actualiza solo ({motivo})")
        }
        Evento::Guardado { bytes, duracion } => {
            format!("índice guardado ({} en {})", formato::tamano(*bytes), formato::duracion(*duracion))
        }
        Evento::NoGuardado { motivo } => motivo.clone(),
    }
}
