//! Genera `recursos/icono/flashfind.ico` con todos los tamaños que pide
//! Windows (los chicos salen del dibujo simplificado, que se lee mejor) y
//! `recursos/icono/flashfind-instalador.png`, la imagen chica del instalador.
//!
//! Uso (desde la raíz del repositorio):
//! `cargo run --release --manifest-path herramientas/icono/Cargo.toml`

use std::fs::{self, File};
use std::path::Path;

use resvg::{tiny_skia, usvg};

const CARPETA: &str = "recursos/icono";
const PEQUENOS: [u32; 3] = [16, 20, 24];
const GRANDES: [u32; 7] = [32, 40, 48, 64, 96, 128, 256];
/// Inno Setup la muestra a 55 px; al doble se ve nítida en pantallas con escala.
const INSTALADOR: u32 = 110;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let carpeta = Path::new(CARPETA);
    let pequeno = leer(&carpeta.join("flashfind-pequeno.svg"))?;
    let grande = leer(&carpeta.join("flashfind.svg"))?;
    let mut icono = ico::IconDir::new(ico::ResourceType::Icon);
    let tamanos = PEQUENOS.iter().map(|&t| (t, &pequeno)).chain(GRANDES.iter().map(|&t| (t, &grande)));
    for (tamano, dibujo) in tamanos {
        let rgba = dibujar(dibujo, tamano)?;
        let imagen = ico::IconImage::from_rgba_data(tamano, tamano, rgba);
        icono.add_entry(ico::IconDirEntry::encode(&imagen)?);
    }
    let destino = carpeta.join("flashfind.ico");
    icono.write(File::create(&destino)?)?;
    println!("{} ({} tamaños)", destino.display(), PEQUENOS.len() + GRANDES.len());
    let imagen = carpeta.join("flashfind-instalador.png");
    lienzo(&grande, INSTALADOR)?.save_png(&imagen)?;
    println!("{} ({INSTALADOR} px)", imagen.display());
    Ok(())
}

fn leer(ruta: &Path) -> Result<usvg::Tree, Box<dyn std::error::Error>> {
    let texto = fs::read_to_string(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
    Ok(usvg::Tree::from_str(&texto, &usvg::Options::default())?)
}

/// RGBA sin premultiplicar, que es lo que guarda un .ico.
fn dibujar(dibujo: &usvg::Tree, tamano: u32) -> Result<Vec<u8>, String> {
    Ok(lienzo(dibujo, tamano)?
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect())
}

fn lienzo(dibujo: &usvg::Tree, tamano: u32) -> Result<tiny_skia::Pixmap, String> {
    let mut lienzo = tiny_skia::Pixmap::new(tamano, tamano).ok_or("tamaño inválido")?;
    let escala = tamano as f32 / dibujo.size().width();
    resvg::render(dibujo, tiny_skia::Transform::from_scale(escala, escala), &mut lienzo.as_mut());
    Ok(lienzo)
}
