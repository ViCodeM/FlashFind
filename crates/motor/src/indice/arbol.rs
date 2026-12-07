//! Arma el índice final a partir de lo crudo: ordena por nombre, recorre el
//! árbol en preorden (eso deja todo en orden de ruta y descarta huérfanas)
//! y suma el tamaño de las carpetas. Las rutas no se guardan: se arman al vuelo.

use rayon::prelude::*;

use super::{Base, HUERFANA, SIN_PADRE};
use crate::minusculas::comparar_nombres;
use crate::texto_en_bloque::TextoEnBloque;

/// Las entradas que van a la base, vistas por posición (`0..cuantas`). Se
/// leen de donde ya están (la base anterior, el catálogo) en lugar de
/// copiarlas antes a columnas: así no hay otra copia de todo el disco.
pub(crate) trait Crudas: Sync {
    fn cuantas(&self) -> usize;
    fn nombre(&self, i: u32) -> &str;
    /// El de la fuente: en carpetas 0 (el total se suma al armar).
    fn tamano(&self, i: u32) -> u64;
    fn modificado(&self, i: u32) -> i64;
    fn carpeta(&self, i: u32) -> bool;
    fn clave(&self, i: u32) -> u64;
}

/// `padres[i]` es la posición del padre de `i` ([`SIN_PADRE`] en las raíces,
/// [`HUERFANA`] si no se sabe); `raices` va en orden de volumen.
pub(crate) fn armar(crudas: &impl Crudas, padres: &[u32], raices: &[u32], separador: char) -> Base {
    let por_nombre = ordenar_por_nombre(crudas);
    let preorden = recorrer_preorden(padres, &por_nombre);

    let mut rango_crudo = vec![0u32; padres.len()];
    for (rango, &id) in por_nombre.iter().enumerate() {
        rango_crudo[id as usize] = rango as u32;
    }
    drop(por_nombre);

    let mut indice = copiar_en_preorden(crudas, padres, raices, &preorden, &rango_crudo, separador);
    drop((preorden, rango_crudo));
    sumar_tamano_de_carpetas(&mut indice);
    indice
}

fn ordenar_por_nombre(crudas: &impl Crudas) -> Vec<u32> {
    let mut ids: Vec<u32> = (0..crudas.cuantas() as u32).collect();
    ids.par_sort_unstable_by(|&a, &b| comparar_nombres(crudas.nombre(a), crudas.nombre(b)));
    ids
}

/// Ids crudos en preorden, con raíces e hijos en orden de nombre. Lo que no
/// cuelga de una raíz (huérfanas, ciclos de un disco dañado) no aparece.
fn recorrer_preorden(padres: &[u32], por_nombre: &[u32]) -> Vec<u32> {
    let n = padres.len();
    let mut inicio_hijos = vec![0u32; n + 1];
    for &p in padres.iter().filter(|&&p| p < HUERFANA) {
        inicio_hijos[p as usize + 1] += 1;
    }
    for i in 0..n {
        inicio_hijos[i + 1] += inicio_hijos[i];
    }

    let mut siguiente = inicio_hijos.clone();
    let mut hijos = vec![0u32; inicio_hijos[n] as usize];
    let mut raices = Vec::new();
    for &id in por_nombre {
        match padres[id as usize] {
            SIN_PADRE => raices.push(id),
            HUERFANA => {}
            p => {
                hijos[siguiente[p as usize] as usize] = id;
                siguiente[p as usize] += 1;
            }
        }
    }
    drop(siguiente);

    let mut orden = Vec::with_capacity(n);
    let mut pila: Vec<u32> = raices.into_iter().rev().collect();
    while let Some(id) = pila.pop() {
        orden.push(id);
        let (a, b) = (inicio_hijos[id as usize] as usize, inicio_hijos[id as usize + 1] as usize);
        pila.extend(hijos[a..b].iter().rev());
    }
    orden
}

fn copiar_en_preorden(
    crudas: &impl Crudas,
    padres: &[u32],
    raices: &[u32],
    preorden: &[u32],
    rango_crudo: &[u32],
    separador: char,
) -> Base {
    let n = preorden.len();
    let mut nuevo_id = vec![SIN_PADRE; padres.len()];
    for (nuevo, &viejo) in preorden.iter().enumerate() {
        nuevo_id[viejo as usize] = nuevo as u32;
    }
    let bytes = preorden.iter().map(|&i| crudas.nombre(i).len()).sum();

    let mut indice = Base::vacia(n, bytes, separador);
    for &viejo in preorden {
        let v = viejo as usize;
        let padre = padres[v];
        let carpeta = crudas.carpeta(viejo);
        indice.nombres.agregar(crudas.nombre(viejo));
        indice.padre.push(if padre == SIN_PADRE { SIN_PADRE } else { nuevo_id[padre as usize] });
        indice.tamano.push(if carpeta { 0 } else { crudas.tamano(viejo) });
        indice.modificado.push(crudas.modificado(viejo));
        indice.carpeta.push(carpeta);
        indice.rango_nombre.push(rango_crudo[v]);
        indice.clave.push(crudas.clave(viejo));
    }
    indice.raiz_de_volumen = raices.iter().map(|&r| nuevo_id[r as usize]).collect();
    indice
}

