//! Cómo se ven números, tamaños y fechas en la ventana (en español: punto de
//! miles, coma decimal, «hoy 18:42»).

use chrono::{DateTime, Local, NaiveDate};

pub fn miles(n: u64) -> String {
    let texto = n.to_string();
    let mut salida = String::with_capacity(texto.len() + texto.len() / 3);
    for (i, c) in texto.chars().enumerate() {
        if i > 0 && (texto.len() - i).is_multiple_of(3) {
            salida.push('.');
        }
        salida.push(c);
    }
    salida
}

/// Vacío para carpetas: su tamaño no dice nada útil en la barra.
pub fn tamano(bytes: u64, es_carpeta: bool) -> String {
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if es_carpeta {
        return String::new();
    }
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut valor = bytes as f64 / 1024.0;
    let mut unidad = 0;
    while valor >= 1024.0 && unidad < UNIDADES.len() - 1 {
        valor /= 1024.0;
        unidad += 1;
    }
    let numero = if valor < 10.0 { format!("{valor:.1}") } else { format!("{valor:.0}") };
    format!("{} {}", numero.replace('.', ","), UNIDADES[unidad])
}

/// «hoy 18:42», «ayer 09:15» o «02/12/2026».
pub fn fecha(segundos: i64, hoy: NaiveDate) -> String {
    let Some(local) = DateTime::from_timestamp(segundos, 0).map(|f| f.with_timezone(&Local)) else {
        return String::new();
    };
    let dia = local.date_naive();
    if dia == hoy {
        local.format("hoy %H:%M").to_string()
    } else if hoy.pred_opt() == Some(dia) {
        local.format("ayer %H:%M").to_string()
    } else {
        local.format("%d/%m/%Y").to_string()
    }
}

/// Lo que tardó la búsqueda en el servicio.
pub fn tiempo(microsegundos: u64) -> String {
    if microsegundos < 1_000 { "<1 ms".into() } else { format!("{} ms", miles(microsegundos / 1_000)) }
}

#[cfg(test)]
mod pruebas {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn numeros_y_tamanos_en_espanol() {
        assert_eq!(miles(12431), "12.431");
        assert_eq!(miles(612_408), "612.408");
        assert_eq!(tamano(512, false), "512 B");
        assert_eq!(tamano(86_016, false), "84 KB");
        assert_eq!(tamano(1_258_291, false), "1,2 MB");
        assert_eq!(tamano(999, true), "", "las carpetas no muestran tamaño");
        assert_eq!(tiempo(3_400), "3 ms");
        assert_eq!(tiempo(400), "<1 ms");
    }

    #[test]
    fn fechas_cercanas_con_hora_y_las_demas_con_dia() {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let en = |d, h, m| Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap().timestamp();
        assert_eq!(fecha(en(4, 18, 42), hoy), "hoy 18:42");
        assert_eq!(fecha(en(3, 9, 15), hoy), "ayer 09:15");
        assert_eq!(fecha(en(2, 10, 0), hoy), "02/12/2026");
    }
}
