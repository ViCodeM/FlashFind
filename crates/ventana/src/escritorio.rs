//! Lo de FlashFind que vive en el escritorio de Windows y no en una ventana:
//! la copia única, los atajos globales y el icono junto al reloj. Todo avisa por
//! el canal; lo que les toca a ellos se atiende aquí y lo demás pasa a las
//! ventanas.

use gpui_kit::AsyncApp;

use crate::combinacion::Combinacion;
use crate::senal::{Canal, Senal};
use crate::sistema::atajo::{self, Atajo, Cual};
use crate::sistema::bandeja::{self, Bandeja};
use crate::sistema::unica::{Pedido, Unica};
use crate::ventanas::Ventanas;

pub struct Escritorio {
    atajo: Atajo,
    /// El atajo que no se pudo tomar al arrancar y por qué: se avisa al
    /// publicar por primera vez.
    sin_tomar: Option<(Cual, String)>,
    bandeja: Bandeja,
    _unica: Option<Unica>,
}

impl Escritorio {
    pub fn preparar(canal: &Canal, unica: Option<Unica>) -> Result<Self, String> {
        if let Some(unica) = &unica {
            let c = canal.clone();
            unica.escuchar(move |pedido| c.mandar(senal_de_otra_copia(pedido)));
        }
        let c = canal.clone();
        let mut atajo = Atajo::nuevo(move |id| c.mandar(Senal::AtajoPulsado(id)))?;
        let sin_tomar = [Cual::Barra, Cual::Completa]
            .into_iter()
            .filter_map(|cual| tomar_al_arrancar(&mut atajo, cual).map(|motivo| (cual, motivo)))
            .next();
        let c = canal.clone();
        let bandeja = Bandeja::crear(move |pedido| c.mandar(senal_de(pedido)))?;
        bandeja.mostrar_atajos(atajo.actual(Cual::Barra), atajo.actual(Cual::Completa));
        Ok(Self { atajo, sin_tomar, bandeja, _unica: unica })
    }

    /// Atiende lo suyo; lo demás se lo pasa a las ventanas.
    pub fn atender(&mut self, senal: Senal, ventanas: &mut Ventanas, cx: &mut AsyncApp) {
        match senal {
            Senal::AlternarInicio => {
                self.bandeja.alternar_inicio();
                self.publicar(ventanas, cx);
            }
            Senal::AtajoPulsado(id) => match self.atajo.cual(id) {
                Some(Cual::Barra) => ventanas.atender(Senal::Alternar, cx),
                Some(Cual::Completa) => ventanas.atender(Senal::CompletaMaximizada, cx),
                None => {}
            },
            Senal::CambiarAtajo(cual) => ventanas.cambiar_atajo(cual, self.atajo.actual(cual).cloned(), cx),
            Senal::ProbarAtajo(cual, nueva) => {
                let resultado = self.atajo.probar(cual, &nueva);
                ventanas.atajo_probado(nueva, resultado, cx);
            }
            Senal::GuardarAtajo(cual, nueva) => {
                ventanas.atajo_guardado(self.guardar_atajo(cual, nueva), cx);
                self.publicar(ventanas, cx);
            }
            otra => ventanas.atender(otra, cx),
        }
    }

    /// Si al arrancar un atajo estaba ocupado, abre «Cambiar atajo» para ese
    /// con el motivo: si no, el atajo no haría nada y nadie sabría por qué.
    pub fn avisar_al_arrancar(&mut self, ventanas: &mut Ventanas, cx: &mut AsyncApp) {
        let Some((cual, motivo)) = self.sin_tomar.take() else { return };
        if crate::prueba::sin_foco() {
            return;
        }
        ventanas.cambiar_atajo(cual, self.atajo.actual(cual).cloned(), cx);
        ventanas.atajo_guardado(Err(motivo), cx);
    }

    /// Cuenta a las ventanas los atajos tomados y si arranca con Windows.
    pub fn publicar(&self, ventanas: &Ventanas, cx: &mut AsyncApp) {
        let atajos = (self.atajo.actual(Cual::Barra).cloned(), self.atajo.actual(Cual::Completa).cloned());
        ventanas.escritorio_al_dia(atajos, crate::sistema::inicio::prendido(), cx);
    }
}

impl Escritorio {
    /// Lo toma, y solo si se pudo lo recuerda y lo pone en el menú.
    fn guardar_atajo(&mut self, cual: Cual, nueva: Combinacion) -> Result<(), String> {
        self.atajo.cambiar(cual, nueva.clone())?;
        atajo::guardar(cual, &nueva);
        self.bandeja.mostrar_atajos(self.atajo.actual(Cual::Barra), self.atajo.actual(Cual::Completa));
        Ok(())
    }
}

/// El guardado; si otro programa lo tomó, el de fábrica; si tampoco, queda
/// sin atajo. Devuelve por qué no se pudo tomar el guardado, para avisar.
fn tomar_al_arrancar(atajo: &mut Atajo, cual: Cual) -> Option<String> {
    let fabrica = cual.de_fabrica();
    let elegido = atajo::guardado(cual).unwrap_or_else(|| fabrica.clone());
    let motivo = atajo.cambiar(cual, elegido.clone()).err()?;
    if elegido != fabrica {
        let _ = atajo.cambiar(cual, fabrica);
    }
    Some(motivo)
}

/// Lo que pide otra copia de FlashFind que se abrió y se va a cerrar.
fn senal_de_otra_copia(pedido: Pedido) -> Senal {
    match pedido {
        // Desde el icono anclado o el menú Inicio: la ventana completa (Victor,
        // 2026-12-07); la barra flotante queda para el atajo.
        Pedido::AbrirCompleta => Senal::VerTodos(None),
        // Desde el clic derecho del Explorador: la búsqueda que dejó, sin filtros.
        Pedido::Buscar => {
            let texto = crate::sistema::encargo::carpeta().and_then(|c| crate::sistema::encargo::tomar(&c));
            Senal::VerTodos(texto.map(|t| (t, Default::default())))
        }
        Pedido::Salir => Senal::Salir,
    }
}

fn senal_de(pedido: bandeja::Pedido) -> Senal {
    match pedido {
        bandeja::Pedido::Abrir => Senal::Mostrar,
        bandeja::Pedido::VerTodos => Senal::VerTodos(None),
        bandeja::Pedido::AlternarInicio => Senal::AlternarInicio,
        bandeja::Pedido::CambiarAtajo => Senal::CambiarAtajo(Cual::Barra),
        bandeja::Pedido::Configuracion => Senal::Configuracion,
        bandeja::Pedido::Salir => Senal::Salir,
    }
}
