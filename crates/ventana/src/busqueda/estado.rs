//! Lo que la barra sabe de la búsqueda en curso, sin nada de pantalla: el
//! texto, las opciones, los resultados y cuál está elegido. Cada pedido lleva
//! un número; una respuesta vieja (de algo que ya se borró al escribir) se
//! descarta para que nunca pise a una nueva.

use chrono::Local;
use flashfind_protocolo::{Direccion, Fila, Orden, Pregunta, Respuesta};

use super::filtros::Filtros;

/// Filas que muestra la barra si el usuario no la agrandó.
pub const FILAS_DE_FABRICA: u32 = 8;

/// Cuántas filas se piden de una vez. Al bajar por la lista se piden las
/// siguientes: nunca se traen todas (pueden ser cientos de miles).
pub const PAGINA: u32 = 100;

/// Cuántas filas antes del final de lo cargado se piden las siguientes.
pub const ANTES_DEL_FINAL: usize = 20;

/// Ruta completa de una fila (la raíz de una unidad trae la carpeta vacía).
pub fn ruta_de(fila: &Fila) -> std::path::PathBuf {
    std::path::Path::new(&fila.carpeta).join(&fila.nombre)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedido {
    pub numero: u64,
    pub pregunta: Pregunta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultado {
    /// Aún no se escribe nada.
    Vacio,
    Filas {
        filas: Vec<Fila>,
        total: u64,
        microsegundos: u64,
    },
    /// La consulta tiene un error (comillas sin cerrar…): se dice cuál.
    Invalida(String),
    /// No se pudo preguntar (el servicio no corre o se cayó).
    Fallo(String),
}

#[derive(Debug)]
pub struct Busqueda {
    texto: String,
    pub distinguir_mayusculas: bool,
    pub palabra_completa: bool,
    /// Por qué columna y en qué sentido se ordena (de fábrica, por relevancia).
    pub orden: Orden,
    pub direccion: Direccion,
    /// Lo elegido en «Filtros» (solo la ventana completa los usa).
    pub filtros: Filtros,
    /// Cuántas filas se ven a la vez (las que caben en la barra).
    filas: u32,
    /// Ya se pidieron las filas que siguen y aún no llegan.
    pidiendo_mas: bool,
    ultimo: u64,
    resultado: Option<Resultado>,
    seleccion: usize,
}

impl Default for Busqueda {
    fn default() -> Self {
        Self {
            texto: String::new(),
            distinguir_mayusculas: false,
            palabra_completa: false,
            orden: Orden::Relevancia,
            direccion: Direccion::Ascendente,
            filtros: Filtros::default(),
            filas: FILAS_DE_FABRICA,
            pidiendo_mas: false,
            ultimo: 0,
            resultado: None,
            seleccion: 0,
        }
    }
}

impl Busqueda {
    pub fn filas(&self) -> u32 {
        self.filas
    }

    /// La barra cambió de alto. No hace falta preguntar de nuevo: cada página
    /// trae más filas de las que caben.
    pub fn cambiar_filas(&mut self, filas: u32) {
        self.filas = filas;
    }

    /// Cuántas filas hay cargadas.
    pub fn cargadas(&self) -> usize {
        match self.resultado() {
            Resultado::Filas { filas, .. } => filas.len(),
            _ => 0,
        }
    }

    /// Se ve hasta la fila `hasta`: si quedan pocas cargadas por debajo y el
    /// servicio tiene más, se piden las siguientes (una sola vez a la vez).
    pub fn mas_si_hace_falta(&mut self, hasta: usize) -> Option<Pedido> {
        let (cargadas, total) = match self.resultado() {
            Resultado::Filas { filas, total, .. } => (filas.len(), *total),
            _ => return None,
        };
        if self.pidiendo_mas || cargadas as u64 >= total || hasta + ANTES_DEL_FINAL < cargadas {
            return None;
        }
        self.pidiendo_mas = true;
        Some(Pedido { numero: self.ultimo, pregunta: self.pregunta(cargadas as u32, PAGINA) })
    }

    pub fn texto(&self) -> &str {
        &self.texto
    }

    pub fn resultado(&self) -> &Resultado {
        self.resultado.as_ref().unwrap_or(&Resultado::Vacio)
    }

    pub fn seleccion(&self) -> usize {
        self.seleccion
    }

    pub fn fila(&self, indice: usize) -> Option<&Fila> {
        match self.resultado() {
            Resultado::Filas { filas, .. } => filas.get(indice),
            _ => None,
        }
    }

    pub fn seleccionada(&self) -> Option<&Fila> {
        match self.resultado() {
            Resultado::Filas { filas, .. } => filas.get(self.seleccion),
            _ => None,
        }
    }

    /// El texto cambió. `None` si quedó vacío (no hay nada que preguntar).
    pub fn escribir(&mut self, texto: &str) -> Option<Pedido> {
        if texto == self.texto {
            return None;
        }
        texto.clone_into(&mut self.texto);
        self.seleccion = 0;
        self.pedir()
    }

    pub fn alternar_mayusculas(&mut self) -> Option<Pedido> {
        self.distinguir_mayusculas = !self.distinguir_mayusculas;
        self.pedir()
    }

    /// Al abrir la barra se busca siempre igual: «Aa», «ab» y los filtros
    /// vuelven a apagarse. Si algo estaba puesto, se repite la búsqueda sin eso.
    pub fn apagar_opciones(&mut self) -> Option<Pedido> {
        let sin_filtros = Filtros::default();
        if !self.distinguir_mayusculas && !self.palabra_completa && self.filtros == sin_filtros {
            return None;
        }
        self.distinguir_mayusculas = false;
        self.palabra_completa = false;
        self.filtros = sin_filtros;
        self.pedir()
    }

    /// Cambia los filtros y busca de nuevo (con filtros se busca aunque no
    /// haya texto: «todos los PDF de D:»).
    pub fn cambiar_filtros(&mut self, filtros: Filtros) -> Option<Pedido> {
        if filtros == self.filtros {
            return None;
        }
        self.filtros = filtros;
        self.seleccion = 0;
        self.pedir()
    }

    /// Lo que se le pregunta al servicio: lo escrito y los filtros.
    fn consulta(&self) -> String {
        [self.texto.trim(), &self.filtros.a_consulta()]
            .iter()
            .filter(|p| !p.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Lo más parecido arriba otra vez, sin buscar (la barra, al abrirse vacía).
    pub fn por_relevancia(&mut self) {
        (self.orden, self.direccion) = (Orden::Relevancia, Direccion::Ascendente);
    }

    /// Ordena por esa columna. Tamaño y fecha empiezan por lo más grande y
    /// lo más nuevo; nombre y ruta, de la A. El segundo clic invierte el
    /// sentido y el tercero vuelve a la relevancia (lo más parecido arriba).
    pub fn ordenar(&mut self, orden: Orden) -> Option<Pedido> {
        let primera =
            if matches!(orden, Orden::Tamano | Orden::Fecha) { Direccion::Descendente } else { Direccion::Ascendente };
        (self.orden, self.direccion) = match (orden == self.orden, self.direccion == primera) {
            (true, true) => (orden, contraria(primera)),
            (true, false) => (Orden::Relevancia, Direccion::Ascendente),
            (false, _) => (orden, primera),
        };
        self.seleccion = 0;
        self.pedir()
    }

    /// Pone la selección en esa fila sin salirse de lo cargado (Inicio y Fin).
    pub fn ir_a(&mut self, indice: usize) {
        self.seleccion = indice.min(self.cargadas().saturating_sub(1));
    }

    pub fn alternar_palabra(&mut self) -> Option<Pedido> {
        self.palabra_completa = !self.palabra_completa;
        self.pedir()
    }

    /// El índice cambió: se repite la misma búsqueda sin mover la selección
    /// y trayendo otra vez todo lo que ya estaba cargado.
    pub fn repetir(&mut self) -> Option<Pedido> {
        let cuantas = (self.cargadas() as u32).max(PAGINA);
        self.pedir_con(cuantas)
    }

    /// Guarda una respuesta. `false` si era de un pedido viejo y se descartó.
    pub fn recibir(&mut self, numero: u64, respuesta: Result<Respuesta, String>) -> bool {
        if numero != self.ultimo || self.consulta().is_empty() {
            return false;
        }
        let mas = std::mem::take(&mut self.pidiendo_mas);
        let resultado = match respuesta {
            Ok(Respuesta::Pagina(p)) if mas => {
                let mut filas = match self.resultado.take() {
                    Some(Resultado::Filas { filas, .. }) => filas,
                    _ => Vec::new(),
                };
                filas.extend(p.filas);
                Resultado::Filas { filas, total: p.total, microsegundos: p.microsegundos }
            }
            Ok(Respuesta::Pagina(p)) => {
                Resultado::Filas { filas: p.filas, total: p.total, microsegundos: p.microsegundos }
            }
            Ok(Respuesta::ConsultaInvalida(motivo)) => Resultado::Invalida(motivo),
            Err(motivo) => Resultado::Fallo(motivo),
        };
        let cuantas = if let Resultado::Filas { filas, .. } = &resultado { filas.len() } else { 0 };
        self.seleccion = self.seleccion.min(cuantas.saturating_sub(1));
        self.resultado = Some(resultado);
        true
    }

    /// Mueve la selección sin salirse de la lista (no da la vuelta).
    pub fn mover(&mut self, pasos: isize) {
        let cuantas = match self.resultado() {
            Resultado::Filas { filas, .. } => filas.len(),
            _ => 0,
        };
        if cuantas > 0 {
            self.seleccion = self.seleccion.saturating_add_signed(pasos).min(cuantas - 1);
        }
    }

    pub fn elegir(&mut self, indice: usize) {
        self.seleccion = indice;
    }

    fn pedir(&mut self) -> Option<Pedido> {
        self.pedir_con(PAGINA)
    }

    /// Una búsqueda nueva desde la primera fila: lo que se esperaba antes ya no cuenta.
    fn pedir_con(&mut self, cuantas: u32) -> Option<Pedido> {
        self.ultimo += 1;
        self.pidiendo_mas = false;
        if self.consulta().is_empty() {
            self.resultado = None;
            return None;
        }
        Some(Pedido { numero: self.ultimo, pregunta: self.pregunta(0, cuantas) })
    }

    fn pregunta(&self, desde: u32, cuantos: u32) -> Pregunta {
        let ahora = Local::now();
        Pregunta {
            texto: self.consulta(),
            distinguir_mayusculas: self.distinguir_mayusculas,
            palabra_completa: self.palabra_completa,
            orden: self.orden,
            direccion: self.direccion,
            desde,
            cuantos,
            ahora: ahora.timestamp(),
            desfase_seg: ahora.offset().local_minus_utc(),
        }
    }
}

fn contraria(direccion: Direccion) -> Direccion {
    match direccion {
        Direccion::Ascendente => Direccion::Descendente,
        Direccion::Descendente => Direccion::Ascendente,
    }
}

#[cfg(test)]
mod pruebas {
    use flashfind_protocolo::Pagina;

    use super::*;

    fn pagina(nombres: &[&str]) -> Result<Respuesta, String> {
        let filas = nombres
            .iter()
            .map(|n| Fila {
                nombre: n.to_string(),
                carpeta: "C:\\".into(),
                es_carpeta: false,
                tamano: 1,
                modificado: 0,
            })
            .collect();
        Ok(Respuesta::Pagina(Pagina { total: nombres.len() as u64, entradas: 10, filas, microsegundos: 5 }))
    }

    #[test]
    fn una_respuesta_vieja_no_pisa_a_la_nueva() {
        let mut b = Busqueda::default();
        let viejo = b.escribir("inf").unwrap();
        let nuevo = b.escribir("informe").unwrap();
        assert!(b.recibir(nuevo.numero, pagina(&["informe.pdf"])));
        assert!(!b.recibir(viejo.numero, pagina(&["infierno.txt"])), "la vieja se descarta");
        assert_eq!(b.seleccionada().unwrap().nombre, "informe.pdf");
    }

    #[test]
    fn borrar_el_texto_limpia_y_no_pregunta() {
        let mut b = Busqueda::default();
        let p = b.escribir("a").unwrap();
        b.recibir(p.numero, pagina(&["a.txt"]));
        assert!(b.escribir("  ").is_none());
        assert_eq!(b.resultado(), &Resultado::Vacio);
        assert!(!b.recibir(p.numero, pagina(&["a.txt"])), "lo que llegue tarde no revive la lista");
    }

    #[test]
    fn la_seleccion_no_se_sale_y_se_ajusta_si_la_lista_encoge() {
        let mut b = Busqueda::default();
        let p = b.escribir("x").unwrap();
        b.recibir(p.numero, pagina(&["1", "2", "3"]));
        b.mover(-1);
        assert_eq!(b.seleccion(), 0);
        b.mover(10);
        assert_eq!(b.seleccion(), 2);
        let p = b.repetir().unwrap();
        b.recibir(p.numero, pagina(&["1"]));
        assert_eq!(b.seleccion(), 0, "quedó una sola fila");
    }

    #[test]
    fn arma_la_ruta_completa_tambien_en_la_raiz() {
        let fila = |carpeta: &str, nombre: &str| Fila {
            nombre: nombre.into(),
            carpeta: carpeta.into(),
            es_carpeta: false,
            tamano: 0,
            modificado: 0,
        };
        assert_eq!(ruta_de(&fila(r"C:\Users\v", "a.txt")), std::path::PathBuf::from(r"C:\Users\v\a.txt"));
        assert_eq!(ruta_de(&fila(r"C:\", "a.txt")), std::path::PathBuf::from(r"C:\a.txt"));
        assert_eq!(ruta_de(&fila("", r"C:\")), std::path::PathBuf::from(r"C:\"));
    }

    #[test]
    fn opciones_y_errores_llegan_a_la_pregunta_y_al_resultado() {
        let mut b = Busqueda::default();
        b.escribir("x");
        let p = b.alternar_mayusculas().unwrap();
        assert!(p.pregunta.distinguir_mayusculas);
        assert_eq!((p.pregunta.desde, p.pregunta.cuantos), (0, PAGINA));
        b.recibir(p.numero, Err("sin servicio".into()));
        assert_eq!(b.resultado(), &Resultado::Fallo("sin servicio".into()));
        assert!(b.seleccionada().is_none());
    }

    fn muchas(desde: usize, cuantas: usize, total: u64) -> Result<Respuesta, String> {
        let nombres: Vec<String> = (desde..desde + cuantas).map(|i| i.to_string()).collect();
        let nombres: Vec<&str> = nombres.iter().map(String::as_str).collect();
        let Ok(Respuesta::Pagina(mut p)) = pagina(&nombres) else { unreachable!() };
        p.total = total;
        Ok(Respuesta::Pagina(p))
    }

    #[test]
    fn ordenar_por_la_misma_columna_invierte_el_sentido() {
        let mut b = Busqueda::default();
        b.escribir("x");
        let p = b.ordenar(Orden::Fecha).unwrap();
        assert_eq!((p.pregunta.orden, p.pregunta.direccion), (Orden::Fecha, Direccion::Descendente), "lo más nuevo");
        let p = b.ordenar(Orden::Fecha).unwrap();
        assert_eq!(p.pregunta.direccion, Direccion::Ascendente);
        let p = b.ordenar(Orden::Fecha).unwrap();
        assert_eq!(p.pregunta.orden, Orden::Relevancia, "el tercer clic vuelve a lo más parecido");
        let p = b.ordenar(Orden::Nombre).unwrap();
        assert_eq!((p.pregunta.orden, p.pregunta.direccion), (Orden::Nombre, Direccion::Ascendente));
        assert_eq!(b.repetir().unwrap().pregunta.orden, Orden::Nombre, "el orden se queda al repetir");
    }

    #[test]
    fn al_abrir_la_barra_vuelve_lo_mas_parecido_arriba() {
        let mut b = Busqueda::default();
        b.escribir("x");
        b.ordenar(Orden::Tamano);
        b.por_relevancia();
        let p = b.escribir("factura").unwrap();
        assert_eq!((p.pregunta.orden, p.pregunta.direccion), (Orden::Relevancia, Direccion::Ascendente));
    }

    #[test]
    fn los_filtros_van_en_la_pregunta_aunque_no_haya_texto() {
        let mut b = Busqueda::default();
        let filtros = Filtros { unidad: Some('D'), ..Default::default() };
        let p = b.cambiar_filtros(filtros.clone()).unwrap();
        assert_eq!(p.pregunta.texto, r"ruta:D:\");
        assert!(b.cambiar_filtros(filtros).is_none(), "los mismos: no se repite");
        let p = b.escribir("informe").unwrap();
        assert_eq!(p.pregunta.texto, r"informe ruta:D:\");
    }

    #[test]
    fn al_abrir_se_apagan_las_opciones() {
        let mut b = Busqueda::default();
        b.escribir("fl");
        assert!(b.apagar_opciones().is_none(), "ya estaban apagadas: no se repite");
        b.alternar_palabra();
        b.alternar_mayusculas();
        let p = b.apagar_opciones().unwrap();
        assert!(!p.pregunta.palabra_completa && !p.pregunta.distinguir_mayusculas);
        b.cambiar_filtros(Filtros { unidad: Some('D'), ..Default::default() });
        let p = b.apagar_opciones().unwrap();
        assert_eq!(p.pregunta.texto, "fl", "los filtros también se quitan");
    }

    #[test]
    fn al_bajar_se_piden_las_siguientes_y_se_agregan() {
        let mut b = Busqueda::default();
        let p = b.escribir("a").unwrap();
        b.recibir(p.numero, muchas(0, 100, 250));
        assert!(b.mas_si_hace_falta(10).is_none(), "aún quedan muchas cargadas abajo");
        let mas = b.mas_si_hace_falta(85).unwrap();
        assert_eq!((mas.pregunta.desde, mas.pregunta.cuantos), (100, PAGINA));
        assert!(b.mas_si_hace_falta(90).is_none(), "no se pide dos veces lo mismo");
        assert!(b.recibir(mas.numero, muchas(100, 100, 250)));
        assert_eq!(b.cargadas(), 200);
        assert_eq!(b.seleccionada().unwrap().nombre, "0", "la selección no se mueve");
        b.mover(150);
        assert_eq!(b.seleccionada().unwrap().nombre, "150");
        let fin = b.mas_si_hace_falta(199).unwrap();
        b.recibir(fin.numero, muchas(200, 50, 250));
        assert!(b.mas_si_hace_falta(249).is_none(), "ya están todas");
    }

    #[test]
    fn escribir_mientras_llegan_las_siguientes_las_descarta() {
        let mut b = Busqueda::default();
        let p = b.escribir("a").unwrap();
        b.recibir(p.numero, muchas(0, 100, 500));
        let mas = b.mas_si_hace_falta(99).unwrap();
        let nueva = b.escribir("ab").unwrap();
        assert!(!b.recibir(mas.numero, muchas(100, 100, 500)), "eran de «a»");
        assert!(b.recibir(nueva.numero, muchas(0, 3, 3)));
        assert_eq!(b.cargadas(), 3, "no se pegaron a la búsqueda nueva");
    }

    #[test]
    fn repetir_trae_otra_vez_todo_lo_cargado() {
        let mut b = Busqueda::default();
        let p = b.escribir("a").unwrap();
        b.recibir(p.numero, muchas(0, 100, 900));
        let mas = b.mas_si_hace_falta(99).unwrap();
        b.recibir(mas.numero, muchas(100, 100, 900));
        assert_eq!(b.repetir().unwrap().pregunta.cuantos, 200);
    }
}
