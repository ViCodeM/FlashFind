//! El panel de vista previa de la ventana completa: qué archivo se está
//! mostrando, lo que se sacó de él y el visor de Windows, si lo usa. Lo
//! lento (leer el disco, pedir la miniatura) va en un hilo propio que solo
//! existe mientras la ventana completa está abierta. Cómo se dibuja está en
//! `completa::previa`.

pub mod ajustes;
mod audio;
mod colores;
mod contenido;
pub mod video;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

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
    /// El reproductor de video, también se abre al dibujar.
    Video,
    /// Un audio: el mismo reproductor, con la portada y las etiquetas encima.
    Audio(Rc<Cancion>),
}

/// Lo que se muestra de un audio mientras suena.
pub struct Cancion {
    pub portada: Option<Arc<RenderImage>>,
    /// El título de sus etiquetas o, si no trae, el nombre del archivo.
    pub titulo: SharedString,
    /// Artista · Álbum · Año.
    pub quien: SharedString,
    /// Género · Pista.
    pub extra: SharedString,
    /// kbps · kHz · canales.
    pub calidad: SharedString,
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
    /// El último pedido, para que el hilo deje a medias lo que ya no se ve.
    ultimo: Arc<AtomicU64>,
    /// El archivo que se muestra (o se está pidiendo), con qué ajustes y en qué tema.
    actual: Option<(PathBuf, AjustesPrevia, bool)>,
    pub mostrado: Mostrado,
    pub hueco: Rc<RefCell<HuecoDelVisor>>,
    pub video: Rc<RefCell<video::HuecoDelVideo>>,
    /// Ya hay un repintado pedido para mover la barra de tiempo.
    pub reloj_pedido: bool,
    /// Imágenes que ya no se ven: la ventana las quita de la memoria de la
    /// tarjeta de video al dibujar (`soltar_imagenes`).
    por_soltar: Vec<Arc<RenderImage>>,
    /// Hasta cuándo se repinta aunque el video no suene: al abrirlo o
    /// tocarlo, el reproductor tarda un poco en cambiar de estado.
    vigilar_hasta: Option<Instant>,
    /// Dónde quedó la barra de tiempo (x y ancho), para saber dónde se tocó.
    pub barra: Rc<Cell<(f32, f32)>>,
    /// Lo mismo para la barra del volumen.
    pub barra_volumen: Rc<Cell<(f32, f32)>>,
    /// El ancho mientras se arrastra el borde; se guarda al soltar.
    pub ancho: f32,
    pub arrastrando: bool,
}

impl VistaPrevia {
    /// `listo` se llama desde el hilo de la vista previa con lo que se sacó.
    /// Si no se pudo crear el hilo, el panel solo muestra los detalles.
    pub fn lanzar(ancho: u32, listo: impl Fn(u64, Contenido) + Send + 'static) -> Self {
        let (pedidos, recibidos) = mpsc::channel::<Encargo>();
        let ultimo = Arc::new(AtomicU64::new(0));
        let ultimo_del_hilo = ultimo.clone();
        let _ = std::thread::Builder::new().name("vista-previa".into()).spawn(move || {
            crate::sistema::miniatura::preparar_hilo();
            let herramientas = contenido::Herramientas::default();
            while let Ok(primero) = recibidos.recv() {
                // Bajando rápido por la lista solo importa el último.
                let e = recibidos.try_iter().last().unwrap_or(primero);
                let adelanto = |c| listo(e.numero, c);
                let cancelado = || ultimo_del_hilo.load(Ordering::Relaxed) != e.numero;
                let pedido = contenido::Pedido {
                    adelanto: &adelanto,
                    cancelado: &cancelado,
                    ruta: &e.ruta,
                    es_carpeta: e.es_carpeta,
                    tamano: e.tamano,
                    ajustes: &e.ajustes,
                    oscuro: e.oscuro,
                };
                // Un archivo raro que haga fallar al lector no cierra la ventana.
                let sacado = crate::sistema::fallos::atrapar(|| contenido::sacar(&pedido, &herramientas));
                listo(e.numero, sacado.unwrap_or(Contenido::Nada("No se pudo mostrar este archivo.")));
            }
        });
        Self {
            pedidos,
            numero: 0,
            ultimo,
            actual: None,
            mostrado: Mostrado::Nada("Elige un archivo para verlo aquí"),
            hueco: Rc::default(),
            video: Rc::default(),
            reloj_pedido: false,
            vigilar_hasta: None,
            por_soltar: Vec::new(),
            barra: Rc::default(),
            barra_volumen: Rc::default(),
            ancho: ancho as f32,
            arrastrando: false,
        }
    }

