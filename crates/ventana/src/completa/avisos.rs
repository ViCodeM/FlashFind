//! Los avisos de la ventana completa: qué se muestra y cuándo se va.
//! Cómo se ven está en `vista::avisos`.

use std::time::Instant;

use gpui_kit::{
    AnyElement, ClipboardItem, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, div,
};

use super::Completa;
use crate::vista::avisos::{self, Accion, Clave, Tipo};

impl Completa {
    /// Si la última vez se cerró por un error, se dice una vez al abrir.
    pub(crate) fn avisar_cierre_anterior(&mut self) {
        let Some(detalle) = crate::sistema::fallos::cierre_sin_avisar() else { return };
        let copiar = Accion { verbo: "Copiar detalle".into(), clave: Clave::Copiar(detalle) };
        self.avisos.mostrar(Tipo::Error, "La última vez FlashFind se cerró por un error.", Some(copiar));
    }

    /// Los avisos en la esquina. Pide un solo repintado para cuando se
    /// vaya el próximo (sin sondear).
    pub(crate) fn dibujar_avisos(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(falta) = self.avisos.vencer(Instant::now())
            && !std::mem::replace(&mut self.reloj_avisos, true)
        {
            cx.spawn(async move |c, cx| {
                cx.background_executor().timer(falta).await;
                let _ = c.update(cx, |c, cx| {
                    c.reloj_avisos = false;
                    cx.notify();
                });
            })
            .detach();
        }
        if self.avisos.lista().is_empty() {
            return None;
        }
        let tema = self.tema;
        let tarjetas = self.avisos.lista().iter().map(|aviso| {
            let numero = aviso.numero;
            let accion = aviso.accion.clone().map(|Accion { verbo, clave }| {
                avisos::boton_accion(numero, verbo, tema).on_click(cx.listener(move |c, _, _, cx| {
                    c.usar_accion(&clave, cx);
                    c.avisos.quitar(numero);
                    cx.notify();
                }))
            });
            let cerrar = avisos::boton_cerrar(numero, tema).on_click(cx.listener(move |c, _, _, cx| {
                c.avisos.quitar(numero);
                cx.notify();
            }));
            div()
                .id(("aviso", numero))
                .on_hover(cx.listener(move |c, encima: &bool, _, cx| {
                    c.avisos.detener(numero, *encima, Instant::now());
                    cx.notify();
                }))
                .child(avisos::tarjeta(aviso, tema).children(accion).child(cerrar))
                .into_any_element()
        });
        Some(avisos::columna(tarjetas.collect()).into_any_element())
    }

    fn usar_accion(&mut self, clave: &Clave, cx: &mut Context<Self>) {
        match clave {
            Clave::Copiar(texto) => cx.write_to_clipboard(ClipboardItem::new_string(texto.clone())),
        }
    }
}
