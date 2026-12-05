//! Lectura de los valores de `tamano:` y `fecha:`.

use super::{ContextoTiempo, ErrorConsulta, Rango};

const SEG_DIA: i64 = 86_400;

pub(super) fn leer_tamano(texto: &str) -> Result<Rango<u64>, ErrorConsulta> {
    let texto = texto.to_lowercase();
    if matches!(texto.as_str(), "vacio" | "vacío" | "empty") {
        return Ok(Rango { desde: Some(0), hasta: Some(0) });
    }
    leer_rango(&texto, |v| bytes(v).map(|b| (b, b)))
        .map(a_sin_signo)
        .ok_or(ErrorConsulta::TamanoInvalido(texto))
}

pub(super) fn leer_fecha(texto: &str, ctx: ContextoTiempo) -> Result<Rango<i64>, ErrorConsulta> {
    let texto = texto.to_lowercase();
    leer_rango(&texto, |v| dias(v, ctx).map(|(a, b)| (segundos_inicio(a, ctx), segundos_fin(b, ctx))))
        .map(|r| Rango { desde: r.desde.map(recortar_i64), hasta: r.hasta.map(recortar_i64) })
        .ok_or(ErrorConsulta::FechaInvalida(texto))
}

/// `a..b`, `>v`, `>=v`, `<v`, `<=v`, `=v` o `v`. `interpretar` da el primer y
/// el último valor que cubre `v` (un día entero cubre 86 400 segundos).
fn leer_rango(texto: &str, interpretar: impl Fn(&str) -> Option<(i128, i128)>) -> Option<Rango<i128>> {
    if let Some((a, b)) = texto.split_once("..") {
        let desde = if a.is_empty() { None } else { Some(interpretar(a)?.0) };
        let hasta = if b.is_empty() { None } else { Some(interpretar(b)?.1) };
        return Some(Rango { desde, hasta });
    }
    let (operador, valor) = separar_operador(texto);
    let (inicio, fin) = interpretar(valor)?;
    Some(match operador {
        ">" => Rango { desde: Some(fin + 1), hasta: None },
        ">=" => Rango { desde: Some(inicio), hasta: None },
        "<" => Rango { desde: None, hasta: Some(inicio - 1) },
        "<=" => Rango { desde: None, hasta: Some(fin) },
        _ => Rango { desde: Some(inicio), hasta: Some(fin) },
    })
}

fn separar_operador(texto: &str) -> (&str, &str) {
    for operador in [">=", "<=", ">", "<", "="] {
        if let Some(resto) = texto.strip_prefix(operador) {
            return (operador, resto);
        }
    }
    ("", texto)
}

fn bytes(texto: &str) -> Option<i128> {
    let corte = texto.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(texto.len());
    let (numero, unidad) = texto.split_at(corte);
    let numero: f64 = numero.parse().ok()?;
    let multiplo: f64 = match unidad {
        "" | "b" => 1.0,
        "k" | "kb" => 1024.0,
        "m" | "mb" => 1024f64.powi(2),
        "g" | "gb" => 1024f64.powi(3),
        "t" | "tb" => 1024f64.powi(4),
        _ => return None,
    };
    Some((numero * multiplo).round() as i128)
}

fn a_sin_signo(r: Rango<i128>) -> Rango<u64> {
    if r.hasta.is_some_and(|h| h < 0) {
        return Rango { desde: Some(1), hasta: Some(0) };
    }
    let recortar = |v: i128| v.clamp(0, u64::MAX as i128) as u64;
    Rango { desde: r.desde.map(recortar), hasta: r.hasta.map(recortar) }
}

