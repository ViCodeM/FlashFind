//! Vigilancia de un volumen NTFS: espera en el diario USN y, por cada
//! archivo que cambió, relee su registro de la MFT para saber cómo quedó.

use std::fs::File;

use flashfind_dominio::{Cambio, ErrorFuente, VigilanteCambios};

use crate::diario::{Accion, leer_lote};
use crate::ensamblador::{Enlaces, clave_de_enlace, entradas_de, es_interno};
use crate::registro::{Firmas, leer_registro};
use crate::win32::{PosicionDiario, leer_diario, leer_registro_mft};

/// Lo que se lee del diario de una vez.
const BYTES_POR_LECTURA: usize = 64 * 1024;

pub struct VigilanteNtfs {
    unidad: String,
    volumen: File,
    posicion: PosicionDiario,
    bytes_por_registro: usize,
    enlaces: Enlaces,
    bufer: Vec<u8>,
}

impl VigilanteNtfs {
    pub(crate) fn nuevo(
        unidad: String,
        volumen: File,
        posicion: PosicionDiario,
        bytes_por_registro: usize,
        enlaces: Enlaces,
    ) -> Self {
        Self { unidad, volumen, posicion, bytes_por_registro, enlaces, bufer: vec![0u8; BYTES_POR_LECTURA] }
    }

    fn reflejar(&mut self, registro: u64, accion: Accion, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        if es_interno(registro) {
            return Ok(());
        }
        if accion == Accion::Borrar {
            self.quitar_desde(registro, 0, destino);
            return Ok(());
        }
        let leido = leer_registro_mft(&self.volumen, registro, self.bytes_por_registro)
            .map_err(|e| ErrorFuente::io(format!("no se pudo releer un archivo de {}", self.unidad), e))?;
        let Some(mut datos) = leido else {
            self.quitar_desde(registro, 0, destino);
            return Ok(());
        };
        match leer_registro(&mut datos, false, Firmas::QuizaCorregidas) {
            // Un registro de extensión no es un archivo: su base trae el cambio.
            Some(r) if r.base != 0 => {}
            // Nombres en extensiones (muy raro): se deja como estaba.
            Some(r) if r.nombres.is_empty() && r.con_lista => {}
            Some(r) => self.poner(registro, entradas_de(registro, r), destino),
            None => self.quitar_desde(registro, 0, destino),
        }
        Ok(())
    }

    fn poner(
        &mut self,
        registro: u64,
        entradas: Vec<flashfind_dominio::EntradaNueva>,
        destino: &mut dyn FnMut(Cambio),
    ) {
        let cuantos = entradas.len();
        self.quitar_desde(registro, cuantos, destino);
        if cuantos > 1 {
            self.enlaces.insert(registro, cuantos);
        }
        entradas.into_iter().for_each(|e| destino(Cambio::Poner(e)));
    }

    /// Quita los nombres del registro a partir del número `desde` (0 = todos).
    fn quitar_desde(&mut self, registro: u64, desde: usize, destino: &mut dyn FnMut(Cambio)) {
        let antes = self.enlaces.remove(&registro).unwrap_or(1);
        (desde..antes).for_each(|i| destino(Cambio::Quitar(clave_de_enlace(registro, i))));
    }
}

impl VigilanteCambios for VigilanteNtfs {
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        loop {
            let leidos = leer_diario(&self.volumen, self.posicion, &mut self.bufer)
                .map_err(|e| ErrorFuente::io(format!("se dejó de leer el diario de {}", self.unidad), e))?;
            let Some(lote) = leer_lote(&self.bufer[..leidos]) else {
                continue;
            };
            self.posicion.siguiente = lote.siguiente;
            if lote.acciones.is_empty() {
                continue;
            }
            for (registro, accion) in lote.acciones {
                self.reflejar(registro, accion, destino)?;
            }
            return Ok(());
        }
    }
}
