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

/// Lo detiene (espera a que pare) y lo arranca otra vez.
pub fn reiniciar() -> Resultado {
    let gestor = gestor(ServiceManagerAccess::CONNECT)?;
    let acceso = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::START;
    let servicio = gestor.open_service(NOMBRE, acceso).map_err(|e| format!("El servicio no está instalado: {e}"))?;
    detener_y_esperar(&servicio)?;
    servicio.start::<&str>(&[]).map_err(|e| format!("Se detuvo pero no arrancó: {e}"))?;
    Ok(format!("Servicio {NOMBRE} reiniciado"))
}

/// Qué se borra al desinstalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alcance {
    /// El servicio, su índice y la carpeta del programa (a mano).
    Todo,
    /// El servicio y su índice; la carpeta la borra el desinstalador.
    SoloServicio,
}

/// Detiene y quita el servicio y su índice guardado; con `Todo`, también el programa.
pub fn desinstalar(alcance: Alcance) -> Resultado {
    let gestor = gestor(ServiceManagerAccess::CONNECT)?;
    let acceso = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE;
    let servicio = gestor.open_service(NOMBRE, acceso).map_err(|e| format!("El servicio no está instalado: {e}"))?;
    detener_y_esperar(&servicio)?;
    servicio.delete().map_err(|e| format!("No se pudo quitar el servicio: {e}"))?;
    drop(servicio);
    let mut quitado = vec![format!("Servicio {NOMBRE} quitado")];
    let programa = carpeta_del_programa().filter(|_| alcance == Alcance::Todo);
    quitado.extend([programa, datos_del_servicio()].into_iter().flatten().filter_map(|c| borrar(&c)));
    Ok(quitado.join("; "))
}

/// Borra la carpeta y dice qué pasó (`None` si no existía). Si este mismo
/// programa está dentro, no puede borrarse mientras corre: se deja para el
/// próximo reinicio.
fn borrar(carpeta: &Path) -> Option<String> {
    let actual = std::env::current_exe().ok();
    if let Some(actual) = actual.filter(|a| mismo_archivo(a.parent().unwrap_or(a), carpeta)) {
        let resultado = std::fs::read_dir(carpeta)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|ruta| !mismo_archivo(ruta, &actual))
            .try_for_each(|ruta| std::fs::remove_file(&ruta))
            .and_then(|()| apartar_para_borrar(&actual))
            .and_then(|()| borrar_al_reiniciar(carpeta));
        return Some(match resultado {
            Ok(()) => format!("{} se borra al reiniciar Windows (este programa corre desde ahí)", carpeta.display()),
            Err(e) => format!("no se pudo borrar {} ({e})", carpeta.display()),
        });
    }
    match std::fs::remove_dir_all(carpeta) {
        Ok(()) => Some(format!("borrado {}", carpeta.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("no se pudo borrar {} ({e})", carpeta.display())),
    }
}

/// Un programa que corre se puede renombrar aunque no borrar: se aparta con
/// otro nombre y se borra al reiniciar. Así, si se vuelve a instalar antes,
/// el programa nuevo (con su nombre de siempre) no se pierde.
fn apartar_para_borrar(programa: &Path) -> std::io::Result<()> {
    let apartado = programa.with_extension(format!("borrar-{}.exe", std::process::id()));
    std::fs::rename(programa, &apartado)?;
    borrar_al_reiniciar(&apartado)
}

/// Le pide a Windows borrarlo al arrancar la próxima vez (una carpeta, solo si ya está vacía).
fn borrar_al_reiniciar(ruta: &Path) -> std::io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    let ancho: Vec<u16> = ruta.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    // SAFETY: la ruta termina en cero y vive durante la llamada; sin destino
    // (nulo) significa «borrar».
    let ok = unsafe { MoveFileExW(ancho.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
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
