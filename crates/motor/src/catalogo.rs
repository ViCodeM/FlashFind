//! Catálogo vivo: lo que hay en cada volumen, por clave de la fuente. Recibe
//! altas y bajas en cualquier orden; de él se arma el [`Indice`] de búsqueda.

mod guardado;

use std::io::{self, Read, Write};

use flashfind_dominio::{Cambio, EntradaNueva, ErrorFuente, FuenteVolumen};
use rustc_hash::FxHashMap;

use crate::indice::{ConstructorIndice, Indice};

pub use guardado::Guardado;

pub type VolumenId = usize;

/// Lo que vale «hay un volumen entero sin guardar».
pub const TODO_SIN_GUARDAR: usize = usize::MAX;

pub struct Catalogo {
    separador: char,
    volumenes: Vec<Volumen>,
    /// Cambios desde la última vez que se guardó. Un volumen leído de cero
    /// cuenta como [`TODO_SIN_GUARDAR`].
    sin_guardar: usize,
}

/// Todo lo que entregó una fuente, listo para entrar al catálogo. Se arma
/// sin tocar el catálogo, así varias unidades se leen a la vez.
pub struct Lectura(Volumen);

impl Lectura {
    pub fn entradas(&self) -> usize {
        self.0.entradas.len()
    }

    pub fn raiz(&self) -> &str {
        &self.0.raiz
    }

    /// Hasta dónde llegaba la fuente cuando se guardó. `None` si no se puede retomar.
    pub fn marca(&self) -> Option<&[u8]> {
        self.0.marca.as_deref()
    }

    pub fn claves(&self) -> impl Iterator<Item = u64> + '_ {
        self.0.entradas.keys().copied()
    }
}

struct Volumen {
    raiz: String,
    clave_raiz: u64,
    entradas: FxHashMap<u64, Registro>,
    /// Hasta dónde ya están aplicados los cambios de la fuente.
    marca: Option<Box<[u8]>>,
}

struct Registro {
    padre: u64,
    nombre: Box<str>,
    es_carpeta: bool,
    tamano: u64,
    modificado: i64,
}

impl Catalogo {
    /// `separador` es `\` en Windows y `/` en Linux.
    pub fn nuevo(separador: char) -> Self {
        Self { separador, volumenes: Vec::new(), sin_guardar: 0 }
    }

    /// Lee todo lo que entrega la fuente. No toca ningún catálogo.
    pub fn leer(fuente: &dyn FuenteVolumen) -> Result<Lectura, ErrorFuente> {
        let mut volumen = Volumen::nuevo(fuente.raiz(), fuente.clave_raiz());
        fuente.enumerar(&mut |entrada| volumen.poner(entrada))?;
        Ok(Lectura(volumen))
    }

    pub fn agregar(&mut self, lectura: Lectura) -> VolumenId {
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.volumenes.push(lectura.0);
        self.volumenes.len() - 1
    }

    /// Cambia todo el contenido de un volumen por una lectura nueva.
    pub fn reemplazar(&mut self, volumen: VolumenId, lectura: Lectura) {
        self.sin_guardar = TODO_SIN_GUARDAR;
        self.volumenes[volumen] = lectura.0;
    }

    /// Volumen vacío al que luego se le aplican cambios.
    pub fn abrir_volumen(&mut self, raiz: &str, clave_raiz: u64) -> VolumenId {
        self.agregar(Lectura(Volumen::nuevo(raiz, clave_raiz)))
    }

    pub fn aplicar(&mut self, volumen: VolumenId, cambio: Cambio) {
        self.sin_guardar = self.sin_guardar.saturating_add(1);
        let volumen = &mut self.volumenes[volumen];
        match cambio {
            Cambio::Poner(entrada) => volumen.poner(entrada),
            Cambio::Quitar(clave) => {
                volumen.entradas.remove(&clave);
            }
        }
    }

    pub fn entradas(&self, volumen: VolumenId) -> usize {
        self.volumenes[volumen].entradas.len()
    }

    /// Anota hasta dónde quedaron aplicados los cambios del volumen. Se
    /// llama con el catálogo ya al día, así lo guardado siempre cuadra.
    pub fn marcar(&mut self, volumen: VolumenId, marca: Option<Vec<u8>>) {
        self.volumenes[volumen].marca = marca.map(Vec::into_boxed_slice);
    }

    pub fn marca(&self, volumen: VolumenId) -> Option<&[u8]> {
        self.volumenes[volumen].marca.as_deref()
    }

