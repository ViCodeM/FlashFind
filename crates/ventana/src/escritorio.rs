//! Lo de FlashFind que vive en el escritorio de Windows y no en una ventana:
//! la copia única, el atajo global y el icono junto al reloj. Todo avisa por
//! el canal; lo que les toca a ellos se atiende aquí y lo demás pasa a las
//! ventanas.

use gpui_kit::AsyncApp;

use crate::combinacion::Combinacion;
use crate::senal::{Canal, Senal};
use crate::sistema::atajo::{self, Atajo};
use crate::sistema::bandeja::{self, Bandeja};
use crate::sistema::unica::{Pedido, Unica};
use crate::ventanas::Ventanas;

pub struct Escritorio {
    atajo: Atajo,
    bandeja: Bandeja,
    _unica: Option<Unica>,
}

impl Escritorio {
    pub fn preparar(canal: &Canal, unica: Option<Unica>) -> Result<Self, String> {
        if let Some(unica) = &unica {
            let c = canal.clone();
            unica.escuchar(move |pedido| {
                c.mandar(match pedido {
                    Pedido::Mostrar => Senal::Mostrar,
                    Pedido::Salir => Senal::Salir,
                })
            });
        }
        let c = canal.clone();
        let mut atajo = Atajo::nuevo(move || c.mandar(Senal::Alternar))?;
        tomar_al_arrancar(&mut atajo);
        let c = canal.clone();
        let bandeja = Bandeja::crear(atajo.actual(), move |pedido| c.mandar(senal_de(pedido)))?;
        Ok(Self { atajo, bandeja, _unica: unica })
    }

    /// Atiende lo suyo; lo demás se lo pasa a las ventanas.
    pub fn atender(&mut self, senal: Senal, ventanas: &mut Ventanas, cx: &mut AsyncApp) {
        match senal {
            Senal::AlternarInicio => {
                self.bandeja.alternar_inicio();
                self.publicar(ventanas, cx);
            }
            Senal::CambiarAtajo => ventanas.cambiar_atajo(self.atajo.actual().cloned(), cx),
            Senal::GuardarAtajo(nueva) => {
                ventanas.atajo_guardado(self.guardar_atajo(nueva), cx);
                self.publicar(ventanas, cx);
            }
            otra => ventanas.atender(otra, cx),
        }
    }

    /// Cuenta a las ventanas el atajo tomado y si arranca con Windows.
    pub fn publicar(&self, ventanas: &Ventanas, cx: &mut AsyncApp) {
        ventanas.escritorio_al_dia(self.atajo.actual().cloned(), crate::sistema::inicio::prendido(), cx);
    }
}

impl Escritorio {
    /// Lo toma, y solo si se pudo lo recuerda y lo pone en el menú.
    fn guardar_atajo(&mut self, nueva: Combinacion) -> Result<(), String> {
        self.atajo.cambiar(nueva.clone())?;
        atajo::guardar(&nueva);
        self.bandeja.mostrar_atajo(self.atajo.actual());
        Ok(())
    }
}

/// El guardado; si otro programa lo tomó, el de fábrica; si tampoco, queda
/// sin atajo (se abre desde el icono y ahí se elige otro).
fn tomar_al_arrancar(atajo: &mut Atajo) {
    let fabrica = Combinacion::de_fabrica();
    let elegido = atajo::guardado().unwrap_or_else(|| fabrica.clone());
    if let Err(motivo) = atajo.cambiar(elegido.clone()) {
        eprintln!("{motivo}");
        if elegido != fabrica
            && let Err(motivo) = atajo.cambiar(fabrica)
        {
            eprintln!("{motivo}");
        }
    }
}

fn senal_de(pedido: bandeja::Pedido) -> Senal {
    match pedido {
        bandeja::Pedido::Abrir => Senal::Mostrar,
        bandeja::Pedido::VerTodos => Senal::VerTodos(None),
        bandeja::Pedido::AlternarInicio => Senal::AlternarInicio,
        bandeja::Pedido::CambiarAtajo => Senal::CambiarAtajo,
        bandeja::Pedido::Configuracion => Senal::Configuracion,
        bandeja::Pedido::Salir => Senal::Salir,
    }
}
