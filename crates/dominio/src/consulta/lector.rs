use super::tokens::{Termino, Token, partir};
use super::valores::{leer_fecha, leer_tamano};
use super::{Ambito, Condicion, Consulta, ContextoTiempo, ErrorConsulta, Expresion, TipoEntrada};

/// Convierte lo que escribió el usuario en una [`Consulta`].
pub fn leer_consulta(texto: &str, ctx: ContextoTiempo) -> Result<Consulta, ErrorConsulta> {
    let mut grupos: Vec<Vec<Expresion>> = Vec::new();
    let mut unir_con_anterior = false;

    for token in partir(texto)? {
        let Token::Termino(termino) = token else {
            unir_con_anterior = true;
            continue;
        };
        let expresion = expresion_de(&termino, ctx)?;
        match grupos.last_mut() {
            Some(grupo) if unir_con_anterior => grupo.push(expresion),
            _ => grupos.push(vec![expresion]),
        }
        unir_con_anterior = false;
    }

    let mut todas: Vec<Expresion> = grupos.into_iter().map(|g| juntar(g, Expresion::O)).collect();
    let expresion = match todas.len() {
        0 => None,
        1 => todas.pop(),
        _ => Some(Expresion::Y(todas)),
    };
    Ok(Consulta { expresion })
}

fn juntar(mut partes: Vec<Expresion>, unir: fn(Vec<Expresion>) -> Expresion) -> Expresion {
    if partes.len() == 1 { partes.remove(0) } else { unir(partes) }
}

fn expresion_de(termino: &Termino, ctx: ContextoTiempo) -> Result<Expresion, ErrorConsulta> {
    let expresion = match funcion(termino, ctx)? {
        Some(e) => e,
        None => texto(&termino.texto, termino.entrecomillado, false),
    };
    Ok(if termino.negado { Expresion::No(Box::new(expresion)) } else { expresion })
}

/// `nombre:valor` cuando `nombre` es una función conocida; si no, `None`
/// (así `C:\Dev` se busca como texto).
fn funcion(termino: &Termino, ctx: ContextoTiempo) -> Result<Option<Expresion>, ErrorConsulta> {
    if termino.entrecomillado {
        return Ok(None);
    }
    let Some((nombre, valor)) = termino.texto.split_once(':') else {
        return Ok(None);
    };
    let nombre = nombre.to_lowercase();
    let sin_valor = || ErrorConsulta::FuncionSinValor(nombre.clone());
    let condicion = |c| Expresion::Condicion(c);

    let expresion = match nombre.as_str() {
        "ext" => {
            let extensiones = extensiones(valor);
            if extensiones.is_empty() {
                return Err(sin_valor());
            }
            condicion(Condicion::Extension(extensiones))
        }
        "tamano" | "tamaño" | "size" => condicion(Condicion::Tamano(leer_tamano(valor)?)),
        "fecha" | "dm" | "date" => condicion(Condicion::Fecha(leer_fecha(valor, ctx)?)),
        "ruta" | "path" if valor.is_empty() => return Err(sin_valor()),
        "ruta" | "path" => texto(valor, false, true),
        "regex" if valor.is_empty() => return Err(sin_valor()),
        "regex" => condicion(Condicion::Regex { patron: valor.to_string() }),
        "dentro" | "in" if valor.is_empty() => return Err(sin_valor()),
        "dentro" | "in" => condicion(Condicion::Dentro(valor.to_string())),
        "carpeta" | "folder" => de_tipo(TipoEntrada::Carpeta, valor),
        "archivo" | "file" => de_tipo(TipoEntrada::Archivo, valor),
        _ => return Ok(None),
    };
    Ok(Some(expresion))
}

fn extensiones(valor: &str) -> Vec<String> {
    valor.split(';').map(|e| e.trim().trim_start_matches('.').to_lowercase()).filter(|e| !e.is_empty()).collect()
}

fn de_tipo(tipo: TipoEntrada, valor: &str) -> Expresion {
    let solo_tipo = Expresion::Condicion(Condicion::Tipo(tipo));
    if valor.is_empty() { solo_tipo } else { Expresion::Y(vec![solo_tipo, texto(valor, false, false)]) }
}

