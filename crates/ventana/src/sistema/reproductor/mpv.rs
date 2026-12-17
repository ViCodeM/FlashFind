//! El motor principal: mpv, que trae ffmpeg dentro y abre prácticamente
//! cualquier video (FLV, RMVB, HEVC, AV1, VP9, AC3, DTS…) con su sonido.
//! Va junto al programa, en `mpv\mpv.exe`, como programa aparte: se abre
//! uno por video, dibuja dentro del hueco del panel (`--wid`) y se maneja
//! por su tubería de órdenes (JSON, una línea por orden).
//!
//! Dos conexiones a la tubería: por una se mandan órdenes (y se leen sus
//! respuestas), por la otra llegan los cambios (tiempo, pausa, final).
//! Si FlashFind se cierra de golpe, Windows cierra mpv con él (trabajo
//! con «matar al cerrar»).

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};

use super::{Arranque, Grande, Lugar, Motor, hueco};

/// Sin consola ni ventana propia: mpv solo dibuja dentro del hueco.
const SIN_CONSOLA: u32 = 0x0800_0000;
/// Lo más que se espera a que mpv abra su tubería. Holgado: la primera
/// vez Windows puede revisar mpv.exe (130 MB) antes de dejarlo arrancar.
const ESPERA_TUBERIA: Duration = Duration::from_secs(20);

/// `mpv\mpv.exe` junto al programa, si está.
pub fn programa() -> Option<&'static Path> {
    static RUTA: OnceLock<Option<PathBuf>> = OnceLock::new();
    RUTA.get_or_init(|| {
        let ruta = std::env::current_exe().ok()?.parent()?.join("mpv").join("mpv.exe");
        ruta.is_file().then_some(ruta)
    })
    .as_deref()
}

/// Lo que mpv va contando por la tubería.
#[derive(Default)]
struct Estado {
    posicion: Option<f64>,
    duracion: Option<f64>,
    pausado: bool,
    /// Está parado en el último cuadro.
    al_final: bool,
    /// Acaba de llegar al final; se avisa una sola vez.
    termino: bool,
    fallo: bool,
}

/// Dónde se ve el video.
#[derive(Debug, Clone, Copy)]
enum Destino {
    /// Dentro del hueco del panel, sin controles propios.
    Hueco(HWND),
    /// En su propia ventana a pantalla completa, con los controles de mpv,
    /// desde ese segundo. Esc la cierra.
    Grande { desde: f64, repetir: bool },
}

pub struct Mpv {
    proceso: Child,
    /// `None` a pantalla completa: ahí mpv tiene su propia ventana.
    hueco: Option<HWND>,
    ruta: PathBuf,
    ordenes: Sender<Value>,
    estado: Arc<Mutex<Estado>>,
}

impl Mpv {
    pub fn abrir(padre: HWND, lugar: Lugar, ruta: &Path, a: &Arranque) -> Option<Self> {
        programa()?;
        let hueco = hueco::crear(padre, lugar)?;
        let mpv = Self::lanzar(Destino::Hueco(hueco), ruta, a);
        if mpv.is_none() {
            hueco::cerrar(hueco);
        }
        mpv
    }

    fn lanzar(destino: Destino, ruta: &Path, a: &Arranque) -> Option<Self> {
        static CUENTA: AtomicU64 = AtomicU64::new(0);
        let tuberia =
            format!(r"\\.\pipe\flashfind-mpv-{}-{}", std::process::id(), CUENTA.fetch_add(1, Ordering::Relaxed));
        let proceso = Command::new(programa()?)
            .args(opciones(destino, &tuberia, a))
            .arg("--")
            .arg(ruta)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(SIN_CONSOLA)
            .spawn()
            .ok()?;
        atar_a_flashfind(&proceso);
        let estado = Arc::new(Mutex::new(Estado { pausado: !a.arrancar, ..Default::default() }));
        let (ordenes, recibidas) = channel();
        let compartido = estado.clone();
        let hilo =
            thread::Builder::new().name("mpv".into()).spawn(move || conversar(&tuberia, &recibidas, &compartido));
        if hilo.is_err() {
            estado_de(&estado).fallo = true;
        }
        let hueco = match destino {
            Destino::Hueco(h) => Some(h),
            Destino::Grande { .. } => None,
        };
        Some(Self { proceso, hueco, ruta: ruta.to_path_buf(), ordenes, estado })
    }

    fn mandar(&self, orden: Value) {
        let _ = self.ordenes.send(orden);
    }

    fn estado(&self) -> MutexGuard<'_, Estado> {
        estado_de(&self.estado)
    }
}

