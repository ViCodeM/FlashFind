use super::ErrorConsulta;

/// Pieza suelta de la consulta antes de darle significado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Token {
    Termino(Termino),
    O,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Termino {
    pub texto: String,
    pub negado: bool,
    pub entrecomillado: bool,
}

impl Termino {
    /// Solo es texto exacto si las comillas abren el término; en
    /// `ruta:"mis docs"` solo agrupan el valor. Devuelve si quedan abiertas.
    fn comillas(&mut self, abiertas: bool) -> bool {
        if self.texto.is_empty() {
            self.entrecomillado = true;
        }
        !abiertas
    }
}

const PREFIJOS_REGEX: [&str; 2] = ["regex:", "rx:"];

/// Parte el texto en términos y `|`, respetando comillas.
pub(super) fn partir(texto: &str) -> Result<Vec<Token>, ErrorConsulta> {
    let mut tokens = Vec::new();
    let mut actual = Termino::default();
    let mut en_comillas = false;

    for c in texto.chars() {
        match c {
            '"' => en_comillas = actual.comillas(en_comillas),
            c if en_comillas => actual.texto.push(c),
            c if c.is_whitespace() => cerrar(&mut tokens, &mut actual),
            '|' if !es_regex(&actual.texto) => {
                cerrar(&mut tokens, &mut actual);
                tokens.push(Token::O);
            }
            '!' if actual.texto.is_empty() && !actual.entrecomillado => {
                actual.negado = !actual.negado;
            }
            c => actual.texto.push(c),
        }
    }
    if en_comillas {
        return Err(ErrorConsulta::ComillasSinCerrar);
    }
    cerrar(&mut tokens, &mut actual);
    Ok(tokens)
}

fn es_regex(texto: &str) -> bool {
    let bajo = texto.to_ascii_lowercase();
    PREFIJOS_REGEX.iter().any(|p| bajo.starts_with(p))
}

fn cerrar(tokens: &mut Vec<Token>, actual: &mut Termino) {
    let termino = std::mem::take(actual);
    if !termino.texto.is_empty() || termino.entrecomillado {
        tokens.push(Token::Termino(termino));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn termino(texto: &str) -> Token {
        Token::Termino(Termino { texto: texto.into(), ..Default::default() })
    }

    #[test]
    fn parte_por_espacios_y_barras() {
        let t = partir("foto  jpg|png").unwrap();
        assert_eq!(t, vec![termino("foto"), termino("jpg"), Token::O, termino("png")]);
    }

    #[test]
    fn respeta_comillas_y_negacion() {
        let t = partir(r#"!"mis fotos" x"#).unwrap();
        assert_eq!(t[0], Token::Termino(Termino { texto: "mis fotos".into(), negado: true, entrecomillado: true }));
        assert_eq!(t[1], termino("x"));
    }

    #[test]
    fn la_barra_dentro_de_regex_no_parte() {
        assert_eq!(partir("regex:a|b").unwrap(), vec![termino("regex:a|b")]);
        assert_eq!(partir("rx:a|b").unwrap(), vec![termino("rx:a|b")]);
    }

    #[test]
    fn comillas_tras_funcion_solo_agrupan() {
        assert_eq!(partir(r#"ruta:"mis docs""#).unwrap(), vec![termino("ruta:mis docs")]);
    }

    #[test]
    fn comillas_sin_cerrar_es_error() {
        assert_eq!(partir("\"abc"), Err(ErrorConsulta::ComillasSinCerrar));
    }
}
