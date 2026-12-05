//! Corridas de datos (data runs): en qué clusters vive un atributo no residente.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corrida {
    /// Primer cluster en el volumen; `None` en tramos dispersos (sin datos).
    pub lcn: Option<u64>,
    pub clusters: u64,
}

/// Decodifica la lista. Se detiene en el terminador o en el primer byte raro.
pub fn leer_corridas(datos: &[u8]) -> Vec<Corrida> {
    let mut corridas = Vec::new();
    let mut pos = 0;
    let mut lcn: i64 = 0;
    while let Some(&cabecera) = datos.get(pos) {
        if cabecera == 0 {
            break;
        }
        let (bytes_largo, bytes_salto) = ((cabecera & 0x0F) as usize, (cabecera >> 4) as usize);
        if bytes_largo == 0 || bytes_largo > 8 || bytes_salto > 8 {
            break;
        }
        let Some(largo) = datos.get(pos + 1..pos + 1 + bytes_largo) else {
            break;
        };
        let Some(salto) = datos.get(pos + 1 + bytes_largo..pos + 1 + bytes_largo + bytes_salto) else {
            break;
        };
        let clusters = entero_sin_signo(largo);
        let lcn_corrida = if salto.is_empty() {
            None
        } else {
            lcn = lcn.wrapping_add(entero_con_signo(salto));
            u64::try_from(lcn).ok()
        };
        corridas.push(Corrida { lcn: lcn_corrida, clusters });
        pos += 1 + bytes_largo + bytes_salto;
    }
    corridas
}

fn entero_sin_signo(b: &[u8]) -> u64 {
    b.iter().rev().fold(0u64, |v, &x| (v << 8) | x as u64)
}

fn entero_con_signo(b: &[u8]) -> i64 {
    let sin_signo = entero_sin_signo(b);
    let bits = b.len() * 8;
    if bits < 64 && b.last().is_some_and(|&x| x & 0x80 != 0) {
        (sin_signo | (u64::MAX << bits)) as i64
    } else {
        sin_signo as i64
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corridas_con_salto_negativo_y_dispersa() {
        // 0x21: 1 byte de largo, 2 de salto.
        // 1) 0x18 clusters desde 0x5634
        // 2) 0x10 clusters, salto -0x0100 → 0x5534
        // 3) disperso de 4 clusters
        let datos = [0x21, 0x18, 0x34, 0x56, 0x21, 0x10, 0x00, 0xFF, 0x01, 0x04, 0x00];
        assert_eq!(
            leer_corridas(&datos),
            [
                Corrida { lcn: Some(0x5634), clusters: 0x18 },
                Corrida { lcn: Some(0x5534), clusters: 0x10 },
                Corrida { lcn: None, clusters: 4 },
            ]
        );
    }

    #[test]
    fn datos_cortados_no_revientan() {
        assert_eq!(leer_corridas(&[0x21, 0x18]), []);
        assert_eq!(leer_corridas(&[]), []);
    }
}
