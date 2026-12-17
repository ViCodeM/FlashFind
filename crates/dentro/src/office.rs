//! Office moderno (docx, xlsx, pptx) y OpenDocument (odt, ods, odp): un zip
//! con el texto en XML. Solo se abren las partes que llevan texto y se le
//! quitan las etiquetas.

use std::io::Read;
use std::path::Path;

use super::Buscado;

/// Si esa parte del zip lleva texto que se ve.
fn lleva_texto(nombre: &str) -> bool {
    let nombre = nombre.to_ascii_lowercase();
    let xml = nombre.ends_with(".xml");
    // Word: el cuerpo, encabezados, pies y notas.
    (xml && nombre.starts_with("word/") && !nombre.contains("/_rels/") && !nombre.contains("/theme/"))
        // Excel: los textos compartidos y las hojas (números y textos sueltos).
        || nombre == "xl/sharedstrings.xml"
        || (xml && nombre.starts_with("xl/worksheets/sheet"))
        // PowerPoint: diapositivas y notas.
        || (xml && (nombre.starts_with("ppt/slides/slide") || nombre.starts_with("ppt/notesslides/")))
        // OpenDocument.
        || nombre == "content.xml"
}

/// `None` si no se pudo abrir el zip.
pub fn contiene(ruta: &Path, buscado: &Buscado, tope: u64) -> Option<bool> {
    let archivo = std::fs::File::open(ruta).ok()?;
    let mut zip = zip::ZipArchive::new(archivo).ok()?;
    let mut leido = 0u64;
    for i in 0..zip.len() {
        let Ok(mut parte) = zip.by_index(i) else { continue };
        if !lleva_texto(parte.name()) {
            continue;
        }
        // Un zip puede inflarse mucho: no se lee más del tope en total.
        let queda = tope.saturating_sub(leido);
        if queda == 0 {
            break;
        }
        let mut xml = String::new();
        if (&mut parte).take(queda).read_to_string(&mut xml).is_err() {
            continue;
        }
        leido += xml.len() as u64;
        if buscado.en(&sin_etiquetas(&xml)) {
            return Some(true);
        }
    }
    Some(false)
}

/// El texto de un XML: sin etiquetas y con `&amp;`, `&lt;`… ya traducidos.
/// Word parte una frase en varios pedazos (`<w:t>Fac</w:t>…<w:t>tura</w:t>`):
/// esos se pegan. Solo entre párrafos, celdas y saltos queda un espacio.
fn sin_etiquetas(xml: &str) -> String {
    let mut salida = String::with_capacity(xml.len() / 2);
    let mut resto = xml;
    while let Some(inicio) = resto.find('<') {
        salida.push_str(&resto[..inicio]);
        let Some(fin) = resto[inicio..].find('>') else { break };
        let etiqueta = &resto[inicio + 1..inicio + fin];
        if separa(etiqueta) && !salida.ends_with(' ') {
            salida.push(' ');
        }
        resto = &resto[inicio + fin + 1..];
    }
    salida.push_str(resto);
    entidades(&salida)
}

/// Fin de párrafo, de celda o de fila, tabulador o salto de línea.
fn separa(etiqueta: &str) -> bool {
    let nombre = etiqueta.trim_start_matches('/').split([' ', '/']).next().unwrap_or_default();
    matches!(
        nombre,
        "w:p" | "w:tab" | "w:br" | "w:tc" | "a:p" | "a:br" | "si" | "c" | "row" | "text:p" | "text:h" | "text:s"
            | "text:tab" | "text:line-break" | "table:table-cell"
    ) && (etiqueta.starts_with('/') || etiqueta.ends_with('/'))
}

fn entidades(texto: &str) -> String {
    if !texto.contains('&') {
        return texto.to_string();
    }
    texto.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod pruebas {
    use std::io::Write;

    use super::*;

    fn zip_con(ruta: &Path, partes: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(ruta).unwrap());
        for (nombre, contenido) in partes {
            zip.start_file(*nombre, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(contenido.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn lee_word_excel_y_powerpoint() {
        let carpeta = tempfile::tempdir().unwrap();
        let b = Buscado::nuevo("factura de enero", false).unwrap();
        let word = carpeta.path().join("carta.docx");
        zip_con(&word, &[("word/document.xml", "<w:p><w:r><w:t>La Factura</w:t></w:r><w:r><w:t> de enero</w:t></w:r></w:p>")]);
        let excel = carpeta.path().join("libro.xlsx");
        zip_con(&excel, &[("xl/sharedStrings.xml", "<si><t>Factura de enero</t></si>"), ("xl/styles.xml", "<x/>")]);
        let ppt = carpeta.path().join("pres.pptx");
        zip_con(&ppt, &[("ppt/slides/slide1.xml", "<a:t>otra cosa</a:t>")]);
        assert_eq!(contiene(&word, &b, 1 << 20), Some(true));
        assert_eq!(contiene(&excel, &b, 1 << 20), Some(true));
        assert_eq!(contiene(&ppt, &b, 1 << 20), Some(false));
        let roto = carpeta.path().join("roto.docx");
        std::fs::write(&roto, "no soy un zip").unwrap();
        assert_eq!(contiene(&roto, &b, 1 << 20), None);
    }

    #[test]
    fn sin_etiquetas_ni_entidades() {
        assert_eq!(sin_etiquetas("<t>Pérez &amp; Hijos</t>").trim(), "Pérez & Hijos");
        assert!(!lleva_texto("xl/styles.xml") && lleva_texto("word/header1.xml") && lleva_texto("content.xml"));
    }
}
