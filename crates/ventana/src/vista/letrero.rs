//! El letrero que sale al dejar el ratón sobre un botón y explica qué hace.

use gpui_kit::{
    AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};

use super::tema::Tema;

struct Letrero {
    texto: SharedString,
    tema: Tema,
}

impl Render for Letrero {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(5.))
            .border_1()
            .border_color(self.tema.borde)
            .bg(self.tema.fondo)
            .text_color(self.tema.texto)
            .text_size(px(12.))
            .font_family("Segoe UI")
            .child(self.texto.clone())
    }
}

/// Para `.tooltip(...)`: `.tooltip(letrero::de("Texto", tema))`.
pub fn de(texto: impl Into<gpui_kit::SharedString>, tema: Tema) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let texto = texto.into();
    move |_, cx| cx.new(|_| Letrero { texto: texto.clone(), tema }).into()
}
