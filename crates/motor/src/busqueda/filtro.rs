//! La consulta del dominio convertida en algo rápido de evaluar: agujas
//! preparadas, expresiones regulares ya compiladas y lo barato primero.

use flashfind_dominio::{Ambito, Condicion, Consulta, ErrorConsulta, Expresion, OpcionesBusqueda, Rango, TipoEntrada};
use memchr::memmem::Finder;
use regex::{Regex, RegexBuilder};

use crate::indice::{Entradas, IdEntrada, juntar};
use crate::minusculas::{agregar_minusculas, en_minusculas, minusculas};

pub(super) struct Filtro {
    raiz: Option<Nodo>,
    /// Las palabras buscadas en el nombre, juntas con espacio (si son varias).
    frase: Option<Vec<u8>>,
    minusculas: bool,
}

enum Nodo {
    Y(Vec<Nodo>),
    O(Vec<Nodo>),
    No(Box<Nodo>),
    Hoja(Hoja),
}

enum Hoja {
    // En caja: el buscador precalculado ocupa cientos de bytes.
    Texto {
        aguja: Box<Finder<'static>>,
        ambito: Ambito,
        palabra: bool,
    },
    Patron {
        regex: Regex,
        ambito: Ambito,
    },
    Extension(Vec<String>),
    Tamano(Rango<u64>),
    Fecha(Rango<i64>),
    Tipo(TipoEntrada),
    /// La carpeta en minúsculas, sin separador al final.
    Dentro(String),
}

/// Espacio de trabajo de un hilo, reutilizado entrada tras entrada: ahí se
/// arma la ruta y se pasan a minúsculas los textos, sin pedir memoria nueva.
#[derive(Default)]
pub(super) struct Espacio {
    ruta: String,
    nombre: String,
    /// La última carpeta armada (ya en minúsculas si la búsqueda las usa).
    /// En orden de ruta las entradas vecinas comparten carpeta: así se arma
    /// una vez y no una por archivo.
    carpeta: String,
    carpeta_de: Option<u64>,
    /// La carpeta tal cual, antes de pasarla a minúsculas.
    tal_cual: String,
}

impl Espacio {
    /// Deja lista en `carpeta` la que contiene a `id`, si no es la de antes.
    fn tener_carpeta<E: Entradas + ?Sized>(&mut self, indice: &E, id: IdEntrada, en_minusculas: bool) {
        let clave = indice.carpeta_de(id);
        if self.carpeta_de == Some(clave) {
            return;
        }
        if en_minusculas {
            indice.escribir_carpeta(id, &mut self.tal_cual);
            minusculas(&self.tal_cual, &mut self.carpeta);
        } else {
            indice.escribir_carpeta(id, &mut self.carpeta);
        }
        self.carpeta_de = Some(clave);
    }
}

/// Lo que se va sabiendo de una entrada mientras se evalúa; la ruta y las
/// minúsculas solo se sacan si alguna condición las pide.
struct Candidato<'a, E: ?Sized> {
    indice: &'a E,
    id: IdEntrada,
    minusculas: bool,
    espacio: &'a mut Espacio,
    ruta_lista: bool,
    nombre_listo: bool,
}