impl Base {
    fn vacia(n: usize, bytes_de_nombres: usize, separador: char) -> Self {
        Self {
            nombres: TextoEnBloque::con_capacidad(n, bytes_de_nombres),
            padre: Vec::with_capacity(n),
            tamano: Vec::with_capacity(n),
            modificado: Vec::with_capacity(n),
            carpeta: Vec::with_capacity(n),
            rango_nombre: Vec::with_capacity(n),
            clave: Vec::with_capacity(n),
            raiz_de_volumen: Vec::new(),
            separador,
        }
    }
}

/// En preorden los descendientes van después de su carpeta: recorriendo al
/// revés, cada carpeta ya tiene su total cuando se lo pasa a su padre.
fn sumar_tamano_de_carpetas(indice: &mut Base) {
    for id in (0..indice.len()).rev() {
        let padre = indice.padre[id];
        if padre != SIN_PADRE {
            let p = padre as usize;
            indice.tamano[p] = indice.tamano[p].saturating_add(indice.tamano[id]);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::sync::Arc;

    use super::super::{Capa, Indice, unir_ruta};
    use crate::indice::ConstructorIndice;

    fn indice_de_prueba() -> Indice {
        let mut c = ConstructorIndice::nuevo('\\');
        let mut posicion = std::collections::HashMap::new();
        posicion.insert(5, c.abrir_volumen("C:", 5));
        // Llegan desordenadas, como en la MFT: hijos antes que sus padres.
        let entradas = [
            (30, 20, "main.rs", false, 100),
            (20, 10, "src", true, 0),
            (10, 5, "Dev", true, 0),
            (11, 5, "a.txt", false, 7),
            (40, 999, "huerfano.txt", false, 1),
            (31, 20, "Lib.rs", false, 50),
        ];
        for (clave, _, nombre, carpeta, tamano) in entradas {
            posicion.insert(clave, c.agregar(clave, nombre, carpeta, tamano, 0));
        }
        for (clave, padre, ..) in entradas {
            c.poner_padre(posicion[&clave], posicion.get(&padre).copied().unwrap_or(super::HUERFANA));
        }
        Indice::nuevo(Arc::new(c.finalizar()), Capa::vacia('\\'))
    }

    #[test]
    fn queda_en_orden_de_ruta_sin_huerfanas() {
        let indice = indice_de_prueba();
        let rutas: Vec<String> = (0..indice.len() as u32).map(|id| indice.ruta_completa(id)).collect();
        assert_eq!(rutas, ["C:", r"C:\a.txt", r"C:\Dev", r"C:\Dev\src", r"C:\Dev\src\Lib.rs", r"C:\Dev\src\main.rs"]);
    }

    #[test]
    fn suma_el_tamano_de_las_carpetas() {
        let indice = indice_de_prueba();
        assert_eq!(indice.fila(3).tamano, 150);
        assert_eq!(indice.fila(2).tamano, 150);
        assert_eq!(indice.fila(0).tamano, 157);
    }

    #[test]
    fn fila_trae_la_carpeta_que_lo_contiene() {
        let indice = indice_de_prueba();
        let fila = indice.fila(4);
        assert_eq!((fila.nombre, fila.carpeta.as_str(), fila.es_carpeta), ("Lib.rs", r"C:\Dev\src", false));
        assert_eq!(indice.fila(0).carpeta, "");
    }

    #[test]
    fn sabe_donde_termina_cada_carpeta_y_cada_volumen() {
        let indice = indice_de_prueba();
        let base = &indice.base;
        assert_eq!(base.subarbol(2), 2..6, "Dev");
        assert_eq!(base.subarbol(3), 3..6, "src");
        assert_eq!(base.subarbol(1), 1..2, "a.txt");
        assert_eq!(base.raiz_de_volumen, [0]);
        assert_eq!(base.clave[4], 31);
    }

    #[test]
    fn la_raiz_slash_no_duplica_el_separador() {
        let mut ruta = String::new();
        unir_ruta("/", "home", '/', &mut ruta);
        assert_eq!(ruta, "/home");
    }
}
