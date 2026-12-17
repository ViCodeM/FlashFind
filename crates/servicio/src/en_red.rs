//! Las carpetas de red elegidas en Configuración › Índice. El servicio no
//! tiene las credenciales de nadie: se leen como el usuario frente al
//! equipo, así que se intenta al arrancar, cuando alguien entra y cuando
//! cambia la red (nunca cada tantos segundos). Una que ya se vigila no se
//! vuelve a leer.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use flashfind_indexador::Indexador;
use flashfind_plataforma::red::{destino_de_red, esperar_cambio_de_red};
use flashfind_plataforma::usuario::para_la_red;
use flashfind_protocolo::{CarpetaRed, EstadoRed};

use crate::registro::Registro;

/// Mientras viva se siguen las carpetas; `intentar` pide otra vuelta.
pub struct CarpetasDeRed {
    avisar: Sender<()>,
}

impl CarpetasDeRed {
    /// Alguien entró al equipo: quizá ahora sí se pueden leer.
    pub fn intentar(&self) {
        let _ = self.avisar.send(());
    }
}

/// Cómo le fue a cada carpeta en su último intento, para mostrarlo en
/// Configuración › Índice (sin esto, el motivo solo quedaba en el registro).
#[derive(Default)]
pub struct EstadosDeRed(Mutex<Vec<CarpetaRed>>);

impl EstadosDeRed {
    /// Todas esperando su primer intento.
    pub fn nuevos(rutas: &[String]) -> Arc<Self> {
        let carpetas = rutas.iter().map(|r| CarpetaRed { ruta: r.clone(), estado: EstadoRed::Esperando }).collect();
        Arc::new(Self(Mutex::new(carpetas)))
    }

    pub fn ver(&self) -> Vec<CarpetaRed> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn poner(&self, ruta: &str, estado: EstadoRed) {
        let mut carpetas = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = carpetas.iter_mut().find(|c| c.ruta == ruta) {
            c.estado = estado;
        }
    }
}

/// `None` si no hay carpetas de red elegidas (no se gasta ni un hilo).
pub fn seguir_carpetas(
    indexador: &Indexador,
    rutas: Vec<String>,
    estados: Arc<EstadosDeRed>,
    registro: &Registro,
) -> Option<CarpetasDeRed> {
    if rutas.is_empty() {
        return None;
    }
    let (avisar, avisos) = channel();
    let _ = avisar.send(());
    let al_cambiar = avisar.clone();
    let (indexador, anotar) = (indexador.clone(), registro.copia());
    let arrancados = std::thread::Builder::new()
        .name("red: cambios".into())
        .spawn(move || while esperar_cambio_de_red().is_ok() && al_cambiar.send(()).is_ok() {})
        .and_then(|_| {
            std::thread::Builder::new()
                .name("red".into())
                .spawn(move || atender(&avisos, &indexador, &rutas, &estados, &anotar))
        });
    if let Err(e) = arrancados {
        registro.anotar(&format!("No se siguen las carpetas de red: {e}"));
        return None;
    }
    Some(CarpetasDeRed { avisar })
}

fn atender(
    avisos: &Receiver<()>,
    indexador: &Indexador,
    rutas: &[String],
    estados: &EstadosDeRed,
    registro: &Registro,
) {
    while avisos.recv().is_ok() {
        // Varios avisos juntos (la red suele avisar en ráfaga) son una sola vuelta.
        while avisos.try_recv().is_ok() {}
        conectar(indexador, rutas, estados, registro);
    }
}

fn conectar(indexador: &Indexador, rutas: &[String], estados: &EstadosDeRed, registro: &Registro) {
    // Como servicio y sin nadie frente al equipo, se espera a que alguien entre.
    let Ok(usuario) = para_la_red() else { return };
    for ruta in rutas {
        // Ya se vigila: su estado sigue como quedó.
        let Some(carga) = indexador.agregar(destino_de_red(ruta, usuario.clone())) else { continue };
        let estado = match carga.fuente {
            Some(_) => {
                registro.anotar(&format!(
                    "{ruta}: {} entradas leídas en {} ms",
                    carga.entradas,
                    carga.duracion.as_millis()
                ));
                EstadoRed::Leida(carga.entradas as u64)
            }
            None => {
                registro.anotar(&format!("{ruta}: no se pudo leer ({})", carga.avisos.join("; ")));
                EstadoRed::NoSePudo(explicar(&carga.avisos))
            }
        };
        estados.poner(ruta, estado);
    }
}

/// El motivo en palabras para el usuario, según el código de Windows.
fn explicar(avisos: &[String]) -> String {
    let codigo = avisos.iter().rev().find_map(|a| codigo_de(a));
    match codigo {
        Some(1326 | 1327 | 1330 | 1331 | 86) => {
            "El servidor no aceptó tu usuario o contraseña. Ábrela una vez en el Explorador y marca «Recordar».".into()
        }
        Some(67) => "El servidor no la deja ver: revisa que exista y ábrela una vez en el Explorador.".into(),
        Some(5) => "Tu usuario no tiene permiso para leer esta carpeta.".into(),
        Some(53 | 64 | 121 | 1231 | 1232 | 1311) => "El servidor no responde: revisa que esté encendido.".into(),
        Some(1219) => "Ya hay otra conexión a ese servidor con otro usuario.".into(),
        _ => avisos.last().cloned().unwrap_or_else(|| "No se pudo leer.".into()),
    }
}

/// `… (os error 1326)` → 1326.
fn codigo_de(aviso: &str) -> Option<i32> {
    let (_, resto) = aviso.rsplit_once("(os error ")?;
    resto.split(')').next()?.parse().ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_motivo_se_dice_claro() {
        let de = |aviso: &str| explicar(&[aviso.to_string()]);
        assert!(de(r"red: no se pudo abrir \\s\x\: El nombre de usuario… (os error 1326)").contains("contraseña"));
        assert!(de("… (os error 1231)").contains("no responde"));
        assert!(de("… (os error 67)").contains("Explorador"));
        assert_eq!(de("otra cosa"), "otra cosa");
        assert_eq!(explicar(&[]), "No se pudo leer.");
    }

    #[test]
    fn cada_carpeta_guarda_su_ultimo_estado() {
        let estados = EstadosDeRed::nuevos(&[r"\\s\a".into(), r"\\s\b".into()]);
        estados.poner(r"\\s\b", EstadoRed::Leida(7));
        estados.poner(r"\\s\otra", EstadoRed::Leida(1));
        let vistos = estados.ver();
        assert_eq!(vistos.len(), 2);
        assert_eq!(vistos[0].estado, EstadoRed::Esperando);
        assert_eq!(vistos[1].estado, EstadoRed::Leida(7));
    }
}