impl<E: Entradas + ?Sized> Candidato<'_, E> {
    /// Nombre o ruta, en minúsculas si la búsqueda no distingue mayúsculas
    /// (las expresiones regulares también ignoran mayúsculas en ese caso).
    fn texto(&mut self, ambito: Ambito) -> &str {
        match ambito {
            Ambito::Nombre if self.minusculas => self.nombre_en_minusculas(),
            Ambito::Nombre => self.indice.nombre(self.id),
            Ambito::Ruta => self.ruta(),
        }
    }

    /// La carpeta que contiene a la entrada, siempre en minúsculas: en
    /// Windows las rutas no distinguen mayúsculas.
    fn carpeta_en_minusculas(&mut self) -> &str {
        let e = &mut *self.espacio;
        e.tener_carpeta(self.indice, self.id, self.minusculas);
        if self.minusculas {
            return &e.carpeta;
        }
        minusculas(&e.carpeta, &mut e.tal_cual);
        &e.tal_cual
    }

    fn nombre_en_minusculas(&mut self) -> &str {
        if !self.nombre_listo {
            minusculas(self.indice.nombre(self.id), &mut self.espacio.nombre);
            self.nombre_listo = true;
        }
        &self.espacio.nombre
    }

    fn ruta(&mut self) -> &str {
        if !self.ruta_lista {
            let e = &mut *self.espacio;
            e.tener_carpeta(self.indice, self.id, self.minusculas);
            e.ruta.clear();
            e.ruta.push_str(&e.carpeta);
            let nombre = self.indice.nombre(self.id);
            if self.minusculas {
                juntar(&mut e.ruta, "", self.indice.separador());
                agregar_minusculas(nombre, &mut e.ruta);
            } else {
                juntar(&mut e.ruta, nombre, self.indice.separador());
            }
            self.ruta_lista = true;
        }
        &self.espacio.ruta
    }
}

impl Filtro {
    pub fn compilar(consulta: &Consulta, opciones: OpcionesBusqueda, separador: char) -> Result<Self, ErrorConsulta> {
        let preparador = Preparador { opciones, separador };
        let raiz = consulta.expresion.as_ref().map(|e| preparador.nodo(e)).transpose()?;
        let frase = raiz.as_ref().and_then(Nodo::frase);
        Ok(Self { raiz, frase, minusculas: !opciones.distinguir_mayusculas })
    }

    pub fn coincide<E: Entradas + ?Sized>(&self, indice: &E, id: IdEntrada, espacio: &mut Espacio) -> bool {
        let Some(raiz) = &self.raiz else { return true };
        let mut candidato =
            Candidato { indice, id, minusculas: self.minusculas, espacio, ruta_lista: false, nombre_listo: false };
        raiz.evaluar(&mut candidato)
    }

    /// Primer texto buscado en el nombre (sin negar): con él se mide la relevancia.
    pub fn aguja_principal(&self) -> Option<&[u8]> {
        self.raiz.as_ref().and_then(Nodo::aguja_principal)
    }

    pub fn frase(&self) -> Option<&[u8]> {
        self.frase.as_deref()
    }

    pub fn en_minusculas(&self) -> bool {
        self.minusculas
    }
}

impl Nodo {
    fn evaluar<E: Entradas + ?Sized>(&self, c: &mut Candidato<E>) -> bool {
        match self {
            Nodo::Y(hijos) => hijos.iter().all(|h| h.evaluar(c)),
            Nodo::O(hijos) => hijos.iter().any(|h| h.evaluar(c)),
            Nodo::No(hijo) => !hijo.evaluar(c),
            Nodo::Hoja(hoja) => hoja.evaluar(c),
        }
    }

    fn aguja_principal(&self) -> Option<&[u8]> {
        match self {
            Nodo::Y(hijos) | Nodo::O(hijos) => hijos.iter().find_map(Nodo::aguja_principal),
            Nodo::No(_) => None,
            Nodo::Hoja(Hoja::Texto { aguja, ambito: Ambito::Nombre, .. }) => Some(aguja.needle()),
            Nodo::Hoja(_) => None,
        }
    }

    /// Con dos o más palabras sueltas en el nombre (no negadas, al primer
    /// nivel), la frase que forman en el orden en que se escribieron.
    fn frase(&self) -> Option<Vec<u8>> {
        let Nodo::Y(hijos) = self else { return None };
        let palabras: Vec<&[u8]> = hijos
            .iter()
            .filter_map(|h| match h {
                Nodo::Hoja(Hoja::Texto { aguja, ambito: Ambito::Nombre, .. }) => Some(aguja.needle()),
                _ => None,
            })
            .collect();
        (palabras.len() >= 2).then(|| palabras.join(&b' '))
    }

