//! `flashfind-ventana`: la barra flotante y la ventana completa de FlashFind.
//! Con Windows arranca escondida, con su icono junto al reloj; abierto desde
//! su icono (anclado o en el menú Inicio) muestra la ventana completa.
//! Ctrl+Shift+K muestra la barra y Ctrl+Alt+Shift+K la ventana completa maximizada.
//! Busca a través del servicio, que es el que lee el disco.
//!
//! Desarrollado por Ing. Víctor Maldonado.

// Sin consola en la versión final: no debe aparecer ninguna ventana negra.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ajustes;
mod barra;
mod busqueda;
mod cambio_de_atajo;
mod combinacion;
mod compartido;
mod completa;
mod conexion;
mod configuracion;
mod escritorio;
mod filtrado;
mod formato;
mod historial;
mod lugar;
mod operaciones;
mod orden;
mod prueba;
mod senal;
mod sistema;
mod ventanas;
mod vista;
mod vista_previa;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::{App, AppContext, Bounds, WindowBounds, WindowKind, WindowOptions, point, px, size};

use lugar::Lugar;

use barra::Barra;
use busqueda::trabajador::{self, Trabajador};
use compartido::Compartido;
use std::process::ExitCode;
use std::time::Duration;

use escritorio::Escritorio;
use orden::Orden;
use senal::{Canal, Destino, Senal};
use sistema::iconos::Iconos;
use sistema::unica::{self, Arranque, Unica};
use ventanas::Ventanas;
use vista::medidas;

