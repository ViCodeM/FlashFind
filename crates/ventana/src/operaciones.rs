//! Lo que se hace con un resultado, igual en la barra y en la ventana
//! completa: el menú de los tres puntos (o clic derecho), sus atajos, los
//! diálogos de renombrar y de papelera, y el aviso corto de lo que se hizo.
//! Si FlashDrop está instalado, el menú trae «Enviar con FlashDrop ›», que
//! cambia a la lista de equipos (también con Ctrl+Shift+E).

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::{App, AppContext, ClipboardItem, Context, Entity, KeyDownEvent, Keystroke, Pixels, Point, Window};

use crate::sistema::acciones;
use crate::sistema::flashdrop::{self, FlashDrop};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Abrir,
    Ubicacion,
    CopiarRuta,
    CopiarArchivo,
    Renombrar,
    Papelera,
}

const FALLO_INTERNO: &str = "No se pudo terminar por un error de FlashFind. El detalle quedó en fallos.txt.";

/// El menú, en orden: qué hace, cómo se dice y su atajo.
pub const MENU: [(Accion, &str, &str); 6] = [
    (Accion::Abrir, "Abrir", "Enter"),
    (Accion::Ubicacion, "Abrir ubicación", "Ctrl+Enter"),
    (Accion::CopiarRuta, "Copiar ruta", "Ctrl+Shift+C"),
    (Accion::CopiarArchivo, "Copiar archivo", "Ctrl+C"),
    (Accion::Renombrar, "Renombrar", "F2"),
    (Accion::Papelera, "Enviar a la papelera", "Supr"),
];

/// Un renglón del menú.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcion {
    Accion(Accion),
    /// «Enviar con FlashDrop ›»: cambia a la lista de equipos.
    AEquipos,
    /// «‹ Enviar con FlashDrop»: vuelve a las acciones.
    Volver,
    /// Mandar al destino con ese número de la lista de FlashDrop.
    Enviar(usize),
}

/// Lo que se ve del menú: las acciones o los equipos de FlashDrop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nivel {
    Acciones,
    Equipos,
}

const A_EQUIPOS: (&str, &str) = ("Enviar con FlashDrop ›", "Ctrl+Shift+E");

/// El menú abierto: de qué fila, dónde se dibuja, cuál opción está marcada y,
/// si FlashDrop está instalado, a quién se puede mandar.
pub struct Menu {
    pub fila: usize,
    pub donde: Point<Pixels>,
    pub marcada: usize,
    pub nivel: Nivel,
    pub flashdrop: Option<FlashDrop>,
}

impl Menu {
    /// Los renglones que se ven ahora: qué hacen, cómo se dicen y su atajo.
    pub fn opciones(&self) -> Vec<(Opcion, String, &'static str)> {
        match (self.nivel, &self.flashdrop) {
            (Nivel::Equipos, Some(fd)) => {
                let mut lista = vec![(Opcion::Volver, "‹ Enviar con FlashDrop".to_owned(), "")];
                lista.extend(fd.destinos.iter().enumerate().map(|(i, d)| (Opcion::Enviar(i), d.nombre.clone(), "")));
                lista
            }
            _ => {
                let mut lista: Vec<_> =
                    MENU.iter().map(|&(accion, texto, atajo)| (Opcion::Accion(accion), texto.to_owned(), atajo)).collect();
                if self.flashdrop.is_some() {
                    // Antes de la papelera, que va sola al final.
                    lista.insert(MENU.len() - 1, (Opcion::AEquipos, A_EQUIPOS.0.to_owned(), A_EQUIPOS.1));
                }
                lista
            }
        }
    }

    /// La raya va antes de la papelera y, en los equipos, después de «Volver».
    pub fn raya_antes(opcion: Opcion) -> bool {
        matches!(opcion, Opcion::Accion(Accion::Papelera) | Opcion::Enviar(0))
    }

    fn cambiar_a(&mut self, nivel: Nivel) {
        let volviendo = nivel == Nivel::Acciones && self.nivel == Nivel::Equipos;
        self.nivel = nivel;
        self.marcada = if volviendo { MENU.len() - 1 } else if nivel == Nivel::Equipos { 1 } else { 0 };
    }
}

pub enum Dialogo {
    Renombrar { ruta: PathBuf, entrada: Entity<InputState>, error: Option<String> },
    Papelera { ruta: PathBuf },
}

/// Cómo terminó una acción.
pub enum Desenlace {
    Nada,
    /// Se abrió algo: la barra se esconde.
    Abierto,
    Aviso(String),
    Error(String),
    /// Se está haciendo en otro hilo (ver `acciones::aparte`); cómo terminó llega después.
    Aparte(futures::channel::oneshot::Receiver<Desenlace>),
}

