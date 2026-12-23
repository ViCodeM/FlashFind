<div align="center">

<img src="recursos/icono/flashfind.svg" width="96" alt="FlashFind">

# FlashFind

**Busca archivos y carpetas al instante en todas tus unidades.**

Una barra flotante que aparece con un atajo, una ventana completa con vista previa
y el clic derecho del Explorador para buscar sin salir de donde estás.

[![Descargar](https://img.shields.io/github/v/release/VicCodeM/FlashFind?label=Descargar&style=for-the-badge&color=2563eb)](https://github.com/VicCodeM/FlashFind/releases/latest)
![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?style=for-the-badge&logo=windows)
![Rust](https://img.shields.io/badge/Rust-2024-b7410e?style=for-the-badge&logo=rust)

Desarrollado por **Ing. Víctor Maldonado**.

</div>

---

## Contenido

- [Qué hace](#qué-hace)
- [Instalar](#instalar)
- [Cómo se usa](#cómo-se-usa)
- [Cómo escribir una búsqueda](#cómo-escribir-una-búsqueda)
- [Vista previa](#vista-previa)
- [Clic derecho del Explorador](#clic-derecho-del-explorador)
- [Línea de comandos](#línea-de-comandos)
- [Cómo está hecho](#cómo-está-hecho)
- [Compilar desde el código](#compilar-desde-el-código)
- [Créditos y licencias](#créditos-y-licencias)

## Qué hace

| | |
|---|---|
| ⚡ **Al instante** | Lee la tabla maestra (MFT) de los discos NTFS en segundos y busca en memoria, en paralelo, mientras escribes. |
| 🔄 **Siempre al día** | Un servicio de Windows vigila los cambios de cada unidad, también memorias USB y carpetas de red. |
| 🪟 **Barra flotante** | `Ctrl+Shift+K` la abre en cualquier momento; queda junto al reloj sin estorbar. |
| 🗂️ **Ventana completa** | Tabla con nombre, carpeta, tamaño y fecha; ordena por columna y filtra. `Ctrl+Alt+Shift+K` la abre maximizada. |
| 👁️ **Vista previa** | Videos que se reproducen ahí mismo, GIF animados, imágenes, código con colores para 591 lenguajes, Markdown con formato, PDF, Word, Excel y todo lo que Windows sabe mostrar. |
| 🎨 **Iconos de cada lenguaje** | Los mismos iconos de VS Code (Material Icon Theme) para Python, JavaScript, Rust, Java, Kotlin, PHP, COBOL, Vue, Flutter, PowerShell… |
| 🖱️ **Clic derecho** | «Buscar aquí con FlashFind» en carpetas y, en un archivo: su carpeta, el mismo nombre, el mismo tipo o sus duplicados. En Windows 11 sale en el menú corto. |
| 📤 **Enviar con FlashDrop** | Si tienes FlashDrop instalado, cualquier resultado se manda a tu laptop o tu celular desde su menú o con `Ctrl+Shift+E`. |
| 🔒 **Ligero y local** | Nada sale de tu equipo. Una sola copia del índice en memoria y las rutas se arman al vuelo. |

## Instalar

1. Descarga **`FlashFind-<versión>-instalar.exe`** de la [última versión](https://github.com/VicCodeM/FlashFind/releases/latest).
2. Ábrelo y acepta el permiso de administrador (el servicio que indexa lo necesita para leer la MFT).
3. Elige las opciones:
   - **Iniciar FlashFind con Windows**: queda junto al reloj, sin ventana.
   - **Buscar con FlashFind desde el clic derecho del Explorador**.
   - **Crear un acceso en el escritorio**.
   - **Usar «flashfind» desde cualquier terminal**: agrega la carpeta al PATH (se quita al desinstalar).

Se instala en `C:\Program Files\FlashFind`. Para quitarlo: *Configuración → Aplicaciones → FlashFind → Desinstalar*; se van también el servicio, el índice y el clic derecho.

**Se actualiza solo** (desde la 0.4.0): al abrir y cada 12 horas pregunta por versiones nuevas aquí, en GitHub. La baja, comprueba que su huella SHA-256 sea la publicada y la instala sin ventanas; Windows pide permiso una vez y FlashFind se vuelve a abrir. En *Configuración → General → Actualizaciones* se elige **Instalar solas**, **Solo avisar** o **No buscar**, y **Buscar ahora**.

> **Windows dice «Windows protegió su PC»?** El instalador no está firmado con un certificado comercial. Pulsa *Más información → Ejecutar de todas formas*.

## Cómo se usa

| Atajo | Qué hace |
|---|---|
| `Ctrl+Shift+K` | Abre o esconde la barra flotante |
| `Ctrl+Alt+Shift+K` | Abre la ventana completa maximizada |
| `Enter` / doble clic | Abre el archivo |
| `Ctrl+Enter` | Abre la carpeta donde está |
| `Ctrl+Shift+C` | Copia la ruta |
| `Ctrl+C` | Copia el archivo (para pegarlo con `Ctrl+V` en otra carpeta) |
| `F2` | Cambia el nombre |
| `Supr` | Lo manda a la papelera |
| `Ctrl+Shift+E` | Lo envía a otro equipo con FlashDrop (si está instalado) |
| `Alt+P` | Muestra u oculta la vista previa |

Los dos atajos globales se cambian en **Configuración → Atajos**.

Con la caja vacía, la ventana completa muestra tus búsquedas recientes. Si prefieres ver **todos los archivos** y filtrarlos al escribir, como en Everything, prende *Configuración → Búsqueda → Mostrar todos los archivos al abrir*.

## Cómo escribir una búsqueda

Escribe parte del nombre y listo. Para afinar, combina:

| Escribe | Encuentra |
|---|---|
| `factura 2024` | Nombres que tienen **las dos** palabras |
| `jpg \| png` | Uno **u** otro |
| `!temp` | Que **no** tengan «temp» |
| `"mis fotos"` | La frase exacta |
| `ext:pdf` · `ext:jpg;png` | Por extensión (corto: `ex:`) |
| `tamaño:>100mb` · `tamaño:1mb..10mb` · `tamaño:vacío` | Por tamaño: `b`, `kb`, `mb`, `gb`, `tb` (corto: `tm:`) |
| `fecha:hoy` · `fecha:semana` · `fecha:2024-05` · `fecha:>2023` | Por fecha de cambio: `hoy`, `ayer`, `semana`, `mes`, `año` o `AAAA-MM-DD` (corto: `fc:`) |
| `dentro:"C:\Proyectos"` | Solo en esa carpeta y sus subcarpetas (corto: `dt:`) |
| `ruta:dev\src` | En cualquier parte de la ruta (corto: `rt:`) |
| `carpeta:` · `archivo:` | Solo carpetas o solo archivos (corto: `cp:` · `ar:`) |
| `texto:factura` · `texto:"pago de enero"` | El texto **dentro** de los archivos: texto, código, Office y PDF (corto: `tx:`) |
| `regex:"^IMG_\d+\.jpg$"` | Con una expresión regular (corto: `rx:`) |

Los botones **Aa** (mayúsculas) y **ab** (palabra completa) y el panel de **Filtros** hacen lo mismo sin escribir.

## Vista previa

En la ventana completa, el panel de la derecha muestra el archivo elegido:

- **Videos** que se reproducen dentro del panel, con su sonido: MP4, MKV, AVI, MOV, WMV, WebM, MPG/MPEG, TS/M2TS, 3GP, FLV, RMVB, VOB, HEVC, AV1, VP9 y casi cualquier otro, de cualquier tamaño (se van leyendo al reproducir). Reproducir y pausa, barra para saltar, tiempo, repetir, sonido, volumen (se recuerda para el siguiente video) y pantalla completa (sigue desde donde iba, con los controles de mpv; Esc vuelve al panel). Los reproduce [mpv](https://mpv.io), que va dentro del instalador y trae ffmpeg; si falta, FlashFind usa el motor de video de Windows, que abre menos formatos.
- **Audios** (MP3, FLAC, M4A, WAV, OGG, Opus, WMA y más) con su **portada**, título, artista, álbum, año, género, pista y calidad, y los mismos controles.
- **GIF animados** con todos sus cuadros.
- **Imágenes** dibujadas directo.
- **Código** con colores de sintaxis para 591 lenguajes, en tema claro u oscuro según la app.
- **Markdown** con títulos, listas, tablas y bloques de código (o como código, si lo prefieres).
- **PDF, Word, Excel, PowerPoint** y cualquier formato con visor de Windows.
- **Detalles** plegables (tipo, tamaño, fecha, ubicación) y botones de acción abajo, como en el Explorador.

El panel se abre y se cierra (`Alt+P`), cambia de ancho arrastrando su borde y recuerda cómo lo dejaste. Cerrado no gasta memoria. Todo se configura en **Configuración → Vista previa**: qué tipos mostrar, si los videos y los audios arrancan solos (cada uno por su lado) o se repiten, si Markdown va con formato y el tamaño máximo de archivo (10 MB, 50 MB, 200 MB, 1 GB, sin límite o el que escribas en MB).

## Clic derecho del Explorador

| Sobre | Opción |
|---|---|
| Una carpeta, una unidad o el fondo de una carpeta abierta | **Buscar aquí con FlashFind** |
| Un archivo → **Buscar con FlashFind** | En su carpeta · Con el mismo nombre · Del mismo tipo · Duplicados (mismo nombre y tamaño) |

En **Windows 11** aparece en el menú corto gracias a un pequeño paquete firmado que registra el instalador. Si Windows no lo acepta, queda en *Mostrar más opciones* y el motivo se guarda en `%LOCALAPPDATA%\FlashFind\menu.log`. En **Windows 10** aparece en el menú de siempre.

## Línea de comandos

`flashfind.exe` busca desde la terminal. Si el servicio está corriendo le pregunta a él (sin administrador y sin leer el disco); si no, indexa por su cuenta.

```powershell
flashfind                                         # consola con colores (:ayuda para los comandos)
flashfind -b "factura ext:pdf"                    # busca y deja abrir por número
flashfind -b "tamaño:>1gb" -o tamano --desc -n 50 # los 50 más grandes
flashfind -b "ext:rs" --rutas > lista.txt         # solo rutas, para otros programas
flashfind C: D:                                   # indexa esas unidades aquí
flashfind --help                                  # todas las opciones
```

Los resultados salen numerados, con lo buscado resaltado y la ruta recortada al ancho de la terminal. En la consola, y también después de `-b` (se queda esperando hasta `:salir`; no si la salida va a un archivo u otro programa): **Enter** trae la página siguiente, `:abrir 3` abre el resultado 3, `:carpeta 3` abre su carpeta, `:ruta 3` muestra la ruta completa, `:orden`, `:asc`/`:desc` y `:limite` cambian cómo se ve. Los colores se apagan solos al mandar la salida a un archivo, con `NO_COLOR` o con `--color nunca`.

## Cómo está hecho

Escrito en **Rust**, con arquitectura limpia: el dominio y el motor no hacen E/S; cada fuente de datos y la interfaz están por fuera.

```
crates/
├── dominio            Entidades, lector de consultas y puertos. Sin E/S.
├── motor              Índice en memoria y búsqueda en paralelo (rayon).
├── fuente-ntfs        Lee la MFT de un volumen NTFS directamente.
├── fuente-recorrido   Recorre carpetas en paralelo y vigila sus cambios.
├── indexador          Carga las unidades, vigila cambios y publica el índice.
├── plataforma         Qué unidades hay y con qué fuente se lee cada una.
├── protocolo          Mensajes entre el servicio y quien busca, con topes de tamaño.
├── servicio           Servicio de Windows: indexa con permisos y contesta por una tubería local.
├── ventana            Barra flotante y ventana completa (GPUI).
├── menu               Clic derecho del menú corto de Windows 11 (IExplorerCommand).
├── cli                Línea de comandos.
└── recursos           Icono y datos de cada .exe.
herramientas/          Generadores de la tabla de iconos y de las gramáticas de colores.
instalador/            Inno Setup y el paquete del menú de Windows 11.
```

## Compilar desde el código

Necesitas [Rust](https://rustup.rs) (edición 2024), [Inno Setup 7](https://jrsoftware.org/isinfo.php) y el SDK de Windows 10/11 (por `makeappx` y `signtool`).

```powershell
cargo test --workspace                          # pruebas
powershell -File instalador\construir.ps1       # compila en release y arma el instalador
```

El instalador queda en `target\instalador\`. La primera vez se crea en tu almacén de certificados una firma propia (`CN=FlashFind`) para el paquete del menú de Windows 11; su clave nunca sale de tu equipo.

## Créditos y licencias

**FlashFind** — Desarrollado por **Ing. Víctor Maldonado**. Licencia propietaria: todos los derechos reservados.

Usa trabajo de terceros con licencia MIT, cuyos avisos van en el instalador:

- Iconos de archivos: [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme), © Material Extensions.
- Gramáticas de colores: [two-face](https://github.com/CosmicHorrorDev/two-face) (de [bat](https://github.com/sharkdp/bat)) y [pysyntect](https://github.com/spyder-ide/pysyntect) (© Spyder IDE), resaltado con [syntect](https://github.com/trishume/syntect).
- Interfaz con [GPUI](https://www.gpui.rs).

Los videos los reproduce [mpv](https://github.com/mpv-player/mpv) (compilación de [shinchiro](https://github.com/shinchiro/mpv-winbuild-cmake), con ffmpeg), un programa aparte bajo la licencia GNU GPL. Va en la carpeta `mpv` del programa instalado, con su aviso y dónde está su código (`LEEME-mpv.txt`).
