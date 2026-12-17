//! Pruebas del estado de la búsqueda.

use flashfind_protocolo::Pagina;

use super::*;

fn pagina(nombres: &[&str]) -> Result<Respuesta, String> {
    let filas = nombres
        .iter()
        .map(|n| Fila { nombre: n.to_string(), carpeta: "C:\\".into(), es_carpeta: false, tamano: 1, modificado: 0 })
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

#[test]
fn con_mostrar_todo_la_caja_vacia_pide_todo_por_nombre() {
    let mut b = Busqueda::default();
    let p = b.mostrar_todo(true).expect("sin texto, pide todo");
    assert_eq!(p.pregunta.texto, "");
    assert_eq!(p.pregunta.orden, Orden::Nombre);
    assert!(b.recibir(p.numero, pagina(&["a.txt", "b.txt"])));
    assert_eq!(b.cargadas(), 2);
    let p = b.escribir("b").unwrap();
    assert_eq!(p.pregunta.orden, Orden::Relevancia, "al escribir, lo más parecido arriba");
    assert!(b.escribir("").is_some(), "al borrar vuelve a todo");
    assert!(b.mostrar_todo(true).is_none(), "igual que antes: nada que pedir");
    assert!(b.mostrar_todo(false).is_none(), "apagado no hay nada que preguntar");
    assert_eq!(b.resultado(), &Resultado::Vacio, "apagado, la caja vacía muestra las recientes");
}
