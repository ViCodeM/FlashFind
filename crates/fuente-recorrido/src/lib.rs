//! Recorre una carpeta y todo lo que tiene, en paralelo, y después vigila sus
//! cambios con los avisos del sistema. Es la fuente de respaldo: no necesita
//! permisos especiales y sirve en cualquier disco.

mod entrada;
#[cfg(windows)]
mod oido_propio;
mod recorrido;
mod vigilante;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use flashfind_dominio::{EntradaNueva, ErrorFuente, FuenteVolumen, VigilanteCambios};

use entrada::clave_de;
pub use recorrido::Preparar;
use recorrido::{Recorrer, escanear};
pub use vigilante::VigilanteRecorrido;

pub struct FuenteRecorrido {
    raiz: PathBuf,
    texto_raiz: String,
    clave_raiz: u64,
    recorrer: Recorrer,
    /// Se enciende al empezar a enumerar para no perder lo que cambie mientras.
    vigilante: Mutex<Option<VigilanteRecorrido>>,
}

impl FuenteRecorrido {
    pub fn nueva(raiz: impl Into<PathBuf>) -> Self {
        // `C:\Dev\` y `C:\Dev` son lo mismo; `C:\` y `/` se quedan como raíz.
        let raiz: PathBuf = raiz.into().components().collect();
        Self {
            texto_raiz: texto_de_raiz(&raiz),
            clave_raiz: clave_de(&raiz),
            raiz,
            recorrer: Recorrer::default(),
            vigilante: Mutex::new(None),
        }
    }

    /// Cada hilo que lea esta carpeta llama antes a `preparar`; el que llama
    /// a `enumerar`, `vigilar` y `esperar` se prepara por su cuenta.
    pub fn con_hilos_preparados(mut self, preparar: Preparar) -> Self {
        self.recorrer.preparar = Some(preparar);
        self
    }

    /// Carpetas que no se pudieron abrir (permisos), en total.
    pub fn carpetas_sin_acceso(&self) -> usize {
        self.recorrer.sin_acceso.load(Ordering::Relaxed)
    }
}

/// `C:\` se muestra como `C:`; `/` y el resto, tal cual.
fn texto_de_raiz(raiz: &Path) -> String {
    let texto = raiz.to_string_lossy();
    let sin_barra = texto.trim_end_matches(['\\', '/']);
    if sin_barra.is_empty() { texto.into_owned() } else { sin_barra.to_string() }
}

impl FuenteVolumen for FuenteRecorrido {
    fn raiz(&self) -> &str {
        &self.texto_raiz
    }

    fn clave_raiz(&self) -> u64 {
        self.clave_raiz
    }

    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        std::fs::read_dir(&self.raiz)
            .map_err(|e| ErrorFuente::io(format!("no se pudo abrir {}", self.raiz.display()), e))?;
        let vigilante = VigilanteRecorrido::iniciar(&self.raiz, self.recorrer.clone())?;
        *self.vigilante.lock().unwrap_or_else(|e| e.into_inner()) = Some(vigilante);
        self.recorrer.sin_acceso.store(0, Ordering::Relaxed);
        escanear(self.raiz.clone(), &self.recorrer, destino)
            .map_err(|e| ErrorFuente::io(format!("no hay hilos para leer {}", self.raiz.display()), e))
    }

    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        let vigilante = self.vigilante.lock().unwrap_or_else(|e| e.into_inner()).take();
        match vigilante {
            Some(v) => Ok(Box::new(v)),
            None => Ok(Box::new(VigilanteRecorrido::iniciar(&self.raiz, self.recorrer.clone())?)),
        }
    }
}

#[cfg(test)]
mod pruebas;
