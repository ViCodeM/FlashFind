//! Cómo se ve la barra: buscador arriba (con «Aa», «ab», «Filtros» y la ×
//! para cerrar), las etiquetas de los filtros, resultados (o un aviso) y el pie.

use chrono::Local;
use flashfind_protocolo::Orden;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Window, WindowControlArea, div, px, uniform_list,
};

use super::medidas::{ALTO_CABEZA, ALTO_FILA, ALTO_ORDEN};
use super::tema::Tema;
use super::{bordes, dialogo, fila, filtros, letrero, menu, partes, pie, recientes, tabla};
use crate::barra::Barra;
use crate::busqueda::estado::{Resultado, ruta_de};
use crate::sistema::iconos::Clave;

impl Render for Barra {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = self.tema;
        let ancho = f32::from(window.viewport_size().width);
        div()
            .id("barra")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(tema.fondo)
            .border_1()
            .border_color(tema.borde)
            .text_color(tema.texto)
            .font_family("Segoe UI")
            .capture_key_down(cx.listener(Self::tecla))
            .child(self.cabeza(cx))
            .children(
                filtros::etiquetas(self, cx)
                    .map(|fila| fila.px(px(12.)).py(px(8.)).border_b_1().border_color(tema.separador)),
            )
            .child(self.cuerpo(cx))
            .child(pie::dibujar(self, ancho, cx))
            // Desde todo el borde de arriba también se arrastra la barra.
            .child(div().absolute().top_0().left_0().right_0().h(px(8.)).window_control_area(WindowControlArea::Drag))
            .child(bordes::dibujar(self, cx))
            .when(self.filtros.abierto, |raiz| raiz.child(filtros::panel(self, window, cx)))
            .children(self.operaciones.menu.as_ref().map(|m| menu::dibujar(m, tema, cx)))
            .children(self.operaciones.dialogo.as_ref().map(|d| dialogo::dibujar(d, tema, cx)))
    }
}

/// El título sobre una columna de números: mismo ancho que el dato, más el
/// aire del título, y alineado a la derecha como el dato.
fn dato_que_ordena(ancho: f32) -> gpui_kit::Div {
    div().flex().items_center().justify_end().gap_1().w(px(ancho + 8.)).mr(px(-8.)).flex_none()
}

/// La × para cerrar la barra (lo mismo que Esc).
fn cerrar(tema: Tema) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id("cerrar")
        .flex_none()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_color(tema.tenue)
        .cursor_pointer()
        .hover(|b| b.bg(tema.seleccion).text_color(tema.texto))
        .child(Icon::new(gpui_kit::assets::IconName::X).size(px(16.)))
}

