//! Lo que la barra sabe de la búsqueda en curso, sin nada de pantalla: el
//! texto, las opciones, los resultados y cuál está elegido. Cada pedido lleva
//! un número; una respuesta vieja (de algo que ya se borró al escribir) se
//! descarta para que nunca pise a una nueva.

use chrono::Local;
use flashfind_protocolo::{Direccion, Fila, Orden, Pregunta, Respuesta};

use super::dentro::Avance;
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
    /// Con `texto:`: cómo va la búsqueda dentro de los archivos.
    avance: Option<Avance>,
    /// Sin nada escrito se muestran todos los archivos (la ventana completa,
    /// si así se eligió), ordenados por nombre.
    todo_si_vacio: bool,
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
            avance: None,
            todo_si_vacio: false,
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

    /// Sin nada escrito: todos los archivos (`true`) o nada. Si cambió y no
    /// hay nada escrito, se pregunta de nuevo.
    pub fn mostrar_todo(&mut self, todo: bool) -> Option<Pedido> {
        if todo == self.todo_si_vacio {
            return None;
        }
        self.todo_si_vacio = todo;
        if !self.consulta().is_empty() {
            return None;
        }
        self.seleccion = 0;
        self.pedir()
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

    /// Con `texto:`: cómo va la búsqueda dentro de los archivos.
    pub fn avance(&self) -> Option<Avance> {
        self.avance
    }

    /// Guarda una respuesta y cómo va la búsqueda dentro de los archivos.
    pub fn recibir_con_avance(
        &mut self,
        numero: u64,
        respuesta: Result<Respuesta, String>,
        avance: Option<Avance>,
    ) -> bool {
        let guardada = self.recibir(numero, respuesta);
        if guardada {
            self.avance = avance;
        }
        guardada
    }

    /// Guarda una respuesta. `false` si era de un pedido viejo y se descartó.
    pub fn recibir(&mut self, numero: u64, respuesta: Result<Respuesta, String>) -> bool {
        if numero != self.ultimo || (self.consulta().is_empty() && !self.todo_si_vacio) {
            return false;
        }
        let mas = std::mem::take(&mut self.pidiendo_mas);
        let resultado = match respuesta {
            Ok(Respuesta::Pagina(p)) if mas => {
                let mut filas = self.quitar_filas();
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

    /// Las filas ya cargadas, para agregarles las siguientes.
    fn quitar_filas(&mut self) -> Vec<Fila> {
        match self.resultado.take() {
            Some(Resultado::Filas { filas, .. }) => filas,
            _ => Vec::new(),
        }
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
        self.avance = None;
        self.pidiendo_mas = false;
        if self.consulta().is_empty() && !self.todo_si_vacio {
            self.resultado = None;
            return None;
        }
        Some(Pedido { numero: self.ultimo, pregunta: self.pregunta(0, cuantas) })
    }

    fn pregunta(&self, desde: u32, cuantos: u32) -> Pregunta {
        let ahora = Local::now();
        let texto = self.consulta();
        // Sin texto no hay nada «más parecido»: todo, por nombre.
        let orden = if texto.is_empty() && self.orden == Orden::Relevancia { Orden::Nombre } else { self.orden };
        Pregunta {
            texto,
            distinguir_mayusculas: self.distinguir_mayusculas,
            palabra_completa: self.palabra_completa,
            orden,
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
mod pruebas;
