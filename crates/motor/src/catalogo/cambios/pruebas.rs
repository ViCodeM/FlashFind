//! La capa debe dar exactamente lo mismo que rearmar todo (salvo el total de
//! las carpetas, que se recalcula al rearmar). Se compara con cambios al
//! azar: altas, renombres, mudanzas, borrados de carpetas enteras.

use flashfind_dominio::{Cambio, ContextoTiempo, EntradaNueva, OpcionesBusqueda, leer_consulta};
use rustc_hash::FxHashMap;

use crate::{Catalogo, Direccion, Indice, Orden, Peticion, buscar};

const RAIZ: u64 = 5;
const DIA: i64 = 86_400;

/// Números al azar repetibles (xorshift), para que un fallo se pueda reproducir.
struct Azar(u64);

impl Azar {
    fn hasta(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn de<'a, T>(&mut self, opciones: &'a [T]) -> &'a T {
        &opciones[self.hasta(opciones.len())]
    }
}

/// Lo que hay de verdad en el disco simulado: clave → (padre, es carpeta).
struct Disco {
    vivos: FxHashMap<u64, (u64, bool)>,
    siguiente: u64,
    azar: Azar,
    historial: Vec<Cambio>,
}

impl Disco {
    fn nuevo(semilla: u64) -> Self {
        Self { vivos: FxHashMap::default(), siguiente: 100, azar: Azar(semilla), historial: Vec::new() }
    }

    fn claves(&self, solo_carpetas: bool) -> Vec<u64> {
        let mut claves: Vec<u64> =
            self.vivos.iter().filter(|(_, (_, carpeta))| !solo_carpetas || *carpeta).map(|(&c, _)| c).collect();
        claves.sort_unstable();
        claves
    }

    fn carpeta_al_azar(&mut self) -> u64 {
        let mut carpetas = self.claves(true);
        carpetas.push(RAIZ);
        *self.azar.de(&carpetas)
    }

    fn poner(&mut self, clave: u64, padre: u64, es_carpeta: bool) -> Cambio {
        self.vivos.insert(clave, (padre, es_carpeta));
        let prefijo = self.azar.de(&["a", "B", "b", "Ñu ", "informe ", "x.", "Informe-"]);
        let extension = if es_carpeta { "" } else { self.azar.de(&[".txt", ".PDF", "", ".rs"]) };
        Cambio::Poner(EntradaNueva {
            clave,
            clave_padre: padre,
            nombre: format!("{prefijo}{clave}{extension}"),
            es_carpeta,
            tamano: self.azar.hasta(1000) as u64,
            modificado: self.azar.hasta(40) as i64 * DIA,
        })
    }

    fn contiene(&self, carpeta: u64, mut clave: u64) -> bool {
        while clave != RAIZ {
            if clave == carpeta {
                return true;
            }
            clave = self.vivos[&clave].0;
        }
        false
    }

    /// Un cambio cualquiera de los que puede dar un disco real.
    fn cambio_al_azar(&mut self) -> Vec<Cambio> {
        let todos = self.claves(false);
        if todos.is_empty() || self.azar.hasta(4) == 0 {
            let (clave, padre, carpeta) = (self.siguiente, self.carpeta_al_azar(), self.azar.hasta(3) == 0);
            self.siguiente += 1;
            return vec![self.poner(clave, padre, carpeta)];
        }
        let clave = *self.azar.de(&todos);
        let (padre, carpeta) = self.vivos[&clave];
        match self.azar.hasta(4) {
            0 => vec![self.poner(clave, padre, carpeta)],
            1 => {
                let destino = self.carpeta_al_azar();
                if self.contiene(clave, destino) { Vec::new() } else { vec![self.poner(clave, destino, carpeta)] }
            }
            2 => self.borrar(clave),
            _ => vec![self.poner(clave, padre, carpeta)],
        }
    }

    /// A veces llega la baja de todo lo de adentro, a veces solo la de la carpeta.
    fn borrar(&mut self, clave: u64) -> Vec<Cambio> {
        let adentro: Vec<u64> = self.claves(false).into_iter().filter(|&c| self.contiene(clave, c)).collect();
        let avisa_todo = self.azar.hasta(2) == 0;
        adentro.iter().for_each(|c| {
            self.vivos.remove(c);
        });
        if avisa_todo { adentro.into_iter().map(Cambio::Quitar).collect() } else { vec![Cambio::Quitar(clave)] }
    }

    fn aplicar(&mut self, catalogo: &mut Catalogo, cambios: Vec<Cambio>) {
        for cambio in cambios {
            catalogo.aplicar(0, cambio.clone());
            self.historial.push(cambio);
        }
    }

    /// Lo que daría leer todo de cero.
    fn armado_de_cero(&self) -> Indice {
        let mut catalogo = Catalogo::nuevo('\\');
        catalogo.abrir_volumen("C:", RAIZ);
        self.historial.iter().for_each(|c| catalogo.aplicar(0, c.clone()));
        catalogo.armar()
    }
}

fn entradas(indice: &Indice) -> Vec<(String, bool, u64, i64)> {
    let mut todas: Vec<_> = indice
        .ids()
        .map(|id| {
            let fila = indice.fila(id);
            let tamano = if fila.es_carpeta { 0 } else { fila.tamano };
            (indice.ruta_completa(id), fila.es_carpeta, tamano, fila.modificado)
        })
        .collect();
    todas.sort();
    todas
}