    /// Sigue a la fila elegida: si cambió (o cambiaron los ajustes), la pide.
    /// `true` si hay que volver a dibujar.
    pub fn seguir(&mut self, fila: Option<&Fila>, ajustes: &AjustesPrevia, oscuro: bool) -> bool {
        let Some(fila) = fila else {
            let habia = self.actual.take().is_some();
            if habia {
                self.nuevo_pedido();
            }
            self.hueco.borrow_mut().quitar();
            self.video.borrow_mut().quitar();
            self.cambiar(Mostrado::Nada("Elige un archivo para verlo aquí"));
            return habia;
        };
        let ruta = ruta_de(fila);
        if self.actual.as_ref().is_some_and(|(r, a, o)| *r == ruta && a.mismo_contenido(ajustes) && *o == oscuro) {
            return false;
        }
        self.hueco.borrow_mut().quitar();
        let mut video = self.video.borrow_mut();
        video.quitar();
        video.arrancar = if contenido::es_audio(&ruta) { ajustes.audio_solo } else { ajustes.video_solo };
        video.volumen = ajustes.video_volumen;
        drop(video);
        self.nuevo_pedido();
        self.cambiar(Mostrado::Cargando);
        let encargo = Encargo {
            numero: self.numero,
            ruta: ruta.clone(),
            es_carpeta: fila.es_carpeta,
            tamano: fila.tamano,
            ajustes: ajustes.clone(),
            oscuro,
        };
        if self.pedidos.send(encargo).is_err() {
            self.cambiar(Mostrado::Nada("Vista previa no disponible"));
        }
        self.actual = Some((ruta, ajustes.clone(), oscuro));
        true
    }

    /// Solo vale lo del último pedido. `true` si cambió lo que se ve.
    pub fn recibir(&mut self, numero: u64, contenido: Contenido) -> bool {
        if numero != self.numero {
            return false;
        }
        let mostrado = match contenido {
            Contenido::Texto(t, _) if self.con_formato() => Mostrado::Markdown(t.into()),
            Contenido::Texto(t, tramos) => Mostrado::Texto(t.into(), tramos.into()),
            Contenido::Animacion(cuadros) => Mostrado::Imagen(Arc::new(RenderImage::new(cuadros))),
            Contenido::Imagen(p) => {
                crate::sistema::iconos::a_imagen(p).map_or(Mostrado::Nada("Sin vista previa"), Mostrado::Imagen)
            }
            Contenido::Visor => Mostrado::Visor,
            Contenido::Video => {
                self.vigilar_video();
                Mostrado::Video
            }
            Contenido::Audio(e) => {
                self.vigilar_video();
                Mostrado::Audio(Rc::new(self.cancion(*e)))
            }
            Contenido::Nada(motivo) => Mostrado::Nada(motivo),
        };
        self.cambiar(mostrado);
        true
    }

    /// Las etiquetas del audio, listas para dibujar.
    fn cancion(&self, mut e: audio::Etiquetas) -> Cancion {
        let nombre = self.actual.as_ref().and_then(|(r, ..)| r.file_stem()).map(|n| n.to_string_lossy().into_owned());
        Cancion {
            portada: e.portada.take().and_then(crate::sistema::iconos::a_imagen),
            titulo: e.titulo.take().or(nombre).unwrap_or_default().into(),
            quien: e.quien().into(),
            extra: e.extra().into(),
            calidad: e.calidad().into(),
        }
    }

    /// Lo que estaba pidiendo el hilo ya no vale: lo deja a medias.
    fn nuevo_pedido(&mut self) {
        self.numero += 1;
        self.ultimo.store(self.numero, Ordering::Relaxed);
    }

    /// Cambia lo que se ve; la imagen que se deja de ver queda para soltarla.
    fn cambiar(&mut self, nuevo: Mostrado) {
        match std::mem::replace(&mut self.mostrado, nuevo) {
            Mostrado::Imagen(vieja) => self.por_soltar.push(vieja),
            Mostrado::Audio(c) => self.por_soltar.extend(c.portada.clone()),
            _ => {}
        }
    }

    /// Las imágenes que ya no se ven, para que la ventana las quite de la
    /// tarjeta de video (sin esto se quedan ahí hasta cerrarla).
    pub fn imagenes_por_soltar(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.por_soltar)
    }

    /// Repintar un par de segundos para ver el cambio del reproductor.
    pub fn vigilar_video(&mut self) {
        self.vigilar_hasta = Some(Instant::now() + Duration::from_secs(2));
    }

    pub fn vigilando_video(&self) -> bool {
        self.vigilar_hasta.is_some_and(|h| Instant::now() < h)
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
        self.nuevo_pedido();
        self.hueco.borrow_mut().quitar();
        self.video.borrow_mut().quitar();
        self.actual = None;
        self.cambiar(Mostrado::Nada(""));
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
