//! La parte de Windows: escuchar los avisos y aplicar cada uno.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use flashfind_indexador::Indexador;
use flashfind_plataforma::expulsion::{Novedad, Vigia};
use flashfind_plataforma::{TipoFuente, destino, todas_las_unidades};

use super::diferencias;
use crate::ajustes::ArchivoAjustes;
use crate::registro::Registro;

/// Un volumen recién llegado tarda un poco en tener letra: se mira otra
/// vez unas cuantas veces, solo tras un aviso (nunca cada tantos segundos).
const INTENTOS_AL_LLEGAR: u32 = 6;
const PAUSA_AL_LLEGAR: Duration = Duration::from_millis(500);

struct EnVivo {
    indexador: Indexador,
    ajustes: ArchivoAjustes,
    registro: Registro,
    vigia: Arc<Vigia>,
}

/// Empieza a escuchar. Lo devuelto debe vivir mientras corra el servicio.
pub fn seguir_unidades(
    indexador: &Indexador,
    ajustes: ArchivoAjustes,
    registro: &Registro,
) -> Result<Arc<Vigia>, String> {
    let (enviar, recibir) = channel();
    let (para_soltar, anotar) = (indexador.clone(), registro.copia());
    let vigia = Vigia::nueva(move |novedad| match novedad {
        // Tiene que ser aquí mismo: Windows espera a que se suelte.
        Novedad::Expulsando(letra) => soltar(&para_soltar, letra, &anotar),
        otra => {
            let _ = enviar.send(otra);
        }
    })
    .map(Arc::new)
    .map_err(|e| format!("No se escuchan las unidades que se conectan: {e}"))?;
    let en_vivo =
        EnVivo { indexador: indexador.clone(), ajustes, registro: registro.copia(), vigia: Arc::clone(&vigia) };
    en_vivo.indexador.vigiladas().iter().for_each(|u| en_vivo.seguir(u));
    std::thread::Builder::new()
        .name("unidades".into())
        .spawn(move || en_vivo.atender(&recibir))
        .map_err(|e| format!("No se escuchan las unidades que se conectan: {e}"))?;
    Ok(vigia)
}

fn soltar(indexador: &Indexador, letra: char, registro: &Registro) {
    if indexador.quitar(&format!("{letra}:")) {
        registro.anotar(&format!("{letra}: se va a expulsar; se soltó"));
    }
}

impl EnVivo {
    fn atender(&self, novedades: &Receiver<Novedad>) {
        novedades.iter().for_each(|novedad| self.atender_una(novedad));
    }

    fn atender_una(&self, novedad: Novedad) {
        match novedad {
            Novedad::Cambiaron => self.al_cambiar(),
            Novedad::NoSeExpulso(letra) => {
                self.al_cambiar_desde(Some(letra));
            }
            Novedad::Quitada(letra) => {
                soltar(&self.indexador, letra, &self.registro);
                self.vigia.olvidar(letra);
            }
            Novedad::Expulsando(_) => {}
        }
    }

    /// Llegó o se fue algo: si aún no hay letra nueva, se espera un poco.
    fn al_cambiar(&self) {
        for _ in 0..INTENTOS_AL_LLEGAR {
            if self.al_cambiar_desde(None) {
                return;
            }
            std::thread::sleep(PAUSA_AL_LLEGAR);
        }
    }

    /// Deja vigilado lo conectado (menos lo apagado). `true` si cambió algo.
    fn al_cambiar_desde(&self, sigue_conectada: Option<char>) -> bool {
        if let Some(letra) = sigue_conectada {
            self.registro.anotar(&format!("{letra}: no se expulsó; se vuelve a vigilar"));
        }
        let (agregar, quitar) = diferencias(&self.conectadas(), &self.indexador.vigiladas());
        for unidad in &quitar {
            let letra = unidad.chars().next().unwrap_or_default();
            soltar(&self.indexador, letra, &self.registro);
            self.vigia.olvidar(letra);
        }
        for unidad in &agregar {
            self.agregar(unidad);
        }
        !(agregar.is_empty() && quitar.is_empty())
    }

    fn agregar(&self, unidad: &str) {
        let Some(carga) = self.indexador.agregar(destino(unidad, TipoFuente::Auto)) else { return };
        let texto = match carga.fuente {
            Some(fuente) => format!(
                "{unidad}: conectada; {} entradas leídas por {fuente} en {} ms",
                carga.entradas,
                carga.duracion.as_millis()
            ),
            None => format!("{unidad}: conectada pero no se pudo leer ({})", carga.avisos.join("; ")),
        };
        self.registro.anotar(&texto);
        self.seguir(unidad);
    }

    /// Pide sus avisos de expulsión (la del sistema nunca se expulsa).
    fn seguir(&self, unidad: &str) {
        let sistema = std::env::var("SystemDrive").unwrap_or_default();
        let Some(letra) = unidad.chars().next().filter(|_| !unidad.eq_ignore_ascii_case(&sistema)) else { return };
        if let Err(e) = self.vigia.seguir(letra) {
            self.registro.anotar(&format!("{unidad}: no se pudo pedir el aviso de expulsión ({e})"));
        }
    }

    fn conectadas(&self) -> Vec<String> {
        prendidas(&self.ajustes.leer().sin_unidades)
    }
}

/// Las unidades conectadas menos las que el usuario apagó en Configuración.
pub fn prendidas(apagadas: &[char]) -> Vec<String> {
    let apagada = |u: &String| u.chars().next().is_some_and(|l| apagadas.contains(&l.to_ascii_uppercase()));
    todas_las_unidades().into_iter().filter(|u| !apagada(u)).collect()
}
