//! Reparte lo que pasa en el indexador a todas las conexiones de avisos, en
//! el momento en que pasa. Nadie pregunta cada X segundos.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use flashfind_indexador::Evento;
use flashfind_protocolo::Aviso;

#[derive(Default)]
pub struct Repartidor {
    suscritos: Mutex<Vec<Sender<Aviso>>>,
    hay_nuevo: Condvar,
    /// Última vez que el índice quedó al día, en segundos desde 1970 (UTC).
    actualizado: AtomicI64,
}

impl Repartidor {
    /// Desde ahora llega aquí cada aviso.
    pub fn suscribir(&self) -> Receiver<Aviso> {
        let (emisor, receptor) = channel();
        self.lista().push(emisor);
        self.hay_nuevo.notify_all();
        receptor
    }

    /// Manda el aviso a todos y olvida a los que ya se fueron.
    pub fn repartir(&self, aviso: &Aviso) {
        if matches!(aviso, Aviso::IndiceAlDia { .. }) {
            self.marcar_al_dia();
        }
        self.lista().retain(|suscrito| suscrito.send(aviso.clone()).is_ok());
    }

    /// El índice está al día desde ahora.
    pub fn marcar_al_dia(&self) {
        self.actualizado.store(chrono::Utc::now().timestamp(), Ordering::Relaxed);
    }

    /// Cuándo quedó al día por última vez (0 si aún no).
    pub fn actualizado(&self) -> i64 {
        self.actualizado.load(Ordering::Relaxed)
    }

    fn lista(&self) -> MutexGuard<'_, Vec<Sender<Aviso>>> {
        self.suscritos.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Para las pruebas: espera (sin sondear) a que haya `cuantos` suscritos.
    #[cfg(test)]
    pub fn esperar_suscritos(&self, cuantos: usize) {
        let lista = self.lista();
        let _lista = self.hay_nuevo.wait_while(lista, |l| l.len() < cuantos).unwrap_or_else(PoisonError::into_inner);
    }
}

/// Lee los eventos del indexador en su propio hilo y los reparte.
pub fn escuchar(eventos: Receiver<Evento>, repartidor: Arc<Repartidor>) {
    let hilo = std::thread::Builder::new().name("avisos".into());
    let lanzado = hilo.spawn(move || {
        for aviso in eventos.iter().filter_map(|evento| traducir(&evento)) {
            repartidor.repartir(&aviso);
        }
    });
    // Sin este hilo nadie se enteraría de los cambios: es un fallo del sistema.
    lanzado.expect("no se pudo crear el hilo de avisos");
}

/// Lo que le importa a quien muestra resultados. Guardar bien no se avisa.
fn traducir(evento: &Evento) -> Option<Aviso> {
    let al_dia = |entradas: usize| Some(Aviso::IndiceAlDia { entradas: entradas as u64 });
    match evento {
        Evento::Actualizado { entradas, .. }
        | Evento::BaseRearmada { entradas, .. }
        | Evento::Recargado { entradas, .. } => al_dia(*entradas),
        Evento::VigilanciaCaida { volumen, motivo } => {
            Some(Aviso::Problema(format!("{volumen}: se perdió la vigilancia ({motivo}); recuperando")))
        }
        Evento::SinVigilancia { volumen, motivo } => {
            Some(Aviso::Problema(format!("{volumen}: ya no se actualiza solo ({motivo})")))
        }
        Evento::NoGuardado { motivo } => Some(Aviso::Problema(motivo.clone())),
        Evento::Retomado { .. } | Evento::Guardado { .. } => None,
    }
}

#[cfg(test)]
mod pruebas {
    use std::time::Duration;

    use super::*;

    #[test]
    fn traduce_lo_que_importa() {
        let actualizado = Evento::Actualizado { entradas: 5, cambios: 1, duracion: Duration::ZERO };
        assert_eq!(traducir(&actualizado), Some(Aviso::IndiceAlDia { entradas: 5 }));
        let caida = Evento::SinVigilancia { volumen: "D:".into(), motivo: "se desconectó".into() };
        assert!(matches!(traducir(&caida), Some(Aviso::Problema(texto)) if texto.contains("D:")));
        assert_eq!(traducir(&Evento::Guardado { bytes: 1, duracion: Duration::ZERO }), None);
    }

    #[test]
    fn olvida_a_quien_ya_se_fue() {
        let repartidor = Repartidor::default();
        let sigue = repartidor.suscribir();
        drop(repartidor.suscribir());
        repartidor.repartir(&Aviso::IndiceAlDia { entradas: 1 });
        assert_eq!(repartidor.lista().len(), 1);
        assert!(repartidor.actualizado() > 0, "quedó la hora del último cambio");
        assert_eq!(sigue.try_recv().unwrap(), Aviso::IndiceAlDia { entradas: 1 });
    }

    #[test]
    fn escucha_en_vivo() {
        let repartidor = Arc::new(Repartidor::default());
        let avisos = repartidor.suscribir();
        let (eventos, recibidos) = channel();
        escuchar(recibidos, Arc::clone(&repartidor));
        eventos.send(Evento::Guardado { bytes: 1, duracion: Duration::ZERO }).unwrap();
        eventos.send(Evento::BaseRearmada { entradas: 3, duracion: Duration::ZERO }).unwrap();
        let aviso = avisos.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(aviso, Aviso::IndiceAlDia { entradas: 3 }, "lo guardado no se avisa");
    }
}