impl Motor for Mpv {
    fn mover(&self, lugar: Lugar) {
        if let Some(h) = self.hueco {
            hueco::mover(h, lugar);
        }
    }

    fn mostrar(&self, visible: bool) {
        if let Some(h) = self.hueco {
            hueco::mostrar(h, visible);
        }
    }

    fn sonando(&self) -> bool {
        let e = self.estado();
        !e.pausado && !e.al_final && !e.fallo
    }

    fn termino(&self) -> bool {
        std::mem::take(&mut self.estado().termino)
    }

    /// Desde el final vuelve a empezar.
    fn reproducir(&self) {
        let al_final = {
            let mut e = self.estado();
            e.pausado = false;
            std::mem::take(&mut e.al_final)
        };
        if al_final {
            self.mandar(json!(["seek", 0, "absolute"]));
        }
        self.mandar(json!(["set_property", "pause", false]));
    }

    fn pausar(&self) {
        self.estado().pausado = true;
        self.mandar(json!(["set_property", "pause", true]));
    }

    fn posicion(&self) -> Option<Duration> {
        self.estado().posicion.and_then(a_duracion)
    }

    fn duracion(&self) -> Option<Duration> {
        self.estado().duracion.and_then(a_duracion)
    }

    fn ir_a(&self, momento: Duration) {
        let segundos = momento.as_secs_f64();
        {
            let mut e = self.estado();
            e.posicion = Some(segundos);
            e.al_final = false;
        }
        self.mandar(json!(["seek", segundos, "absolute+exact"]));
    }

    fn silenciar(&self, mudo: bool) {
        self.mandar(json!(["set_property", "mute", mudo]));
    }

    fn volumen(&self, volumen: u8) {
        self.mandar(json!(["set_property", "volume", volumen]));
    }

    fn fallo(&self) -> bool {
        self.estado().fallo
    }

    fn pantalla_completa(&self, a: &Arranque, repetir: bool) -> Option<Box<dyn Grande>> {
        let desde = self.estado().posicion.unwrap_or(0.);
        let grande = Self::lanzar(Destino::Grande { desde, repetir }, &self.ruta, a)?;
        // Esc cierra la pantalla completa (sin esto, solo la achica).
        grande.mandar(json!(["keybind", "ESC", "quit"]));
        Some(Box::new(grande))
    }
}

impl Grande for Mpv {
    fn cerrado(&mut self) -> bool {
        !matches!(self.proceso.try_wait(), Ok(None))
    }

    fn posicion(&self) -> Option<Duration> {
        self.estado().posicion.and_then(a_duracion)
    }
}

impl Drop for Mpv {
    /// Se cierra de una vez: no guarda nada (`--no-config`). La tubería se
    /// cae con él y sus dos hilos terminan solos. Con un video de la red,
    /// mpv puede tardar en irse (Windows cancela lo que estaba leyendo):
    /// se espera en otro hilo para no trabar la ventana, y el hueco se
    /// cierra cuando mpv ya no está adentro.
    fn drop(&mut self) {
        let _ = self.proceso.kill();
        let Some(hueco) = self.hueco else {
            let _ = self.proceso.wait();
            return;
        };
        hueco::mostrar(hueco, false);
        let Some(proceso) = clonar(&self.proceso) else {
            let _ = self.proceso.wait();
            hueco::cerrar(hueco);
            return;
        };
        let crudo = hueco.0 as isize;
        let espera = thread::Builder::new().name("mpv-cierre".into()).spawn(move || {
            proceso.esperar();
            hueco::cerrar_desde_otro_hilo(HWND(crudo as _));
        });
        if espera.is_err() {
            let _ = self.proceso.wait();
            hueco::cerrar(hueco);
        }
    }
}

/// Un identificador del proceso para esperarlo desde otro hilo.
struct Esperable(std::os::windows::io::OwnedHandle);

impl Esperable {
    fn esperar(&self) {
        use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
        // SAFETY: el identificador es nuestro (duplicado) y vive lo que dure `self`.
        unsafe {
            WaitForSingleObject(HANDLE(self.0.as_raw_handle()), INFINITE);
        }
    }
}

fn clonar(proceso: &Child) -> Option<Esperable> {
    use std::os::windows::io::{AsHandle, BorrowedHandle};
    let prestado: BorrowedHandle<'_> = proceso.as_handle();
    prestado.try_clone_to_owned().ok().map(Esperable)
}

