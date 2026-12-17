//! `texto:` (o `tx:`): busca dentro de los archivos. El índice da los
//! candidatos (los que se saben leer y cumplen lo demás de la consulta) y
//! aquí se abren, con los permisos de quien busca, en varios hilos. Se
//! revisa página por página: los hallados se muestran mientras se busca, y
//! un pedido nuevo (se siguió escribiendo) deja lo anterior a medias.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use flashfind_dentro::{Buscado, Lectura};
use flashfind_protocolo::{FILAS_POR_PAGINA_MAXIMO, Fila, Pagina, Pregunta, Respuesta};

use super::estado::ruta_de;

/// Lo más que se revisa por búsqueda: más que eso, mejor afinar la consulta.
pub const TOPE_CANDIDATOS: u64 = 20_000;

/// Lo más grande que se abre de un archivo.
const TOPE_POR_ARCHIVO: u64 = 64 * 1024 * 1024;

/// Cada cuánto se muestran los hallados mientras sigue buscando.
const CADA: Duration = Duration::from_millis(250);

/// Cómo va la búsqueda dentro de los archivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Avance {
    pub revisados: u64,
    /// Cuántos hay que revisar (sin pasar del tope).
    pub candidatos: u64,
    pub terminado: bool,
    /// Había más candidatos que el tope: solo se revisaron los primeros.
    pub recortado: bool,
}

/// Lo que ya se encontró, para dar las páginas siguientes sin volver a buscar.
pub struct Hallado {
    clave: Pregunta,
    filas: Vec<Fila>,
    avance: Avance,
    microsegundos: u64,
}

/// Lo que necesita la búsqueda de afuera: preguntar al servicio, saber si
/// ya llegó otro pedido y avisar lo que va saliendo.
pub trait Entorno {
    fn preguntar(&mut self, pregunta: &Pregunta) -> Result<Respuesta, String>;
    /// `true` si ya llegó otro pedido: lo de ahora ya no importa.
    fn otro_pedido(&mut self) -> bool;
    fn mostrar(&mut self, respuesta: Result<Respuesta, String>, avance: Avance);
}

/// Lo que va al índice: lo demás de la consulta, solo archivos que se saben leer.
pub fn consulta_de_candidatos(resto: &str) -> String {
    let leibles = format!("archivo: ext:{}", flashfind_dentro::extensiones_para_consulta());
    if resto.trim().is_empty() { leibles } else { format!("{} {leibles}", resto.trim()) }
}

/// Atiende un pedido con `texto:`. `guardado` es lo de la búsqueda anterior.
pub fn atender(pregunta: &Pregunta, resto: &str, texto: &str, guardado: &mut Option<Hallado>, e: &mut dyn Entorno) {
    let Some(buscado) = Buscado::nuevo(texto, pregunta.distinguir_mayusculas) else { return };
    let clave = Pregunta { desde: 0, cuantos: 0, ahora: 0, desfase_seg: 0, ..pregunta.clone() };
    // La misma búsqueda (bajar por la lista, o el índice cambió): lo ya hallado.
    if let Some(h) = guardado.as_ref().filter(|h| h.clave == clave) {
        e.mostrar(Ok(pagina(&h.filas, h.microsegundos)), h.avance);
        return;
    }
    *guardado = None;
    let inicio = Instant::now();
    let mut ultima_vez = inicio;
    let mut filas = Vec::new();
    let mut avance = Avance::default();
    let mut base = Pregunta {
        texto: consulta_de_candidatos(resto),
        desde: 0,
        cuantos: FILAS_POR_PAGINA_MAXIMO,
        ..pregunta.clone()
    };
    loop {
        let candidatos = match e.preguntar(&base) {
            Ok(Respuesta::Pagina(p)) => p,
            otra => return e.mostrar(otra, avance),
        };
        if avance.revisados == 0 {
            avance.candidatos = candidatos.total.min(TOPE_CANDIDATOS);
            avance.recortado = candidatos.total > TOPE_CANDIDATOS;
        }
        let faltan = avance.candidatos.saturating_sub(avance.revisados);
        let cuantos = (candidatos.filas.len() as u64).min(faltan) as usize;
        let Some(hallados) = revisar(&candidatos.filas[..cuantos], &buscado, e) else { return };
        filas.extend(hallados);
        avance.revisados += cuantos as u64;
        let microsegundos = inicio.elapsed().as_micros() as u64;
        if cuantos == 0 || avance.revisados >= avance.candidatos {
            avance.terminado = true;
            e.mostrar(Ok(pagina(&filas, microsegundos)), avance);
            *guardado = Some(Hallado { clave, filas, avance, microsegundos });
            return;
        }
        if ultima_vez.elapsed() >= CADA {
            ultima_vez = Instant::now();
            e.mostrar(Ok(pagina(&filas, microsegundos)), avance);
        }
        if e.otro_pedido() {
            return;
        }
        base.desde = avance.revisados as u32;
    }
}

