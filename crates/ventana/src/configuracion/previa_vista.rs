//! La sección «Vista previa»: qué se muestra en el panel de la ventana
//! completa. Cada cambio vale al momento, también con la ventana abierta.

use gpui_kit::component::input::Input;
use gpui_kit::{
    AnyElement, Context, Div, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::Configuracion;
use super::dibujo::{fila, fila_abajo, grupo, interruptor, pastilla, tarjeta};
use crate::vista_previa::AjustesPrevia;
use crate::vista_previa::ajustes::{SIN_TOPE, TOPE_MAXIMO_MB, TOPES, tope_de};

/// Cada interruptor de la sección: su id, título, explicación y qué cambia.
type Interruptor = (&'static str, &'static str, &'static str, fn(&mut AjustesPrevia) -> &mut bool);

const INTERRUPTORES: [Interruptor; 10] = [
    ("previa-abierta", "Mostrar el panel", "A la derecha de la ventana completa. También con Alt+P.", |a| {
        &mut a.abierta
    }),
    ("previa-imagenes", "Imágenes", "Fotos y dibujos (jpg, png, heic, webp…).", |a| &mut a.imagenes),
    ("previa-texto", "Texto y código", "El principio del archivo (txt, md, json, rs…).", |a| &mut a.texto),
    (
        "previa-videos",
        "Videos y audios",
        "Se reproducen en el panel (mp4, mkv, mov, mp3, flac, wav…), de cualquier tamaño.",
        |a| &mut a.videos,
    ),
    ("previa-video-solo", "Reproducir videos al elegirlo", "Apagado, el video espera a que pulses reproducir.", |a| {
        &mut a.video_solo
    }),
    ("previa-audio-solo", "Reproducir audios al elegirlo", "Apagado, el audio espera a que pulses reproducir.", |a| {
        &mut a.audio_solo
    }),
    (
        "previa-video-repetir",
        "Repetir",
        "Al terminar, el video o el audio vuelve a empezar. También con su botón.",
        |a| &mut a.video_repetir,
    ),
    ("previa-documentos", "Documentos y lo demás", "PDF, Office… con los visores y miniaturas de Windows.", |a| {
        &mut a.documentos
    }),
    (
        "previa-markdown",
        "Markdown con formato",
        "Los .md con títulos, listas y tablas. Apagado, se ven como código.",
        |a| &mut a.markdown,
    ),
    ("previa-detalles", "Detalles abiertos", "Tipo, tamaño, fecha y ubicación debajo de la vista.", |a| {
        &mut a.detalles
    }),
];

impl Configuracion {
    pub(super) fn seccion_previa(&self, cx: &mut Context<Self>) -> AnyElement {
        let tema = self.tema;
        let previa = self.compartido.read(cx).ajustes.elegido().previa.clone();
        let mut tarjeta = tarjeta(tema);
        for (id, titulo, ayuda, campo) in INTERRUPTORES {
            let mut copia = previa.clone();
            let prendido = *campo(&mut copia);
            let control = interruptor(id, prendido, tema)
                .on_click(cx.listener(move |c, _, _, cx| c.ajustar(|e| *campo(&mut e.previa) = !prendido, cx)));
            tarjeta = tarjeta.child(fila(titulo, ayuda, control, tema));
        }
        let topes = TOPES.into_iter().chain([SIN_TOPE]).map(|mb| {
            pastilla(texto_de_tope(mb), mb == previa.tope_mb, tema)
                .on_click(cx.listener(move |c, _, window, cx| c.elegir_tope(mb, window, cx)))
        });
        let ayuda = if self.tope_mal {
            format!("Escribe los MB, de 1 a {TOPE_MAXIMO_MB}, o 0 para no poner límite.")
        } else {
            "Un archivo más grande no se abre en el panel. Escribe otro en MB (0 = sin límite).".to_string()
        };
        let control = grupo(topes).flex_wrap().child(self.caja_de_tope());
        tarjeta.child(fila_abajo("Tamaño máximo", ayuda, control, tema)).into_any_element()
    }

    /// Un botón: también queda escrito en la caja.
    fn elegir_tope(&mut self, mb: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.tope_mal = false;
        self.tope.update(cx, |caja, cx| caja.set_value(mb.to_string(), window, cx));
        self.ajustar(|e| e.previa.tope_mb = mb, cx);
    }

    /// Lo escrito vale al momento si es un tope válido; si no, se avisa y
    /// queda lo anterior.
    pub(super) fn escribir_tope(&mut self, cx: &mut Context<Self>) {
        let texto = self.tope.read(cx).value().to_string();
        match tope_de(&texto) {
            Some(mb) => {
                self.tope_mal = false;
                self.ajustar(|e| e.previa.tope_mb = mb, cx);
            }
            None => self.tope_mal = !texto.trim().is_empty(),
        }
        cx.notify();
    }

    /// Para escribir el tope en MB; en rojo si no vale.
    fn caja_de_tope(&self) -> Div {
        let tema = self.tema;
        div()
            .w(px(72.))
            .h(px(30.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(5.))
            .border_1()
            .border_color(if self.tope_mal { tema.error } else { tema.borde })
            .bg(tema.pagina)
            .text_size(px(13.))
            .child(div().flex_1().min_w_0().child(Input::new(&self.tope).appearance(false)))
            .child(div().flex_none().text_size(px(11.)).text_color(tema.tenue).child("MB"))
    }
}

fn texto_de_tope(mb: u32) -> String {
    match mb {
        SIN_TOPE => "Sin límite".into(),
        mb if mb >= 1000 && mb % 1000 == 0 => format!("{} GB", mb / 1000),
        mb => format!("{mb} MB"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_interruptor_cambia_lo_suyo() {
        for (id, _, _, campo) in INTERRUPTORES {
            let mut a = AjustesPrevia::default();
            *campo(&mut a) = !*campo(&mut AjustesPrevia::default());
            assert_ne!(a, AjustesPrevia::default(), "{id}");
        }
        assert_eq!(texto_de_tope(50), "50 MB");
        assert_eq!(texto_de_tope(1000), "1 GB");
        assert_eq!(texto_de_tope(SIN_TOPE), "Sin límite");
    }
}
