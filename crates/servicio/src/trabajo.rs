//! Lo que hace el servicio mientras corre, igual en el servicio de Windows
//! que en modo consola: indexa todas las unidades, escucha en la tubería y,
//! al pedírsele parar, guarda el índice.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use flashfind_indexador::{Arranque, CAMBIOS_PARA_GUARDAR, Carga, Indexador, Opciones};
use flashfind_plataforma::{TipoFuente, destino, rutas, todas_las_unidades};
use flashfind_protocolo::TUBERIA;

use crate::ajustes::ArchivoAjustes;
use crate::atencion::Partes;
use crate::avisos::{self, Repartidor};
use crate::en_red;
use crate::en_vivo;
use crate::registro::Registro;
use crate::reinicio::{DelServicio, Sistema};
use crate::servidor::Servidor;

/// Lo que llega de afuera mientras corre.
pub enum Orden {
    Parar,
    /// Alguien entró al equipo: con su sesión quizá ya se lea la red.
    EntroAlguien,
}

/// Corre hasta que llegue [`Orden::Parar`]. Llama a `listo` cuando ya
/// contesta por la tubería.
pub fn trabajar(ordenes: &Receiver<Orden>, registro: &Registro, listo: impl FnOnce()) -> Result<(), String> {
    let archivo = rutas::indice_del_servicio();
    let carpeta = archivo.as_deref().and_then(Path::parent).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    rutas::preparar_carpeta_privada(&carpeta)
        .map_err(|e| format!("No se pudo preparar la carpeta {}: {e}", carpeta.display()))?;
    let ajustes = ArchivoAjustes::en(carpeta.clone());
    let Arranque { indexador, eventos, cargas, avisos } = iniciar(&ajustes, archivo, registro);
    avisos.iter().for_each(|aviso| registro.anotar(aviso));
    cargas.iter().for_each(|carga| registro.anotar(&describir(carga)));

    let repartidor = Arc::new(Repartidor::default());
    registro.copia().escuchar_problemas(repartidor.suscribir());
    avisos::escuchar(eventos, Arc::clone(&repartidor));
    repartidor.marcar_al_dia();
    let carpetas_de_red = ajustes.leer().red;
    let estados_de_red = en_red::EstadosDeRed::nuevos(&carpetas_de_red);
    let servidor =
        abrir_tuberia(&indexador, repartidor, ArchivoAjustes::en(carpeta.clone()), Arc::clone(&estados_de_red))?;
    // Sin esto el servicio sirve igual; solo no ve las USB que se conecten después.
    let unidades = en_vivo::seguir_unidades(&indexador, ArchivoAjustes::en(carpeta), registro)
        .inspect_err(|e| registro.anotar(e))
        .ok();
    let red = en_red::seguir_carpetas(&indexador, carpetas_de_red, estados_de_red, registro);
    registro.anotar(&format!("Listo: {} entradas, escuchando en {TUBERIA}", indexador.indice().len()));
    listo();

    // Se espera sin gastar nada; los mensajes llegan de Windows.
    for orden in ordenes {
        match orden {
            Orden::Parar => break,
            Orden::EntroAlguien => red.iter().for_each(en_red::CarpetasDeRed::intentar),
        }
    }
    servidor.detener();
    drop((unidades, red));
    guardar_al_parar(&indexador, &ajustes, registro);
    Ok(())
}

/// Con lo que eligió el usuario. Si pidió reconstruir, sin el índice guardado.
fn iniciar(ajustes: &ArchivoAjustes, archivo: Option<PathBuf>, registro: &Registro) -> Arranque {
    if ajustes.tomar_releer() {
        if let Some(viejo) = &archivo {
            let _ = std::fs::remove_file(viejo);
        }
        registro.anotar("Se pidió reconstruir: se lee el disco desde cero");
    }
    let elegidos = ajustes.leer();
    let destinos = en_vivo::prendidas(&elegidos.sin_unidades).iter().map(|d| destino(d, TipoFuente::Auto)).collect();
    let opciones = Opciones {
        separador: std::path::MAIN_SEPARATOR,
        archivo,
        cambios_para_guardar: CAMBIOS_PARA_GUARDAR,
        excluidas: elegidos.excluidas,
    };
    Indexador::iniciar(destinos, opciones)
}

fn abrir_tuberia(
    indexador: &Indexador,
    avisos: Arc<Repartidor>,
    ajustes: ArchivoAjustes,
    red: Arc<en_red::EstadosDeRed>,
) -> Result<Servidor, String> {
    let sistema = DelEquipo { indexador: indexador.clone(), red };
    let administrador = DelServicio::nuevo(ajustes, Arc::clone(&avisos), Box::new(sistema));
    let partes = Partes { buscador: Box::new(indexador.clone()), avisos, administrador: Box::new(administrador) };
    Servidor::iniciar(TUBERIA, Arc::new(partes)).map_err(|e| format!("No se pudo abrir la tubería {TUBERIA}: {e}"))
}

/// Si al arrancar se va a releer el disco, guardar sería tiempo perdido.
fn guardar_al_parar(indexador: &Indexador, ajustes: &ArchivoAjustes, registro: &Registro) {
    if ajustes.hay_que_releer() {
        registro.anotar("Detenido para leer el disco otra vez; no se guarda el índice");
        return;
    }
    match indexador.guardar() {
        Ok(Some(bytes)) => registro.anotar(&format!("Detenido; índice guardado ({bytes} bytes)")),
        Ok(None) => registro.anotar("Detenido; el índice guardado ya estaba al día"),
        Err(motivo) => registro.anotar(&format!("Detenido sin guardar: {motivo}")),
    }
}

/// El equipo de verdad: sus unidades, el índice y el administrador de servicios.
struct DelEquipo {
    indexador: Indexador,
    red: Arc<en_red::EstadosDeRed>,
}

impl Sistema for DelEquipo {
    fn unidades(&self) -> Vec<char> {
        todas_las_unidades().iter().filter_map(|u| u.chars().next()).collect()
    }

    fn entradas(&self) -> u64 {
        self.indexador.indice().len() as u64
    }

    fn red(&self) -> Vec<flashfind_protocolo::CarpetaRed> {
        self.red.ver()
    }

    /// Lanza `flashfind-servicio reiniciar` aparte: detiene este proceso y lo
    /// vuelve a arrancar. Sigue vivo aunque este se cierre.
    fn reiniciar(&self) -> std::io::Result<()> {
        use std::os::windows::process::CommandExt;
        const APARTE_Y_SIN_VENTANA: u32 = 0x0000_0008 | 0x0800_0000; // DETACHED_PROCESS | CREATE_NO_WINDOW
        let programa = std::env::current_exe()?;
        std::process::Command::new(programa).arg("reiniciar").creation_flags(APARTE_Y_SIN_VENTANA).spawn().map(drop)
    }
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
