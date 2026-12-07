//! Atiende una conexión, venga de una tubería o de donde sea: saluda,
//! contesta preguntas o empuja avisos. Cualquier mensaje malo cierra solo esa
//! conexión; el servicio sigue.

use std::io::{self, Read, Write};

use flashfind_indexador::Indexador;
use flashfind_protocolo::{
    Bienvenida, Pregunta, Respuesta, Saludo, TOPE_DEL_CLIENTE, TOPE_DEL_SERVICIO, TipoConexion, VERSION, enviar,
    recibir,
};

use crate::administracion::{Administrador, administrar};
use crate::avisos::Repartidor;

/// Lo que hace falta para atender cualquier tipo de conexión.
pub struct Partes {
    pub buscador: Box<dyn Buscador>,
    pub avisos: std::sync::Arc<Repartidor>,
    pub administrador: Box<dyn Administrador>,
}

/// Quien contesta las búsquedas. El servicio usa el [`Indexador`]; las
/// pruebas, uno falso.
pub trait Buscador: Send + Sync {
    fn responder(&self, pregunta: &Pregunta) -> Respuesta;
    fn entradas(&self) -> u64;
}

impl Buscador for Indexador {
    fn responder(&self, pregunta: &Pregunta) -> Respuesta {
        Indexador::responder(self, pregunta)
    }

    fn entradas(&self) -> u64 {
        self.indice().len() as u64
    }
}

/// Devuelve cuando el cliente cierra (eso no es error) o cuando algo falla.
/// `puede_cambiar`: si quien se conectó está frente al equipo.
pub fn atender(mut conexion: impl Read + Write, partes: &Partes, puede_cambiar: bool) -> io::Result<()> {
    let saludo: Saludo = recibir(&mut conexion, TOPE_DEL_CLIENTE)?;
    let bienvenida = Bienvenida { version: VERSION, entradas: partes.buscador.entradas() };
    enviar(&mut conexion, &bienvenida, TOPE_DEL_SERVICIO)?;
    if saludo.version != VERSION {
        // El cliente ve la versión en la bienvenida y sabe por qué se cerró.
        return Ok(());
    }
    let resultado = match saludo.tipo {
        TipoConexion::Consultas => contestar(&mut conexion, partes.buscador.as_ref()),
        TipoConexion::Avisos => empujar_avisos(&mut conexion, &partes.avisos),
        TipoConexion::Indice => administrar(&mut conexion, partes.administrador.as_ref(), puede_cambiar),
    };
    match resultado {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof || e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        otro => otro,
    }
}

fn contestar(conexion: &mut (impl Read + Write), buscador: &dyn Buscador) -> io::Result<()> {
    loop {
        let pregunta: Pregunta = recibir(conexion, TOPE_DEL_CLIENTE)?;
        enviar(conexion, &buscador.responder(&pregunta), TOPE_DEL_SERVICIO)?;
    }
}

