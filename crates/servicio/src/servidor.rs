//! Escucha en la tubería y atiende cada conexión en su propio hilo.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;

use flashfind_protocolo::tuberia::{Escucha, conectar, es_de_la_consola};

use crate::atencion::{Partes, atender};

/// Más conexiones a la vez que esto se rechazan: nadie puede llenar el
/// servicio de hilos abriendo conexiones sin fin.
const CONEXIONES_MAXIMAS: usize = 64;

pub struct Servidor {
    nombre: String,
    parar: Arc<AtomicBool>,
    hilo: Option<JoinHandle<()>>,
}

impl Servidor {
    /// Reserva la tubería y empieza a escuchar. Falla si otro ya la tiene.
    pub fn iniciar(nombre: &str, partes: Arc<Partes>) -> io::Result<Self> {
        let escucha = Escucha::nueva(nombre)?;
        let parar = Arc::new(AtomicBool::new(false));
        let bucle = Bucle { escucha, partes, parar: Arc::clone(&parar), abiertas: Arc::default() };
        let hilo = std::thread::Builder::new().name("tubería".into()).spawn(move || bucle.correr())?;
        Ok(Self { nombre: nombre.to_string(), parar, hilo: Some(hilo) })
    }

    /// Deja de aceptar conexiones y espera a que el hilo termine.
    pub fn detener(mut self) {
        self.parar.store(true, Ordering::SeqCst);
        // El hilo está esperando un cliente: se le manda uno para despertarlo.
        let _ = conectar(&self.nombre, false);
        if let Some(hilo) = self.hilo.take() {
            let _ = hilo.join();
        }
    }
}

struct Bucle {
    escucha: Escucha,
    partes: Arc<Partes>,
    parar: Arc<AtomicBool>,
    abiertas: Arc<AtomicUsize>,
}

impl Bucle {
    fn correr(mut self) {
        while !self.parar.load(Ordering::SeqCst) {
            match self.escucha.aceptar() {
                Ok(conexion) if !self.parar.load(Ordering::SeqCst) => self.atender_aparte(conexion),
                Ok(_) => {}
                // Un cliente que se fue antes de tiempo no detiene al servicio.
                Err(e) => eprintln!("No se pudo aceptar una conexión: {e}"),
            }
        }
    }

    fn atender_aparte(&self, conexion: std::fs::File) {
        if self.abiertas.fetch_add(1, Ordering::SeqCst) >= CONEXIONES_MAXIMAS {
            self.abiertas.fetch_sub(1, Ordering::SeqCst);
            return;
        }
        let (partes, abiertas) = (Arc::clone(&self.partes), Arc::clone(&self.abiertas));
        let lanzado = std::thread::Builder::new().name("conexión".into()).spawn(move || {
            let puede_cambiar = es_de_la_consola(&conexion);
            if let Err(e) = atender(conexion, &partes, puede_cambiar) {
                eprintln!("Conexión cerrada: {e}");
            }
            abiertas.fetch_sub(1, Ordering::SeqCst);
        });
        if lanzado.is_err() {
            self.abiertas.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::atomic::AtomicUsize;

    use flashfind_protocolo::{
        Aviso, Bienvenida, Pagina, Pregunta, Respuesta, Saludo, TOPE_DEL_CLIENTE, TOPE_DEL_SERVICIO, TipoConexion,
        VERSION, enviar, recibir,
    };

    use super::*;
    use crate::administracion::pruebas::Anota;
    use crate::atencion::Buscador;
    use crate::avisos::Repartidor;

    struct Fijo;

    impl Buscador for Fijo {
        fn responder(&self, pregunta: &Pregunta) -> Respuesta {
            Respuesta::Pagina(Pagina { total: pregunta.desde as u64, entradas: 3, filas: vec![], microsegundos: 0 })
        }
        fn entradas(&self) -> u64 {
            3
        }
    }

    fn partes(avisos: Arc<Repartidor>) -> Arc<Partes> {
        Arc::new(Partes { buscador: Box::new(Fijo), avisos, administrador: Box::new(Anota::default()) })
    }

    fn nombre_unico() -> String {
        static CUENTA: AtomicUsize = AtomicUsize::new(0);
        format!(r"\\.\pipe\FlashFind-servidor-{}-{}", std::process::id(), CUENTA.fetch_add(1, Ordering::Relaxed))
    }

    fn abrir(nombre: &str, tipo: TipoConexion) -> std::fs::File {
        let mut conexion = conectar(nombre, false).unwrap();
        enviar(&mut conexion, &Saludo { version: VERSION, tipo }, TOPE_DEL_CLIENTE).unwrap();
        let bienvenida: Bienvenida = recibir(&mut conexion, TOPE_DEL_SERVICIO).unwrap();
        assert_eq!(bienvenida, Bienvenida { version: VERSION, entradas: 3 });
        conexion
    }

    #[test]
    fn contesta_y_avisa_por_la_tuberia_y_se_detiene() {
        let nombre = nombre_unico();
        let repartidor = Arc::new(Repartidor::default());
        let servidor = Servidor::iniciar(&nombre, partes(Arc::clone(&repartidor))).unwrap();

        let mut avisos = abrir(&nombre, TipoConexion::Avisos);
        let mut consultas = abrir(&nombre, TipoConexion::Consultas);
        let pregunta = Pregunta {
            texto: "x".into(),
            distinguir_mayusculas: false,
            palabra_completa: false,
            orden: Default::default(),
            direccion: Default::default(),
            desde: 42,
            cuantos: 1,
            ahora: 0,
            desfase_seg: 0,
        };
        enviar(&mut consultas, &pregunta, TOPE_DEL_CLIENTE).unwrap();
        let respuesta: Respuesta = recibir(&mut consultas, TOPE_DEL_SERVICIO).unwrap();
        assert!(matches!(respuesta, Respuesta::Pagina(Pagina { total: 42, .. })));

        repartidor.esperar_suscritos(1);
        repartidor.repartir(&Aviso::IndiceAlDia { entradas: 4 });
        assert_eq!(recibir::<Aviso>(&mut avisos, TOPE_DEL_SERVICIO).unwrap(), Aviso::IndiceAlDia { entradas: 4 });

        servidor.detener();
        assert!(conectar(&nombre, false).is_err(), "ya no escucha");
    }

    #[test]
    fn no_arranca_si_otro_tiene_la_tuberia() {
        let nombre = nombre_unico();
        let _otro = Escucha::nueva(&nombre).unwrap();
        assert!(Servidor::iniciar(&nombre, partes(Arc::default())).is_err());
    }
}
