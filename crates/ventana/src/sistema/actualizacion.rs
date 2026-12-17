//! Las versiones nuevas de FlashFind, desde sus publicaciones en GitHub.
//! Se pregunta al abrir y cada 12 horas. El instalador se descarga en
//! `%LOCALAPPDATA%\FlashFind\actualizacion` y se comprueba con la huella
//! SHA-256 que publica GitHub antes de abrirlo: si no coincide, se borra.
//! Instalar en Archivos de programa pide permiso de administrador: Windows
//! lo pregunta una vez y el instalador corre sin ventanas, cierra FlashFind,
//! lo reemplaza y lo vuelve a abrir.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// Dónde se publican las versiones.
const ULTIMA: &str = "https://api.github.com/repos/VicCodeM/FlashFind/releases/latest";

/// Cada cuánto se vuelve a preguntar.
pub const CADA: Duration = Duration::from_secs(12 * 60 * 60);

/// Lo más que puede pesar un instalador (el de hoy pesa unos 45 MB).
const TOPE_INSTALADOR: u64 = 300 * 1024 * 1024;

/// La versión que corre.
pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");

/// Una versión publicada más nueva que la que corre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nueva {
    pub version: String,
    pub nombre: String,
    pub url: String,
    /// En hexadecimal, en minúsculas.
    pub sha256: String,
}

/// Pregunta a GitHub. `Ok(None)` si ya se tiene la última.
pub fn buscar() -> Result<Option<Nueva>, String> {
    Ok(elegir(&ultima_publicada()?, ACTUAL))
}

fn ultima_publicada() -> Result<serde_json::Value, String> {
    let texto = agente()
        .get(ULTIMA)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("No se pudo preguntar por versiones nuevas: {e}"))?
        .into_body()
        .read_to_string()
        .map_err(|e| format!("No se pudo leer la respuesta de GitHub: {e}"))?;
    serde_json::from_str(&texto).map_err(|_| "GitHub contestó algo raro.".to_string())
}

