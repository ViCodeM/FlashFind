//! PDF: el texto de sus páginas. Un PDF escaneado (solo imágenes) no trae
//! texto y no se encuentra. Un PDF raro puede hacer fallar al lector: se
//! atrapa y cuenta como no revisado.

use std::path::Path;

use super::Buscado;

/// `Some(true)` si lo contiene; `None` si no se pudo leer.
pub fn contiene(ruta: &Path, buscado: &Buscado) -> Option<bool> {
    let bytes = std::fs::read(ruta).ok()?;
    let texto = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes)).ok()?.ok()?;
    Some(buscado.en(&juntar_espacios(&texto)))
}

/// En un PDF las palabras vienen separadas por saltos y espacios de más:
/// se dejan con un solo espacio, como se escriben al buscar.
pub fn juntar_espacios(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un PDF mínimo de una página con ese texto (con su tabla de lugares).
    fn pdf_con(texto: &str) -> Vec<u8> {
        let contenido = format!("BT /F1 12 Tf 72 720 Td ({texto}) Tj ET");
        let objetos = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
            format!("<< /Length {} >>\nstream\n{contenido}\nendstream", contenido.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut lugares = Vec::new();
        for (i, o) in objetos.iter().enumerate() {
            lugares.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).bytes());
        for l in lugares {
            pdf.extend(format!("{l:010} 00000 n \n").bytes());
        }
        pdf.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objetos.len() + 1).bytes());
        pdf
    }

    #[test]
    fn lee_el_texto_de_un_pdf() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("factura.pdf");
        std::fs::write(&ruta, pdf_con("Pago de Enero 2026")).unwrap();
        assert_eq!(contiene(&ruta, &Buscado::nuevo("pago de enero", false).unwrap()), Some(true));
        assert_eq!(contiene(&ruta, &Buscado::nuevo("febrero", false).unwrap()), Some(false));
    }

    #[test]
    fn un_pdf_roto_no_revienta() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("roto.pdf");
        std::fs::write(&ruta, b"%PDF-1.4\nbasura sin fin").unwrap();
        assert_eq!(contiene(&ruta, &Buscado::nuevo("x", false).unwrap()), None);
    }

    #[test]
    fn deja_un_solo_espacio() {
        assert_eq!(juntar_espacios("Pago\n de   enero\t"), "Pago de enero");
    }
}
