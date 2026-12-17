//! Lo que llega de los otros hilos (atajo, bandeja, servicio, iconos) a las
//! ventanas. Todo pasa por un solo canal que se atiende en el hilo de la pantalla: nada
//! se consulta cada tantos segundos, cada cosa avisa cuando ocurre.

use futures::channel::mpsc::UnboundedSender;

use crate::busqueda::filtros::Filtros;
use crate::combinacion::Combinacion;
use crate::conexion::Novedad;
use crate::sistema::atajo::Cual;
use crate::sistema::iconos::{Clave, Pixeles};

pub enum Senal {
    /// Se pulsó uno de los atajos globales (su número): `Escritorio` sabe cuál.
    AtajoPulsado(u32),
    /// El atajo de la barra: si está escondida se muestra, si se ve se esconde.
    Alternar,
    /// Desde la bandeja: mostrarla siempre.
    Mostrar,
    Salir,
    /// Desde la bandeja: prender o apagar «Iniciar con Windows».
    AlternarInicio,
    /// Desde la bandeja o «Configuración»: abrir «Cambiar atajo» para ese.
    CambiarAtajo(Cual),
    /// Desde la bandeja o el engrane: abrir «Configuración».
    Configuracion,
    /// Desde esa ventanita: tomar este atajo (y soltar el anterior).
    GuardarAtajo(Cual, Combinacion),
    /// Desde esa ventanita, al pulsar una: ¿está libre? (se avisa antes de guardar).
    ProbarAtajo(Cual, Combinacion),
    /// Abrir la ventana completa (o traerla al frente) buscando ese texto
    /// con esos filtros; `None` la abre con lo que ya tenía.
    VerTodos(Option<(String, Filtros)>),
    /// El atajo de la ventana completa: abrirla (o traerla) maximizada.
    CompletaMaximizada,
    Contestacion(Destino, u64, crate::busqueda::trabajador::Contestacion),
    Conexion(Novedad),
    Icono(Clave, Option<Pixeles>),
    /// Un paso de la versión nueva (se buscó, se bajó, se abrió el instalador).
    Actualizacion(crate::compartido::actualizar::Paso),
    /// Lo que se sacó para la vista previa de la ventana completa.
    Previa(u64, crate::vista_previa::Contenido),
}

/// Cada ventana pregunta por su lado: la respuesta vuelve a la que preguntó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    Barra,
    Completa,
}

#[derive(Clone)]
pub struct Canal(UnboundedSender<Senal>);

impl Canal {
    pub fn nuevo(enviar: UnboundedSender<Senal>) -> Self {
        Self(enviar)
    }

    pub fn mandar(&self, senal: Senal) {
        // Si nadie escucha, el programa se está cerrando.
        let _ = self.0.unbounded_send(senal);
    }
}
