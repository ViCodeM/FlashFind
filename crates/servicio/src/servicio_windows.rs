//! El enlace con el administrador de servicios de Windows: avisar que se
//! arranca, que ya está listo y atender la orden de parar.

use std::ffi::OsString;
use std::sync::mpsc::channel;
use std::time::Duration;

use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
    SessionChangeReason,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult, ServiceStatusHandle};
use windows_service::{define_windows_service, service_dispatcher};

use flashfind_servicio::registro::Registro;
use flashfind_servicio::trabajo::{Orden, trabajar};

pub const NOMBRE: &str = "FlashFind";
/// Lo que Windows espera, como mucho, a que el servicio quede listo: la
/// primera vez lee la MFT de todas las unidades.
const ESPERA_AL_ARRANCAR: Duration = Duration::from_secs(120);

define_windows_service!(entrada_del_servicio, correr_servicio);

/// Le entrega el control a Windows; vuelve cuando el servicio se detiene.
pub fn despachar() -> windows_service::Result<()> {
    service_dispatcher::start(NOMBRE, entrada_del_servicio)
}

fn correr_servicio(_argumentos: Vec<OsString>) {
    let registro = flashfind_servicio::bitacora();
    if let Err(e) = correr(&registro) {
        registro.anotar(&format!("El servicio no pudo correr: {e}"));
    }
}

fn correr(registro: &Registro) -> Result<(), String> {
    let (parar, al_parar) = channel();
    let al_recibir = move |orden| match orden {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = parar.send(Orden::Parar);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::SessionChange(cambio) => {
            if matches!(cambio.reason, SessionChangeReason::SessionLogon | SessionChangeReason::ConsoleConnect) {
                let _ = parar.send(Orden::EntroAlguien);
            }
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let estado = service_control_handler::register(NOMBRE, al_recibir).map_err(|e| e.to_string())?;
    avisar(&estado, ServiceState::StartPending, ESPERA_AL_ARRANCAR)?;
    let resultado = trabajar(&al_parar, registro, || {
        if let Err(e) = avisar(&estado, ServiceState::Running, Duration::ZERO) {
            registro.anotar(&e);
        }
    });
    // Un código «específico del servicio», aunque sea 0, Windows lo toma como
    // fallo y lo reinicia: al terminar bien va `Win32(0)`.
    let salida = if resultado.is_ok() { ServiceExitCode::Win32(0) } else { ServiceExitCode::ServiceSpecific(1) };
    let detenido = ServiceStatus { exit_code: salida, ..estado_de(ServiceState::Stopped) };
    estado.set_service_status(detenido).map_err(|e| e.to_string())?;
    resultado
}

fn avisar(estado: &ServiceStatusHandle, cual: ServiceState, espera: Duration) -> Result<(), String> {
    estado.set_service_status(ServiceStatus { wait_hint: espera, ..estado_de(cual) }).map_err(|e| e.to_string())
}

fn estado_de(cual: ServiceState) -> ServiceStatus {
    let acepta = if cual == ServiceState::Running {
        ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN | ServiceControlAccept::SESSION_CHANGE
    } else {
        ServiceControlAccept::empty()
    };
    ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: cual,
        controls_accepted: acepta,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::ZERO,
        process_id: None,
    }
}
