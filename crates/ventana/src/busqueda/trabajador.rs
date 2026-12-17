//! Pregunta al servicio en su propio hilo para que la pantalla nunca espere.
//! Si llegan varios pedidos mientras contesta uno (se escribe rápido), solo
//! se pregunta el último. Si la conexión se cae (el servicio se reinició), se
//! vuelve a abrir una vez antes de dar el error.

use std::io;
use std::sync::mpsc::{self, Receiver, Sender};

use flashfind_protocolo::cliente::Consultas;
use flashfind_protocolo::{Pregunta, Respuesta};

use super::dentro::{self, Avance, Entorno, Hallado};
use super::estado::Pedido;

/// Quien contesta las preguntas (el servicio, o uno de prueba).
pub trait Preguntador: Send {
    fn preguntar(&mut self, pregunta: &Pregunta) -> io::Result<Respuesta>;
}

impl Preguntador for Consultas {
    fn preguntar(&mut self, pregunta: &Pregunta) -> io::Result<Respuesta> {
        Consultas::preguntar(self, pregunta)
    }
}

pub type Conector = Box<dyn FnMut() -> io::Result<Box<dyn Preguntador>> + Send>;

/// Abre una conexión nueva con el servicio.
pub fn al_servicio() -> Conector {
    Box::new(|| Consultas::conectar().map(|(c, _)| Box::new(c) as Box<dyn Preguntador>))
}

pub struct Trabajador {
    pedidos: Sender<Pedido>,
}

/// Lo que contesta el hilo a un pedido: la respuesta (o por qué no la hay)
/// y, con `texto:`, cómo va la búsqueda dentro de los archivos.
#[derive(Debug)]
pub struct Contestacion {
    pub respuesta: Result<Respuesta, String>,
    pub avance: Option<Avance>,
}

impl Trabajador {
    /// `contestar` recibe el número del pedido y su respuesta (o por qué no la hay).
    pub fn lanzar(conectar: Conector, contestar: impl Fn(u64, Contestacion) + Send + 'static) -> io::Result<Self> {
        let (pedidos, recibidos) = mpsc::channel();
        std::thread::Builder::new().name("consultas".into()).spawn(move || {
            Atencion { recibidos, conectar, conexion: None, pendiente: None, guardado: None, contestar }.atender();
        })?;
        Ok(Self { pedidos })
    }

    pub fn pedir(&self, pedido: Pedido) {
        // Si el hilo terminó, el programa se está cerrando: no hay a quién decirle.
        let _ = self.pedidos.send(pedido);
    }
}

struct Atencion<C> {
    recibidos: Receiver<Pedido>,
    conectar: Conector,
    conexion: Option<Box<dyn Preguntador>>,
    /// Llegó mientras se buscaba dentro de los archivos: es el que sigue.
    pendiente: Option<Pedido>,
    /// Lo hallado con `texto:` la última vez.
    guardado: Option<Hallado>,
    contestar: C,
}

impl<C: Fn(u64, Contestacion)> Atencion<C> {
    fn atender(mut self) {
        while let Some(pedido) = self.siguiente() {
            let separada = flashfind_dominio::separar_texto(&pedido.pregunta.texto);
            match separada.texto {
                Some(texto) => {
                    let mut entorno = EnCurso { atencion: &mut self, numero: pedido.numero };
                    let mut guardado = entorno.atencion.guardado.take();
                    dentro::atender(&pedido.pregunta, &separada.resto, &texto, &mut guardado, &mut entorno);
                    self.guardado = guardado;
                }
                None => {
                    let respuesta = preguntar(&mut self.conexion, &mut self.conectar, &pedido.pregunta);
                    (self.contestar)(pedido.numero, Contestacion { respuesta, avance: None });
                }
            }
        }
    }

    /// El pedido que llegó mientras se buscaba o, si no, el más nuevo que espera.
    fn siguiente(&mut self) -> Option<Pedido> {
        match self.pendiente.take() {
            Some(p) => Some(self.recibidos.try_iter().last().unwrap_or(p)),
            None => el_ultimo(&self.recibidos),
        }
    }
}

/// Una búsqueda dentro de los archivos en curso, con su número de pedido.
struct EnCurso<'a, C> {
    atencion: &'a mut Atencion<C>,
    numero: u64,
}

impl<C: Fn(u64, Contestacion)> Entorno for EnCurso<'_, C> {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String> {
        let a = &mut *self.atencion;
        preguntar(&mut a.conexion, &mut a.conectar, pregunta)
    }

    fn otro_pedido(&mut self) -> bool {
        let a = &mut *self.atencion;
        if let Some(nuevo) = a.recibidos.try_iter().last() {
            a.pendiente = Some(nuevo);
        }
        a.pendiente.is_some()
    }

    fn mostrar(&mut self, respuesta: Result<Respuesta, String>, avance: Avance) {
        (self.atencion.contestar)(self.numero, Contestacion { respuesta, avance: Some(avance) });
    }
}