fn texto(valor: &str, literal: bool, forzar_ruta: bool) -> Expresion {
    let ambito = if forzar_ruta || valor.contains(['\\', '/']) { Ambito::Ruta } else { Ambito::Nombre };
    let condicion = if !literal && valor.contains(['*', '?']) {
        Condicion::Comodin { patron: valor.to_string(), ambito }
    } else {
        Condicion::Texto { aguja: valor.to_string(), ambito }
    };
    Expresion::Condicion(condicion)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Rango;

    const CTX: ContextoTiempo = ContextoTiempo { ahora: 0, desfase_seg: 0 };

    fn leer(texto: &str) -> Option<Expresion> {
        leer_consulta(texto, CTX).unwrap().expresion
    }

    fn txt(aguja: &str) -> Expresion {
        Expresion::Condicion(Condicion::Texto { aguja: aguja.into(), ambito: Ambito::Nombre })
    }

    #[test]
    fn vacia_es_todo() {
        assert_eq!(leer("   "), None);
    }

    #[test]
    fn el_o_pesa_mas_que_el_y() {
        let esperado = Expresion::Y(vec![txt("foto"), Expresion::O(vec![txt("jpg"), txt("png")])]);
        assert_eq!(leer("foto jpg | png"), Some(esperado.clone()));
        assert_eq!(leer("foto jpg|png"), Some(esperado));
    }

    #[test]
    fn negacion_y_comillas() {
        assert_eq!(leer("!temp"), Some(Expresion::No(Box::new(txt("temp")))));
        assert_eq!(leer(r#""a*b""#), Some(txt("a*b")));
    }

    #[test]
    fn comodines_y_rutas() {
        assert_eq!(
            leer("*.rs"),
            Some(Expresion::Condicion(Condicion::Comodin { patron: "*.rs".into(), ambito: Ambito::Nombre }))
        );
        assert_eq!(
            leer(r"dev\flash"),
            Some(Expresion::Condicion(Condicion::Texto { aguja: r"dev\flash".into(), ambito: Ambito::Ruta }))
        );
    }

    #[test]
    fn dentro_de_una_carpeta() {
        assert_eq!(
            leer(r#"dentro:"C:\mis fotos""#),
            Some(Expresion::Condicion(Condicion::Dentro(r"C:\mis fotos".into())))
        );
        assert!(leer_consulta("dentro:", CTX).is_err());
    }

    #[test]
    fn unidad_de_disco_no_es_funcion() {
        assert_eq!(
            leer(r"C:\Dev"),
            Some(Expresion::Condicion(Condicion::Texto { aguja: r"C:\Dev".into(), ambito: Ambito::Ruta }))
        );
    }

    #[test]
    fn funciones() {
        assert_eq!(
            leer("ext:.JPG;png"),
            Some(Expresion::Condicion(Condicion::Extension(vec!["jpg".into(), "png".into()])))
        );
        assert_eq!(
            leer("size:>1kb"),
            Some(Expresion::Condicion(Condicion::Tamano(Rango { desde: Some(1025), hasta: None })))
        );
        assert_eq!(
            leer("ruta:\"mis docs\""),
            Some(Expresion::Condicion(Condicion::Texto { aguja: "mis docs".into(), ambito: Ambito::Ruta }))
        );
        assert_eq!(leer("carpeta:"), Some(Expresion::Condicion(Condicion::Tipo(TipoEntrada::Carpeta))));
        assert_eq!(leer("regex:a|b"), Some(Expresion::Condicion(Condicion::Regex { patron: "a|b".into() })));
    }

    #[test]
    fn funciones_sin_valor_avisan() {
        assert_eq!(leer_consulta("ext:", CTX), Err(ErrorConsulta::FuncionSinValor("ext".into())));
        assert_eq!(leer_consulta("regex:", CTX), Err(ErrorConsulta::FuncionSinValor("regex".into())));
    }
}
