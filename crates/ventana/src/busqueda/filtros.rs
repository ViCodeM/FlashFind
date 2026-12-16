//! Los filtros del botón «Filtros» de la ventana completa. Cada uno se
//! traduce a la sintaxis que el motor ya entiende (`ruta:`, `archivo:`,
//! `ext:`, `fecha:`, `tamano:`) y se agrega a lo escrito, sin tocar el campo.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grupo {
    Unidad,
    Tipo,
    Clase,
    Fecha,
    Tamano,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Archivos,
    Carpetas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Documentos,
    Imagenes,
    Audio,
    Video,
    Comprimidos,
    Programas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fecha {
    Hoy,
    Semana,
    Mes,
    Anio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tamano {
    MasDe1Mb,
    MasDe100Mb,
    MasDe1Gb,
}

pub const TIPOS: [(Tipo, &str); 2] = [(Tipo::Archivos, "Archivos"), (Tipo::Carpetas, "Carpetas")];
pub const CLASES: [(Clase, &str); 6] = [
    (Clase::Documentos, "Documentos"),
    (Clase::Imagenes, "Imágenes"),
    (Clase::Audio, "Audio"),
    (Clase::Video, "Video"),
    (Clase::Comprimidos, "Comprimidos"),
    (Clase::Programas, "Programas"),
];
pub const FECHAS: [(Fecha, &str); 4] =
    [(Fecha::Hoy, "Hoy"), (Fecha::Semana, "Última semana"), (Fecha::Mes, "Último mes"), (Fecha::Anio, "Último año")];
pub const TAMANOS: [(Tamano, &str); 3] =
    [(Tamano::MasDe1Mb, "Más de 1 MB"), (Tamano::MasDe100Mb, "Más de 100 MB"), (Tamano::MasDe1Gb, "Más de 1 GB")];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filtros {
    pub unidad: Option<char>,
    pub tipo: Option<Tipo>,
    pub clase: Option<Clase>,
    pub fecha: Option<Fecha>,
    pub tamano: Option<Tamano>,
}

impl Filtros {
    /// Lo que se agrega a la consulta (vacío si no hay filtros).
    pub fn a_consulta(&self) -> String {
        let partes = [
            self.unidad.map(|u| format!("ruta:{u}:\\")),
            self.tipo.map(|t| if t == Tipo::Archivos { "archivo:" } else { "carpeta:" }.to_string()),
            self.clase.map(|c| format!("ext:{}", extensiones(c))),
            self.fecha.map(|f| format!("fecha:{}", palabra_de_fecha(f))),
            self.tamano.map(|t| format!("tamano:{}", limite(t))),
        ];
        partes.into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    /// Las etiquetas que se ven debajo del buscador, cada una con su ×.
    pub fn etiquetas(&self) -> Vec<(Grupo, String)> {
        let mut salida = Vec::new();
        if let Some(u) = self.unidad {
            salida.push((Grupo::Unidad, format!("Unidad: {u}:")));
        }
        if let Some(n) = self.tipo.and_then(|t| nombre(&TIPOS, t)) {
            salida.push((Grupo::Tipo, format!("Tipo: {n}")));
        }
        if let Some(n) = self.clase.and_then(|c| nombre(&CLASES, c)) {
            salida.push((Grupo::Clase, format!("Clase: {n}")));
        }
        if let Some(n) = self.fecha.and_then(|f| nombre(&FECHAS, f)) {
            salida.push((Grupo::Fecha, format!("Modificado: {n}")));
        }
        if let Some(n) = self.tamano.and_then(|t| nombre(&TAMANOS, t)) {
            salida.push((Grupo::Tamano, format!("Tamaño: {n}")));
        }
        salida
    }

    pub fn cuantos(&self) -> usize {
        self.etiquetas().len()
    }

    pub fn quitar(&mut self, grupo: Grupo) {
        match grupo {
            Grupo::Unidad => self.unidad = None,
            Grupo::Tipo => self.tipo = None,
            Grupo::Clase => self.clase = None,
            Grupo::Fecha => self.fecha = None,
            Grupo::Tamano => self.tamano = None,
        }
    }
}

/// El nombre que se muestra de una opción.
pub fn nombre<T: PartialEq + Copy>(lista: &[(T, &'static str)], buscado: T) -> Option<&'static str> {
    lista.iter().find(|(v, _)| *v == buscado).map(|(_, n)| *n)
}

fn extensiones(clase: Clase) -> &'static str {
    match clase {
        Clase::Documentos => "pdf;doc;docx;xls;xlsx;ppt;pptx;odt;ods;odp;txt;rtf;csv;md",
        Clase::Imagenes => "jpg;jpeg;png;gif;bmp;webp;svg;tif;tiff;heic;ico;raw",
        Clase::Audio => "mp3;wav;flac;aac;ogg;m4a;wma;opus",
        Clase::Video => "mp4;mkv;avi;mov;wmv;webm;m4v;mpg;mpeg;flv;ts;m2ts;mts;3gp;vob;rmvb;rm;ogv;divx",
        Clase::Comprimidos => "zip;rar;7z;tar;gz;bz2;xz;iso",
        Clase::Programas => "exe;msi;bat;cmd;ps1;lnk",
    }
}

fn palabra_de_fecha(fecha: Fecha) -> &'static str {
    match fecha {
        Fecha::Hoy => "hoy",
        Fecha::Semana => "semana",
        Fecha::Mes => "mes",
        Fecha::Anio => "año",
    }
}

fn limite(tamano: Tamano) -> &'static str {
    match tamano {
        Tamano::MasDe1Mb => ">1mb",
        Tamano::MasDe100Mb => ">100mb",
        Tamano::MasDe1Gb => ">1gb",
    }
}

#[cfg(test)]
mod pruebas {
    use flashfind_dominio::{ContextoTiempo, leer_consulta};

    use super::*;

    #[test]
    fn sin_filtros_no_agrega_nada() {
        assert_eq!(Filtros::default().a_consulta(), "");
        assert_eq!(Filtros::default().cuantos(), 0);
    }

    #[test]
    fn cada_filtro_se_vuelve_sintaxis_que_el_motor_entiende() {
        let filtros = Filtros {
            unidad: Some('D'),
            tipo: Some(Tipo::Archivos),
            clase: Some(Clase::Documentos),
            fecha: Some(Fecha::Semana),
            tamano: Some(Tamano::MasDe1Mb),
        };
        let consulta = format!("informe {}", filtros.a_consulta());
        assert!(consulta.starts_with(r"informe ruta:D:\ archivo: ext:pdf;"));
        let contexto = ContextoTiempo { ahora: 1_800_000_000, desfase_seg: 0 };
        assert!(leer_consulta(&consulta, contexto).is_ok(), "el lector la acepta: {consulta}");
        assert_eq!(filtros.cuantos(), 5);
    }

    #[test]
    fn la_etiqueta_dice_el_filtro_y_su_x_lo_quita() {
        let mut filtros = Filtros { unidad: Some('D'), fecha: Some(Fecha::Hoy), ..Default::default() };
        let etiquetas: Vec<String> = filtros.etiquetas().into_iter().map(|(_, t)| t).collect();
        assert_eq!(etiquetas, ["Unidad: D:", "Modificado: Hoy"]);
        filtros.quitar(Grupo::Unidad);
        assert_eq!(filtros.a_consulta(), "fecha:hoy");
    }
}
