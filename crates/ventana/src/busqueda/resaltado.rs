//! Qué parte de cada nombre se marca: las palabras buscadas, entendidas con
//! el mismo lector de consultas que usa el servicio. Lo negado (`!temp`) y lo
//! que se busca en la ruta no se marca en el nombre.

use flashfind_dominio::{Ambito, Condicion, ContextoTiempo, Expresion, leer_consulta};

/// Las palabras que deben verse marcadas en el nombre.
pub fn palabras(consulta: &str) -> Vec<String> {
    // La hora no importa para saber qué palabras hay.
    let contexto = ContextoTiempo { ahora: 0, desfase_seg: 0 };
    let mut salida = Vec::new();
    // Lo de `texto:` está dentro del archivo, no en el nombre.
    let consulta = flashfind_dominio::separar_texto(consulta).resto;
    if let Ok(leida) = leer_consulta(&consulta, contexto)
        && let Some(expresion) = &leida.expresion
    {
        juntar(expresion, &mut salida);
    }
    salida
}

fn juntar(expresion: &Expresion, salida: &mut Vec<String>) {
    match expresion {
        Expresion::Y(partes) | Expresion::O(partes) => partes.iter().for_each(|p| juntar(p, salida)),
        Expresion::Condicion(Condicion::Texto { aguja, ambito: Ambito::Nombre }) if !aguja.is_empty() => {
            salida.push(aguja.clone());
        }
        Expresion::No(_) | Expresion::Condicion(_) => {}
    }
}

/// El nombre partido en tramos; `true` = va marcado.
pub fn tramos(nombre: &str, palabras: &[String], distinguir_mayusculas: bool) -> Vec<(String, bool)> {
    let letras: Vec<char> = nombre.chars().collect();
    let mut marcada = vec![false; letras.len()];
    for palabra in palabras {
        let aguja: Vec<char> = palabra.chars().collect();
        marcar(&letras, &aguja, distinguir_mayusculas, &mut marcada);
    }
    agrupar(&letras, &marcada)
}

fn marcar(letras: &[char], aguja: &[char], distinguir: bool, marcada: &mut [bool]) {
    if aguja.is_empty() || aguja.len() > letras.len() {
        return;
    }
    let igual = |a: char, b: char| if distinguir { a == b } else { a.to_lowercase().eq(b.to_lowercase()) };
    for inicio in 0..=letras.len() - aguja.len() {
        if aguja.iter().zip(&letras[inicio..]).all(|(&a, &l)| igual(a, l)) {
            marcada[inicio..inicio + aguja.len()].fill(true);
        }
    }
}

fn agrupar(letras: &[char], marcada: &[bool]) -> Vec<(String, bool)> {
    let mut salida: Vec<(String, bool)> = Vec::new();
    for (&letra, &marca) in letras.iter().zip(marcada) {
        match salida.last_mut() {
            Some((texto, m)) if *m == marca => texto.push(letra),
            _ => salida.push((letra.to_string(), marca)),
        }
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ver(nombre: &str, consulta: &str) -> String {
        tramos(nombre, &palabras(consulta), false)
            .into_iter()
            .map(|(t, m)| if m { format!("[{t}]") } else { t })
            .collect()
    }

    #[test]
    fn marca_cada_palabra_sin_importar_mayusculas() {
        assert_eq!(ver("Informe trimestral.xlsx", "informe trim"), "[Informe] [trim]estral.xlsx");
        assert_eq!(ver("informe.pdf", "jpg | pdf"), "informe.[pdf]");
    }

    #[test]
    fn no_marca_lo_negado_ni_las_funciones_ni_la_ruta() {
        assert_eq!(palabras("foto !temp ext:jpg dev\\src"), vec!["foto".to_string()]);
        assert_eq!(ver("temp foto.jpg", "foto !temp"), "temp [foto].jpg");
    }

    #[test]
    fn respeta_mayusculas_si_se_pide_y_letras_con_acento() {
        let p = palabras("Año");
        assert_eq!(tramos("año AÑO Año", &p, true), vec![("año AÑO ".into(), false), ("Año".into(), true)]);
        assert_eq!(ver("Reporte AÑO.txt", "año"), "Reporte [AÑO].txt");
    }

    #[test]
    fn consulta_rota_o_vacia_no_marca_nada() {
        assert!(palabras("\"sin cerrar").is_empty());
        assert_eq!(ver("abc", ""), "abc");
    }
}
