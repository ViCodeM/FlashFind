//! Las carpetas de red (`\\servidor\carpeta`): se recorren y se vigilan con
//! los avisos de cambios de la red, como cualquier carpeta, pero leyendo
//! como el usuario de la consola (ver [`crate::usuario`]).

use std::sync::Arc;

use flashfind_dominio::{Cambio, Corte, EntradaNueva, ErrorFuente, FuenteVolumen, VigilanteCambios};
use flashfind_fuente_recorrido::FuenteRecorrido;
use flashfind_indexador::{Candidata, Destino};

use crate::usuario::{ComoUsuario, Usuario};

const RED: &str = "red";

/// Cómo leer una carpeta de red. Sin `usuario` (modo consola) se lee como
/// quien corre el programa.
pub fn destino_de_red(ruta: &str, usuario: Option<Arc<Usuario>>) -> Destino {
    let mut interna = FuenteRecorrido::nueva(ruta);
    if let Some(u) = &usuario {
        let u = Arc::clone(u);
        // Hilos que nacen solo para este recorrido: sin permiso, ven «sin acceso».
        interna = interna.con_hilos_preparados(Arc::new(move || {
            let _ = u.para_siempre_en_este_hilo();
        }));
    }
    let fuente = Arc::new(ComoUsuarioFuente { interna, usuario });
    Destino { nombre: ruta.to_string(), candidatas: vec![Candidata { tipo: RED, fuente }] }
}

struct ComoUsuarioFuente {
    interna: FuenteRecorrido,
    usuario: Option<Arc<Usuario>>,
}

struct ComoUsuarioVigilante {
    interno: Box<dyn VigilanteCambios>,
    usuario: Option<Arc<Usuario>>,
}

/// Mientras viva lo devuelto, este hilo lee como el usuario.
fn como(usuario: &Option<Arc<Usuario>>) -> Result<Option<ComoUsuario>, ErrorFuente> {
    usuario
        .as_ref()
        .map(|u| u.en_este_hilo())
        .transpose()
        .map_err(|e| ErrorFuente::io("no se pudo leer la red como el usuario del equipo", e))
}

impl FuenteVolumen for ComoUsuarioFuente {
    fn raiz(&self) -> &str {
        self.interna.raiz()
    }

    fn clave_raiz(&self) -> u64 {
        self.interna.clave_raiz()
    }

    fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
        let _como = como(&self.usuario)?;
        self.interna.enumerar(destino)
    }

    fn vigilar(&self) -> Result<Box<dyn VigilanteCambios>, ErrorFuente> {
        let _como = como(&self.usuario)?;
        let interno = self.interna.vigilar()?;
        Ok(Box::new(ComoUsuarioVigilante { interno, usuario: self.usuario.clone() }))
    }
}

impl VigilanteCambios for ComoUsuarioVigilante {
    fn esperar(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let _como = como(&self.usuario)?;
        self.interno.esperar(destino)
    }

    fn ponerse_al_dia(&mut self, destino: &mut dyn FnMut(Cambio)) -> Result<(), ErrorFuente> {
        let _como = como(&self.usuario)?;
        self.interno.ponerse_al_dia(destino)
    }

    fn marca(&self) -> Option<Vec<u8>> {
        self.interno.marca()
    }

    fn corte(&self) -> Option<Corte> {
        self.interno.corte()
    }
}

/// Espera (sin gastar) a que cambie la red del equipo: se conectó, se
/// desconectó o cambió de dirección. Es el momento de reintentar.
pub fn esperar_cambio_de_red() -> std::io::Result<()> {
    use windows_sys::Win32::NetworkManagement::IpHelper::NotifyAddrChange;
    // SAFETY: sin handle ni OVERLAPPED (nulos) la llamada espera aquí mismo.
    let resultado = unsafe { NotifyAddrChange(std::ptr::null_mut(), std::ptr::null()) };
    if resultado != 0 {
        return Err(std::io::Error::from_raw_os_error(resultado as i32));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Por la carpeta compartida de administración del propio equipo; si
    /// esta cuenta no la puede abrir, la prueba no tiene con qué y no dice nada.
    #[test]
    fn lee_y_vigila_una_carpeta_por_la_red() {
        let carpeta = tempfile::tempdir().unwrap();
        std::fs::write(carpeta.path().join("hola.txt"), b"x").unwrap();
        let local = carpeta.path().to_string_lossy().replacen(':', "$", 1);
        let ruta = format!(r"\\localhost\{local}");
        if std::fs::read_dir(&ruta).is_err() {
            return;
        }
        // Con hilos preparados, como cuando se lee como el usuario: avisos con hilo propio.
        let fuente = FuenteRecorrido::nueva(&ruta).con_hilos_preparados(Arc::new(|| {}));
        let fuente = ComoUsuarioFuente { interna: fuente, usuario: None };
        let mut nombres = Vec::new();
        fuente.enumerar(&mut |e| nombres.push(e.nombre)).unwrap();
        assert!(nombres.iter().any(|n| n == "hola.txt"), "{nombres:?}");
        let mut vigilante = fuente.vigilar().unwrap();
        std::fs::write(carpeta.path().join("nuevo.txt"), b"x").unwrap();
        let mut cambios = 0;
        vigilante.esperar(&mut |_| cambios += 1).unwrap();
        assert!(cambios > 0);
    }
}
