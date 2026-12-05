//! `flashfind-ventana`: la barra flotante de FlashFind. Arranca escondida;
//! en pantalla solo queda su icono junto al reloj. Ctrl+Shift+K la muestra.
//! Busca a través del servicio, que es el que lee el disco.
//!
//! Desarrollado por Ing. Víctor Maldonado.

// Sin consola en la versión final: no debe aparecer ninguna ventana negra.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod barra;
mod busqueda;
mod compartido;
mod completa;
mod conexion;
mod formato;
mod lugar;
mod operaciones;
mod prueba;
mod senal;
mod sistema;
mod ventanas;
mod vista;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::{App, AppContext, Bounds, WindowBounds, WindowKind, WindowOptions, point, px, size};

use lugar::Lugar;

use barra::Barra;
use busqueda::trabajador::{self, Trabajador};
use compartido::Compartido;
use senal::{Canal, Destino, Senal};
use sistema::atajo::{self, Atajo};
use sistema::bandeja::{self, Bandeja};
use sistema::iconos::Iconos;
use ventanas::Ventanas;
use vista::medidas;

fn main() {
    let (enviar, recibir) = futures::channel::mpsc::unbounded();
    let canal = Canal::nuevo(enviar);
    gpui_kit::application().with_assets(vista::recursos::Recursos).run(move |cx| {
        gpui_kit::init(cx);
        if let Err(motivo) = arrancar(canal, recibir, cx) {
            eprintln!("FlashFind no pudo arrancar: {motivo}");
            cx.quit();
        }
    });
}

fn arrancar(canal: Canal, mut recibir: UnboundedReceiver<Senal>, cx: &mut App) -> Result<(), String> {
    let c = canal.clone();
    let atajo = Atajo::registrar(atajo::DE_FABRICA, move || c.mandar(Senal::Alternar))?;
    let c = canal.clone();
    let bandeja = Bandeja::crear(move |pedido| {
        c.mandar(match pedido {
            bandeja::Pedido::Abrir => Senal::Mostrar,
            bandeja::Pedido::VerTodos => Senal::VerTodos(None),
            bandeja::Pedido::Salir => Senal::Salir,
        })
    })?;
    let c = canal.clone();
    let contestar = move |n, r| c.mandar(Senal::Contestacion(Destino::Barra, n, r));
    let trabajador = Trabajador::lanzar(trabajador::al_servicio(), contestar)
        .map_err(|e| format!("No se pudo preparar las búsquedas: {e}"))?;
    let c = canal.clone();
    let iconos = Iconos::lanzar(move |clave, pixeles| c.mandar(Senal::Icono(clave, pixeles)))
        .map_err(|e| format!("No se pudo preparar los iconos: {e}"))?;

    let lugar = lugar_inicial(cx);
    // Solo en desarrollo: con un texto de prueba la barra arranca a la vista.
    if let Some(texto) = prueba::texto() {
        canal.mandar(if prueba::completa() { Senal::VerTodos(Some(texto)) } else { Senal::Mostrar });
    }
    let compartido = cx.new(|_| Compartido::nuevo(iconos, canal.clone()));
    let c = canal.clone();
    let para_la_barra = compartido.clone();
    let barra = gpui_kit::open_window(opciones(lugar), cx, |window, cx| {
        cx.new(|cx| Barra::nueva(trabajador, para_la_barra, c, lugar, window, cx))
    })
    .map_err(|e| format!("No se pudo crear la barra: {e}"))?;

    let mut ventanas = Ventanas::nuevas(barra, compartido, canal);
    cx.spawn(async move |cx| {
        // El atajo y el icono viven mientras se atienda.
        let _vivos = (atajo, bandeja);
        while let Some(senal) = recibir.next().await {
            ventanas.atender(senal, cx);
        }
    })
    .detach();
    Ok(())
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
