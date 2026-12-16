//! Los colores de la terminal y los avisos. Se apagan solos si la salida va
//! a un archivo o a otro programa, con `NO_COLOR` o con `--color nunca`.

use anstyle::{AnsiColor, Color, Style};

pub const MARCA: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightBlue))).bold();
pub const CARPETA: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightBlue))).bold();
pub const ARCHIVO: Style = Style::new().bold();
pub const TENUE: Style = Style::new().dimmed();
pub const TAMANO: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::Cyan)));
pub const COINCIDE: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightYellow))).bold();
pub const BIEN: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green))).bold();
pub const AVISO: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::Yellow))).bold();
pub const ERROR: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::Red))).bold();
pub const COMANDO: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::Magenta)));

/// El texto con su estilo (y el cierre, para que no se corra al resto).
pub fn pintar(texto: impl std::fmt::Display, estilo: Style) -> String {
    format!("{estilo}{texto}{estilo:#}")
}

/// Un dato del proceso (conexión, índice listo, cambios).
pub fn info(texto: impl std::fmt::Display) {
    anstream::eprintln!("{} {texto}", pintar("●", TAMANO));
}

pub fn bien(texto: impl std::fmt::Display) {
    anstream::eprintln!("{} {texto}", pintar("●", BIEN));
}

pub fn aviso(texto: impl std::fmt::Display) {
    anstream::eprintln!("{} {texto}", pintar("●", AVISO));
}

pub fn error(texto: impl std::fmt::Display) {
    anstream::eprintln!("{} {texto}", pintar("●", ERROR));
}

/// Los colores de `--help`.
pub fn de_la_ayuda() -> clap::builder::Styles {
    clap::builder::Styles::styled()
        .header(MARCA.underline())
        .usage(MARCA)
        .literal(COMANDO.bold())
        .placeholder(TAMANO)
        .valid(BIEN)
        .invalid(ERROR)
        .error(ERROR)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_color_se_cierra() {
        let texto = pintar("hola", ERROR);
        assert!(texto.contains("hola"));
        assert!(texto.ends_with("\u{1b}[0m"));
    }
}