#[derive(Default)]
pub struct Operaciones {
    pub menu: Option<Menu>,
    pub dialogo: Option<Dialogo>,
    /// El aviso corto del pie («Ruta copiada») y su número, para quitar solo ese.
    pub aviso: Option<(u64, String)>,
    avisos: u64,
}

impl Operaciones {
    pub fn hacer(&mut self, accion: Accion, ruta: PathBuf, window: &mut Window, cx: &mut App) -> Desenlace {
        self.menu = None;
        let hecho = match accion {
            Accion::Abrir => Ok(Desenlace::Aparte(acciones::aparte(move || {
                acciones::abrir(&ruta).map_or_else(Desenlace::Error, |()| Desenlace::Abierto)
            }))),
            Accion::Ubicacion => acciones::abrir_ubicacion(&ruta).map(|()| Desenlace::Abierto),
            Accion::CopiarRuta => {
                cx.write_to_clipboard(ClipboardItem::new_string(ruta.to_string_lossy().into_owned()));
                Ok(Desenlace::Aviso("Ruta copiada".into()))
            }
            Accion::CopiarArchivo => acciones::copiar_archivo(&ruta)
                .map(|()| Desenlace::Aviso("Archivo copiado: pégalo con Ctrl+V en una carpeta".into())),
            Accion::Renombrar => {
                self.abrir_renombrar(ruta, window, cx);
                Ok(Desenlace::Nada)
            }
            Accion::Papelera => {
                self.dialogo = Some(Dialogo::Papelera { ruta });
                Ok(Desenlace::Nada)
            }
        };
        hecho.unwrap_or_else(Desenlace::Error)
    }

    /// Enter o el botón principal del diálogo.
    pub fn confirmar(&mut self, cx: &App) -> Desenlace {
        match self.dialogo.take() {
            Some(Dialogo::Renombrar { ruta, entrada, .. }) => self.renombrar(ruta, entrada, cx),
            Some(Dialogo::Papelera { ruta }) => {
                Desenlace::Aparte(acciones::aparte(move || match acciones::a_la_papelera(&ruta) {
                    Ok(()) => Desenlace::Aviso(format!("«{}» se envió a la papelera", nombre_de(&ruta))),
                    Err(error) => Desenlace::Error(error),
                }))
            }
            None => Desenlace::Nada,
        }
    }

    /// El diálogo con el nombre actual ya elegido, listo para escribir encima.
    fn abrir_renombrar(&mut self, ruta: PathBuf, window: &mut Window, cx: &mut App) {
        let nombre = nombre_de(&ruta);
        let entrada = cx.new(|cx| InputState::new(window, cx).default_value(nombre));
        entrada.update(cx, |e, cx| {
            e.select_all(window, cx);
            e.focus(window, cx);
        });
        self.dialogo = Some(Dialogo::Renombrar { ruta, entrada, error: None });
    }

    fn renombrar(&mut self, ruta: PathBuf, entrada: Entity<InputState>, cx: &App) -> Desenlace {
        let nuevo = entrada.read(cx).value().to_string();
        match acciones::renombrar(&ruta, &nuevo) {
            Ok(destino) => Desenlace::Aviso(format!("Renombrado a «{}»", nombre_de(&destino))),
            Err(error) => {
                // Se queda abierto para corregir el nombre.
                self.dialogo = Some(Dialogo::Renombrar { ruta, entrada, error: Some(error) });
                Desenlace::Nada
            }
        }
    }

    pub fn cancelar(&mut self) {
        self.menu = None;
        self.dialogo = None;
    }

    fn avisar(&mut self, texto: String) -> u64 {
        self.avisos += 1;
        self.aviso = Some((self.avisos, texto));
        self.avisos
    }

    fn quitar_aviso(&mut self, numero: u64) {
        if self.aviso.as_ref().is_some_and(|(n, _)| *n == numero) {
            self.aviso = None;
        }
    }
}

