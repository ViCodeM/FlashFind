//! Junta en un solo archivo las gramáticas de colores de la vista previa:
//! las de `two-face` (las mismas de `bat`) y las de la colección pysyntect
//! (MIT), que traen PowerShell, VB.NET, Ada, Haxe, ABAP, AutoHotkey… Si un
//! lenguaje ya está, se queda el de `two-face`. Las que no compilan se
//! saltan y se dice cuáles.
//!
//! Uso (desde la raíz): primero `python -I herramientas/sintaxis/bajar.py`,
//! luego `cargo run --release --manifest-path herramientas/sintaxis/Cargo.toml`.
//!
//! Desarrollado por Ing. Víctor Maldonado.

use std::collections::HashSet;
use std::path::Path;

use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::{SyntaxDefinition, SyntaxSet, SyntaxSetBuilder};

const GRAMATICAS: &str = "herramientas/sintaxis/gramaticas";
const SALIDA: &str = "crates/ventana/sintaxis/sintaxis.packdump";

/// Extensiones que la gramática no declara pero que son suyas (por su nombre).
const EXTENSIONES_DE_MAS: &[(&str, &[&str])] = &[("Jade", &["pug"]), ("Prisma", &["prisma"])];

fn main() {
    let base = two_face::syntax::extra_newlines();
    let ya: HashSet<String> = base.syntaxes().iter().map(|s| s.name.to_lowercase()).collect();
    // Una gramática nueva nunca le quita su extensión a otra (así `.txt` sigue siendo texto).
    let mut tomadas: HashSet<String> =
        base.syntaxes().iter().flat_map(|s| s.file_extensions.iter().map(|e| e.to_lowercase())).collect();
    let mut builder = base.into_builder();
    let mut agregadas = Vec::new();
    for archivo in archivos() {
        match leer(&archivo) {
            Some(mut d) if !ya.contains(&d.name.to_lowercase()) && compila(&d) => {
                d.file_extensions.retain(|e| tomadas.insert(e.to_lowercase()));
                // Las que se le agregan a mano van siempre: se eligieron a propósito.
                completar(&mut d);
                agregadas.push(d.name.clone());
                builder.add(d);
            }
            Some(_) => {}
            None => eprintln!("  no se pudo leer: {}", archivo.display()),
        }
    }
    let juntas = builder.build();
    std::fs::create_dir_all(Path::new(SALIDA).parent().unwrap()).unwrap();
    syntect::dumps::dump_to_file(&juntas, SALIDA).expect("guardar");
    println!("{} lenguajes ({} nuevos) en {SALIDA}", juntas.syntaxes().len(), agregadas.len());
}

fn completar(d: &mut SyntaxDefinition) {
    if let Some((_, de_mas)) = EXTENSIONES_DE_MAS.iter().find(|(n, _)| *n == d.name) {
        d.file_extensions.extend(de_mas.iter().map(|e| e.to_string()));
    }
}

fn archivos() -> Vec<std::path::PathBuf> {
    let mut lista: Vec<_> = std::fs::read_dir(GRAMATICAS)
        .expect("falta correr bajar.py")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sublime-syntax"))
        .collect();
    lista.sort();
    lista
}

fn leer(ruta: &Path) -> Option<SyntaxDefinition> {
    let texto = std::fs::read_to_string(ruta).ok()?;
    SyntaxDefinition::load_from_str(&texto, true, ruta.file_stem().and_then(|s| s.to_str())).ok()
}

/// Sola, ¿se puede usar? Algunas dependen de otras que no están o usan
/// expresiones que el motor sin Oniguruma no entiende: esas se saltan.
fn compila(d: &SyntaxDefinition) -> bool {
    let mut b = SyntaxSetBuilder::new();
    b.add_plain_text_syntax();
    b.add(d.clone());
    let nombre = d.name.clone();
    let resultado = std::panic::catch_unwind(move || {
        let set: SyntaxSet = b.build();
        let s = set.find_syntax_by_name(&nombre)?;
        let tema = &ThemeSet::load_defaults().themes["base16-ocean.dark"];
        let mut h = HighlightLines::new(s, tema);
        h.highlight_line("a = 1 # \"x\" (y) {z}\n", &set).ok()
    });
    let ok = matches!(resultado, Ok(Some(_)));
    if !ok {
        eprintln!("  se salta: {}", d.name);
    }
    ok
}
