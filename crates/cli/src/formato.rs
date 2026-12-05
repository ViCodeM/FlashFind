//! Cómo se muestran números, tamaños, fechas y tiempos.

use std::time::Duration;

use chrono::{DateTime, Local};

pub fn miles(n: u64) -> String {
    let texto = n.to_string();
    let mut salida = String::with_capacity(texto.len() + texto.len() / 3);
    for (i, c) in texto.chars().enumerate() {
        if i > 0 && (texto.len() - i).is_multiple_of(3) {
            salida.push(',');
        }
        salida.push(c);
    }
    salida
}

pub fn tamano(bytes: u64) -> String {
    const UNIDADES: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut valor = bytes as f64;
    let mut unidad = 0;
    while valor >= 1024.0 && unidad < UNIDADES.len() - 1 {
        valor /= 1024.0;
        unidad += 1;
    }
    if unidad == 0 { format!("{bytes} B") } else { format!("{valor:.1} {}", UNIDADES[unidad]) }
}

pub fn fecha(segundos: i64) -> String {
    DateTime::from_timestamp(segundos, 0)
        .map(|f| f.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

pub fn duracion(d: Duration) -> String {
    if d.as_secs() >= 1 { format!("{:.2} s", d.as_secs_f64()) } else { format!("{:.1} ms", d.as_secs_f64() * 1000.0) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn numeros_legibles() {
        assert_eq!(miles(0), "0");
        assert_eq!(miles(1234567), "1,234,567");
        assert_eq!(tamano(512), "512 B");
        assert_eq!(tamano(1536), "1.5 KB");
        assert_eq!(duracion(Duration::from_millis(15)), "15.0 ms");
    }
}
