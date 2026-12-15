//! El panel de vista previa de la ventana completa: qué archivo se está
//! mostrando, lo que se sacó de él y el visor de Windows, si lo usa. Lo
//! lento (leer el disco, pedir la miniatura) va en un hilo propio que solo
//! existe mientras la ventana completa está abierta. Cómo se dibuja está en
//! `completa::previa`.

pub mod ajustes;
mod colores;
mod contenido;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use flashfind_protocolo::Fila;
use gpui_kit::{RenderImage, SharedString};

pub use ajustes::AjustesPrevia;
pub use colores::Tramo;
pub use contenido::Contenido;

use crate::busqueda::estado::ruta_de;
use crate::sistema::visor::{Lugar, Visor};

/// Lo que se ve en el panel ahora.
pub enum Mostrado {
    Nada(&'static str),
    Cargando,
    /// El texto con los colores del código (si los hay).
    Texto(SharedString, Arc<[Tramo]>),
    Imagen(Arc<RenderImage>),
    /// Markdown con formato (títulos, listas, tablas, código).
    Markdown(SharedString),
    /// El visor de Windows: se abre al saber dónde va (al dibujar).
    Visor,
}

/// El visor abierto y dónde está. Lo comparten el estado y el dibujo, que es
/// quien sabe dónde quedó el panel.
#[derive(Default)]
pub struct HuecoDelVisor {
    visor: Option<Visor>,
    lugar: Lugar,
}

impl HuecoDelVisor {
    /// Lo abre la primera vez y lo mueve si el panel cambió de lugar.
    pub fn poner(&mut self, padre: isize, lugar: Lugar, ruta: &std::path::Path) {
        match &self.visor {
            Some(visor) if self.lugar != lugar => visor.mover(lugar),
            Some(_) => {}
            None => self.visor = Visor::abrir(padre, lugar, ruta),
        }
        self.lugar = lugar;
    }

    /// Lo cierra y suelta su proceso.
    pub fn quitar(&mut self) {
        self.visor = None;
    }
}

struct Encargo {
    numero: u64,
    ruta: PathBuf,
    es_carpeta: bool,
    tamano: u64,
    ajustes: AjustesPrevia,
    oscuro: bool,
}

pub struct VistaPrevia {
    pedidos: Sender<Encargo>,
    numero: u64,
    /// El archivo que se muestra (o se está pidiendo), con qué ajustes y en qué tema.
    actual: Option<(PathBuf, AjustesPrevia, bool)>,
    pub mostrado: Mostrado,
    pub hueco: Rc<RefCell<HuecoDelVisor>>,
    /// El ancho mientras se arrastra el borde; se guarda al soltar.
    pub ancho: f32,
    pub arrastrando: bool,
}

impl VistaPrevia {
    /// `listo` se llama desde el hilo de la vista previa con lo que se sacó.
    /// Si no se pudo crear el hilo, el panel solo muestra los detalles.
    pub fn lanzar(ancho: u32, listo: impl Fn(u64, Contenido) + Send + 'static) -> Self {
        let (pedidos, recibidos) = mpsc::channel::<Encargo>();
        let _ = std::thread::Builder::new().name("vista-previa".into()).spawn(move || {
            crate::sistema::miniatura::preparar_hilo();
            let herramientas = contenido::Herramientas::default();
            while let Ok(primero) = recibidos.recv() {
                // Bajando rápido por la lista solo importa el último.
                let e = recibidos.try_iter().last().unwrap_or(primero);
                let pedido = contenido::Pedido {
                    ruta: &e.ruta,
                    es_carpeta: e.es_carpeta,
                    tamano: e.tamano,
                    ajustes: &e.ajustes,
                    oscuro: e.oscuro,
                };
                listo(e.numero, contenido::sacar(&pedido, &herramientas));
            }
        });
        Self {
            pedidos,
            numero: 0,
            actual: None,
            mostrado: Mostrado::Nada("Elige un archivo para verlo aquí"),
            hueco: Rc::default(),
            ancho: ancho as f32,
            arrastrando: false,
        }
    }

    /// Sigue a la fila elegida: si cambió (o cambiaron los ajustes), la pide.
    /// `true` si hay que volver a dibujar.
    pub fn seguir(&mut self, fila: Option<&Fila>, ajustes: &AjustesPrevia, oscuro: bool) -> bool {
        let Some(fila) = fila else {
            let habia = self.actual.take().is_some();
            self.hueco.borrow_mut().quitar();
            self.mostrado = Mostrado::Nada("Elige un archivo para verlo aquí");
            return habia;
        };
        let ruta = ruta_de(fila);
        if self.actual.as_ref().is_some_and(|(r, a, o)| *r == ruta && a == ajustes && *o == oscuro) {
            return false;
        }
        self.hueco.borrow_mut().quitar();
        self.numero += 1;
        self.mostrado = Mostrado::Cargando;
        let encargo = Encargo {
            numero: self.numero,
            ruta: ruta.clone(),
            es_carpeta: fila.es_carpeta,
            tamano: fila.tamano,
            ajustes: ajustes.clone(),
            oscuro,
        };
        if self.pedidos.send(encargo).is_err() {
            self.mostrado = Mostrado::Nada("Vista previa no disponible");
        }
        self.actual = Some((ruta, ajustes.clone(), oscuro));
        true
    }

    /// Solo vale lo del último pedido. `true` si cambió lo que se ve.
    pub fn recibir(&mut self, numero: u64, contenido: Contenido) -> bool {
        if numero != self.numero {
            return false;
        }
        self.mostrado = match contenido {
            Contenido::Texto(t, _) if self.con_formato() => Mostrado::Markdown(t.into()),
            Contenido::Texto(t, tramos) => Mostrado::Texto(t.into(), tramos.into()),
            Contenido::Imagen(p) => {
                crate::sistema::iconos::a_imagen(p).map_or(Mostrado::Nada("Sin vista previa"), Mostrado::Imagen)
            }
            Contenido::Visor => Mostrado::Visor,
            Contenido::Nada(motivo) => Mostrado::Nada(motivo),
        };
        true
    }

    /// Si lo que se muestra es Markdown y se pidió con formato.
    fn con_formato(&self) -> bool {
        self.actual.as_ref().is_some_and(|(ruta, ajustes, _)| ajustes.markdown && es_markdown(ruta))
    }

    /// El archivo que se está mostrando.
    pub fn ruta(&self) -> Option<&std::path::Path> {
        self.actual.as_ref().map(|(r, _, _)| r.as_path())
    }

    /// Al cerrar el panel: se suelta todo lo cargado (el visor y la imagen).
    pub fn soltar(&mut self) {
        self.hueco.borrow_mut().quitar();
        self.actual = None;
        self.mostrado = Mostrado::Nada("");
    }
}

/// `.md`, `.markdown` o `.mdx`.
fn es_markdown(ruta: &std::path::Path) -> bool {
    ruta.extension().is_some_and(|e| ["md", "markdown", "mdx"].iter().any(|m| e.eq_ignore_ascii_case(m)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_lo_de_markdown() {
        assert!(es_markdown(std::path::Path::new(r"C:\x\LEEME.MD")));
        assert!(es_markdown(std::path::Path::new("a.mdx")));
        assert!(!es_markdown(std::path::Path::new("a.txt")));
    }
}