    /// Para evaluar primero lo barato: comparar números antes que textos y
    /// el nombre antes que la ruta.
    fn costo(&self) -> u8 {
        match self {
            Nodo::Y(hijos) | Nodo::O(hijos) => hijos.iter().map(Nodo::costo).max().unwrap_or(0),
            Nodo::No(hijo) => hijo.costo(),
            Nodo::Hoja(hoja) => hoja.costo(),
        }
    }
}

impl Hoja {
    fn evaluar<E: Entradas + ?Sized>(&self, c: &mut Candidato<E>) -> bool {
        match self {
            Hoja::Tamano(rango) => rango.contiene(c.indice.tamano(c.id)),
            Hoja::Fecha(rango) => rango.contiene(c.indice.modificado(c.id)),
            Hoja::Tipo(TipoEntrada::Carpeta) => c.indice.es_carpeta(c.id),
            Hoja::Tipo(TipoEntrada::Archivo) => !c.indice.es_carpeta(c.id),
            Hoja::Extension(lista) => extension(c.nombre_en_minusculas()).is_some_and(|e| lista.iter().any(|x| x == e)),
            Hoja::Texto { aguja, ambito, palabra } => contiene(c.texto(*ambito).as_bytes(), aguja, *palabra),
            Hoja::Patron { regex, ambito } => regex.is_match(c.texto(*ambito)),
            Hoja::Dentro(prefijo) => {
                let separador = c.indice.separador();
                esta_dentro(c.carpeta_en_minusculas(), prefijo, separador)
            }
        }
    }

    fn costo(&self) -> u8 {
        match self {
            Hoja::Tamano(_) | Hoja::Fecha(_) | Hoja::Tipo(_) => 0,
            Hoja::Extension(_) | Hoja::Dentro(_) => 1,
            Hoja::Texto { ambito: Ambito::Nombre, .. } => 2,
            Hoja::Patron { ambito: Ambito::Nombre, .. } => 3,
            Hoja::Texto { ambito: Ambito::Ruta, .. } => 4,
            Hoja::Patron { ambito: Ambito::Ruta, .. } => 5,
        }
    }
}

/// `carpeta` es `prefijo` o queda debajo de él.
fn esta_dentro(carpeta: &str, prefijo: &str, separador: char) -> bool {
    carpeta.strip_prefix(prefijo).is_some_and(|resto| resto.is_empty() || resto.starts_with(separador))
}

fn extension(nombre: &str) -> Option<&str> {
    nombre.rsplit_once('.').map(|(_, e)| e)
}

fn contiene(texto: &[u8], aguja: &Finder, palabra_completa: bool) -> bool {
    if !palabra_completa {
        return aguja.find(texto).is_some();
    }
    let largo = aguja.needle().len();
    aguja.find_iter(texto).any(|inicio| {
        let antes = inicio.checked_sub(1).map(|p| texto[p]);
        let despues = texto.get(inicio + largo).copied();
        !antes.is_some_and(es_letra) && !despues.is_some_and(es_letra)
    })
}

