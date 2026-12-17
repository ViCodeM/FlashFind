//! Una conexión de tipo [`TipoConexion::Indice`](flashfind_protocolo::TipoConexion):
//! ver qué se indexa y, solo para quien está frente al equipo, cambiarlo o
//! pedir que se lea el disco otra vez.

use std::io::{self, Read, Write};

use flashfind_protocolo::{
    AjustesIndice, EstadoIndice, PedidoIndice, RespuestaIndice, TOPE_DEL_CLIENTE, TOPE_DEL_SERVICIO, enviar, recibir,
};

/// Quien sabe y cambia qué se indexa. El servicio guarda y se reinicia; las
/// pruebas, uno falso.
pub trait Administrador: Send + Sync {
    /// El estado sin `puede_cambiar` (eso depende de la conexión).
    fn estado(&self) -> EstadoIndice;
    /// Guarda los ajustes y vuelve a leer el disco.
    fn guardar(&self, ajustes: AjustesIndice) -> Result<(), String>;
    /// Vuelve a leer el disco con los mismos ajustes.
    fn reconstruir(&self) -> Result<(), String>;
}

const SOLO_DESDE_EL_EQUIPO: &str = "Solo quien usa este equipo puede cambiar qué se indexa";

/// Contesta pedidos hasta que el cliente cierra.
pub fn administrar(
    conexion: &mut (impl Read + Write),
    administrador: &dyn Administrador,
    puede_cambiar: bool,
) -> io::Result<()> {
    loop {
        let pedido: PedidoIndice = recibir(conexion, TOPE_DEL_CLIENTE)?;
        enviar(conexion, &contestar(pedido, administrador, puede_cambiar), TOPE_DEL_SERVICIO)?;
    }
}

fn contestar(pedido: PedidoIndice, administrador: &dyn Administrador, puede_cambiar: bool) -> RespuestaIndice {
    let hecho = |resultado: Result<(), String>| match resultado {
        Ok(()) => RespuestaIndice::Reconstruyendo,
        Err(motivo) => RespuestaIndice::Rechazado(motivo),
    };
    match pedido {
        PedidoIndice::Estado => RespuestaIndice::Estado(EstadoIndice { puede_cambiar, ..administrador.estado() }),
        _ if !puede_cambiar => RespuestaIndice::Rechazado(SOLO_DESDE_EL_EQUIPO.into()),
        PedidoIndice::Guardar(ajustes) => hecho(administrador.guardar(ajustes)),
        PedidoIndice::Reconstruir => hecho(administrador.reconstruir()),
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    use std::sync::Mutex;

    use super::*;

    /// Anota lo que se le pide; sirve a las pruebas de otros módulos.
    #[derive(Default)]
    pub(crate) struct Anota(pub(crate) Mutex<Vec<String>>);

    impl Administrador for Anota {
        fn estado(&self) -> EstadoIndice {
            EstadoIndice {
                unidades: vec!['C'],
                ajustes: AjustesIndice::default(),
                entradas: 5,
                actualizado: 1,
                puede_cambiar: true,
                red: Vec::new(),
            }
        }
        fn guardar(&self, ajustes: AjustesIndice) -> Result<(), String> {
            if ajustes.excluidas.is_empty() {
                return Err("nada".into());
            }
            self.0.lock().unwrap().push("guardar".into());
            Ok(())
        }
        fn reconstruir(&self) -> Result<(), String> {
            self.0.lock().unwrap().push("reconstruir".into());
            Ok(())
        }
    }

    #[test]
    fn cualquiera_ve_el_estado_con_su_permiso() {
        let anota = Anota::default();
        let RespuestaIndice::Estado(estado) = contestar(PedidoIndice::Estado, &anota, false) else { panic!() };
        assert!(!estado.puede_cambiar);
        assert_eq!(estado.entradas, 5);
    }

    #[test]
    fn sin_permiso_no_cambia_nada() {
        let anota = Anota::default();
        let ajustes = AjustesIndice { excluidas: vec![r"C:\x".into()], ..Default::default() };
        for pedido in [PedidoIndice::Reconstruir, PedidoIndice::Guardar(ajustes)] {
            assert!(matches!(contestar(pedido, &anota, false), RespuestaIndice::Rechazado(_)));
        }
        assert!(anota.0.lock().unwrap().is_empty());
    }

    #[test]
    fn con_permiso_guarda_reconstruye_o_dice_por_que_no() {
        let anota = Anota::default();
        let ajustes = AjustesIndice { excluidas: vec![r"C:\x".into()], ..Default::default() };
        assert_eq!(contestar(PedidoIndice::Guardar(ajustes), &anota, true), RespuestaIndice::Reconstruyendo);
        assert_eq!(contestar(PedidoIndice::Reconstruir, &anota, true), RespuestaIndice::Reconstruyendo);
        let vacio = PedidoIndice::Guardar(AjustesIndice::default());
        assert_eq!(contestar(vacio, &anota, true), RespuestaIndice::Rechazado("nada".into()));
        assert_eq!(*anota.0.lock().unwrap(), ["guardar", "reconstruir"]);
    }
}
