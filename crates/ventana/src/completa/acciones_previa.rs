//! Los botones al pie de la vista previa, como en el panel de detalles del
//! Explorador: lo mismo que el menú de cada fila (abrir, su ubicación,
//! copiar, renombrar, papelera), sobre el archivo que se está viendo.

use gpui_kit::component::Icon;
use gpui_kit::{
    Context, Div, InteractiveElement, ParentElement, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use super::Completa;
use super::previa::Icono;
use crate::operaciones::{Accion, ConOperaciones, MENU};
use crate::vista::tema::Tema;

/// El icono de cada acción.
fn icono(accion: Accion) -> Icono {
    match accion {
        Accion::Abrir => Icono::ExternalLink,
        Accion::Ubicacion => Icono::FolderOpen,
        Accion::CopiarRuta => Icono::Link,
        Accion::CopiarArchivo => Icono::Copy,
        Accion::Renombrar => Icono::PencilLine,
        Accion::Papelera => Icono::Trash,
    }
}

impl Completa {
    /// «Abrir» destacado y las demás al lado; si no caben, bajan de renglón.
    pub(super) fn acciones_previa(&self, cx: &mut Context<Self>) -> Div {
        let tema = self.tema;
        let botones = MENU.iter().enumerate().map(|(i, &(accion, nombre, atajo))| {
            boton(i, accion, nombre, atajo, i == 0, tema)
                .on_click(cx.listener(move |c, _, window, cx| c.ejecutar(accion, window, cx)))
        });
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .p(px(10.))
            .border_t_1()
            .border_color(tema.separador)
            .children(botones)
    }
}

fn boton(
    i: usize,
    accion: Accion,
    nombre: &'static str,
    atajo: &'static str,
    principal: bool,
    tema: Tema,
) -> Stateful<Div> {
    let base = div()
        .id(("accion-previa", i))
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(5.))
        .border_1()
        .text_size(px(12.))
        .cursor_pointer()
        .child(Icon::new(icono(accion)).size(px(14.)))
        .child(nombre)
        .tooltip(crate::vista::letrero::de(format!("{nombre} ({atajo})"), tema));
    if principal {
        base.bg(tema.acento).border_color(tema.acento).text_color(gpui_kit::white()).hover(|b| b.opacity(0.9))
    } else {
        base.border_color(tema.borde).text_color(tema.texto).hover(|b| b.bg(tema.seleccion))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_accion_del_menu_tiene_su_boton() {
        let iconos: std::collections::HashSet<_> = MENU.iter().map(|(a, _, _)| format!("{:?}", icono(*a))).collect();
        assert_eq!(iconos.len(), MENU.len(), "un icono distinto por acción");
    }
}
