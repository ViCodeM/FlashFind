//! El submenú que el Explorador recorre: una opción tras otra.

use std::cell::Cell;

use windows::Win32::Foundation::{S_FALSE, S_OK};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IEnumExplorerCommand_Impl, IExplorerCommand,
};
use windows::core::{HRESULT, Result, implement};

use crate::acciones::Accion;
use crate::comando::Comando;

#[implement(IEnumExplorerCommand)]
pub struct Lista {
    hijos: &'static [Accion],
    siguiente: Cell<usize>,
}

impl Lista {
    pub fn nueva(hijos: &'static [Accion], desde: usize) -> Self {
        Self { hijos, siguiente: Cell::new(desde) }
    }
}

impl IEnumExplorerCommand_Impl for Lista_Impl {
    fn Next(&self, cuantos: u32, salida: *mut Option<IExplorerCommand>, dados: *mut u32) -> HRESULT {
        if salida.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        let mut puestos = 0;
        while puestos < cuantos as usize && self.siguiente.get() < self.hijos.len() {
            let accion = self.hijos[self.siguiente.get()];
            unsafe { salida.add(puestos).write(Some(Comando::hoja(accion).into())) };
            self.siguiente.set(self.siguiente.get() + 1);
            puestos += 1;
        }
        if !dados.is_null() {
            unsafe { *dados = puestos as u32 };
        }
        if puestos == cuantos as usize { S_OK } else { S_FALSE }
    }

    fn Skip(&self, cuantos: u32) -> Result<()> {
        let hasta = (self.siguiente.get() + cuantos as usize).min(self.hijos.len());
        self.siguiente.set(hasta);
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        self.siguiente.set(0);
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        Ok(Lista::nueva(self.hijos, self.siguiente.get()).into())
    }
}