/// En el panel, sin teclas, menús ni mensajes de mpv: los controles son
/// los del panel. A pantalla completa, con los controles de mpv.
fn opciones(destino: Destino, tuberia: &str, a: &Arranque) -> Vec<String> {
    let si_no = |v: bool| if v { "yes" } else { "no" };
    let mut lista: Vec<String> = [
        "--no-config",
        "--keep-open=always",
        "--idle=no",
        "--force-window=yes",
        "--terminal=no",
        "--msg-level=all=no",
        "--ytdl=no",
        "--load-scripts=no",
        // De un audio se ve su portada, si la trae.
        "--audio-display=embedded-first",
        "--hwdec=auto-safe",
        "--volume-max=100",
    ]
    .map(String::from)
    .into();
    match destino {
        Destino::Hueco(hueco) => {
            lista.extend(
                [
                    "--osc=no",
                    "--osd-level=0",
                    "--no-input-default-bindings",
                    "--input-vo-keyboard=no",
                    "--input-media-keys=no",
                    "--cursor-autohide=no",
                    "--focus-on=never",
                ]
                .map(String::from),
            );
            lista.push(format!("--wid={}", hueco.0 as isize));
        }
        Destino::Grande { desde, repetir } => lista.extend([
            "--fs".into(),
            "--title=${filename} - FlashFind".into(),
            format!("--start={desde:.3}"),
            format!("--loop-file={}", if repetir { "inf" } else { "no" }),
        ]),
    }
    lista.extend([
        format!("--input-ipc-server={tuberia}"),
        format!("--pause={}", si_no(!a.arrancar)),
        format!("--mute={}", si_no(a.mudo)),
        format!("--volume={}", a.volumen),
    ]);
    lista
}

/// Que Windows cierre mpv si FlashFind se cierra (aunque sea de golpe).
fn atar_a_flashfind(proceso: &Child) {
    struct Trabajo(HANDLE);
    // SAFETY: el identificador del trabajo no cambia y vive lo que el programa.
    unsafe impl Send for Trabajo {}
    // SAFETY: igual que arriba; solo se lee.
    unsafe impl Sync for Trabajo {}
    static TRABAJO: OnceLock<Option<Trabajo>> = OnceLock::new();
    let trabajo = TRABAJO.get_or_init(|| {
        // SAFETY: un trabajo sin nombre; se suelta al cerrar el programa.
        unsafe {
            let trabajo = CreateJobObjectW(None, None).ok()?;
            let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                trabajo,
                JobObjectExtendedLimitInformation,
                (&raw const limites).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            Some(Trabajo(trabajo))
        }
    });
    if let Some(Trabajo(trabajo)) = trabajo {
        // SAFETY: el proceso está vivo: se acaba de abrir.
        unsafe {
            let _ = AssignProcessToJobObject(*trabajo, HANDLE(proceso.as_raw_handle()));
        }
    }
}

/// El hilo de las órdenes: se conecta, abre la escucha y manda lo que pida
/// la pantalla, leyendo cada respuesta (si no, la tubería se llena).
fn conversar(tuberia: &str, ordenes: &Receiver<Value>, estado: &Arc<Mutex<Estado>>) {
    let conexiones = conectar(tuberia).and_then(|o| Some((o, conectar(tuberia)?)));
    let Some((orden, escucha)) = conexiones else {
        estado_de(estado).fallo = true;
        return;
    };
    let compartido = estado.clone();
    if thread::Builder::new().name("mpv-escucha".into()).spawn(move || escuchar(escucha, &compartido)).is_err() {
        estado_de(estado).fallo = true;
        return;
    }
    let Ok(lectura) = orden.try_clone() else { return };
    let mut respuestas = BufReader::new(lectura);
    let mut orden = orden;
    let mut linea = String::new();
    let mut mandar = |o: Value| -> bool {
        linea.clear();
        writeln!(orden, "{}", json!({ "command": o })).is_ok() && respuestas.read_line(&mut linea).is_ok_and(|n| n > 0)
    };
    // Por aquí solo respuestas: los avisos llegan por la escucha.
    if !mandar(json!(["disable_event", "all"])) {
        return;
    }
    for o in ordenes {
        if !mandar(o) {
            return;
        }
    }
}

/// Lee los cambios que mpv avisa hasta que se cierra.
fn escuchar(escucha: File, estado: &Arc<Mutex<Estado>>) {
    let Ok(lectura) = escucha.try_clone() else { return };
    let mut escucha = escucha;
    for (n, propiedad) in ["time-pos", "duration", "pause", "eof-reached"].into_iter().enumerate() {
        if writeln!(escucha, "{}", json!({ "command": ["observe_property", n + 1, propiedad] })).is_err() {
            return;
        }
    }
    for linea in BufReader::new(lectura).lines() {
        let Ok(linea) = linea else { break };
        if let Ok(aviso) = serde_json::from_str::<Value>(&linea) {
            aplicar(&aviso, &mut estado_de(estado));
        }
    }
    // Se cerró sin llegar a saber cuánto dura: no pudo abrir el video.
    let mut e = estado_de(estado);
    if e.duracion.is_none() {
        e.fallo = true;
    }
}