impl Barra {
    fn cabeza(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busqueda = &self.buscador.busqueda;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(ALTO_CABEZA))
            .px(px(12.))
            .border_b_1()
            .border_color(self.tema.separador)
            .child(
                // La lupa también sirve para arrastrar la barra (como el pie).
                div()
                    .id("asa")
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(Icon::new(IconName::Search).text_color(self.tema.tenue)),
            )
            .child(
                // Sin `min_w_0` el campo pide todo el ancho y saca de la vista a «Aa» y «ab».
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(17.))
                    .child(Input::new(&self.entrada).appearance(false).cleanable(true)),
            )
            .child(div().w(px(1.)).h(px(22.)).bg(self.tema.separador))
            .child(
                partes::opcion("Aa", busqueda.distinguir_mayusculas, self.tema)
                    .tooltip(letrero::de("Distinguir mayúsculas y minúsculas", self.tema))
                    .on_click(cx.listener(|barra, _, _, cx| barra.alternar(true, cx))),
            )
            .child(
                partes::opcion("ab", busqueda.palabra_completa, self.tema)
                    .tooltip(letrero::de("Buscar solo la palabra completa", self.tema))
                    .underline()
                    .on_click(cx.listener(|barra, _, _, cx| barra.alternar(false, cx))),
            )
            .child(filtros::boton(self, cx).flex_none())
            .child(div().w(px(1.)).h(px(22.)).bg(self.tema.separador))
            .child(
                cerrar(self.tema)
                    .tooltip(letrero::de("Cerrar (Esc)", self.tema))
                    .on_click(cx.listener(|barra, _, window, cx| barra.cerrar(window, cx))),
            )
    }

    fn cuerpo(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let busqueda = &self.buscador.busqueda;
        if let Some((texto, color)) = partes::aviso_de(busqueda, self.problema.as_ref(), tema) {
            return partes::mensaje(texto, color, ALTO_FILA);
        }
        if self.mostrar_recientes() {
            return recientes::dibujar(self, cx);
        }
        let Resultado::Filas { filas, .. } = busqueda.resultado() else { return div().into_any_element() };
        // Solo se dibujan las filas a la vista; la rueda del ratón y las
        // flechas bajan por todas, y al acercarse al final se piden más.
        let lista = uniform_list(
            "resultados",
            filas.len(),
            cx.processor(move |barra, visibles: std::ops::Range<usize>, _, cx| {
                barra.buscador.mas_si_hace_falta(visibles.end);
                visibles.map(|i| barra.fila(i, tema, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.buscador.lista)
        .flex_1()
        .min_h_0();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .p(px(6.))
            .child(self.titulos_que_ordenan(cx))
            .child(lista)
            .into_any_element()
    }

    /// Nombre, Tamaño y Modificado sobre sus datos de la fila: un clic ordena,
    /// otro invierte el sentido y el tercero vuelve a lo más parecido arriba.
    fn titulos_que_ordenan(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (orden, direccion, tema) = (self.buscador.busqueda.orden, self.buscador.busqueda.direccion, self.tema);
        // Los títulos tienen 8 px de aire por lado: se corren para que el texto
        // quede justo sobre el nombre y sobre los números de la fila.
        let titulo = |base: gpui_kit::Div, nombre: &'static str, pide: Orden, cx: &mut Context<Self>| {
            tabla::que_ordena(base, nombre, orden == pide, direccion, tema)
                .on_click(cx.listener(move |barra, _, _, cx| barra.ordenar(pide, cx)))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(px(ALTO_ORDEN))
            .px(px(11.))
            .text_size(px(12.))
            .child(div().w(px(20.)).flex_none())
            .child(titulo(
                div().flex().items_center().gap_1().flex_1().min_w_0().ml(px(-8.)),
                "Nombre",
                Orden::Nombre,
                cx,
            ))
            .child(titulo(dato_que_ordena(fila::ANCHO_TAMANO), "Tamaño", Orden::Tamano, cx))
            .child(titulo(dato_que_ordena(fila::ANCHO_FECHA), "Modificado", Orden::Fecha, cx))
            .child(tabla::hueco_del_menu())
    }

    fn fila(&mut self, i: usize, tema: Tema, cx: &mut Context<Self>) -> AnyElement {
        let busqueda = &self.buscador.busqueda;
        let Some(f) = busqueda.fila(i).cloned() else { return div().into_any_element() };
        let elegida = busqueda.seleccion();
        let distinguir = busqueda.distinguir_mayusculas;
        let icono = self.icono(Clave::de(&f.nombre, &ruta_de(&f), f.es_carpeta), cx);
        let datos = fila::Datos {
            fila: &f,
            palabras: &self.buscador.palabras,
            distinguir_mayusculas: distinguir,
            icono,
            elegida: i == elegida,
            hoy: Local::now().date_naive(),
        };
        let fila = fila::dibujar(datos, &tema)
            .child(menu::boton(i, tema, cx))
            .id(("fila", i))
            .on_click(cx.listener(move |barra, evento: &gpui_kit::ClickEvent, window, cx| {
                barra.clic_en_fila(i, evento.click_count(), window, cx);
            }))
            .when(i != elegida, |f| f.hover(|f| f.bg(tema.seleccion)));
        menu::con_clic_derecho(fila, i, cx).into_any_element()
    }
}
