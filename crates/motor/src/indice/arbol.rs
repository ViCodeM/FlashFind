//! Arma el índice final a partir de lo crudo: ordena por nombre, recorre el
//! árbol en preorden (eso deja todo en orden de ruta y descarta huérfanas),
//! guarda la ruta de cada carpeta y suma el tamaño de las carpetas.

use rayon::prelude::*;

use super::{HUERFANA, Indice, SIN_PADRE, SIN_RUTA};
use crate::texto_en_bloque::TextoEnBloque;

/// Columnas tal como llegaron de las fuentes.
pub(super) struct Crudo {
    pub separador: char,
    pub nombres: TextoEnBloque,
    pub nombres_min: TextoEnBloque,
    pub tamano: Vec<u64>,
    pub modificado: Vec<i64>,
    pub carpeta: Vec<bool>,
    pub raices: Vec<u32>,
}

pub(super) fn armar(crudo: Crudo, padres: Vec<u32>) -> Indice {
    let por_nombre = ordenar_por_nombre(&crudo);
    let preorden = recorrer_preorden(&padres, &por_nombre);

    let mut rango_crudo = vec![0u32; padres.len()];
    for (rango, &id) in por_nombre.iter().enumerate() {
        rango_crudo[id as usize] = rango as u32;
    }

    let mut indice = copiar_en_preorden(&crudo, &padres, &preorden, &rango_crudo);
    sumar_tamano_de_carpetas(&mut indice);
    indice
}

fn ordenar_por_nombre(crudo: &Crudo) -> Vec<u32> {
    let mut ids: Vec<u32> = (0..crudo.carpeta.len() as u32).collect();
    ids.par_sort_unstable_by(|&a, &b| {
        crudo
            .nombres_min
            .obtener(a)
            .cmp(crudo.nombres_min.obtener(b))
            .then_with(|| crudo.nombres.obtener(a).cmp(crudo.nombres.obtener(b)))
    });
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

    let mut orden = Vec::with_capacity(n);
    let mut pila: Vec<u32> = raices.into_iter().rev().collect();
    while let Some(id) = pila.pop() {
        orden.push(id);
        let (a, b) = (inicio_hijos[id as usize] as usize, inicio_hijos[id as usize + 1] as usize);
        pila.extend(hijos[a..b].iter().rev());
    }
    orden
}

fn copiar_en_preorden(crudo: &Crudo, padres: &[u32], preorden: &[u32], rango_crudo: &[u32]) -> Indice {
    let n = preorden.len();
    let mut nuevo_id = vec![SIN_PADRE; padres.len()];
    for (nuevo, &viejo) in preorden.iter().enumerate() {
        nuevo_id[viejo as usize] = nuevo as u32;
    }

    let mut indice = Indice::vacio(n, crudo.separador);
    let mut ruta = String::new();
    for &viejo in preorden {
        let v = viejo as usize;
        let padre = padres[v];
        let id = indice.nombres.agregar(crudo.nombres.obtener(viejo));
        indice.nombres_min.agregar(crudo.nombres_min.obtener(viejo));
        indice.padre.push(if padre == SIN_PADRE { SIN_PADRE } else { nuevo_id[padre as usize] });
        indice.tamano.push(crudo.tamano[v]);
        indice.modificado.push(crudo.modificado[v]);
        indice.carpeta.push(crudo.carpeta[v]);
        indice.rango_nombre.push(rango_crudo[v]);
        indice.ruta_de.push(SIN_RUTA);
        if crudo.carpeta[v] {
            guardar_ruta_de_carpeta(&mut indice, id, &mut ruta);
        }
    }
    indice
}

impl Indice {
    fn vacio(n: usize, separador: char) -> Self {
        Self {
            nombres: TextoEnBloque::con_capacidad(n, 0),
            nombres_min: TextoEnBloque::con_capacidad(n, 0),
            padre: Vec::with_capacity(n),
            tamano: Vec::with_capacity(n),
            modificado: Vec::with_capacity(n),
            carpeta: Vec::with_capacity(n),
            rango_nombre: Vec::with_capacity(n),
            rutas: TextoEnBloque::default(),
            rutas_min: TextoEnBloque::default(),
            ruta_de: Vec::with_capacity(n),
            separador,
        }
    }
}

fn guardar_ruta_de_carpeta(indice: &mut Indice, id: u32, ruta: &mut String) {
    indice.escribir_ruta(id, false, ruta);
    let posicion = indice.rutas.agregar(ruta);
    indice.escribir_ruta(id, true, ruta);
    indice.rutas_min.agregar(ruta);
    indice.ruta_de[id as usize] = posicion;
}

/// En preorden los descendientes van después de su carpeta: recorriendo al
/// revés, cada carpeta ya tiene su total cuando se lo pasa a su padre.
fn sumar_tamano_de_carpetas(indice: &mut Indice) {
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
    use super::super::unir_ruta;
    use super::*;
    use crate::ConstructorIndice;
    use flashfind_dominio::{EntradaNueva, ErrorFuente, FuenteVolumen};

    struct FuenteFija(Vec<EntradaNueva>);

    impl FuenteVolumen for FuenteFija {
        fn raiz(&self) -> &str {
            "C:"
        }
        fn clave_raiz(&self) -> u64 {
            5
        }
        fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
            self.0.iter().cloned().for_each(destino);
            Ok(())
        }
    }

    fn entrada(clave: u64, padre: u64, nombre: &str, carpeta: bool, tamano: u64) -> EntradaNueva {
        EntradaNueva { clave, clave_padre: padre, nombre: nombre.into(), es_carpeta: carpeta, tamano, modificado: 0 }
    }

    fn indice_de_prueba() -> Indice {
        // Llegan desordenadas, como en la MFT: hijos antes que sus padres.
        let fuente = FuenteFija(vec![
            entrada(30, 20, "main.rs", false, 100),
            entrada(20, 10, "src", true, 0),
            entrada(10, 5, "Dev", true, 0),
            entrada(11, 5, "a.txt", false, 7),
            entrada(40, 999, "huerfano.txt", false, 1),
            entrada(31, 20, "Lib.rs", false, 50),
        ]);
        let mut constructor = ConstructorIndice::nuevo('\\');
        constructor.cargar(&fuente).unwrap();
        constructor.finalizar()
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
        assert_eq!((fila.nombre, fila.carpeta, fila.es_carpeta), ("Lib.rs", r"C:\Dev\src", false));
        assert_eq!(indice.fila(0).carpeta, "");
    }

    #[test]
    fn la_raiz_slash_no_duplica_el_separador() {
        let mut ruta = String::new();
        unir_ruta("/", "home", '/', &mut ruta);
        assert_eq!(ruta, "/home");
    }

    /// Entrega una entrada y luego falla, como un disco que se desconecta.
    struct Falla;

    impl FuenteVolumen for Falla {
        fn raiz(&self) -> &str {
            "D:"
        }
        fn clave_raiz(&self) -> u64 {
            5
        }
        fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
            destino(entrada(6, 5, "x", false, 0));
            Err(ErrorFuente::SinPermiso("D:".into()))
        }
    }

    #[test]
    fn una_fuente_que_falla_no_deja_rastro() {
        let mut constructor = ConstructorIndice::nuevo('\\');
        assert!(constructor.cargar(&Falla).is_err());
        assert!(constructor.is_empty());
        let indice = constructor.finalizar();
        assert!(indice.is_empty());
    }
}
