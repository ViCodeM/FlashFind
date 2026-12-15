"""Baja las gramáticas de la colección pysyntect (MIT) a herramientas/sintaxis/gramaticas.
Uso (desde la raíz): python -I herramientas/sintaxis/bajar.py"""

import json
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
DESTINO = RAIZ / "herramientas" / "sintaxis" / "gramaticas"
REPO = "spyder-ide/pysyntect"
CRUDO = f"https://raw.githubusercontent.com/{REPO}/master/"


def bajar(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=30) as r:
        return r.read()


def main() -> int:
    DESTINO.mkdir(parents=True, exist_ok=True)
    arbol = json.loads(bajar(f"https://api.github.com/repos/{REPO}/git/trees/master?recursive=1"))
    rutas = [t["path"] for t in arbol["tree"] if t["path"].endswith(".sublime-syntax") and "grammars/" in t["path"]]

    def una(ruta: str) -> None:
        (DESTINO / Path(ruta).name).write_bytes(bajar(CRUDO + urllib.request.quote(ruta)))

    with ThreadPoolExecutor(16) as hilos:
        list(hilos.map(una, rutas))
    licencia = RAIZ / "crates" / "ventana" / "sintaxis" / "LICENSE-pysyntect"
    licencia.parent.mkdir(parents=True, exist_ok=True)
    licencia.write_bytes(bajar(CRUDO + "LICENSE"))
    print(f"{len(rutas)} gramáticas en {DESTINO}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