/// Espera un pedido y se queda con el más nuevo de los que ya esperan.
/// `None` cuando ya no habrá más (la barra se cerró).
fn el_ultimo(recibidos: &Receiver<Pedido>) -> Option<Pedido> {
    let primero = recibidos.recv().ok()?;
    Some(recibidos.try_iter().last().unwrap_or(primero))
}

fn preguntar(
    conexion: &mut Option<Box<dyn Preguntador>>,
    conectar: &mut Conector,
    pregunta: &Pregunta,
) -> Result<Respuesta, String> {
    for intento in 0..2 {
        if conexion.is_none() {
            *conexion = Some(conectar().map_err(explicar)?);
        }
        let Some(abierta) = conexion.as_mut() else { continue };
        match abierta.preguntar(pregunta) {
            Ok(respuesta) => return Ok(respuesta),
            Err(e) if intento == 1 => return Err(explicar(e)),
            Err(_) => *conexion = None,
        }
    }
    Err(explicar(io::ErrorKind::BrokenPipe.into()))
}

fn explicar(error: io::Error) -> String {
    if error.kind() == io::ErrorKind::NotFound {
        "El servicio de FlashFind no está corriendo.".into()
    } else {
        format!("No se pudo hablar con el servicio: {error}")
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::busqueda::estado::Busqueda;

    /// Contesta con el texto preguntado; falla las primeras `fallas` veces.
    struct Eco {
        fallas: Arc<Mutex<u32>>,
    }

    impl Preguntador for Eco {
        fn preguntar(&mut self, pregunta: &Pregunta) -> io::Result<Respuesta> {
            let mut fallas = self.fallas.lock().unwrap();
            if *fallas > 0 {
                *fallas -= 1;
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            Ok(Respuesta::ConsultaInvalida(pregunta.texto.clone()))
        }
    }

    fn conector(fallas: u32, aperturas: Arc<Mutex<u32>>) -> Conector {
        let fallas = Arc::new(Mutex::new(fallas));
        Box::new(move || {
            *aperturas.lock().unwrap() += 1;
            Ok(Box::new(Eco { fallas: fallas.clone() }) as Box<dyn Preguntador>)
        })
    }

    #[test]
    fn de_varios_pedidos_en_espera_solo_contesta_el_ultimo() {
        let (tx, rx) = mpsc::channel();
        let mut b = Busqueda::default();
        for texto in ["i", "in", "inf"] {
            tx.send(b.escribir(texto).unwrap()).unwrap();
        }
        assert_eq!(el_ultimo(&rx).unwrap().pregunta.texto, "inf");
        drop(tx);
        assert!(el_ultimo(&rx).is_none(), "sin pedidos y sin quien mande, termina");
    }

    #[test]
    fn si_se_cae_la_conexion_abre_otra_y_contesta() {
        let aperturas = Arc::new(Mutex::new(0));
        let mut conectar = conector(1, aperturas.clone());
        let mut conexion = None;
        let pregunta = Busqueda::default().escribir("hola").unwrap().pregunta;
        let respuesta = preguntar(&mut conexion, &mut conectar, &pregunta).unwrap();
        assert_eq!(respuesta, Respuesta::ConsultaInvalida("hola".into()));
        assert_eq!(*aperturas.lock().unwrap(), 2, "la primera conexión falló y se abrió otra");
    }

    #[test]
    fn sin_servicio_lo_dice_claro() {
        let mut conectar: Conector = Box::new(|| Err(io::ErrorKind::NotFound.into()));
        let pregunta = Busqueda::default().escribir("x").unwrap().pregunta;
        let error = preguntar(&mut None, &mut conectar, &pregunta).unwrap_err();
        assert_eq!(error, "El servicio de FlashFind no está corriendo.");
    }

    #[test]
    fn el_hilo_contesta_con_el_numero_del_pedido() {
        let (tx, rx) = mpsc::channel();
        let aperturas = Arc::new(Mutex::new(0));
        let trabajador = Trabajador::lanzar(conector(0, aperturas), move |n, r| tx.send((n, r)).unwrap()).unwrap();
        let pedido = Busqueda::default().escribir("abc").unwrap();
        let numero = pedido.numero;
        trabajador.pedir(pedido);
        let (n, r) = rx.recv().unwrap();
        assert_eq!(n, numero);
        assert!(matches!(r.respuesta, Ok(Respuesta::ConsultaInvalida(t)) if t == "abc"));
    }
}
