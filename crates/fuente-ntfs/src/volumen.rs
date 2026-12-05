//! Lee la MFT de un volumen de Windows (`\\.\C:`). Necesita administrador.
//! Un hilo lee bloques grandes del disco mientras los demás los interpretan.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::FileExt;
use std::sync::Mutex;
use std::sync::mpsc::{SyncSender, sync_channel};

use flashfind_dominio::{EntradaNueva, ErrorFuente, FuenteVolumen, VigilanteCambios};
use rayon::prelude::*;

use crate::arranque::{BYTES_ARRANQUE, Geometria, leer_arranque};
use crate::corridas::Corrida;
use crate::ensamblador::{Enlaces, Ensamblador, REGISTRO_RAIZ};
use crate::marca::{EstadoDiario, PosicionDiario, decodificar, enlaces_de, impedimento};
use crate::registro::{Firmas, RegistroMft, leer_registro};
use crate::vigilante::VigilanteNtfs;
use crate::win32::consultar_diario;

/// Bytes que se leen de una vez: múltiplo de cualquier cluster de NTFS.
const BLOQUE: u64 = 8 * 1024 * 1024;
const BLOQUES_EN_COLA: usize = 2;

pub struct FuenteNtfs {
    unidad: String,
    /// Lo que deja `enumerar` para que `vigilar` siga desde ese momento.
    pendiente: Mutex<Option<Pendiente>>,
}

struct Pendiente {
    posicion: PosicionDiario,
    bytes_por_registro: usize,
    enlaces: Enlaces,
}

impl FuenteNtfs {
    /// `letra` es la de la unidad, p. ej. `'C'`.
    pub fn nueva(letra: char) -> Self {
        Self { unidad: format!("{}:", letra.to_ascii_uppercase()), pendiente: Mutex::new(None) }
    }
}

impl FuenteVolumen for FuenteNtfs {
    fn raiz(&self) -> &str {
        &self.unidad
    }

    fn clave_raiz(&self) -> u64 {
        REGISTRO_RAIZ
    }

    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        let volumen = self.abrir()?;
        let geometria = self.geometria(&volumen)?;
        // Antes de leer: lo que cambie mientras se lee queda en el diario.
        let posicion = self.posicion_del_diario(&volumen)?;
        let tramos = self.tramos_de_la_mft(&volumen, &geometria)?;
        let enlaces = leer_tramos(&volumen, &geometria, &tramos, destino)
            .map_err(|e| self.error_io("no se pudo leer la MFT", e))?;
        let pendiente = Pendiente { posicion, bytes_por_registro: geometria.bytes_por_registro as usize, enlaces };
        *self.pendiente.lock().unwrap_or_else(|e| e.into_inner()) = Some(pendiente);
        Ok(())
    }

    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        let volumen = self.abrir()?;
        let pendiente = self.pendiente.lock().unwrap_or_else(|e| e.into_inner()).take();
        let pendiente = match pendiente {
            Some(p) => p,
            None => Pendiente {
                bytes_por_registro: self.geometria(&volumen)?.bytes_por_registro as usize,
                posicion: self.posicion_del_diario(&volumen)?,
                enlaces: Enlaces::new(),
            },
        };
        Ok(Box::new(VigilanteNtfs::nuevo(
            self.unidad.clone(),
            volumen,
            pendiente.posicion,
            pendiente.bytes_por_registro,
            pendiente.enlaces,
        )))
    }

    fn reanudar(&self, marca: &[u8], claves: &mut dyn Iterator<Item = u64>) -> Result<(), ErrorFuente> {
        let posicion = decodificar(marca).ok_or_else(|| self.no_soportado("la marca guardada no es válida"))?;
        let volumen = self.abrir()?;
        let ahora = self.estado_del_diario(&volumen)?;
        if let Some(motivo) = impedimento(posicion, &ahora) {
            return Err(self.no_soportado(motivo));
        }
        let bytes_por_registro = self.geometria(&volumen)?.bytes_por_registro as usize;
        let pendiente = Pendiente { posicion, bytes_por_registro, enlaces: enlaces_de(claves) };
        *self.pendiente.lock().unwrap_or_else(|e| e.into_inner()) = Some(pendiente);
        Ok(())
    }
}

/// Parte contigua de la MFT en el disco.
struct Tramo {
    primer_registro: u64,
    desplazamiento: u64,
    bytes: u64,
}

impl FuenteNtfs {
    fn abrir(&self) -> Result<File, ErrorFuente> {
        OpenOptions::new().read(true).open(format!(r"\\.\{}", self.unidad)).map_err(|e| match e.kind() {
            io::ErrorKind::PermissionDenied => ErrorFuente::SinPermiso(self.unidad.clone()),
            _ => self.error_io("no se pudo abrir el volumen", e),
        })
    }

    fn geometria(&self, volumen: &File) -> Result<Geometria, ErrorFuente> {
        let mut sector = vec![0u8; BYTES_ARRANQUE];
        leer_en(volumen, 0, &mut sector).map_err(|e| self.error_io("no se pudo leer el sector de arranque", e))?;
        leer_arranque(&sector).ok_or_else(|| self.no_soportado("no es NTFS"))
    }

    /// El registro 0 es la MFT misma: sus corridas dicen dónde está el resto.
    fn tramos_de_la_mft(&self, volumen: &File, g: &Geometria) -> Result<Vec<Tramo>, ErrorFuente> {
        let mut registro = vec![0u8; g.bytes_por_registro as usize];
        leer_en(volumen, g.inicio_mft, &mut registro).map_err(|e| self.error_io("no se pudo leer la MFT", e))?;
        let mft = leer_registro(&mut registro, true, Firmas::SinCorregir)
            .ok_or_else(|| self.no_soportado("la MFT está dañada"))?;
        Ok(tramos(&mft, g))
    }

