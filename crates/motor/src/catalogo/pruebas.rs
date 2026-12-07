use super::*;
use flashfind_dominio::EntradaNueva;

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

/// Una sola copia: tras armar, lo de cada volumen vive en la base y el
/// catálogo solo guarda sus ids (nada de nombres ni registros por entrada).
#[test]
fn tras_armar_no_queda_otra_copia() {
    let (mut c, v) = catalogo();
    c.armar();
    let volumen = &c.volumenes[v];
    assert!(volumen.cambios.is_empty(), "los cambios quedaron dentro de la base");
    assert_eq!(volumen.por_clave.len(), c.entradas(v));
    // Un cambio después vive aparte hasta el siguiente armado, y se ve.
    c.aplicar(v, e(30, 20, "main.rs", false, 900));
    assert_eq!(c.volumenes[v].cambios.len(), 1);
    assert_eq!(c.actualizar().fila(0).tamano, 101, "la carpeta conserva su total hasta rearmar");
    assert_eq!(c.armar().fila(0).tamano, 901);
    assert!(c.volumenes[v].cambios.is_empty());
}

#[test]
fn borrar_y_volver_a_crear_cuenta_una_vez() {
    let (mut c, v) = catalogo();
    c.armar();
    c.aplicar(v, Cambio::Quitar(40));
    c.aplicar(v, e(40, 5, "a.txt", false, 1));
    assert_eq!(c.entradas(v), 4);
    assert_eq!(c.claves(v).filter(|&k| k == 40).count(), 1);
    assert_eq!(rutas(&c.armar()), ["C:", r"C:\a.txt", r"C:\Dev", r"C:\Dev\src", r"C:\Dev\src\main.rs"]);
}

fn todas(indice: &Indice) -> Vec<String> {
    indice.ids().map(|id| indice.ruta_completa(id)).collect()
}

#[test]
fn lo_excluido_no_entra_ni_al_armar_ni_en_la_capa() {
    let (mut c, v) = catalogo();
    c.excluir(&[r"c:\DEV\src\".to_string()]);
    assert_eq!(rutas(&c.armar()), ["C:", r"C:\a.txt", r"C:\Dev"]);
    // Lo que se crea dentro (y la carpeta misma, si cambia su fecha) tampoco se ve.
    c.aplicar(v, e(50, 20, "nuevo.rs", false, 1));
    c.aplicar(v, e(20, 10, "src", true, 0));
    c.aplicar(v, e(60, 10, "otro.txt", false, 1));
    assert_eq!(todas(&c.actualizar()), ["C:", r"C:\a.txt", r"C:\Dev", r"C:\Dev\otro.txt"]);
}

#[test]
fn sin_excluidas_se_ve_todo_incluido_windows() {
    let mut c = Catalogo::nuevo('\\');
    let v = c.abrir_volumen("C:", 5);
    c.aplicar(v, e(10, 5, "Windows", true, 0));
    c.aplicar(v, e(11, 10, "notepad.exe", false, 1));
    assert_eq!(rutas(&c.armar()), ["C:", r"C:\Windows", r"C:\Windows\notepad.exe"]);
}

/// C: con lo de siempre y una USB E: con un archivo.
fn con_usb() -> (Catalogo, VolumenId, VolumenId) {
    let (mut c, v) = catalogo();
    let usb = c.abrir_volumen("E:", 5);
    c.aplicar(usb, e(80, 5, "fotos.jpg", false, 9));
    (c, v, usb)
}

#[test]
fn una_unidad_quitada_sale_y_las_demas_quedan_igual() {
    let (mut c, v, usb) = con_usb();
    c.armar();
    c.quitar(usb);
    c.aplicar(usb, e(81, 5, "tarde.jpg", false, 1));
    assert_eq!(todas(&c.actualizar()), ["C:", r"C:\a.txt", r"C:\Dev", r"C:\Dev\src", r"C:\Dev\src\main.rs"]);
    // La capa sigue sirviendo para C: después de quitar E:.
    c.aplicar(v, e(90, 5, "b.txt", false, 1));
    assert!(todas(&c.actualizar()).contains(&r"C:\b.txt".to_string()));
    assert_eq!(c.volumen_de("e:"), Some(usb));
}

#[test]
fn una_unidad_que_vuelve_ocupa_su_lugar() {
    let (mut c, _, usb) = con_usb();
    c.armar();
    c.quitar(usb);
    c.armar();
    let mut otra = Catalogo::nuevo('\\');
    let w = otra.abrir_volumen("E:", 5);
    otra.aplicar(w, e(82, 5, "nueva.txt", false, 1));
    c.reemplazar(usb, Lectura(otra.volumenes.remove(w)));
    assert!(todas(&c.armar()).ends_with(&["E:".to_string(), r"E:\nueva.txt".to_string()]));
}

#[test]
fn una_unidad_quitada_no_se_guarda() {
    let (mut c, _, usb) = con_usb();
    c.quitar(usb);
    let leido = Catalogo::leer_guardado(&mut guardado(&c).as_slice()).unwrap();
    assert_eq!(leido.volumenes.len(), 1);
    assert_eq!(leido.volumenes[0].raiz(), "C:");
}