fn nombre_de(ruta: &std::path::Path) -> String {
    ruta.file_name().map_or_else(|| ruta.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}

/// El atajo de una acción, si lo es. Ctrl+C copia el archivo solo si no hay
/// texto elegido en el buscador; Supr, solo con el cursor al final del texto
/// (ahí no borraría nada).
pub fn accion_de_tecla(golpe: &Keystroke, entrada: &InputState) -> Option<Accion> {
    let m = &golpe.modifiers;
    let sin_seleccion = entrada.selected_range().is_empty();
    match golpe.key.as_str() {
        "enter" if m.control => Some(Accion::Ubicacion),
        "enter" => Some(Accion::Abrir),
        "f2" => Some(Accion::Renombrar),
        "c" if m.control && m.shift => Some(Accion::CopiarRuta),
        "c" if m.control && sin_seleccion => Some(Accion::CopiarArchivo),
        "delete" if sin_seleccion && entrada.cursor() >= entrada.value().len() => Some(Accion::Papelera),
        _ => None,
    }
}

/// La barra y la ventana completa: cada una dice dónde están sus piezas y
/// qué hace después; lo demás es común.
pub trait ConOperaciones: 'static + Sized {
    fn operaciones(&mut self) -> &mut Operaciones;
    fn entrada(&self) -> &Entity<InputState>;
    /// La ruta de la fila elegida (y elige `fila` si se da).
    fn ruta_de_fila(&mut self, fila: Option<usize>) -> Option<PathBuf>;
    fn mostrar_problema(&mut self, problema: String);
    /// Después de abrir algo (la barra se esconde).
    fn al_abrir(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    /// Se abrió o cerró el menú o un diálogo (la barra cambia de alto).
    fn al_cambiar(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    /// Dónde abrir el menú cuando se pide con el teclado.
    fn donde_menu_de_teclado(&self, window: &Window) -> Point<Pixels>;

    fn abrir_menu(&mut self, fila: usize, donde: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.ruta_de_fila(Some(fila));
        let flashdrop = flashdrop::leer();
        self.operaciones().menu = Some(Menu { fila, donde, marcada: 0, nivel: Nivel::Acciones, flashdrop });
        self.al_cambiar(window, cx);
        cx.notify();
    }

    /// Un renglón del menú, con clic o Enter.
    fn elegir(&mut self, opcion: Opcion, window: &mut Window, cx: &mut Context<Self>) {
        match opcion {
            Opcion::Accion(accion) => return self.ejecutar(accion, window, cx),
            Opcion::Enviar(destino) => return self.enviar_con_flashdrop(destino, window, cx),
            Opcion::AEquipos => self.cambiar_nivel(Nivel::Equipos),
            Opcion::Volver => self.cambiar_nivel(Nivel::Acciones),
        }
        self.al_cambiar(window, cx);
        cx.notify();
    }

    fn cambiar_nivel(&mut self, nivel: Nivel) {
        if let Some(menu) = self.operaciones().menu.as_mut().filter(|m| m.flashdrop.is_some()) {
            menu.cambiar_a(nivel);
        }
    }

    /// Le pasa la ruta de la fila a FlashDrop; él avisa cómo le fue.
    fn enviar_con_flashdrop(&mut self, destino: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.operaciones().menu.take() else { return };
        let (Some(fd), Some(ruta)) = (menu.flashdrop, self.ruta_de_fila(Some(menu.fila))) else { return };
        let Some(elegido) = fd.destinos.get(destino) else { return };
        let desenlace = match fd.enviar(elegido, &ruta) {
            Ok(()) => Desenlace::Aviso(format!("Enviando «{}» a {} con FlashDrop", nombre_de(&ruta), elegido.nombre)),
            Err(error) => Desenlace::Error(error),
        };
        self.despues(desenlace, window, cx);
    }

    /// Ctrl+Shift+E: la lista de equipos de FlashDrop para la fila elegida.
    fn equipos_desde_el_teclado(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_desde_el_teclado(window, cx);
        let sin_flashdrop = self.operaciones().menu.as_ref().is_some_and(|m| m.flashdrop.is_none());
        if sin_flashdrop {
            self.operaciones().menu = None;
            let aviso = "Para enviar a otro equipo instala FlashDrop y vincula otro equipo".to_owned();
            return self.despues(Desenlace::Aviso(aviso), window, cx);
        }
        self.cambiar_nivel(Nivel::Equipos);
        self.al_cambiar(window, cx);
        cx.notify();
    }

    fn ejecutar(&mut self, accion: Accion, window: &mut Window, cx: &mut Context<Self>) {
        let fila = self.operaciones().menu.as_ref().map(|m| m.fila);
        let Some(ruta) = self.ruta_de_fila(fila) else { return };
        let desenlace = self.operaciones().hacer(accion, ruta, window, cx);
        self.despues(desenlace, window, cx);
    }

    fn confirmar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let desenlace = self.operaciones().confirmar(cx);
        self.despues(desenlace, window, cx);
    }

    fn cancelar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.operaciones().cancelar();
        self.al_cambiar(window, cx);
        self.entrada().update(cx, |e, cx| e.focus(window, cx));
        cx.notify();
    }

    fn despues(&mut self, desenlace: Desenlace, window: &mut Window, cx: &mut Context<Self>) {
        match desenlace {
            Desenlace::Nada => {}
            Desenlace::Abierto => self.al_abrir(window, cx),
            Desenlace::Aviso(texto) => self.mostrar_aviso(texto, window, cx),
            Desenlace::Error(error) => self.mostrar_problema(error),
            Desenlace::Aparte(llegara) => {
                cx.spawn_in(window, async move |vista, cx| {
                    // Sin respuesta: la acción falló de golpe en su hilo.
                    let desenlace = llegara.await.unwrap_or_else(|_| Desenlace::Error(FALLO_INTERNO.into()));
                    let _ = vista.update_in(cx, |v, window, cx| v.despues(desenlace, window, cx));
                })
                .detach();
            }
        }
        if self.operaciones().dialogo.is_none() {
            self.entrada().update(cx, |e, cx| e.focus(window, cx));
        }
        self.al_cambiar(window, cx);
        cx.notify();
    }

    /// El aviso se quita solo a los tres segundos (una sola espera, no un sondeo).
    fn mostrar_aviso(&mut self, texto: String, window: &mut Window, cx: &mut Context<Self>) {
        let numero = self.operaciones().avisar(texto);
        cx.spawn_in(window, async move |vista, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = vista.update(cx, |v, cx| {
                v.operaciones().quitar_aviso(numero);
                cx.notify();
            });
        })
        .detach();
    }

    /// Lo que hacen las teclas con el menú o un diálogo abierto, y los atajos.
    /// `true` si la tecla ya se usó.
    fn tecla_de_operaciones(&mut self, evento: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let golpe = &evento.keystroke;
        if self.operaciones().dialogo.is_some() {
            match golpe.key.as_str() {
                "enter" => self.confirmar(window, cx),
                "escape" => self.cancelar(window, cx),
                _ => return false,
            }
            return true;
        }
        if self.operaciones().menu.is_some() {
            self.tecla_del_menu(golpe.key.as_str(), window, cx);
            return true;
        }
        if golpe.key == "f10" && golpe.modifiers.shift {
            self.menu_desde_el_teclado(window, cx);
            return true;
        }
        if golpe.key == "e" && golpe.modifiers.control && golpe.modifiers.shift {
            self.equipos_desde_el_teclado(window, cx);
            return true;
        }
        let Some(accion) = accion_de_tecla(golpe, self.entrada().read(cx)) else { return false };
        if self.ruta_de_fila(None).is_none() {
            return false;
        }
        self.ejecutar(accion, window, cx);
        true
    }

    /// Flechas, Enter y cualquier otra tecla (cierra) con el menú abierto.
    /// Derecha entra a los equipos de FlashDrop e izquierda vuelve.
    fn tecla_del_menu(&mut self, tecla: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.operaciones().menu.as_mut() else { return };
        let opciones = menu.opciones();
        let marcada = opciones.get(menu.marcada).map(|o| o.0);
        match tecla {
            "up" => menu.marcada = menu.marcada.saturating_sub(1),
            "down" => menu.marcada = (menu.marcada + 1).min(opciones.len().saturating_sub(1)),
            "right" if marcada == Some(Opcion::AEquipos) => self.elegir(Opcion::AEquipos, window, cx),
            "left" if menu.nivel == Nivel::Equipos => self.elegir(Opcion::Volver, window, cx),
            "enter" => {
                if let Some(opcion) = marcada {
                    self.elegir(opcion, window, cx);
                }
            }
            _ => self.cancelar(window, cx),
        }
        cx.notify();
    }

    /// Shift+F10: el menú de la fila elegida, sin ratón.
    fn menu_desde_el_teclado(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ruta_de_fila(None).is_some() {
            let donde = self.donde_menu_de_teclado(window);
            let fila = self.fila_elegida();
            self.abrir_menu(fila, donde, window, cx);
        }
    }

    fn fila_elegida(&self) -> usize;
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_aviso_viejo_no_borra_al_nuevo() {
        let mut o = Operaciones::default();
        let primero = o.avisar("Ruta copiada".into());
        let segundo = o.avisar("Archivo copiado".into());
        o.quitar_aviso(primero);
        assert_eq!(o.aviso.as_ref().map(|(n, _)| *n), Some(segundo), "el de antes ya no estaba");
        o.quitar_aviso(segundo);
        assert!(o.aviso.is_none());
    }

    #[test]
    fn el_menu_tiene_las_seis_acciones_con_su_atajo() {
        let atajos: Vec<&str> = MENU.iter().map(|(_, _, atajo)| *atajo).collect();
        assert_eq!(atajos, ["Enter", "Ctrl+Enter", "Ctrl+Shift+C", "Ctrl+C", "F2", "Supr"]);
    }
}