    pub fn claves(&self, volumen: VolumenId) -> impl Iterator<Item = u64> + '_ {
        self.volumenes[volumen].entradas.keys().copied()
    }

    /// Escribe todo el catálogo, con sus marcas, para abrir la próxima vez
    /// sin releer el disco. No cambia la cuenta de lo que falta guardar: eso
    /// lo decide quien de verdad lo deja en disco, con [`Catalogo::dar_por_guardado`].
    pub fn guardar(&self, salida: &mut dyn Write) -> io::Result<()> {
        guardado::escribir(self.separador, &self.volumenes, salida)
    }

    /// Cuántos cambios todavía no se guardaron ([`TODO_SIN_GUARDAR`] si hay
    /// un volumen recién leído). Un cambio de marca solo no cuenta: no vale
    /// una escritura.
    pub fn cambios_sin_guardar(&self) -> usize {
        self.sin_guardar
    }

    /// Lo que hay ya coincide con lo guardado.
    pub fn dar_por_guardado(&mut self) {
        self.sin_guardar = 0;
    }

    /// La escritura falló: vuelven a quedar pendientes esos cambios.
    pub fn dar_por_no_guardado(&mut self, cambios: usize) {
        self.sin_guardar = self.sin_guardar.saturating_add(cambios);
    }

    /// Lee lo que dejó `guardar`. Falla si el archivo está cortado, dañado
    /// o es de otra versión.
    pub fn leer_guardado(entrada: &mut dyn Read) -> io::Result<Guardado> {
        guardado::leer(entrada)
    }

    /// Quita lo que ya no cuelga de su raíz (el contenido de una carpeta
    /// borrada, por ejemplo) y arma un índice nuevo.
    pub fn armar(&mut self) -> Indice {
        let mut constructor = ConstructorIndice::nuevo(self.separador);
        for volumen in &mut self.volumenes {
            volumen.podar();
            constructor.abrir_volumen(&volumen.raiz, volumen.clave_raiz);
            for (&clave, r) in &volumen.entradas {
                constructor.agregar(clave, r.padre, &r.nombre, r.es_carpeta, r.tamano, r.modificado);
            }
        }
        constructor.finalizar()
    }
}

impl Volumen {
    fn nuevo(raiz: &str, clave_raiz: u64) -> Self {
        Self { raiz: raiz.to_string(), clave_raiz, entradas: FxHashMap::default(), marca: None }
    }

    fn poner(&mut self, e: EntradaNueva) {
        if e.clave == self.clave_raiz {
            return;
        }
        let registro = Registro {
            padre: e.clave_padre,
            nombre: e.nombre.into_boxed_str(),
            es_carpeta: e.es_carpeta,
            tamano: if e.es_carpeta { 0 } else { e.tamano },
            modificado: e.modificado,
        };
        self.entradas.insert(e.clave, registro);
    }

    /// Deja solo lo que llega a la raíz subiendo por sus padres.
    fn podar(&mut self) {
        let mut alcanza: FxHashMap<u64, bool> = FxHashMap::default();
        alcanza.insert(self.clave_raiz, true);
        let mut cadena = Vec::new();
        let claves: Vec<u64> = self.entradas.keys().copied().collect();
        for clave in claves {
            let resultado = self.subir(clave, &alcanza, &mut cadena);
            alcanza.extend(cadena.drain(..).map(|c| (c, resultado)));
        }
        self.entradas.retain(|clave, _| alcanza.get(clave) == Some(&true));
    }