fn recortar_i64(v: i128) -> i64 {
    v.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Primer y último día (contados desde 1970-01-01 en hora local) que cubre el texto.
fn dias(texto: &str, ctx: ContextoTiempo) -> Option<(i64, i64)> {
    let hoy = (ctx.ahora + ctx.desfase_seg as i64).div_euclid(SEG_DIA);
    let atras = |n: i64| Some((hoy - n, hoy));
    match texto {
        "hoy" | "today" => atras(0),
        "ayer" | "yesterday" => Some((hoy - 1, hoy - 1)),
        "semana" | "week" => atras(6),
        "mes" | "month" => atras(29),
        "año" | "ano" | "year" => atras(364),
        _ => dias_de_fecha(texto),
    }
}

/// `2026`, `2026-12` o `2026-12-31`.
fn dias_de_fecha(texto: &str) -> Option<(i64, i64)> {
    let partes: Vec<i64> = texto.split('-').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match partes.as_slice() {
        [a] => Some((dia_civil(*a, 1, 1)?, dia_civil(a + 1, 1, 1)? - 1)),
        [a, m] => {
            let (sig_a, sig_m) = if *m == 12 { (a + 1, 1) } else { (*a, m + 1) };
            Some((dia_civil(*a, *m, 1)?, dia_civil(sig_a, sig_m, 1)? - 1))
        }
        [a, m, d] => dia_civil(*a, *m, *d).map(|x| (x, x)),
        _ => None,
    }
}

/// Días desde 1970-01-01 (algoritmo de Howard Hinnant).
fn dia_civil(anio: i64, mes: i64, dia: i64) -> Option<i64> {
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) || !(1..=9999).contains(&anio) {
        return None;
    }
    let a = if mes <= 2 { anio - 1 } else { anio };
    let era = a.div_euclid(400);
    let anio_era = a - era * 400;
    let mes_marzo = (mes + 9) % 12;
    let dia_anio = (153 * mes_marzo + 2) / 5 + dia - 1;
    let dia_era = anio_era * 365 + anio_era / 4 - anio_era / 100 + dia_anio;
    Some(era * 146_097 + dia_era - 719_468)
}

fn segundos_inicio(dia: i64, ctx: ContextoTiempo) -> i128 {
    (dia * SEG_DIA - ctx.desfase_seg as i64) as i128
}

fn segundos_fin(dia: i64, ctx: ContextoTiempo) -> i128 {
    segundos_inicio(dia, ctx) + SEG_DIA as i128 - 1
}

#[cfg(test)]
mod pruebas {
    use super::*;

    // 2026-12-04 15:00 UTC; en México (UTC-6) son las 09:00 del mismo día.
    fn ctx() -> ContextoTiempo {
        let ahora = dia_civil(2026, 12, 4).unwrap() * SEG_DIA + 15 * 3600;
        ContextoTiempo { ahora, desfase_seg: -6 * 3600 }
    }

    #[test]
    fn tamanos_con_operador_y_unidad() {
        assert_eq!(leer_tamano(">10mb").unwrap(), Rango { desde: Some(10 * 1024 * 1024 + 1), hasta: None });
        assert_eq!(leer_tamano("<=1kb").unwrap(), Rango { desde: None, hasta: Some(1024) });
        assert_eq!(leer_tamano("1kb..2kb").unwrap(), Rango { desde: Some(1024), hasta: Some(2048) });
        assert_eq!(leer_tamano("1.5k").unwrap(), Rango { desde: Some(1536), hasta: Some(1536) });
        assert_eq!(leer_tamano("vacío").unwrap(), Rango { desde: Some(0), hasta: Some(0) });
    }

    #[test]
    fn tamano_menor_que_cero_no_trae_nada() {
        let r = leer_tamano("<0").unwrap();
        assert!(!r.contiene(0));
    }

    #[test]
    fn tamano_invalido() {
        assert!(matches!(leer_tamano(">diez"), Err(ErrorConsulta::TamanoInvalido(_))));
        assert!(matches!(leer_tamano("5zb"), Err(ErrorConsulta::TamanoInvalido(_))));
    }

    #[test]
    fn dia_civil_conocido() {
        assert_eq!(dia_civil(1970, 1, 1), Some(0));
        assert_eq!(dia_civil(2000, 3, 1), Some(11_017));
        assert_eq!(dia_civil(2026, 13, 1), None);
    }

    #[test]
    fn hoy_respeta_la_zona_horaria() {
        let r = leer_fecha("hoy", ctx()).unwrap();
        // 2026-12-04 00:00 en UTC-6 = 06:00 UTC.
        let inicio = dia_civil(2026, 12, 4).unwrap() * SEG_DIA + 6 * 3600;
        assert_eq!(r, Rango { desde: Some(inicio), hasta: Some(inicio + SEG_DIA - 1) });
        assert!(r.contiene(ctx().ahora));
    }

    #[test]
    fn fechas_exactas_mes_y_operadores() {
        let dic = leer_fecha("2026-12", ctx()).unwrap();
        assert!(dic.contiene(ctx().ahora));
        let despues = leer_fecha(">2026-12-04", ctx()).unwrap();
        assert!(!despues.contiene(ctx().ahora));
        let antes = leer_fecha("<2026-12-05", ctx()).unwrap();
        assert!(antes.contiene(ctx().ahora));
        assert!(matches!(leer_fecha("2026-02-xx", ctx()), Err(ErrorConsulta::FechaInvalida(_))));
    }
}
