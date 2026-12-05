//! Si el servicio está ahí y qué cambió: un hilo escucha los avisos que el
//! servicio empuja. Si el servicio se va, el hilo termina y la barra muestra
//! «Sin servicio»; se vuelve a intentar al abrir la barra otra vez (nunca
//! preguntando cada tantos segundos).

use std::io;

use chrono::{DateTime, Local};
use flashfind_protocolo::Aviso;
use flashfind_protocolo::cliente::Avisos;

/// Lo que llega del hilo de avisos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Novedad {
    Conectado { entradas: u64 },
    IndiceAlDia { entradas: u64 },
    Problema(String),
    Desconectado(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Conectando,
    EnVivo { entradas: u64, ultimo_cambio: Option<DateTime<Local>> },
    SinServicio(String),
}

impl Estado {
    /// Aplica una novedad. `true` si el índice cambió y conviene repetir la búsqueda.
    pub fn aplicar(&mut self, novedad: Novedad, ahora: DateTime<Local>) -> bool {
        match novedad {
            Novedad::Conectado { entradas } => {
                *self = Estado::EnVivo { entradas, ultimo_cambio: None };
                true
            }
            Novedad::IndiceAlDia { entradas } => {
                *self = Estado::EnVivo { entradas, ultimo_cambio: Some(ahora) };
                true
            }
            Novedad::Problema(_) => false,
            Novedad::Desconectado(motivo) => {
                *self = Estado::SinServicio(motivo);
                false
            }
        }
    }

    /// Se puede volver a intentar: no hay conexión ni un intento en curso.
    pub fn hay_que_reconectar(&self) -> bool {
        matches!(self, Estado::SinServicio(_))
    }
}

/// Abre la conexión de avisos en su propio hilo y manda cada novedad.
/// Termina con `Desconectado` cuando el servicio no está o se va.
pub fn escuchar(enviar: impl Fn(Novedad) + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new().name("avisos".into()).spawn(move || {
        let motivo = match recibir_hasta_perder(&enviar) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => "El servicio de FlashFind no está corriendo.".into(),
            Err(e) => format!("Se perdió la conexión con el servicio: {e}"),
            Ok(()) => "El servicio se detuvo.".into(),
        };
        enviar(Novedad::Desconectado(motivo));
    })?;
    Ok(())
}

fn recibir_hasta_perder(enviar: &impl Fn(Novedad)) -> io::Result<()> {
    let (mut avisos, bienvenida) = Avisos::conectar()?;
    enviar(Novedad::Conectado { entradas: bienvenida.entradas });
    loop {
        enviar(match avisos.siguiente()? {
            Aviso::IndiceAlDia { entradas } => Novedad::IndiceAlDia { entradas },
            Aviso::Problema(texto) => Novedad::Problema(texto),
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pasa_de_conectando_a_en_vivo_y_a_sin_servicio() {
        let ahora = Local::now();
        let mut estado = Estado::Conectando;
        assert!(!estado.hay_que_reconectar(), "mientras conecta no se abre otro intento");
        assert!(estado.aplicar(Novedad::Conectado { entradas: 5 }, ahora));
        assert_eq!(estado, Estado::EnVivo { entradas: 5, ultimo_cambio: None });
        assert!(estado.aplicar(Novedad::IndiceAlDia { entradas: 6 }, ahora), "repetir la búsqueda");
        assert_eq!(estado, Estado::EnVivo { entradas: 6, ultimo_cambio: Some(ahora) });
        assert!(!estado.aplicar(Novedad::Problema("x".into()), ahora));
        assert!(!estado.aplicar(Novedad::Desconectado("se fue".into()), ahora));
        assert!(estado.hay_que_reconectar());
    }
}