    /// Sube desde `clave` hasta algo ya conocido; deja en `cadena` lo
    /// recorrido. Un ciclo (disco dañado) cuenta como que no llega.
    fn subir(&self, mut clave: u64, conocido: &FxHashMap<u64, bool>, cadena: &mut Vec<u64>) -> bool {
        loop {
            if let Some(&resultado) = conocido.get(&clave) {
                return resultado;
            }
            if cadena.len() > self.entradas.len() {
                return false;
            }
            let Some(registro) = self.entradas.get(&clave) else {
                return false;
            };
            cadena.push(clave);
            clave = registro.padre;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn e(clave: u64, padre: u64, nombre: &str, carpeta: bool, tamano: u64) -> Cambio {
        Cambio::Poner(EntradaNueva {
            clave,
            clave_padre: padre,
            nombre: nombre.into(),
            es_carpeta: carpeta,
            tamano,
            modificado: 0,
        })
    }

    fn catalogo() -> (Catalogo, VolumenId) {
        let mut c = Catalogo::nuevo('\\');
        let v = c.abrir_volumen("C:", 5);
        for cambio in [
            e(10, 5, "Dev", true, 0),
            e(20, 10, "src", true, 0),
            e(30, 20, "main.rs", false, 100),
            e(40, 5, "a.txt", false, 1),
        ] {
            c.aplicar(v, cambio);
        }
        (c, v)
    }

    fn rutas(indice: &Indice) -> Vec<String> {
        (0..indice.len() as u32).map(|id| indice.ruta_completa(id)).collect()
    }

    #[test]
    fn arma_lo_que_tiene() {
        let (mut c, _) = catalogo();
        assert_eq!(rutas(&c.armar()), ["C:", r"C:\a.txt", r"C:\Dev", r"C:\Dev\src", r"C:\Dev\src\main.rs"]);
    }

    #[test]
    fn lo_borrado_desaparece_con_todo_su_contenido() {
        let (mut c, v) = catalogo();
        c.aplicar(v, Cambio::Quitar(10));
        assert_eq!(rutas(&c.armar()), ["C:", r"C:\a.txt"]);
        // La poda también los saca del catálogo, no solo del índice.
        assert_eq!(c.entradas(v), 1);
    }

    #[test]
    fn renombrar_o_mover_una_carpeta_arrastra_a_sus_hijos() {
        let (mut c, v) = catalogo();
        c.aplicar(v, e(20, 5, "fuentes", true, 0));
        let indice = c.armar();
        assert!(rutas(&indice).contains(&r"C:\fuentes\main.rs".to_string()));
        assert_eq!(indice.fila(0).tamano, 101);
    }

    #[test]
    fn cambiar_tamano_actualiza_las_carpetas() {
        let (mut c, v) = catalogo();
        c.aplicar(v, e(30, 20, "main.rs", false, 900));
        assert_eq!(c.armar().fila(0).tamano, 901);
    }

    #[test]
    fn un_ciclo_no_cuelga_ni_entra() {
        let (mut c, v) = catalogo();
        c.aplicar(v, e(60, 61, "x", true, 0));
        c.aplicar(v, e(61, 60, "y", true, 0));
        assert_eq!(c.armar().len(), 5);
    }

    struct Falla;

    impl FuenteVolumen for Falla {
        fn raiz(&self) -> &str {
            "D:"
        }
        fn clave_raiz(&self) -> u64 {
            5
        }
        fn enumerar(&self, destino: &mut dyn FnMut(EntradaNueva)) -> Result<(), ErrorFuente> {
            destino(EntradaNueva {
                clave: 6,
                clave_padre: 5,
                nombre: "x".into(),
                es_carpeta: false,
                tamano: 0,
                modificado: 0,
            });
            Err(ErrorFuente::SinPermiso("D:".into()))
        }
        fn vigilar(&self) -> Result<Box<dyn flashfind_dominio::VigilanteCambios>, ErrorFuente> {
            Err(ErrorFuente::SinPermiso("D:".into()))
        }
    }

    #[test]
    fn una_fuente_que_falla_no_da_lectura() {
        assert!(Catalogo::leer(&Falla).is_err());
    }

    #[test]
    fn reemplazar_cambia_todo_el_volumen() {
        let (mut c, v) = catalogo();
        let mut otro = Catalogo::nuevo('\\');
        let w = otro.abrir_volumen("C:", 5);
        otro.aplicar(w, e(70, 5, "solo.txt", false, 3));
        c.reemplazar(v, Lectura(otro.volumenes.remove(w)));
        assert_eq!(rutas(&c.armar()), ["C:", r"C:\solo.txt"]);
    }

    fn guardado(c: &Catalogo) -> Vec<u8> {
        let mut bytes = Vec::new();
        c.guardar(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn lo_guardado_vuelve_igual_con_su_marca() {
        let (mut c, v) = catalogo();
        c.aplicar(v, e(50, 10, "ñandú ü.txt", false, 7));
        c.marcar(v, Some(vec![1, 2, 3]));
        let sin_marca = c.abrir_volumen("D:", 9);
        c.aplicar(sin_marca, e(60, 9, "d.txt", false, 2));

        let leido = Catalogo::leer_guardado(&mut guardado(&c).as_slice()).unwrap();
        assert_eq!(leido.separador, '\\');
        assert_eq!(leido.volumenes[0].marca(), Some(&[1u8, 2, 3][..]));
        assert_eq!(leido.volumenes[1].marca(), None);

        let mut otro = Catalogo::nuevo(leido.separador);
        leido.volumenes.into_iter().for_each(|l| {
            otro.agregar(l);
        });
        assert_eq!(rutas(&otro.armar()), rutas(&c.armar()));
    }

    #[test]
    fn un_archivo_cortado_danado_o_de_otra_version_no_se_usa() {
        let (c, _) = catalogo();
        let bueno = guardado(&c);
        let leer = |bytes: &[u8]| Catalogo::leer_guardado(&mut &bytes[..]).is_ok();
        assert!(leer(&bueno));
        assert!(!leer(&bueno[..bueno.len() - 3]), "cortado");
        for posicion in [0, 5, 20, bueno.len() / 2, bueno.len() - 1] {
            let mut danado = bueno.clone();
            danado[posicion] ^= 0x40;
            assert!(!leer(&danado), "byte {posicion} cambiado");
        }
        assert!(!leer(b""), "vacío");
    }
}