fn main() -> ExitCode {
    sistema::fallos::vigilar();
    let orden = Orden::de(std::env::args().skip(1));
    if orden == Orden::Salir {
        // Para el instalador: 0 si ya no queda ninguna abierta.
        let cerrada = unica::pedir_que_salga(unica::NOMBRE, ESPERA_AL_SALIR);
        return if cerrada { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let Some(unica) = ser_la_unica(&orden) else { return ExitCode::SUCCESS };
    let (enviar, recibir) = futures::channel::mpsc::unbounded();
    let canal = Canal::nuevo(enviar);
    gpui_kit::application().with_assets(vista::recursos::Recursos).run(move |cx| {
        gpui_kit::init(cx);
        if let Err(motivo) = arrancar(canal, recibir, unica, cx) {
            eprintln!("FlashFind no pudo arrancar: {motivo}");
            cx.quit();
        }
    });
    ExitCode::SUCCESS
}

/// Lo que espera `--salir` a que la copia abierta guarde su lugar y se cierre.
const ESPERA_AL_SALIR: Duration = Duration::from_secs(15);

/// Si ya hay un FlashFind abierto, esta copia no sigue: si se abrió a mano,
/// antes le pide que muestre la ventana completa. En prueba no se mira: nunca se
/// despierta la copia real.
fn ser_la_unica(orden: &Orden) -> Option<Option<Unica>> {
    if prueba::sin_foco() {
        return Some(None);
    }
    let pedido = pedido_de(orden);
    match unica::tomar(unica::NOMBRE) {
        Ok(Arranque::Primera(unica)) => {
            // Abierto a mano: la ventana completa al momento (con Windows, nada).
            if let Some(pedido) = pedido {
                unica.pedir_al_arrancar(pedido);
            }
            Some(Some(unica))
        }
        Ok(Arranque::YaAbierta) => {
            if let Some(pedido) = pedido {
                unica::pedir(unica::NOMBRE, pedido);
            }
            None
        }
        // Sin poder comprobarlo, mejor abrir que quedarse sin FlashFind.
        Err(motivo) => {
            eprintln!("{motivo}");
            Some(None)
        }
    }
}

/// Lo que hay que pedirle a la copia que se queda. Una búsqueda deja antes
/// su texto en el encargo; si no se pudo dejar, al menos abre la ventana.
fn pedido_de(orden: &Orden) -> Option<unica::Pedido> {
    match orden {
        Orden::Abrir => Some(unica::Pedido::AbrirCompleta),
        Orden::Buscar(texto) => {
            let dejado = sistema::encargo::carpeta().is_some_and(|c| sistema::encargo::dejar(&c, texto).is_ok());
            Some(if dejado { unica::Pedido::Buscar } else { unica::Pedido::AbrirCompleta })
        }
        Orden::Escondido | Orden::Salir => None,
    }
}

fn arrancar(canal: Canal, recibir: UnboundedReceiver<Senal>, unica: Option<Unica>, cx: &mut App) -> Result<(), String> {
    let escritorio = Escritorio::preparar(&canal, unica)?;
    let c = canal.clone();
    let contestar = move |n, r| c.mandar(Senal::Contestacion(Destino::Barra, n, r));
    let trabajador = Trabajador::lanzar(trabajador::al_servicio(), contestar)
        .map_err(|e| format!("No se pudo preparar las búsquedas: {e}"))?;
    let c = canal.clone();
    let iconos = Iconos::lanzar(move |clave, pixeles| c.mandar(Senal::Icono(clave, pixeles)))
        .map_err(|e| format!("No se pudo preparar los iconos: {e}"))?;

    let lugar = lugar_inicial(cx);
    abrir_lo_de_prueba(&canal);
    let compartido = cx.new(|_| Compartido::nuevo(iconos, canal.clone()));
    // El tema elegido, antes de abrir cualquier ventana.
    let apariencia = compartido.read(cx).ajustes.elegido().apariencia;
    cx.set_global(apariencia);
    let c = canal.clone();
    let para_la_barra = compartido.clone();
    let barra = gpui_kit::open_window(opciones(lugar), cx, |window, cx| {
        cx.new(|cx| Barra::nueva(trabajador, para_la_barra, c, lugar, window, cx))
    })
    .map_err(|e| format!("No se pudo crear la barra: {e}"))?;

    let ventanas = Ventanas::nuevas(barra, compartido, canal);
    atender(escritorio, ventanas, recibir, cx);
    Ok(())
}

/// Solo en desarrollo: con un texto de prueba la barra (o lo que se pida)
/// arranca a la vista.
fn abrir_lo_de_prueba(canal: &Canal) {
    let Some(texto) = prueba::texto() else { return };
    canal.mandar(if prueba::completa() {
        Senal::VerTodos(Some((texto, prueba::filtros_de_prueba())))
    } else {
        Senal::Mostrar
    });
    if prueba::atajo().is_some() {
        canal.mandar(Senal::CambiarAtajo(sistema::atajo::Cual::Barra));
    }
    if prueba::configuracion().is_some() {
        canal.mandar(Senal::Configuracion);
    }
}

/// El atajo, el icono y la copia única viven mientras se atienda.
fn atender(mut escritorio: Escritorio, mut ventanas: Ventanas, mut recibir: UnboundedReceiver<Senal>, cx: &mut App) {
    cx.spawn(async move |cx| {
        escritorio.publicar(&ventanas, cx);
        escritorio.avisar_al_arrancar(&mut ventanas, cx);
        while let Some(senal) = recibir.next().await {
            escritorio.atender(senal, &mut ventanas, cx);
        }
    })
    .detach();
}

/// Donde la dejó el usuario, si esa esquina sigue en alguna pantalla (se
/// pudo desconectar un monitor). Si no, centrada a lo ancho y a un quinto del
/// alto de la pantalla principal.
fn lugar_inicial(cx: &App) -> Lugar {
    let principal = cx.primary_display().map(|p| p.bounds());
    let (ancho, alto) = principal.map_or((1920., 1080.), |p| (f32::from(p.size.width), f32::from(p.size.height)));
    let guardado = Lugar::leer().filter(|l| {
        let esquina = point(px(l.x), px(l.y));
        cx.displays().iter().any(|d| d.bounds().contains(&esquina))
    });
    let lugar = guardado.unwrap_or_else(|| {
        let origen = principal.map_or((0., 0.), |p| (f32::from(p.origin.x), f32::from(p.origin.y)));
        Lugar {
            x: origen.0 + (ancho - medidas::ANCHO) / 2.,
            y: origen.1 + alto / 5.,
            ancho: medidas::ANCHO,
            alto_maximo: medidas::alto_de_fabrica(),
        }
    });
    lugar.ajustado(ancho, alto)
}

/// Escondida, sin marco, encima de todo y sin botón en la barra de tareas.
/// Empieza con el alto mínimo: crece con los resultados.
fn opciones(lugar: Lugar) -> WindowOptions {
    let limites =
        Bounds { origin: point(px(lugar.x), px(lugar.y)), size: size(px(lugar.ancho), px(medidas::alto(0, false))) };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(limites)),
        titlebar: None,
        kind: WindowKind::PopUp,
        show: false,
        focus: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}
