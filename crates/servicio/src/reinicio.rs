//! El [`Administrador`] del servicio: guarda los ajustes en su carpeta
//! privada, deja pedido leer el disco desde cero y se reinicia. Reiniciar el
//! proceso es la forma limpia de soltar la vigilancia de cada unidad.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use flashfind_protocolo::{AjustesIndice, CarpetaRed, EstadoIndice};

use crate::administracion::Administrador;
use crate::ajustes::{ArchivoAjustes, validar};
use crate::avisos::Repartidor;

/// Lo que el administrador necesita del equipo y del índice.
pub trait Sistema: Send + Sync {
    /// Letras de las unidades que se pueden indexar.
    fn unidades(&self) -> Vec<char>;
    fn entradas(&self) -> u64;
    /// Pide que el servicio se detenga y vuelva a arrancar (no espera).
    fn reiniciar(&self) -> io::Result<()>;
    /// Cómo le fue a cada carpeta de red.
    fn red(&self) -> Vec<CarpetaRed> {
        Vec::new()
    }
}

pub struct DelServicio {
    archivo: ArchivoAjustes,
    avisos: Arc<Repartidor>,
    sistema: Box<dyn Sistema>,
    reiniciando: AtomicBool,
}

impl DelServicio {
    pub fn nuevo(archivo: ArchivoAjustes, avisos: Arc<Repartidor>, sistema: Box<dyn Sistema>) -> Self {
        Self { archivo, avisos, sistema, reiniciando: AtomicBool::new(false) }
    }

    /// Releer y reiniciar, una sola vez aunque lleguen varios pedidos.
    fn releer(&self) -> Result<(), String> {
        if self.reiniciando.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let hecho = self.archivo.pedir_releer().and_then(|()| self.sistema.reiniciar());
        hecho.map_err(|e| {
            self.reiniciando.store(false, Ordering::SeqCst);
            format!("No se pudo reiniciar el servicio: {e}")
        })
    }
}

impl Administrador for DelServicio {
    fn estado(&self) -> EstadoIndice {
        EstadoIndice {
            unidades: self.sistema.unidades(),
            ajustes: self.archivo.leer(),
            entradas: self.sistema.entradas(),
            actualizado: self.avisos.actualizado(),
            puede_cambiar: false,
            red: self.sistema.red(),
        }
    }

    fn guardar(&self, ajustes: AjustesIndice) -> Result<(), String> {
        let ajustes = validar(ajustes, &self.sistema.unidades())?;
        self.archivo.guardar(&ajustes).map_err(|e| format!("No se pudieron guardar los ajustes: {e}"))?;
        self.releer()
    }

    fn reconstruir(&self) -> Result<(), String> {
        self.releer()
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[derive(Default)]
    struct Falso(Arc<AtomicUsize>);

    impl Sistema for Falso {
        fn unidades(&self) -> Vec<char> {
            vec!['C', 'D']
        }
        fn entradas(&self) -> u64 {
            9
        }
        fn reiniciar(&self) -> io::Result<()> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn armar() -> (tempfile::TempDir, DelServicio, Arc<AtomicUsize>) {
        let carpeta = tempfile::tempdir().unwrap();
        let reinicios = Arc::new(AtomicUsize::new(0));
        let archivo = ArchivoAjustes::en(carpeta.path().to_path_buf());
        let servicio = DelServicio::nuevo(archivo, Arc::default(), Box::new(Falso(Arc::clone(&reinicios))));
        (carpeta, servicio, reinicios)
    }

    #[test]
    fn guarda_limpio_pide_releer_y_reinicia_una_vez() {
        let (carpeta, servicio, reinicios) = armar();
        let pedidos = AjustesIndice {
            sin_unidades: vec!['d'],
            excluidas: vec![r"c:\Dev\".into()],
            red: vec![r"\\srv\x\".into()],
        };
        servicio.guardar(pedidos).unwrap();
        servicio.reconstruir().unwrap();
        let estado = servicio.estado();
        let limpios =
            AjustesIndice { sin_unidades: vec!['D'], excluidas: vec![r"C:\Dev".into()], red: vec![r"\\srv\x".into()] };
        assert_eq!(estado.ajustes, limpios);
        assert_eq!((estado.unidades, estado.entradas), (vec!['C', 'D'], 9));
        assert!(ArchivoAjustes::en(carpeta.path().to_path_buf()).hay_que_releer());
        assert_eq!(reinicios.load(Ordering::SeqCst), 1, "el segundo pedido no reinicia otra vez");
    }

    #[test]
    fn lo_invalido_no_se_guarda_ni_reinicia() {
        let (_carpeta, servicio, reinicios) = armar();
        let malos = AjustesIndice { sin_unidades: vec!['C', 'D'], excluidas: vec![], red: vec![] };
        assert!(servicio.guardar(malos).is_err());
        assert_eq!(servicio.estado().ajustes, AjustesIndice::default());
        assert_eq!(reinicios.load(Ordering::SeqCst), 0);
    }
}