/// Cada aviso sale en cuanto pasa; si el cliente se fue, la escritura falla y se termina.
fn empujar_avisos(conexion: &mut impl Write, avisos: &Repartidor) -> io::Result<()> {
    for aviso in avisos.suscribir() {
        enviar(conexion, &aviso, TOPE_DEL_SERVICIO)?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use std::io::{PipeReader, PipeWriter, pipe};
    use std::sync::Arc;
    use std::thread;

    use flashfind_protocolo::{Aviso, Direccion, Orden, Pagina, PedidoIndice, RespuestaIndice};

    use super::*;
    use crate::administracion::pruebas::Anota;

    /// Una punta de un tubo de dos sentidos, en memoria.
    struct Punta(PipeReader, PipeWriter);

    impl Read for Punta {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }

    impl Write for Punta {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.1.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.1.flush()
        }
    }

    fn tubo() -> (Punta, Punta) {
        let (a_lee, b_escribe) = pipe().unwrap();
        let (b_lee, a_escribe) = pipe().unwrap();
        (Punta(a_lee, a_escribe), Punta(b_lee, b_escribe))
    }

    struct Eco;

    impl Buscador for Eco {
        fn responder(&self, pregunta: &Pregunta) -> Respuesta {
            if pregunta.texto.is_empty() {
                return Respuesta::ConsultaInvalida("vacía".into());
            }
            Respuesta::Pagina(Pagina {
                total: pregunta.texto.len() as u64,
                entradas: 7,
                filas: vec![],
                microsegundos: 0,
            })
        }
        fn entradas(&self) -> u64 {
            7
        }
    }

    fn pregunta(texto: &str) -> Pregunta {
        Pregunta {
            texto: texto.into(),
            distinguir_mayusculas: false,
            palabra_completa: false,
            orden: Orden::Relevancia,
            direccion: Direccion::Ascendente,
            desde: 0,
            cuantos: 10,
            ahora: 0,
            desfase_seg: 0,
        }
    }

    fn servir(repartidor: &Arc<Repartidor>) -> (Punta, thread::JoinHandle<io::Result<()>>) {
        let (cliente, servicio) = tubo();
        let partes = Partes {
            buscador: Box::new(Eco),
            avisos: Arc::clone(repartidor),
            administrador: Box::new(Anota::default()),
        };
        (cliente, thread::spawn(move || atender(servicio, &partes, true)))
    }

    fn saludar(cliente: &mut Punta, version: u16, tipo: TipoConexion) -> Bienvenida {
        enviar(cliente, &Saludo { version, tipo }, TOPE_DEL_CLIENTE).unwrap();
        recibir(cliente, TOPE_DEL_SERVICIO).unwrap()
    }

    #[test]
    fn saluda_y_contesta_hasta_que_el_cliente_cierra() {
        let (mut cliente, servicio) = servir(&Arc::new(Repartidor::default()));
        assert_eq!(
            saludar(&mut cliente, VERSION, TipoConexion::Consultas),
            Bienvenida { version: VERSION, entradas: 7 }
        );
        for (texto, total) in [("abc", 3), ("abcde", 5)] {
            enviar(&mut cliente, &pregunta(texto), TOPE_DEL_CLIENTE).unwrap();
            let respuesta: Respuesta = recibir(&mut cliente, TOPE_DEL_SERVICIO).unwrap();
            assert!(matches!(respuesta, Respuesta::Pagina(Pagina { total: t, .. }) if t == total));
        }
        drop(cliente);
        assert!(servicio.join().unwrap().is_ok(), "cerrar no es un error");
    }

    #[test]
    fn otra_version_recibe_la_bienvenida_y_se_cierra() {
        let (mut cliente, servicio) = servir(&Arc::new(Repartidor::default()));
        assert_eq!(saludar(&mut cliente, VERSION + 1, TipoConexion::Consultas).version, VERSION);
        assert!(servicio.join().unwrap().is_ok());
        enviar(&mut cliente, &pregunta("x"), TOPE_DEL_CLIENTE).ok();
        assert!(recibir::<Respuesta>(&mut cliente, TOPE_DEL_SERVICIO).is_err(), "ya no contesta");
    }

    #[test]
    fn un_mensaje_basura_cierra_solo_esa_conexion() {
        let (mut cliente, servicio) = servir(&Arc::new(Repartidor::default()));
        saludar(&mut cliente, VERSION, TipoConexion::Consultas);
        cliente.write_all(&u32::MAX.to_le_bytes()).unwrap();
        assert_eq!(servicio.join().unwrap().unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn los_avisos_llegan_a_cada_suscrito_al_momento() {
        let repartidor = Arc::new(Repartidor::default());
        let (mut uno, _) = servir(&repartidor);
        let (mut dos, _) = servir(&repartidor);
        saludar(&mut uno, VERSION, TipoConexion::Avisos);
        saludar(&mut dos, VERSION, TipoConexion::Avisos);
        repartidor.esperar_suscritos(2);
        repartidor.repartir(&Aviso::IndiceAlDia { entradas: 9 });
        for cliente in [&mut uno, &mut dos] {
            assert_eq!(recibir::<Aviso>(cliente, TOPE_DEL_SERVICIO).unwrap(), Aviso::IndiceAlDia { entradas: 9 });
        }
    }

    #[test]
    fn la_conexion_de_indice_contesta_su_estado() {
        let (mut cliente, _) = servir(&Arc::new(Repartidor::default()));
        saludar(&mut cliente, VERSION, TipoConexion::Indice);
        enviar(&mut cliente, &PedidoIndice::Estado, TOPE_DEL_CLIENTE).unwrap();
        let respuesta: RespuestaIndice = recibir(&mut cliente, TOPE_DEL_SERVICIO).unwrap();
        assert!(matches!(respuesta, RespuestaIndice::Estado(e) if e.puede_cambiar && e.entradas == 5));
    }
}
