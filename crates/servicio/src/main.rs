//! `flashfind-servicio`: el servicio de Windows de FlashFind.
//!
//! - `instalar`: lo instala (o actualiza) y lo arranca. Como administrador.
//! - `desinstalar`: lo detiene y lo quita con su índice y el programa. Como
//!   administrador. Con `--solo-servicio` deja el programa (lo usa el
//!   desinstalador, que borra la carpeta él mismo).
//! - `reiniciar`: lo detiene y lo arranca otra vez. Lo usa el propio
//!   servicio al cambiar qué se indexa.
//! - `consola`: corre igual que el servicio pero en esta ventana, hasta Enter.
//! - `correr`: lo usa Windows para arrancarlo; no se llama a mano.

#[cfg(windows)]
mod instalacion;
#[cfg(windows)]
mod servicio_windows;

use std::process::ExitCode;

const USO: &str = "Uso: flashfind-servicio instalar | desinstalar [--solo-servicio] | reiniciar | consola";

#[cfg(windows)]
fn main() -> ExitCode {
    let orden = std::env::args().nth(1).unwrap_or_default();
    let resultado = match orden.as_str() {
        "instalar" => instalacion::instalar(),
        "desinstalar" => instalacion::desinstalar(alcance_de(std::env::args().nth(2).as_deref())),
        "reiniciar" => instalacion::reiniciar(),
        "consola" => consola(),
        "correr" => servicio_windows::despachar()
            .map(|()| String::new())
            .map_err(|e| format!("Esto lo arranca Windows como servicio: {e}")),
        _ => Err(format!("{USO}\n{}", flashfind_dominio::CREDITO)),
    };
    match resultado {
        Ok(texto) if texto.is_empty() => ExitCode::SUCCESS,
        Ok(texto) => {
            println!("{texto}");
            ExitCode::SUCCESS
        }
        Err(texto) => {
            eprintln!("{texto}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn alcance_de(opcion: Option<&str>) -> instalacion::Alcance {
    if opcion == Some("--solo-servicio") { instalacion::Alcance::SoloServicio } else { instalacion::Alcance::Todo }
}

/// Para probar sin instalar: lo mismo que el servicio, en primer plano.
#[cfg(windows)]
fn consola() -> Result<String, String> {
    use flashfind_servicio::registro::Registro;

    let (parar, al_parar) = std::sync::mpsc::channel();
    let registro = Registro::en_consola();
    let esperar_enter = move || {
        println!("Pulsa Enter para detenerlo.");
        let _ = std::io::stdin().read_line(&mut String::new());
        let _ = parar.send(flashfind_servicio::trabajo::Orden::Parar);
    };
    flashfind_servicio::trabajo::trabajar(&al_parar, &registro, || {
        std::thread::spawn(esperar_enter);
    })?;
    Ok(String::new())
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("El servicio de Linux (systemd) llega en la Fase 4. {USO}");
    ExitCode::FAILURE
}