    fn posicion_del_diario(&self, volumen: &File) -> Result<PosicionDiario, ErrorFuente> {
        Ok(self.estado_del_diario(volumen)?.actual)
    }

    fn estado_del_diario(&self, volumen: &File) -> Result<EstadoDiario, ErrorFuente> {
        // Sin diario no hay cambios en vivo: mejor que decida otra fuente.
        consultar_diario(volumen).map_err(|e| self.no_soportado(&format!("sin diario de cambios (USN): {e}")))
    }

    fn error_io(&self, que: &str, e: io::Error) -> ErrorFuente {
        ErrorFuente::io(format!("{} {}", que, self.unidad), e)
    }

    fn no_soportado(&self, motivo: &str) -> ErrorFuente {
        ErrorFuente::NoSoportado(self.unidad.clone(), motivo.into())
    }
}

fn tramos(mft: &RegistroMft, g: &Geometria) -> Vec<Tramo> {
    let mut restante = mft.tamano.unwrap_or(0);
    let mut primer_registro = 0;
    let mut salida = Vec::new();
    for &Corrida { lcn, clusters } in &mft.corridas {
        let bytes = (clusters * g.bytes_por_cluster).min(restante);
        if let Some(lcn) = lcn.filter(|_| bytes > 0) {
            salida.push(Tramo { primer_registro, desplazamiento: lcn * g.bytes_por_cluster, bytes });
        }
        primer_registro += bytes / g.bytes_por_registro;
        restante -= bytes;
    }
    salida
}

fn leer_tramos(
    volumen: &File,
    g: &Geometria,
    tramos: &[Tramo],
    destino: &mut dyn FnMut(EntradaNueva),
) -> io::Result<Enlaces> {
    let (emisor, receptor) = sync_channel::<io::Result<(u64, Vec<u8>)>>(BLOQUES_EN_COLA);
    let mut ensamblador = Ensamblador::default();
    std::thread::scope(|hilos| {
        hilos.spawn(move || enviar_bloques(volumen, g, tramos, &emisor));
        for bloque in receptor {
            let (primer, mut datos) = bloque?;
            for (numero, registro) in interpretar(primer, &mut datos, g.bytes_por_registro as usize) {
                ensamblador.recibir(numero, registro, destino);
            }
        }
        Ok::<(), io::Error>(())
    })?;
    Ok(ensamblador.terminar(destino))
}

/// Lee bloque por bloque y los manda a interpretar. Para en el primer error
/// (que también se manda) o si ya nadie escucha.
fn enviar_bloques(volumen: &File, g: &Geometria, tramos: &[Tramo], emisor: &SyncSender<io::Result<(u64, Vec<u8>)>>) {
    for bloque in bloques(tramos, g) {
        let mut datos = vec![0u8; bloque.bytes as usize];
        let leido = leer_en(volumen, bloque.desplazamiento, &mut datos).map(|_| (bloque.primer_registro, datos));
        let fallo = leido.is_err();
        if emisor.send(leido).is_err() || fallo {
            return;
        }
    }
}

/// Parte los tramos en bloques de tamaño fijo.
fn bloques<'a>(tramos: &'a [Tramo], g: &'a Geometria) -> impl Iterator<Item = Tramo> + 'a {
    tramos.iter().flat_map(move |t| {
        (0..t.bytes).step_by(BLOQUE as usize).map(move |inicio| Tramo {
            primer_registro: t.primer_registro + inicio / g.bytes_por_registro,
            desplazamiento: t.desplazamiento + inicio,
            bytes: BLOQUE.min(t.bytes - inicio),
        })
    })
}

fn interpretar(primer: u64, datos: &mut [u8], bytes_por_registro: usize) -> Vec<(u64, RegistroMft)> {
    datos
        .par_chunks_exact_mut(bytes_por_registro)
        .enumerate()
        .filter_map(|(i, r)| leer_registro(r, false, Firmas::SinCorregir).map(|reg| (primer + i as u64, reg)))
        .collect()
}

fn leer_en(volumen: &File, mut desplazamiento: u64, mut destino: &mut [u8]) -> io::Result<()> {
    while !destino.is_empty() {
        match volumen.seek_read(destino, desplazamiento)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => {
                destino = &mut destino[n..];
                desplazamiento += n as u64;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn geometria() -> Geometria {
        Geometria { bytes_por_sector: 512, bytes_por_cluster: 4096, inicio_mft: 0, bytes_por_registro: 1024 }
    }

    #[test]
    fn tramos_respetan_el_tamano_real_y_los_huecos() {
        let mft = RegistroMft {
            tamano: Some(4096 * 3 + 2048),
            corridas: vec![
                Corrida { lcn: Some(100), clusters: 2 },
                Corrida { lcn: None, clusters: 1 },
                Corrida { lcn: Some(500), clusters: 10 },
            ],
            ..Default::default()
        };
        let t = tramos(&mft, &geometria());
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].primer_registro, t[0].desplazamiento, t[0].bytes), (0, 409_600, 8192));
        assert_eq!((t[1].primer_registro, t[1].desplazamiento, t[1].bytes), (12, 2_048_000, 2048));
    }

    #[test]
    fn bloques_numeran_registros_seguidos() {
        let g = geometria();
        let t = [Tramo { primer_registro: 4, desplazamiento: 0, bytes: BLOQUE + 1024 }];
        let b: Vec<_> = bloques(&t, &g).map(|b| (b.primer_registro, b.desplazamiento, b.bytes)).collect();
        assert_eq!(b, [(4, 0, BLOQUE), (4 + BLOQUE / 1024, BLOQUE, 1024)]);
    }
}