/// Letra o número ASCII, o cualquier byte de un carácter no ASCII (á, ñ…).
fn es_letra(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

struct Preparador {
    opciones: OpcionesBusqueda,
    separador: char,
}

impl Preparador {
    fn nodo(&self, expresion: &Expresion) -> Result<Nodo, ErrorConsulta> {
        Ok(match expresion {
            Expresion::Y(partes) => Nodo::Y(self.ordenados(partes)?),
            Expresion::O(partes) => Nodo::O(self.ordenados(partes)?),
            Expresion::No(parte) => Nodo::No(Box::new(self.nodo(parte)?)),
            Expresion::Condicion(condicion) => Nodo::Hoja(self.hoja(condicion)?),
        })
    }

    fn ordenados(&self, partes: &[Expresion]) -> Result<Vec<Nodo>, ErrorConsulta> {
        let mut nodos = partes.iter().map(|p| self.nodo(p)).collect::<Result<Vec<_>, _>>()?;
        nodos.sort_by_key(Nodo::costo);
        Ok(nodos)
    }

    fn hoja(&self, condicion: &Condicion) -> Result<Hoja, ErrorConsulta> {
        Ok(match condicion {
            Condicion::Texto { aguja, ambito } => Hoja::Texto {
                aguja: Box::new(Finder::new(self.aguja(aguja, *ambito).as_bytes()).into_owned()),
                ambito: *ambito,
                palabra: self.opciones.palabra_completa,
            },
            Condicion::Comodin { patron, ambito } => Hoja::Patron {
                regex: self.regex(&comodin_a_regex(&self.separadores(patron, *ambito)), patron)?,
                ambito: *ambito,
            },
            Condicion::Regex { patron } => Hoja::Patron { regex: self.regex(patron, patron)?, ambito: Ambito::Nombre },
            Condicion::Extension(lista) => Hoja::Extension(lista.clone()),
            Condicion::Tamano(rango) => Hoja::Tamano(*rango),
            Condicion::Fecha(rango) => Hoja::Fecha(*rango),
            Condicion::Tipo(tipo) => Hoja::Tipo(*tipo),
            Condicion::Dentro(carpeta) => Hoja::Dentro(self.carpeta(carpeta)),
        })
    }

    fn carpeta(&self, texto: &str) -> String {
        let texto = en_minusculas(&self.separadores(texto, Ambito::Ruta));
        texto.trim_end_matches(self.separador).to_string()
    }

    fn aguja(&self, texto: &str, ambito: Ambito) -> String {
        let texto = self.separadores(texto, ambito);
        if self.opciones.distinguir_mayusculas { texto } else { en_minusculas(&texto) }
    }

    /// En rutas, `/` y `\` valen lo mismo: se usa el del sistema.
    fn separadores(&self, texto: &str, ambito: Ambito) -> String {
        match ambito {
            Ambito::Nombre => texto.to_string(),
            Ambito::Ruta => texto.replace(['/', '\\'], &self.separador.to_string()),
        }
    }

    fn regex(&self, patron: &str, original: &str) -> Result<Regex, ErrorConsulta> {
        RegexBuilder::new(patron)
            .case_insensitive(!self.opciones.distinguir_mayusculas)
            .build()
            .map_err(|e| ErrorConsulta::RegexInvalida { patron: original.to_string(), motivo: e.to_string() })
    }
}

fn comodin_a_regex(patron: &str) -> String {
    let mut regex = String::from("(?s)^");
    let mut literal = String::new();
    for c in patron.chars() {
        if c == '*' || c == '?' {
            regex.push_str(&regex::escape(&literal));
            literal.clear();
            regex.push_str(if c == '*' { ".*" } else { "." });
        } else {
            literal.push(c);
        }
    }
    regex.push_str(&regex::escape(&literal));
    regex.push('$');
    regex
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn comodin_cubre_el_nombre_entero() {
        let re = Regex::new(&comodin_a_regex("*.rs")).unwrap();
        assert!(re.is_match("main.rs"));
        assert!(!re.is_match("main.rs.bak"));
        let re = Regex::new(&comodin_a_regex("a?c(1)")).unwrap();
        assert!(re.is_match("abc(1)"));
    }

    #[test]
    fn dentro_mira_carpetas_enteras() {
        assert!(esta_dentro(r"c:\fotos", r"c:\fotos", '\\'));
        assert!(esta_dentro(r"c:\fotos\2026", r"c:\fotos", '\\'));
        assert!(!esta_dentro(r"c:\fotos viejas", r"c:\fotos", '\\'));
        assert!(esta_dentro(r"c:\", "c:", '\\'));
    }

    #[test]
    fn palabra_completa_mira_los_bordes() {
        let aguja = Finder::new(b"cat");
        assert!(contiene(b"mi cat.txt", &aguja, true));
        assert!(!contiene(b"concatenar", &aguja, true));
        assert!(!contiene("catálogo".as_bytes(), &aguja, true));
        assert!(contiene(b"concatenar", &aguja, false));
    }
}