/// De la publicación, el instalador si es más nuevo que `actual`.
fn elegir(json: &serde_json::Value, actual: &str) -> Option<Nueva> {
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if !mas_nueva(&version, actual) {
        return None;
    }
    let esperado = format!("FlashFind-{version}-instalar.exe");
    let archivo = json["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(esperado.as_str()))?;
    // Sin huella no se instala: no habría cómo comprobar lo que llegó.
    let sha256 = archivo["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let url = archivo["browser_download_url"].as_str()?.to_string();
    let valida = sha256.len() == 64 && sha256.chars().all(|c| c.is_ascii_hexdigit());
    (valida && url.starts_with("https://github.com/")).then_some(Nueva { version, nombre: esperado, url, sha256 })
}

/// `0.4.0` es más nueva que `0.3.10`. Lo que no sea número cuenta como 0.
fn mas_nueva(nueva: &str, actual: &str) -> bool {
    let partes = |v: &str| v.split(['.', '-']).take(3).map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    partes(nueva) > partes(actual)
}

/// Descarga el instalador y lo comprueba. Si ya estaba bajado y está bien,
/// no lo vuelve a bajar. Deja solo ese en la carpeta.
pub fn descargar(nueva: &Nueva) -> Result<PathBuf, String> {
    let carpeta = carpeta().ok_or("No se encontró la carpeta de datos del usuario.")?;
    std::fs::create_dir_all(&carpeta).map_err(|e| format!("No se pudo preparar la descarga: {e}"))?;
    let destino = carpeta.join(&nueva.nombre);
    if huella(&destino).as_deref() == Some(nueva.sha256.as_str()) {
        return Ok(destino);
    }
    limpiar(&carpeta, None);
    let parcial = carpeta.join(format!("{}.parcial", nueva.nombre));
    let resultado = bajar(&nueva.url, &parcial);
    let bien = resultado.as_ref().is_ok_and(|h| *h == nueva.sha256);
    if !bien {
        let _ = std::fs::remove_file(&parcial);
        return Err(match resultado {
            Err(e) => e,
            Ok(_) => "La descarga no coincide con la publicada; se borró.".into(),
        });
    }
    std::fs::rename(&parcial, &destino).map_err(|e| format!("No se pudo guardar el instalador: {e}"))?;
    Ok(destino)
}

/// Baja el archivo y devuelve su huella.
fn bajar(url: &str, destino: &Path) -> Result<String, String> {
    let respuesta = agente().get(url).call().map_err(|e| format!("No se pudo descargar la versión nueva: {e}"))?;
    let mut lector = respuesta.into_body().into_with_config().limit(TOPE_INSTALADOR).reader();
    let mut archivo = std::fs::File::create(destino).map_err(|e| format!("No se pudo guardar el instalador: {e}"))?;
    let mut sha = Sha256::new();
    let mut bloque = vec![0; 64 * 1024];
    loop {
        let n = lector.read(&mut bloque).map_err(|e| format!("Se cortó la descarga: {e}"))?;
        if n == 0 {
            break;
        }
        sha.update(&bloque[..n]);
        archivo.write_all(&bloque[..n]).map_err(|e| format!("No se pudo guardar el instalador: {e}"))?;
    }
    archivo.sync_all().map_err(|e| format!("No se pudo guardar el instalador: {e}"))?;
    Ok(hex(&sha.finalize()))
}

/// La huella de un archivo ya bajado.
fn huella(ruta: &Path) -> Option<String> {
    let mut archivo = std::fs::File::open(ruta).ok()?;
    let mut sha = Sha256::new();
    std::io::copy(&mut archivo, &mut sha).ok()?;
    Some(hex(&sha.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Borra las descargas que sobran (todas menos `deja`).
pub fn limpiar(carpeta: &Path, deja: Option<&Path>) {
    let Ok(entradas) = std::fs::read_dir(carpeta) else { return };
    for e in entradas.flatten() {
        if Some(e.path().as_path()) != deja {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// `%LOCALAPPDATA%\FlashFind\actualizacion`.
pub fn carpeta() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("FlashFind").join("actualizacion"))
}

fn agente() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(15 * 60)))
        .user_agent(format!("FlashFind/{ACTUAL}"))
        .build()
        .into()
}

/// Abre el instalador sin ventanas, con permiso de administrador (Windows
/// lo pregunta). Va en otro hilo: la pregunta de Windows espera al usuario.
#[cfg(windows)]
pub fn instalar(instalador: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let ancho = |t: &std::ffi::OsStr| t.encode_wide().chain([0]).collect::<Vec<u16>>();
    let verbo = ancho("runas".as_ref());
    let archivo = ancho(instalador.as_os_str());
    let parametros = ancho("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /REABRIR=1".as_ref());
    // SAFETY: la estructura vive mientras dura la llamada y los textos terminan en 0.
    let abierto = unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOASYNC;
        info.lpVerb = verbo.as_ptr();
        info.lpFile = archivo.as_ptr();
        info.lpParameters = parametros.as_ptr();
        info.nShow = SW_HIDE;
        ShellExecuteExW(&mut info)
    };
    if abierto != 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    // 1223: en la pregunta de Windows se eligió «No».
    Err(if error.raw_os_error() == Some(1223) {
        "No se dio permiso para instalar la versión nueva.".into()
    } else {
        format!("No se pudo abrir el instalador: {error}")
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn publicacion(tag: &str, nombre: &str, digest: &str) -> serde_json::Value {
        serde_json::json!({
            "tag_name": tag,
            "assets": [{
                "name": nombre,
                "digest": digest,
                "browser_download_url": format!("https://github.com/VicCodeM/FlashFind/releases/download/{tag}/{nombre}"),
            }]
        })
    }

    const HUELLA: &str = "sha256:E919FC216059E211B2058A842638B5A65F9947A099BAE10F5B4405A1942865FD";

    #[test]
    fn compara_versiones_por_numero() {
        assert!(mas_nueva("0.4.0", "0.3.10"));
        assert!(mas_nueva("0.10.0", "0.9.9"));
        assert!(mas_nueva("1.0.0", "0.99.0"));
        assert!(!mas_nueva("0.3.3", "0.3.3"));
        assert!(!mas_nueva("0.3.2", "0.3.3"), "nunca baja de versión");
    }

    #[test]
    fn elige_el_instalador_con_su_huella() {
        let n = elegir(&publicacion("v0.4.0", "FlashFind-0.4.0-instalar.exe", HUELLA), "0.3.3").unwrap();
        assert_eq!(n.version, "0.4.0");
        assert_eq!(n.sha256, HUELLA.trim_start_matches("sha256:").to_lowercase());
        assert!(elegir(&publicacion("v0.3.3", "FlashFind-0.3.3-instalar.exe", HUELLA), "0.3.3").is_none(), "al día");
    }

    #[test]
    fn sin_huella_o_con_otro_nombre_no_se_instala() {
        assert!(elegir(&publicacion("v0.4.0", "FlashFind-0.4.0-instalar.exe", ""), "0.3.3").is_none());
        assert!(elegir(&publicacion("v0.4.0", "FlashFind-0.4.0-instalar.exe", "sha256:abc"), "0.3.3").is_none());
        assert!(elegir(&publicacion("v0.4.0", "otro.exe", HUELLA), "0.3.3").is_none());
    }

    /// Pregunta de verdad a GitHub: `cargo test -- --ignored github`.
    #[test]
    #[ignore = "usa la red"]
    fn github_contesta() {
        let publicada = ultima_publicada().unwrap();
        let n = elegir(&publicada, "0.0.1").expect("la última publicada trae su instalador con huella");
        println!("{n:?}");
        assert!(buscar().is_ok());
        let dir = tempfile::tempdir().unwrap();
        let destino = dir.path().join(&n.nombre);
        assert_eq!(bajar(&n.url, &destino).unwrap(), n.sha256, "lo bajado coincide con la huella publicada");
    }

    #[test]
    fn la_huella_de_un_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("x.bin");
        std::fs::write(&ruta, b"abc").unwrap();
        assert_eq!(huella(&ruta).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
