//! Vigilancia de un volumen NTFS: espera en el diario USN y, por cada
//! archivo que cambió, relee su registro de la MFT para saber cómo quedó.

use std::fs::File;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use flashfind_dominio::{Cambio, Corte, ErrorFuente, VigilanteCambios};

use crate::diario::{Accion, leer_lote};
use crate::ensamblador::{Enlaces, clave_de_enlace, entradas_de, es_interno};
use crate::marca::{PosicionDiario, codificar};
use crate::registro::{Firmas, leer_registro};
use crate::win32::{cancelar_lecturas, leer_diario, leer_registro_mft};

/// Lo que se lee del diario de una vez.
const BYTES_POR_LECTURA: usize = 64 * 1024;

pub struct VigilanteNtfs {
    unidad: String,
    /// Compartido solo con su corte, que lo ve sin retenerlo: al soltarse el
    /// vigilante la unidad queda libre.
    volumen: Arc<File>,
    cortado: Arc<AtomicBool>,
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
        Self {
            unidad,
            volumen: Arc::new(volumen),
            cortado: Arc::default(),
            posicion,
            bytes_por_registro,
            enlaces,
            bufer: vec![0u8; BYTES_POR_LECTURA],
        }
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

impl VigilanteNtfs {
    /// Lee un lote del diario y lo refleja. Devuelve `false` si no había
    /// nada nuevo (solo posible sin `esperar`).
    fn leer_un_lote(&mut self, esperar: bool, destino: &mut dyn FnMut(Cambio)) -> Result<bool, ErrorFuente> {
        let cortado = || ErrorFuente::io(format!("se soltó {}", self.unidad), std::io::ErrorKind::Interrupted.into());
        if self.cortado.load(Ordering::SeqCst) {
            return Err(cortado());
        }
        let leidos = leer_diario(&self.volumen, self.posicion, &mut self.bufer, esperar).map_err(|e| {
            if self.cortado.load(Ordering::SeqCst) {
                return cortado();
            }
            ErrorFuente::io(format!("se dejó de leer el diario de {}", self.unidad), e)
        })?;
        let Some(lote) = leer_lote(&self.bufer[..leidos]) else {
            return Ok(esperar);
        };
        let avanzo = lote.siguiente != self.posicion.siguiente;
        self.posicion.siguiente = lote.siguiente;
        for (registro, accion) in lote.acciones {
            self.reflejar(registro, accion, destino)?;
        }
        Ok(avanzo)
    }
}

impl VigilanteCambios for VigilanteNtfs {
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let mut entrego = false;
        while !entrego {
            self.leer_un_lote(true, &mut |cambio| {
                entrego = true;
                destino(cambio);
            })?;
        }
        Ok(())
    }

    fn ponerse_al_dia(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        while self.leer_un_lote(false, destino)? {}
        Ok(())
    }

    fn marca(&self) -> Option<Vec<u8>> {
        Some(codificar(self.posicion))
    }

    /// Marca el corte y cancela la espera en el diario.
    fn corte(&self) -> Option<Corte> {
        let (volumen, cortado) = (Arc::downgrade(&self.volumen), Arc::clone(&self.cortado));
        Some(Arc::new(move || {
            cortado.store(true, Ordering::SeqCst);
            if let Some(volumen) = volumen.upgrade() {
                cancelar_lecturas(&volumen);
            }
        }))
    }
}
