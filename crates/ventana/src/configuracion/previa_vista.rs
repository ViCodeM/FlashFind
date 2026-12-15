//! La sección «Vista previa»: qué se muestra en el panel de la ventana
//! completa. Cada cambio vale al momento, también con la ventana abierta.

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement};

use super::Configuracion;
use super::dibujo::{fila, grupo, interruptor, pastilla, tarjeta};
use crate::vista_previa::AjustesPrevia;
use crate::vista_previa::ajustes::TOPES;

/// Cada interruptor de la sección: su id, título, explicación y qué cambia.
type Interruptor = (&'static str, &'static str, &'static str, fn(&mut AjustesPrevia) -> &mut bool);

const INTERRUPTORES: [Interruptor; 6] = [
    ("previa-abierta", "Mostrar el panel", "A la derecha de la ventana completa. También con Alt+P.", |a| {
        &mut a.abierta
    }),
    ("previa-imagenes", "Imágenes", "Fotos y dibujos (jpg, png, heic, webp…).", |a| &mut a.imagenes),
    ("previa-texto", "Texto y código", "El principio del archivo (txt, md, json, rs…).", |a| &mut a.texto),
    (
        "previa-documentos",
        "Documentos y lo demás",
        "PDF, Office, videos… con los visores y miniaturas de Windows.",
        |a| &mut a.documentos,
    ),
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
        let topes = TOPES.map(|mb| {
            pastilla(texto_de_tope(mb), mb == previa.tope_mb, tema)
                .on_click(cx.listener(move |c, _, _, cx| c.ajustar(|e| e.previa.tope_mb = mb, cx)))
        });
        tarjeta
            .child(fila("Tamaño máximo", "Un archivo más grande no se abre en el panel.", grupo(topes), tema))
            .into_any_element()
    }
}

fn texto_de_tope(mb: u32) -> String {
    if mb >= 1000 { format!("{} GB", mb / 1000) } else { format!("{mb} MB") }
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
    }
}