/// Todo lo hallado hasta ahora (se muestra entero: la lista ya lo tiene todo).
fn pagina(filas: &[Fila], microsegundos: u64) -> Respuesta {
    Respuesta::Pagina(Pagina { total: filas.len() as u64, entradas: 0, filas: filas.to_vec(), microsegundos })
}

/// Abre los archivos en varios hilos y deja los que lo contienen, en el
/// mismo orden. `None` si mientras tanto llegó otro pedido.
fn revisar(filas: &[Fila], buscado: &Buscado, e: &mut dyn Entorno) -> Option<Vec<Fila>> {
    let hilos = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    let parar = AtomicBool::new(false);
    let pedazo = filas.len().div_ceil(hilos).max(1);
    let resultados = std::thread::scope(|s| {
        let trabajos: Vec<_> = filas
            .chunks(pedazo)
            .map(|parte| {
                let parar = &parar;
                s.spawn(move || {
                    let mut si = Vec::new();
                    for fila in parte {
                        if parar.load(Ordering::Relaxed) {
                            break;
                        }
                        let hallado = crate::sistema::fallos::atrapar(|| {
                            flashfind_dentro::buscar(&ruta_de(fila), buscado, TOPE_POR_ARCHIVO)
                        });
                        if hallado == Some(Lectura::Esta) {
                            si.push(fila.clone());
                        }
                    }
                    si
                })
            })
            .collect();
        while !trabajos.iter().all(std::thread::ScopedJoinHandle::is_finished) {
            if e.otro_pedido() {
                parar.store(true, Ordering::Relaxed);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        trabajos.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    (!parar.load(Ordering::Relaxed)).then_some(resultados)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un servicio de mentira: da las filas de a `pagina` y anota lo preguntado.
    struct Prueba {
        filas: Vec<Fila>,
        pagina: usize,
        preguntado: Vec<String>,
        mostrado: Vec<(u64, Avance)>,
    }

    impl Entorno for Prueba {
        fn preguntar(&mut self, p: &Pregunta) -> Result<Respuesta, String> {
            self.preguntado.push(p.texto.clone());
            let desde = (p.desde as usize).min(self.filas.len());
            let hasta = (desde + self.pagina).min(self.filas.len());
            let filas = self.filas[desde..hasta].to_vec();
            Ok(Respuesta::Pagina(Pagina { total: self.filas.len() as u64, entradas: 0, filas, microsegundos: 1 }))
        }

        fn otro_pedido(&mut self) -> bool {
            false
        }

        fn mostrar(&mut self, r: Result<Respuesta, String>, a: Avance) {
            let Ok(Respuesta::Pagina(p)) = r else { panic!("esperaba una página") };
            self.mostrado.push((p.total, a));
        }
    }

    fn pregunta(texto: &str) -> Pregunta {
        Pregunta {
            texto: texto.into(),
            distinguir_mayusculas: false,
            palabra_completa: false,
            orden: flashfind_protocolo::Orden::Relevancia,
            direccion: flashfind_protocolo::Direccion::Ascendente,
            desde: 0,
            cuantos: 100,
            ahora: 0,
            desfase_seg: 0,
        }
    }

    #[test]
    fn encuentra_por_paginas_y_la_segunda_vez_no_vuelve_a_buscar() {
        let dir = tempfile::tempdir().unwrap();
        let mut filas = Vec::new();
        for i in 0..5 {
            let nombre = format!("nota{i}.txt");
            let texto = if i % 2 == 0 { "Pago de ENERO" } else { "otra cosa" };
            std::fs::write(dir.path().join(&nombre), texto).unwrap();
            let carpeta = dir.path().to_string_lossy().into_owned();
            filas.push(Fila { nombre, carpeta, es_carpeta: false, tamano: 10, modificado: 0 });
        }
        let mut e = Prueba { filas, pagina: 2, preguntado: Vec::new(), mostrado: Vec::new() };
        let mut guardado = None;
        let p = pregunta("notas tx:enero");
        atender(&p, "notas", "pago de enero", &mut guardado, &mut e);
        let (total, avance) = *e.mostrado.last().unwrap();
        assert_eq!(total, 3, "nota0, nota2 y nota4");
        assert!(avance.terminado && !avance.recortado);
        assert_eq!((avance.revisados, avance.candidatos), (5, 5));
        assert_eq!(e.preguntado.len(), 3, "tres páginas de a dos");
        assert!(e.preguntado[0].starts_with("notas archivo: ext:txt;"));

        // Bajar por la lista o el índice al día: lo ya hallado, sin preguntar.
        atender(&Pregunta { desde: 100, ..p }, "notas", "pago de enero", &mut guardado, &mut e);
        assert_eq!(e.preguntado.len(), 3);
        assert_eq!(e.mostrado.last().unwrap().0, 3);
    }

    #[test]
    fn sin_nada_mas_busca_en_todos_los_que_sabe_leer() {
        assert!(consulta_de_candidatos("  ").starts_with("archivo: ext:txt;"));
        assert!(consulta_de_candidatos("ext:docx").starts_with("ext:docx archivo: ext:"));
    }
}
