//! Instalar, actualizar y quitar el servicio. Necesita administrador.
//!
//! El programa se copia a `%ProgramFiles%\FlashFind`: un servicio que corre
//! como sistema nunca debe ejecutarse desde una carpeta donde un usuario
//! normal pueda cambiar el archivo.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_service::service::{
    Service, ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl, ServiceFailureActions,
    ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState, ServiceType,
};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use crate::servicio_windows::NOMBRE;

const DESCRIPCION: &str = "Indexa los archivos de todas las unidades y contesta las búsquedas de FlashFind. \
Desarrollado por Ing. Víctor Maldonado.";
const ARGUMENTO_DE_SERVICIO: &str = "correr";
/// Lo que se espera a que el servicio se detenga antes de darse por vencido.
const ESPERA_AL_DETENER: Duration = Duration::from_secs(60);
const PASO_DE_ESPERA: Duration = Duration::from_millis(250);

type Resultado = Result<String, String>;

/// Instala el servicio o, si ya estaba, lo actualiza con este programa. Lo deja corriendo.
pub fn instalar() -> Resultado {
    let gestor = gestor(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let acceso =
        ServiceAccess::QUERY_STATUS | ServiceAccess::START | ServiceAccess::STOP | ServiceAccess::CHANGE_CONFIG;
    let existente = gestor.open_service(NOMBRE, acceso).ok();
    if let Some(servicio) = &existente {
        detener_y_esperar(servicio)?;
    }
    let programa = copiar_programa()?;
    let info = informacion(programa.clone());
    let servicio = match existente {
        Some(servicio) => {
            servicio.change_config(&info).map_err(|e| format!("No se pudo actualizar el servicio: {e}"))?;
            servicio
        }
        None => gestor.create_service(&info, acceso).map_err(|e| format!("No se pudo crear el servicio: {e}"))?,
    };
    configurar(&servicio)?;
    servicio.start::<&str>(&[]).map_err(|e| format!("Se instaló pero no arrancó: {e}"))?;
    Ok(format!("Servicio {NOMBRE} instalado y corriendo desde {}", programa.display()))
}

/// Detiene y quita el servicio, su programa y su índice guardado.
pub fn desinstalar() -> Resultado {
    let gestor = gestor(ServiceManagerAccess::CONNECT)?;
    let acceso = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE;
    let servicio = gestor.open_service(NOMBRE, acceso).map_err(|e| format!("El servicio no está instalado: {e}"))?;
    detener_y_esperar(&servicio)?;
    servicio.delete().map_err(|e| format!("No se pudo quitar el servicio: {e}"))?;
    drop(servicio);
    let mut quitado = vec![format!("Servicio {NOMBRE} quitado")];
    for carpeta in [carpeta_del_programa(), datos_del_servicio()].into_iter().flatten() {
        match std::fs::remove_dir_all(&carpeta) {
            Ok(()) => quitado.push(format!("borrado {}", carpeta.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => quitado.push(format!("no se pudo borrar {} ({e})", carpeta.display())),
        }
    }
    Ok(quitado.join("; "))
}

fn gestor(acceso: ServiceManagerAccess) -> Result<ServiceManager, String> {
    ServiceManager::local_computer(None::<&str>, acceso)
        .map_err(|e| format!("No se pudo abrir el administrador de servicios (¿como administrador?): {e}"))
}

fn informacion(programa: PathBuf) -> ServiceInfo {
    ServiceInfo {
        name: OsString::from(NOMBRE),
        display_name: OsString::from("FlashFind"),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: programa,
        launch_arguments: vec![OsString::from(ARGUMENTO_DE_SERVICIO)],
        dependencies: vec![],
        // Sin cuenta: corre como el sistema, lo único que puede leer la MFT.
        account_name: None,
        account_password: None,
    }
}

/// Descripción y qué hacer si se cae: reiniciarlo a los 5 s, hasta tres veces al día.
fn configurar(servicio: &Service) -> Result<(), String> {
    servicio.set_description(DESCRIPCION).map_err(|e| format!("No se pudo poner la descripción: {e}"))?;
    let reiniciar = ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(5) };
    let si_falla = ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(24 * 3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![reiniciar; 3]),
    };
    servicio.update_failure_actions(si_falla).map_err(|e| format!("No se pudo configurar el reinicio: {e}"))
}

/// Pide parar y espera a que Windows diga que paró (guardar el índice toma
/// un momento). Si ya estaba detenido, no hace nada.
fn detener_y_esperar(servicio: &Service) -> Result<(), String> {
    let estado = || servicio.query_status().map(|s| s.current_state).map_err(|e| e.to_string());
    if estado()? == ServiceState::Stopped {
        return Ok(());
    }
    servicio.stop().map_err(|e| format!("No se pudo detener el servicio: {e}"))?;
    let inicio = Instant::now();
    while estado()? != ServiceState::Stopped {
        if inicio.elapsed() > ESPERA_AL_DETENER {
            return Err("El servicio no se detuvo a tiempo".into());
        }
        std::thread::sleep(PASO_DE_ESPERA);
    }
    Ok(())
}

fn copiar_programa() -> Result<PathBuf, String> {
    let actual = std::env::current_exe().map_err(|e| format!("No se sabe dónde está este programa: {e}"))?;
    let carpeta = carpeta_del_programa().ok_or("No está definida %ProgramFiles%")?;
    let destino = carpeta.join(actual.file_name().unwrap_or_else(|| "flashfind-servicio.exe".as_ref()));
    if mismo_archivo(&actual, &destino) {
        return Ok(destino);
    }
    std::fs::create_dir_all(&carpeta).map_err(|e| format!("No se pudo crear {}: {e}", carpeta.display()))?;
    std::fs::copy(&actual, &destino).map_err(|e| format!("No se pudo copiar a {}: {e}", destino.display()))?;
    Ok(destino)
}

fn mismo_archivo(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

fn carpeta_del_programa() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("ProgramFiles")?).join("FlashFind"))
}

fn datos_del_servicio() -> Option<PathBuf> {
    flashfind_plataforma::rutas::indice_del_servicio()?.parent().map(Path::to_path_buf)
}