fn busqueda(indice: &Indice, texto: &str, orden: Orden, direccion: Direccion, desde: usize) -> (usize, Vec<String>) {
    let consulta = leer_consulta(texto, ContextoTiempo { ahora: 40 * DIA, desfase_seg: 0 }).unwrap();
    let peticion =
        Peticion { consulta: &consulta, opciones: OpcionesBusqueda::default(), orden, direccion, desde, cuantos: 7 };
    let r = buscar(indice, &peticion).unwrap();
    (r.total, r.ids.iter().map(|&id| indice.ruta_completa(id)).collect())
}

fn comparar(vista: &Indice, de_cero: &Indice, momento: &str) {
    assert_eq!(vista.len(), de_cero.len(), "{momento}: cuántas hay");
    assert_eq!(entradas(vista), entradas(de_cero), "{momento}: qué hay");
    let ordenes = [Orden::Relevancia, Orden::Nombre, Orden::Ruta, Orden::Fecha];
    let direcciones = [Direccion::Ascendente, Direccion::Descendente];
    let textos = ["", "informe", "b1", "archivo:", "carpeta:", "*.txt", r"ruta:\b"];
    let casos = textos.into_iter().flat_map(|t| {
        ordenes.into_iter().flat_map(move |o| direcciones.into_iter().flat_map(move |d| [(t, o, d, 0), (t, o, d, 5)]))
    });
    for (texto, orden, direccion, desde) in casos {
        let que = format!("{momento}: «{texto}» {orden:?} {direccion:?} desde {desde}");
        let a = busqueda(vista, texto, orden, direccion, desde);
        assert_eq!(a, busqueda(de_cero, texto, orden, direccion, desde), "{que}");
    }
    // El total de las carpetas se pone al día al rearmar: se compara solo con archivos.
    for direccion in [Direccion::Ascendente, Direccion::Descendente] {
        let (a, b) = (
            busqueda(vista, "archivo:", Orden::Tamano, direccion, 2),
            busqueda(de_cero, "archivo:", Orden::Tamano, direccion, 2),
        );
        assert_eq!(a, b, "{momento}: por tamaño {direccion:?}");
    }
}

#[test]
fn la_capa_da_lo_mismo_que_rearmar_todo() {
    for semilla in [7, 1234, 99_991] {
        let mut disco = Disco::nuevo(semilla);
        let mut catalogo = Catalogo::nuevo('\\');
        catalogo.abrir_volumen("C:", RAIZ);
        for _ in 0..150 {
            let cambios = disco.cambio_al_azar();
            disco.aplicar(&mut catalogo, cambios);
        }
        catalogo.armar();
        for lote in 0..40 {
            for _ in 0..1 + lote % 6 {
                let cambios = disco.cambio_al_azar();
                disco.aplicar(&mut catalogo, cambios);
            }
            let vista = catalogo.actualizar();
            comparar(&vista, &disco.armado_de_cero(), &format!("semilla {semilla}, lote {lote}"));
            if lote % 15 == 14 {
                comparar(&catalogo.armar(), &disco.armado_de_cero(), &format!("semilla {semilla}, rearmado {lote}"));
            }
        }
    }
}

fn catalogo_con_base() -> (Catalogo, Disco) {
    let mut disco = Disco::nuevo(42);
    let mut catalogo = Catalogo::nuevo('\\');
    catalogo.abrir_volumen("C:", RAIZ);
    let cambios = vec![
        disco.poner(10, RAIZ, true),
        disco.poner(11, 10, true),
        disco.poner(12, 11, false),
        disco.poner(13, RAIZ, false),
    ];
    disco.aplicar(&mut catalogo, cambios);
    catalogo.armar();
    (catalogo, disco)
}

#[test]
fn solo_lo_que_cambio_va_a_la_capa() {
    let (mut catalogo, mut disco) = catalogo_con_base();
    let cambio = vec![disco.poner(13, RAIZ, false)];
    disco.aplicar(&mut catalogo, cambio);
    assert_eq!(catalogo.actualizar().cambios_encima(), 2, "una tapada y una nueva");

    // Cambiar solo la fecha de una carpeta no mueve lo que tiene adentro.
    let (padre, nombre) = (RAIZ, catalogo.volumenes[0].ver(catalogo.base.as_deref(), 10).unwrap().nombre.to_string());
    let Cambio::Poner(mut misma) = disco.poner(10, padre, true) else { unreachable!() };
    misma.nombre = nombre;
    disco.aplicar(&mut catalogo, vec![Cambio::Poner(misma)]);
    assert_eq!(catalogo.actualizar().cambios_encima(), 4);

    // Renombrarla sí: todo lo de adentro cambia de ruta.
    let renombre = vec![disco.poner(10, RAIZ, true)];
    disco.aplicar(&mut catalogo, renombre);
    let vista = catalogo.actualizar();
    assert_eq!(vista.cambios_encima(), 8);
    comparar(&vista, &disco.armado_de_cero(), "renombre");

    // Lo mismo tocado mil veces no hace crecer la lista.
    for _ in 0..1000 {
        let cambio = vec![disco.poner(12, 11, false)];
        disco.aplicar(&mut catalogo, cambio);
    }
    catalogo.actualizar();
    assert!(catalogo.tocados.len() <= 4, "quedaron {}", catalogo.tocados.len());
}

#[test]
fn rearmar_deja_la_capa_vacia_y_releer_un_volumen_obliga_a_rearmar() {
    let (mut catalogo, mut disco) = catalogo_con_base();
    let cambio = vec![disco.poner(20, 10, false)];
    disco.aplicar(&mut catalogo, cambio);
    assert_eq!(catalogo.armar().cambios_encima(), 0);

    catalogo.abrir_volumen("D:", RAIZ);
    let vista = catalogo.actualizar();
    assert_eq!(vista.cambios_encima(), 0, "sin base que sirva, se armó entera");
    assert!(entradas(&vista).iter().any(|(ruta, ..)| ruta == "D:"));
}
