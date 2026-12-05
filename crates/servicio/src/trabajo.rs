//! Lo que hace el servicio mientras corre, igual en el servicio de Windows
//! que en modo consola: indexa todas las unidades, escucha en la tubería y,
//! al pedírsele parar, guarda el índice.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use flashfind_indexador::{Arranque, CAMBIOS_PARA_GUARDAR, Carga, Indexador, Opciones};
use flashfind_plataforma::{TipoFuente, destino, rutas, todas_las_unidades};
use flashfind_protocolo::TUBERIA;

use crate::avisos::{self, Repartidor};
use crate::registro::Registro;
use crate::servidor::Servidor;

/// Corre hasta que llegue algo por `parar`. Llama a `listo` cuando ya
/// contesta por la tubería.
pub fn trabajar(parar: &Receiver<()>, registro: &Registro, listo: impl FnOnce()) -> Result<(), String> {
    let archivo = rutas::indice_del_servicio();
    if let Some(carpeta) = archivo.as_deref().and_then(std::path::Path::parent) {
        rutas::preparar_carpeta_privada(carpeta)
            .map_err(|e| format!("No se pudo preparar la carpeta {}: {e}", carpeta.display()))?;
    }
    let destinos = todas_las_unidades().iter().map(|d| destino(d, TipoFuente::Auto)).collect();
    let opciones =
        Opciones { separador: std::path::MAIN_SEPARATOR, archivo, cambios_para_guardar: CAMBIOS_PARA_GUARDAR };
    let Arranque { indexador, eventos, cargas, avisos } = Indexador::iniciar(destinos, opciones);
    avisos.iter().for_each(|aviso| registro.anotar(aviso));
    cargas.iter().for_each(|carga| registro.anotar(&describir(carga)));

    let repartidor = Arc::new(Repartidor::default());
    registro.copia().escuchar_problemas(repartidor.suscribir());
    avisos::escuchar(eventos, Arc::clone(&repartidor));
    let servidor = Servidor::iniciar(TUBERIA, Arc::new(indexador.clone()), repartidor)
        .map_err(|e| format!("No se pudo abrir la tubería {TUBERIA}: {e}"))?;
    registro.anotar(&format!("Listo: {} entradas, escuchando en {TUBERIA}", indexador.indice().len()));
    listo();

    // Se espera sin gastar nada; el mensaje llega cuando Windows pide parar.
    let _ = parar.recv();
    servidor.detener();
    match indexador.guardar() {
        Ok(Some(bytes)) => registro.anotar(&format!("Detenido; índice guardado ({bytes} bytes)")),
        Ok(None) => registro.anotar("Detenido; el índice guardado ya estaba al día"),
        Err(motivo) => registro.anotar(&format!("Detenido sin guardar: {motivo}")),
    }
    Ok(())
}

fn describir(carga: &Carga) -> String {
    let avisos: String = carga.avisos.iter().map(|a| format!(" ({a})")).collect();
    match carga.fuente {
        Some(fuente) => format!(
            "{}: {} entradas {} {fuente} en {} ms{avisos}",
            carga.destino,
            carga.entradas,
            if carga.retomada { "retomadas del índice guardado con" } else { "leídas por" },
            carga.duracion.as_millis(),
        ),
        None => format!("{}: no se pudo leer{avisos}", carga.destino),
    }
}
