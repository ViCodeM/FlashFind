"""Genera los iconos de lenguajes de FlashFind a partir de Material Icon Theme
(el de VS Code, licencia MIT): lee su mapa extensión → icono, baja los SVG y
escribe la tabla en Rust.

Uso (desde la raíz del repositorio):
    python -I herramientas/iconos-lenguajes/generar.py

Escribe:
    crates/ventana/iconos-lenguajes/*.svg   los iconos
    crates/ventana/iconos-lenguajes/LICENSE la licencia del tema
    crates/ventana/src/vista/iconos_lenguajes.rs  la tabla (generada, no se edita a mano)

Desarrollado por Ing. Víctor Maldonado.
"""

from __future__ import annotations

import re
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
CARPETA = RAIZ / "crates" / "ventana" / "iconos-lenguajes"
SALIDA = RAIZ / "crates" / "ventana" / "src" / "vista" / "iconos_lenguajes.rs"
REPO = "https://raw.githubusercontent.com/material-extensions/vscode-material-icon-theme/main"


def bajar(ruta: str) -> bytes:
    with urllib.request.urlopen(f"{REPO}/{ruta}", timeout=30) as r:
        return r.read()


def lista(bloque: str, campo: str) -> list[str]:
    m = re.search(rf"{campo}:\s*\[(.*?)\]", bloque, re.S)
    return re.findall(r"'([^']+)'", m.group(1)) if m else []


def entradas(ts: str) -> list[dict]:
    """Cada `{ name: '…', fileExtensions: […], fileNames: […] }` del arreglo de iconos.
    Se saltan los de paquetes opcionales (`enabledFor`) y los clones."""
    cuerpo = ts[ts.index("parseByPattern([") :]
    salida = []
    for bloque in re.split(r"\n    \{", cuerpo)[1:]:
        nombre = re.match(r"\s*name:\s*'([^']+)'", bloque)
        if not nombre or "enabledFor" in bloque or "clone:" in bloque:
            continue
        salida.append({
            "nombre": nombre.group(1),
            "extensiones": [e.lower() for e in lista(bloque, "fileExtensions")],
            "archivos": [n.lower() for n in lista(bloque, "fileNames")],
            "claro": bool(re.search(r"light:\s*true", bloque)),
        })
    return salida


def bajar_iconos(iconos: list[dict]) -> list[dict]:
    """Baja cada SVG (y su versión clara). Los que no existan se quitan."""
    def uno(icono: dict) -> dict | None:
        try:
            (CARPETA / f"{icono['nombre']}.svg").write_bytes(bajar(f"icons/{icono['nombre']}.svg"))
            if icono["claro"]:
                (CARPETA / f"{icono['nombre']}_light.svg").write_bytes(bajar(f"icons/{icono['nombre']}_light.svg"))
            return icono
        except OSError as e:
            print(f"  sin icono {icono['nombre']}: {e}", file=sys.stderr)
            return None

    with ThreadPoolExecutor(16) as hilos:
        return [i for i in hilos.map(uno, iconos) if i]


def tabla_rust(iconos: list[dict]) -> str:
    por_extension: dict[str, int] = {}
    por_archivo: dict[str, int] = {}
    for i, icono in enumerate(iconos):
        for e in icono["extensiones"]:
            por_extension.setdefault(e, i)
        for n in icono["archivos"]:
            por_archivo.setdefault(n, i)
    lineas = [
        "// Generado por herramientas/iconos-lenguajes/generar.py: no se edita a mano.",
        "// Iconos de Material Icon Theme (MIT), ver crates/ventana/iconos-lenguajes/LICENSE.",
        "",
        "/// Cada icono: su SVG y, si tiene, el de tema claro.",
        "pub static ICONOS: &[(&[u8], Option<&[u8]>)] = &[",
    ]
    for icono in iconos:
        base = f'include_bytes!("../../iconos-lenguajes/{icono["nombre"]}.svg")'
        claro = f'Some(include_bytes!("../../iconos-lenguajes/{icono["nombre"]}_light.svg"))' if icono["claro"] else "None"
        lineas.append(f"    ({base}, {claro}),")
    lineas += ["];", "", "/// Extensión (en minúsculas, sin punto) → icono. Ordenada para buscar rápido.",
               "pub static POR_EXTENSION: &[(&str, u16)] = &["]
    lineas += [f'    ("{e}", {i}),' for e, i in sorted(por_extension.items())]
    lineas += ["];", "", "/// Nombre de archivo completo (en minúsculas) → icono. Ordenada.",
               "pub static POR_ARCHIVO: &[(&str, u16)] = &["]
    lineas += [f'    ("{n}", {i}),' for n, i in sorted(por_archivo.items())]
    lineas += ["];", ""]
    return "\n".join(lineas)


def main() -> int:
    CARPETA.mkdir(parents=True, exist_ok=True)
    for viejo in CARPETA.glob("*.svg"):
        viejo.unlink()
    (CARPETA / "LICENSE").write_bytes(bajar("LICENSE"))
    iconos = bajar_iconos(entradas(bajar("src/core/icons/fileIcons.ts").decode("utf-8")))
    SALIDA.write_text(tabla_rust(iconos), encoding="utf-8", newline="\n")
    print(f"{len(iconos)} iconos en {CARPETA}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
