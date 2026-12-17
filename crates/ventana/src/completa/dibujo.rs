//! Cómo se ve la ventana completa, con el estilo de Nucleo.VM: el buscador
//! arriba (campo con borde), la tabla en una tarjeta y el pie con el estado.

use chrono::Local;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window, div, px, uniform_list,
};

use super::Completa;
use crate::busqueda::estado::{Resultado, ruta_de};
use crate::sistema::iconos::Clave;
use crate::vista::fila::Datos;
use crate::vista::filtros;
use crate::vista::medidas::ALTO_FILA_TABLA;
use crate::vista::tabla::{self, COLUMNAS};
use crate::vista::tema::Tema;
use crate::vista::{dialogo, menu, partes, recientes};

impl Render for Completa {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        let ajustes = self.ajustes_previa(cx);
        self.seguir_la_seleccion(&ajustes);
        for imagen in self.previa.imagenes_por_soltar() {
            let _ = window.drop_image(imagen);
        }
        let tapado = self.filtros.abierto || self.operaciones.menu.is_some() || self.operaciones.dialogo.is_some();
        let previa = self.previa(&ajustes, tapado, cx);
        let cuerpo = div().flex_1().min_h_0().flex().child(self.tabla(cx)).children(previa);
        div()
            .id("completa")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p(px(16.))
            .pb(px(0.))
            .bg(tema.pagina)
            .text_color(tema.texto)
            .font_family("Segoe UI")
            .capture_key_down(cx.listener(Self::tecla))
            .child(self.cabeza(ajustes.abierta, cx))
            .children(filtros::etiquetas(self, cx))
            .child(cuerpo)
            .child(self.pie(cx))
            .when(self.filtros.abierto, |raiz| raiz.child(filtros::panel(self, window, cx)))
            .children(self.operaciones.menu.as_ref().map(|m| menu::dibujar(m, tema, cx)))
            .children(self.operaciones.dialogo.as_ref().map(|d| dialogo::dibujar(d, tema, cx)))
            .children(self.dibujar_avisos(cx))
    }
}

/// El botón de «Configuración», del alto del campo.
fn engrane(tema: Tema) -> gpui_kit::Stateful<Div> {
    div()
        .id("configurar")
        .flex_none()
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(tema.borde)
        .text_color(tema.tenue)
        .cursor_pointer()
        .hover(|b| b.bg(tema.seleccion).text_color(tema.texto))
        .child(Icon::new(gpui_kit::assets::IconName::Settings).size(px(16.)))
}

impl Completa {
    /// El campo como los de Nucleo: tarjeta con borde; «Aa» y «ab» al lado.
    fn cabeza(&self, previa_abierta: bool, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let configurar = engrane(tema)
            .tooltip(crate::vista::letrero::de("Configuración", tema))
            .on_click(cx.listener(|c, _, _, _| c.configurar()));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(self.campo())
            .children(partes::aa_y_ab(&self.buscador.busqueda, tema, Self::alternar, cx))
            .child(filtros::boton(self, cx))
            .child(self.boton_previa(previa_abierta, cx))
            .child(configurar)
    }

    /// La tarjeta del buscador: lupa y campo.
    fn campo(&self) -> Div {
        let tema = self.tema;
        let entrada = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_size(px(15.))
            .child(Input::new(&self.entrada).appearance(false).cleanable(true));
        div()
            .flex_1()
            .min_w_0()
            .h(px(40.))
            .flex()
            .items_center()
            .gap_2()
            .px(px(12.))
            .rounded(px(5.))
            .border_1()
            .border_color(tema.borde)
            .bg(tema.fondo)
            .child(Icon::new(IconName::Search).text_color(tema.tenue))
            .child(entrada)
    }

    /// La tarjeta con los encabezados y la lista (o un aviso).
    fn tabla(&mut self, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let (orden, direccion) = (self.buscador.busqueda.orden, self.buscador.busqueda.direccion);
        let columnas = COLUMNAS.iter().map(|columna| {
            let pide = columna.orden;
            tabla::encabezado(columna, orden, direccion, tema)
                .on_click(cx.listener(move |c, _, _, cx| c.ordenar(pide, cx)))
        });
        let encabezados = tabla::fila_de_encabezados(tema).children(columnas).child(tabla::hueco_del_menu());
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(tema.borde)
            .bg(tema.fondo)
            .overflow_hidden()
            .child(encabezados)
            .child(self.lista(cx))
    }

    fn lista(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let busqueda = &self.buscador.busqueda;
        if let Some((texto, color)) = partes::aviso_de(busqueda, None, tema) {
            return partes::mensaje(texto, color, ALTO_FILA_TABLA);
        }
        let Resultado::Filas { filas, .. } = busqueda.resultado() else {
            // Sin nada escrito ni filtros: las búsquedas recientes, como en la barra.
            let recientes = self.compartido.read(cx).historial.busquedas().to_vec();
            if recientes.is_empty() || busqueda.filtros.cuantos() > 0 {
                return partes::mensaje("Escribe arriba lo que buscas.".into(), tema.tenue, ALTO_FILA_TABLA);
            }
            return recientes::dibujar(&recientes, None, &self.lista_recientes, tema, cx);
        };
        // Solo se dibujan las filas a la vista; al bajar se piden las siguientes.
        let lista = uniform_list(
            "tabla",
            filas.len(),
            cx.processor(move |c, visibles: std::ops::Range<usize>, _, cx| {
                c.buscador.mas_si_hace_falta(visibles.end);
                visibles.map(|i| c.fila(i, tema, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.buscador.lista)
        .size_full();
        div().flex_1().min_h_0().p(px(4.)).child(lista).into_any_element()
    }

    fn fila(&mut self, i: usize, tema: Tema, cx: &mut Context<Self>) -> AnyElement {
        let busqueda = &self.buscador.busqueda;
        let Some(f) = busqueda.fila(i).cloned() else { return div().into_any_element() };
        let elegida = busqueda.seleccion();
        let distinguir = busqueda.distinguir_mayusculas;
        let icono = self.icono(Clave::de(&f.nombre, &ruta_de(&f), f.es_carpeta), cx);
        let datos = Datos {
            fila: &f,
            palabras: &self.buscador.palabras,
            distinguir_mayusculas: distinguir,
            icono,
            elegida: i == elegida,
            hoy: Local::now().date_naive(),
        };
        let fila = tabla::dibujar(datos, tema)
            .child(menu::boton(i, tema, cx))
            .id(("fila", i))
            .on_click(cx.listener(move |c, evento: &gpui_kit::ClickEvent, window, cx| {
                c.clic_en_fila(i, evento.click_count(), window, cx);
            }))
            .when(i != elegida, |f| f.hover(|f| f.bg(tema.seleccion)));
        menu::con_clic_derecho(fila, i, cx).into_any_element()
    }

    fn pie(&self, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let busqueda = &self.buscador.busqueda;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(14.))
            .h(px(36.))
            .text_size(px(12.))
            .text_color(tema.tenue)
            .child(partes::conexion(&self.compartido.read(cx).conexion, tema))
            .child(partes::cuenta_o_aviso(busqueda, &self.operaciones, tema))
            .children(partes::opciones_prendidas(busqueda).map(|texto| div().text_color(tema.acento).child(texto)))
            .child(div().flex_1())
            .child("Doble clic o Enter abre · Ctrl+Enter abre la carpeta · Clic en una columna ordena · Alt+P vista previa")
    }
}
