//! `texto:` (o `tx:`) no lo resuelve el índice: busca dentro de los
//! archivos y lo hace quien pregunta, con sus permisos. Aquí solo se separa
//! del resto de la consulta, que sí va al índice.

/// La consulta sin `texto:` y lo que se busca dentro de los archivos.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Separada {
    /// Lo demás, tal como se escribió.
    pub resto: String,
    /// Lo de `texto:`/`tx:`; si hay varios, juntos con un espacio.
    pub texto: Option<String>,
}

const PREFIJOS: [&str; 2] = ["texto:", "tx:"];

/// Saca `texto:factura` o `tx:"la factura"` de la consulta.
pub fn separar_texto(consulta: &str) -> Separada {
    let mut resto: Vec<&str> = Vec::new();
    let mut buscados: Vec<String> = Vec::new();
    for pedazo in pedazos(consulta) {
        let bajo = pedazo.to_lowercase();
        match PREFIJOS.iter().find(|p| bajo.starts_with(*p)) {
            Some(p) => {
                let valor = pedazo[p.len()..].replace('"', "");
                let valor = valor.trim();
                if !valor.is_empty() {
                    buscados.push(valor.to_string());
                }
            }
            None => resto.push(pedazo),
        }
    }
    Separada { resto: resto.join(" "), texto: (!buscados.is_empty()).then(|| buscados.join(" ")) }
}

/// Parte por espacios sin cortar lo que va entre comillas.
fn pedazos(texto: &str) -> Vec<&str> {
    let mut lista = Vec::new();
    let mut inicio = None;
    let mut en_comillas = false;
    for (i, c) in texto.char_indices() {
        if c == '"' {
            en_comillas = !en_comillas;
        }
        if c.is_whitespace() && !en_comillas {
            if let Some(a) = inicio.take() {
                lista.push(&texto[a..i]);
            }
        } else if inicio.is_none() {
            inicio = Some(i);
        }
    }
    if let Some(a) = inicio {
        lista.push(&texto[a..]);
    }
    lista
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separa_lo_de_dentro_del_nombre() {
        let s = separar_texto(r#"informe ext:docx tx:"la factura" dentro:"C:\Mis docs""#);
        assert_eq!(s.resto, r#"informe ext:docx dentro:"C:\Mis docs""#);
        assert_eq!(s.texto.as_deref(), Some("la factura"));
        let s = separar_texto("TEXTO:enero");
        assert_eq!((s.resto.as_str(), s.texto.as_deref()), ("", Some("enero")));
    }

    #[test]
    fn sin_texto_queda_igual() {
        assert_eq!(separar_texto("foto jpg|png").texto, None);
        assert_eq!(separar_texto("foto jpg|png").resto, "foto jpg|png");
        assert_eq!(separar_texto("tx:").texto, None, "vacío no busca nada");
    }
}
