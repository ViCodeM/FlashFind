//! Las carpetas de red elegidas en Configuración › Índice. El servicio no
//! tiene las credenciales de nadie: se leen como el usuario frente al
//! equipo, así que se intenta al arrancar, cuando alguien entra y cuando
//! cambia la red (nunca cada tantos segundos). Una que ya se vigila no se
//! vuelve a leer.

use std::sync::mpsc::{Receiver, Sender, channel};

use flashfind_indexador::Indexador;
use flashfind_plataforma::red::{destino_de_red, esperar_cambio_de_red};
use flashfind_plataforma::usuario::para_la_red;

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

/// `None` si no hay carpetas de red elegidas (no se gasta ni un hilo).
pub fn seguir_carpetas(indexador: &Indexador, rutas: Vec<String>, registro: &Registro) -> Option<CarpetasDeRed> {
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
            std::thread::Builder::new().name("red".into()).spawn(move || atender(&avisos, &indexador, &rutas, &anotar))
        });
    if let Err(e) = arrancados {
        registro.anotar(&format!("No se siguen las carpetas de red: {e}"));
        return None;
    }
    Some(CarpetasDeRed { avisar })
}

fn atender(avisos: &Receiver<()>, indexador: &Indexador, rutas: &[String], registro: &Registro) {
    while avisos.recv().is_ok() {
        // Varios avisos juntos (la red suele avisar en ráfaga) son una sola vuelta.
        while avisos.try_recv().is_ok() {}
        conectar(indexador, rutas, registro);
    }
}

fn conectar(indexador: &Indexador, rutas: &[String], registro: &Registro) {
    // Como servicio y sin nadie frente al equipo, se espera a que alguien entre.
    let Ok(usuario) = para_la_red() else { return };
    for ruta in rutas {
        let Some(carga) = indexador.agregar(destino_de_red(ruta, usuario.clone())) else { continue };
        registro.anotar(&match carga.fuente {
            Some(_) => format!("{ruta}: {} entradas leídas en {} ms", carga.entradas, carga.duracion.as_millis()),
            None => format!("{ruta}: no se pudo leer ({})", carga.avisos.join("; ")),
        });
    }
}
