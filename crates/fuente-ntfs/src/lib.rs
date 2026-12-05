//! Lee la tabla maestra de archivos (MFT) de un volumen NTFS sin recorrer
//! carpetas: millones de entradas en segundos, con tamaño y fecha.
//!
//! La interpretación de la MFT no depende del sistema y se prueba en
//! cualquiera; abrir el volumen solo existe en Windows.

// Fuera de Windows solo se compila para las pruebas de la interpretación.
#![cfg_attr(not(windows), allow(dead_code))]

mod arranque;
mod bytes;
mod corridas;
mod diario;
mod ensamblador;
mod marca;
mod registro;
#[cfg(windows)]
mod vigilante;
#[cfg(windows)]
mod volumen;
#[cfg(windows)]
mod win32;

#[cfg(windows)]
pub use volumen::FuenteNtfs;
