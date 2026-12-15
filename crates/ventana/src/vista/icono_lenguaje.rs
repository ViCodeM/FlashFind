//! El icono de cada tipo de archivo como en VS Code (Material Icon Theme):
//! Python con su serpiente, Rust con su engrane, Docker con su ballena…
//! La tabla y los SVG vienen de `iconos_lenguajes` (generada). Cada SVG se
//! prepara una sola vez y se comparte entre todas las filas.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::{Image, ImageFormat};

use super::iconos_lenguajes::{ICONOS, POR_ARCHIVO, POR_EXTENSION};

/// El icono de este archivo, si el tema tiene uno. `oscuro`: con el tema
/// oscuro se usa el normal; con el claro, su versión clara si la hay.
pub fn de(nombre: &str, oscuro: bool) -> Option<Arc<Image>> {
    let indice = indice(&nombre.to_lowercase())?;
    let (normal, claro) = ICONOS[indice];
    let usa_claro = !oscuro && claro.is_some();
    let svg = if usa_claro { claro.unwrap_or(normal) } else { normal };
    let mut guardados = GUARDADOS.get_or_init(Default::default).lock().ok()?;
    let imagen = guardados
        .entry((indice, usa_claro))
        .or_insert_with(|| Arc::new(Image::from_bytes(ImageFormat::Svg, svg.to_vec())));
    Some(imagen.clone())
}

/// Por icono y si es la versión clara.
type Guardados = HashMap<(usize, bool), Arc<Image>>;

/// Ya preparados: a lo más uno por cada SVG del tema.
static GUARDADOS: OnceLock<Mutex<Guardados>> = OnceLock::new();

/// Primero el nombre completo (`cargo.toml`, `dockerfile`); luego de la
/// extensión más larga a la más corta (`a.spec.ts` → `spec.ts` → `ts`).
fn indice(nombre: &str) -> Option<usize> {
    if let Some(i) = buscar(POR_ARCHIVO, nombre) {
        return Some(i);
    }
    nombre.match_indices('.').find_map(|(punto, _)| buscar(POR_EXTENSION, &nombre[punto + 1..]))
}

fn buscar(tabla: &[(&str, u16)], clave: &str) -> Option<usize> {
    tabla.binary_search_by(|(k, _)| (*k).cmp(clave)).ok().map(|i| usize::from(tabla[i].1))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tiene(nombre: &str) -> bool {
        indice(&nombre.to_lowercase()).is_some()
    }

    #[test]
    fn los_lenguajes_de_siempre_tienen_icono() {
        for nombre in ["main.py", "lib.rs", "app.js", "app.ts", "main.go", "Program.cs", "a.cpp", "Main.java", "x.php"]
        {
            assert!(tiene(nombre), "{nombre}");
        }
        assert!(tiene("Dockerfile") && tiene(".gitignore") && tiene("Cargo.toml"));
        assert!(!tiene("foto.zzz") && !tiene("LEEME"));
    }

    #[test]
    fn la_extension_mas_larga_gana() {
        assert_ne!(indice("tipos.d.ts"), indice("tipos.ts"), "d.ts tiene su propio icono");
        assert_eq!(indice("lib.rs"), indice("otro.rs"));
    }

    #[test]
    fn las_tablas_estan_ordenadas_y_apuntan_a_iconos_que_existen() {
        for tabla in [POR_EXTENSION, POR_ARCHIVO] {
            assert!(tabla.windows(2).all(|p| p[0].0 < p[1].0), "ordenada para buscar");
            assert!(tabla.iter().all(|(_, i)| usize::from(*i) < ICONOS.len()));
        }
    }

    #[test]
    fn cada_svg_se_prepara_una_vez() {
        let a = de("a.py", true).unwrap();
        let b = de("b.py", true).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }
}