/// Un aviso de mpv sobre el estado.
fn aplicar(aviso: &Value, e: &mut Estado) {
    let dato = &aviso["data"];
    match (aviso["event"].as_str(), aviso["name"].as_str()) {
        (Some("property-change"), Some("time-pos")) => e.posicion = dato.as_f64().or(e.posicion),
        (Some("property-change"), Some("duration")) => e.duracion = dato.as_f64().filter(|d| *d > 0.),
        (Some("property-change"), Some("pause")) => e.pausado = dato.as_bool().unwrap_or(e.pausado),
        (Some("property-change"), Some("eof-reached")) => {
            let al_final = dato.as_bool().unwrap_or(false);
            e.termino |= al_final && !e.al_final;
            e.al_final = al_final;
        }
        (Some("end-file"), _) if aviso["reason"].as_str() == Some("error") => e.fallo = true,
        _ => {}
    }
}

/// mpv tarda un momento en abrir su tubería al arrancar.
fn conectar(tuberia: &str) -> Option<File> {
    let desde = Instant::now();
    loop {
        match OpenOptions::new().read(true).write(true).open(tuberia) {
            Ok(f) => return Some(f),
            Err(_) if desde.elapsed() < ESPERA_TUBERIA => thread::sleep(Duration::from_millis(20)),
            Err(_) => return None,
        }
    }
}

fn estado_de(estado: &Mutex<Estado>) -> MutexGuard<'_, Estado> {
    estado.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn a_duracion(segundos: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(segundos.max(0.)).ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn aviso(texto: &str) -> Value {
        serde_json::from_str(texto).unwrap()
    }

    #[test]
    fn el_estado_sigue_lo_que_avisa_mpv() {
        let mut e = Estado::default();
        aplicar(&aviso(r#"{"event":"property-change","id":2,"name":"duration","data":12.5}"#), &mut e);
        aplicar(&aviso(r#"{"event":"property-change","id":1,"name":"time-pos","data":3.25}"#), &mut e);
        aplicar(&aviso(r#"{"event":"property-change","id":3,"name":"pause","data":true}"#), &mut e);
        assert_eq!((e.duracion, e.posicion, e.pausado), (Some(12.5), Some(3.25), true));
        // Sin dato (al cambiar de archivo) se queda lo último.
        aplicar(&aviso(r#"{"event":"property-change","id":1,"name":"time-pos"}"#), &mut e);
        assert_eq!(e.posicion, Some(3.25));
    }

    #[test]
    fn el_final_se_avisa_una_vez() {
        let mut e = Estado::default();
        let fin = aviso(r#"{"event":"property-change","id":4,"name":"eof-reached","data":true}"#);
        aplicar(&fin, &mut e);
        assert!(e.termino && e.al_final);
        e.termino = false;
        aplicar(&fin, &mut e);
        assert!(!e.termino);
        aplicar(&aviso(r#"{"event":"property-change","id":4,"name":"eof-reached","data":false}"#), &mut e);
        assert!(!e.al_final);
    }

    #[test]
    fn si_no_lo_abre_es_fallo() {
        let mut e = Estado::default();
        aplicar(&aviso(r#"{"event":"end-file","reason":"eof"}"#), &mut e);
        assert!(!e.fallo);
        aplicar(&aviso(r#"{"event":"end-file","reason":"error","file_error":"unrecognized file format"}"#), &mut e);
        assert!(e.fallo);
    }

    #[test]
    fn las_opciones_llevan_el_hueco_y_el_sonido() {
        let a = Arranque { arrancar: false, mudo: true, volumen: 40 };
        let o = opciones(Destino::Hueco(HWND(0x1234 as _)), r"\\.\pipe\x", &a);
        for esperado in ["--wid=4660", r"--input-ipc-server=\\.\pipe\x", "--pause=yes", "--mute=yes", "--volume=40"] {
            assert!(o.iter().any(|x| x == esperado), "falta {esperado}");
        }
    }

    #[test]
    fn a_pantalla_completa_sigue_desde_donde_iba() {
        let a = Arranque { arrancar: true, mudo: false, volumen: 80 };
        let o = opciones(Destino::Grande { desde: 12.5, repetir: true }, r"\\.\pipe\y", &a);
        for esperado in ["--fs", "--start=12.500", "--loop-file=inf", "--pause=no", "--volume=80"] {
            assert!(o.iter().any(|x| x == esperado), "falta {esperado}");
        }
        assert!(!o.iter().any(|x| x.starts_with("--wid") || x == "--osc=no"));
    }
}
