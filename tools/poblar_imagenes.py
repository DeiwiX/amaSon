#!/usr/bin/env python3
"""Pone una foto a cada artículo del catálogo, por la API [PROPUESTA · RF-142].

Las fotos son ilustraciones SVG propias (dibujadas aquí, sin derechos de terceros ni servicios
en la nube, RNF-18): se elige una por palabras del nombre del artículo (auriculares, mochila,
lámpara, cargador, libro, taza, camiseta...) y, si ninguna encaja, una caja con las iniciales
del artículo. Se guardan en la base de datos del servidor (tabla `catalogo_articulo_imagen`), así
que las ven igual la web, el escritorio, Android, macOS e iOS.

Va por la API (PUT /api/v1/catalogo/articulos/{id}/imagen) para que pase por las validaciones,
los permisos (catalogo.articulos_modificar) y la auditoría. Repetible: los artículos que ya
tienen foto se saltan, salvo con --sobrescribir. Solo usa la biblioteca estándar (RNF-03).

Uso, en el equipo del servidor (o en cualquiera de la red local):

    python tools/poblar_imagenes.py --servidor http://127.0.0.1:8080 --correo admin@amason.es

La contraseña se pide por teclado y no se muestra (o en la variable AMASON_POBLAR_CONTRASENA).
Con --simular solo dice qué foto pondría a cada artículo.

Otras salidas (no necesitan servidor):
    --exportar DIR   guarda las ilustraciones como ficheros .svg
    --ts FICHERO     regenera frontend/src/app/core/mock/mock-fotos.ts (fotos del simulado)
"""

from __future__ import annotations

import argparse
import getpass
import json
import os
import sys
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

# --------------------------------------------------------------------------- ilustraciones

ANCHO, ALTO = 400, 300


def _lienzo(fondo: str, dibujo: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {ANCHO} {ALTO}">'
        f'<rect width="{ANCHO}" height="{ALTO}" fill="{fondo}"/>'
        f'<ellipse cx="200" cy="262" rx="120" ry="12" fill="#000" opacity=".08"/>'
        f"{dibujo}</svg>"
    )


DIBUJOS: dict[str, str] = {
    "auriculares": _lienzo("#e8eefc", (
        '<path d="M110 175v-35a90 90 0 0 1 180 0v35" fill="none" stroke="#1f2a44" stroke-width="16" stroke-linecap="round"/>'
        '<rect x="88" y="150" width="50" height="90" rx="22" fill="#2f6fed"/>'
        '<rect x="262" y="150" width="50" height="90" rx="22" fill="#2f6fed"/>'
        '<rect x="100" y="162" width="26" height="66" rx="13" fill="#5b8ef2"/>'
        '<rect x="274" y="162" width="26" height="66" rx="13" fill="#5b8ef2"/>'
    )),
    "funda": _lienzo("#eef3ea", (
        '<rect x="70" y="70" width="260" height="175" rx="22" fill="#4a7c59"/>'
        '<rect x="70" y="70" width="260" height="34" rx="17" fill="#3c6649"/>'
        '<path d="M90 87h220" stroke="#c9d8c5" stroke-width="4" stroke-dasharray="8 6"/>'
        '<rect x="300" y="80" width="18" height="14" rx="4" fill="#d9a441"/>'
        '<rect x="110" y="140" width="180" height="70" rx="10" fill="#5e9470"/>'
    )),
    "lampara": _lienzo("#fdf5e2", (
        '<path d="M205 105l60 95" stroke="#2b2b2b" stroke-width="12" stroke-linecap="round"/>'
        '<path d="M150 70l55 35" stroke="#2b2b2b" stroke-width="12" stroke-linecap="round"/>'
        '<path d="M110 40l70 10-30 60z" fill="#f2b632"/>'
        '<path d="M150 110l-55 120h110z" fill="#ffe7a3" opacity=".55"/>'
        '<circle cx="205" cy="105" r="10" fill="#2b2b2b"/>'
        '<rect x="215" y="200" width="100" height="40" rx="12" fill="#2b2b2b"/>'
    )),
    "mochila": _lienzo("#fdeceb", (
        '<path d="M160 70a40 40 0 0 1 80 0" fill="none" stroke="#8c2f2a" stroke-width="12"/>'
        '<rect x="120" y="70" width="160" height="180" rx="40" fill="#d2453d"/>'
        '<rect x="145" y="150" width="110" height="80" rx="18" fill="#b8362f"/>'
        '<path d="M160 165h80" stroke="#f3d1ce" stroke-width="5" stroke-linecap="round"/>'
        '<rect x="185" y="100" width="30" height="20" rx="6" fill="#f3d1ce"/>'
    )),
    "cargador": _lienzo("#ecf2f5", (
        '<rect x="95" y="90" width="120" height="120" rx="22" fill="#fafafa" stroke="#c4ccd2" stroke-width="4"/>'
        '<rect x="125" y="62" width="14" height="32" rx="4" fill="#9aa5ad"/>'
        '<rect x="171" y="62" width="14" height="32" rx="4" fill="#9aa5ad"/>'
        '<text x="155" y="160" font-family="Arial, sans-serif" font-size="30" font-weight="700" text-anchor="middle" fill="#2f6fed">65W</text>'
        '<path d="M215 170c60 0 40 60 100 60" fill="none" stroke="#3a3f44" stroke-width="10" stroke-linecap="round"/>'
        '<rect x="300" y="215" width="48" height="30" rx="10" fill="#3a3f44"/>'
    )),
    "libro": _lienzo("#f4efe6", (
        '<rect x="125" y="55" width="160" height="200" rx="8" fill="#e9e1d1"/>'
        '<rect x="115" y="50" width="160" height="200" rx="8" fill="#1d6f8c"/>'
        '<rect x="115" y="50" width="18" height="200" rx="6" fill="#165a72"/>'
        '<rect x="150" y="90" width="100" height="12" rx="6" fill="#f2c14e"/>'
        '<rect x="150" y="112" width="70" height="8" rx="4" fill="#cfe6ee"/>'
        '<circle cx="200" cy="180" r="30" fill="#f2c14e" opacity=".9"/>'
    )),
    "taza": _lienzo("#f1ece4", (
        '<path d="M260 120h20a35 35 0 0 1 0 70h-20" fill="none" stroke="#c0623e" stroke-width="14"/>'
        '<path d="M120 95h150v110a35 35 0 0 1-35 35h-80a35 35 0 0 1-35-35z" fill="#e07a52"/>'
        '<ellipse cx="195" cy="95" rx="75" ry="12" fill="#6b3a24"/>'
        '<path d="M170 55c-10 10 10 15 0 28M205 50c-10 10 10 15 0 28" fill="none" stroke="#b9a99a" stroke-width="5" stroke-linecap="round"/>'
    )),
    "camiseta": _lienzo("#eaf4f4", (
        '<path d="M150 55l-70 35 25 50 30-15v120h130V125l30 15 25-50-70-35a50 25 0 0 1-100 0z" fill="#2a9d8f"/>'
        '<path d="M150 55a50 25 0 0 0 100 0" fill="none" stroke="#1f776c" stroke-width="6"/>'
    )),
    "zapatillas": _lienzo("#f3eefa", (
        '<path d="M70 200c0-40 20-80 60-90l40 30c30 20 80 20 130 35 30 9 40 25 40 45z" fill="#7b5cd6"/>'
        '<rect x="62" y="198" width="286" height="26" rx="13" fill="#f5f5f5" stroke="#d3cce6" stroke-width="3"/>'
        '<path d="M150 130l20 15M165 120l20 15M180 110l20 15" stroke="#f5f5f5" stroke-width="5" stroke-linecap="round"/>'
    )),
    "reloj": _lienzo("#eef0f3", (
        '<rect x="170" y="30" width="60" height="240" rx="18" fill="#3d4652"/>'
        '<circle cx="200" cy="150" r="65" fill="#c9ced6"/>'
        '<circle cx="200" cy="150" r="52" fill="#fdfdfd"/>'
        '<path d="M200 150v-32M200 150l22 14" stroke="#1f2a44" stroke-width="6" stroke-linecap="round"/>'
        '<circle cx="200" cy="150" r="5" fill="#d2453d"/>'
    )),
    "movil": _lienzo("#e9eef5", (
        '<rect x="140" y="35" width="120" height="230" rx="22" fill="#1f2a44"/>'
        '<rect x="150" y="55" width="100" height="185" rx="10" fill="#5b8ef2"/>'
        '<circle cx="200" cy="252" r="6" fill="#56627a"/>'
        '<rect x="180" y="43" width="40" height="5" rx="2.5" fill="#56627a"/>'
        '<rect x="165" y="80" width="70" height="10" rx="5" fill="#cfe0fc"/>'
        '<rect x="165" y="100" width="45" height="10" rx="5" fill="#cfe0fc"/>'
    )),
    "teclado": _lienzo("#eef0f3", (
        '<rect x="50" y="100" width="300" height="120" rx="16" fill="#3d4652"/>'
        + "".join(
            f'<rect x="{68 + c * 27}" y="{116 + f * 27}" width="21" height="21" rx="4" fill="#e7eaee"/>'
            for f in range(3) for c in range(10)
        )
        + '<rect x="122" y="197" width="156" height="14" rx="4" fill="#e7eaee"/>'
    )),
    "raton": _lienzo("#eef0f3", (
        '<rect x="145" y="60" width="110" height="180" rx="55" fill="#3d4652"/>'
        '<path d="M200 60v70" stroke="#e7eaee" stroke-width="4"/>'
        '<rect x="194" y="85" width="12" height="28" rx="6" fill="#2f6fed"/>'
        '<path d="M200 60c0-30 40-30 40-50" fill="none" stroke="#3d4652" stroke-width="6"/>'
    )),
    "botella": _lienzo("#e6f3f8", (
        '<rect x="178" y="30" width="44" height="30" rx="8" fill="#1d6f8c"/>'
        '<path d="M170 60h60v30l15 20v130a20 20 0 0 1-20 20h-50a20 20 0 0 1-20-20V110l15-20z" fill="#5fb3d4"/>'
        '<rect x="155" y="140" width="90" height="60" fill="#e6f3f8" opacity=".8"/>'
        '<path d="M175 170h50" stroke="#1d6f8c" stroke-width="6" stroke-linecap="round"/>'
    )),
}

# Palabras (sin tildes, en minúsculas) que eligen cada dibujo, en orden: gana la primera que
# aparezca en el nombre. Por eso «cargador de móvil» es un cargador y «botella» no es una «bota».
PALABRAS: list[tuple[tuple[str, ...], str]] = [
    (("auricular", "cascos", "headphone"), "auriculares"),
    (("cargador", "cable", "usb", "bateria", "adaptador"), "cargador"),
    (("botella", "termo", "cantimplora"), "botella"),
    (("movil", "telefono", "smartphone"), "movil"),
    (("funda", "portatil", "ordenador"), "funda"),
    (("lampara", "flexo", "bombilla"), "lampara"),
    (("mochila", "bolso", "maleta", "bolsa"), "mochila"),
    (("libro", "guia", "cuaderno", "novela", "agenda"), "libro"),
    (("taza", "vaso", "tazon"), "taza"),
    (("camiseta", "sudadera", "camisa", "jersey"), "camiseta"),
    (("zapatilla", "zapato", "bota", "calzado"), "zapatillas"),
    (("reloj",), "reloj"),
    (("teclado",), "teclado"),
    (("raton",), "raton"),
]

COLORES_CAJA = ["#c98b4a", "#b5773a", "#d49a5c", "#a86d34"]


def _sin_tildes(texto: str) -> str:
    return "".join(
        c for c in unicodedata.normalize("NFD", texto.lower()) if unicodedata.category(c) != "Mn"
    )


def _escapar(texto: str) -> str:
    return texto.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def caja(nombre: str) -> str:
    """Caja de cartón con las iniciales del artículo, para los que no encajan en ningún dibujo."""
    palabras = [p for p in _sin_tildes(nombre).replace("-", " ").split() if p.isalnum() and len(p) > 2]
    iniciales = "".join(p[0] for p in palabras[:2]).upper() or "AM"
    color = COLORES_CAJA[sum(map(ord, nombre)) % len(COLORES_CAJA)]
    return _lienzo("#f5efe6", (
        f'<path d="M100 110l100-45 100 45v110l-100 45-100-45z" fill="{color}"/>'
        '<path d="M100 110l100 45 100-45M200 155v110" fill="none" stroke="#7a4f22" stroke-width="4"/>'
        '<path d="M150 87l100 45" stroke="#e8d3b5" stroke-width="14"/>'
        f'<text x="150" y="220" font-family="Arial, sans-serif" font-size="34" font-weight="700" '
        f'text-anchor="middle" fill="#fff4e3">{_escapar(iniciales)}</text>'
    ))


def elegir(nombre: str) -> tuple[str, str]:
    """(nombre del dibujo, SVG) para un artículo."""
    n = _sin_tildes(nombre)
    for palabras, dibujo in PALABRAS:
        if any(p in n for p in palabras):
            return dibujo, DIBUJOS[dibujo]
    return "caja", caja(nombre)


# --------------------------------------------------------------------------- API


class ErrorApi(Exception):
    def __init__(self, estado: int, cuerpo: str, ruta: str):
        super().__init__(f"{ruta} -> {estado}: {cuerpo[:300]}")
        self.estado = estado


class Api:
    def __init__(self, servidor: str):
        self.base = servidor.rstrip("/") + "/api/v1"
        self.token: str | None = None

    def peticion(self, metodo, ruta, cuerpo: bytes | None = None, tipo="application/json", consulta=None):
        url = self.base + ruta
        if consulta:
            url += "?" + urllib.parse.urlencode(consulta)
        pet = urllib.request.Request(url, data=cuerpo, method=metodo)
        pet.add_header("content-type", tipo)
        if self.token:
            pet.add_header("authorization", "Bearer " + self.token)
        try:
            with urllib.request.urlopen(pet, timeout=60) as r:
                texto = r.read()
                return json.loads(texto) if texto else None
        except urllib.error.HTTPError as e:
            raise ErrorApi(e.code, e.read().decode("utf-8", "replace"), f"{metodo} {ruta}") from None

    def articulos(self) -> list[dict]:
        pagina, salida = 1, []
        while True:
            r = self.peticion("GET", "/catalogo/articulos", consulta={"pagina": pagina, "tam": 200})
            salida += r["datos"]
            if len(salida) >= r["total"] or not r["datos"]:
                return salida
            pagina += 1


# --------------------------------------------------------------------------- salidas


def exportar(carpeta: Path) -> None:
    carpeta.mkdir(parents=True, exist_ok=True)
    for nombre, svg in DIBUJOS.items():
        (carpeta / f"{nombre}.svg").write_text(svg, encoding="utf-8")
    (carpeta / "caja-ejemplo.svg").write_text(caja("Artículo de ejemplo"), encoding="utf-8")
    print(f"{len(DIBUJOS) + 1} ilustraciones en {carpeta}")


def generar_ts(fichero: Path, nombres: dict[str, str]) -> None:
    """Fotos del simulado: data: URL por id de artículo de mock-pedidos.ts."""
    lineas = [
        "// GENERADO con `python tools/poblar_imagenes.py --ts <este fichero>`: no editar a mano.",
        "/**",
        " * Fotos de los artículos del simulado [PROPUESTA · RF-142]: las mismas ilustraciones que",
        " * tools/poblar_imagenes.py sube al servidor real, como data: URL (no piden nada a la red).",
        " */",
        "export const FOTOS_ARTICULOS: Record<string, string> = {",
    ]
    for id_, nombre in nombres.items():
        _, svg = elegir(nombre)
        url = "data:image/svg+xml;charset=utf-8," + urllib.parse.quote(svg, safe=" =:/,;'()-.")
        lineas.append(f"  '{id_}': {json.dumps(url, ensure_ascii=False)},")
    lineas.append("};")
    fichero.write_text("\n".join(lineas) + "\n", encoding="utf-8")
    print(f"Fotos del simulado en {fichero}")


# Artículos del simulado (frontend/src/app/core/mock/mock-pedidos.ts, ARTICULOS).
ARTICULOS_SIMULADO = {
    "1": "Auriculares inalámbricos",
    "2": 'Funda de portátil 15"',
    "3": "Lámpara LED de escritorio",
    "4": "Mochila impermeable",
    "5": "Cargador USB-C 65 W",
    "6": "Libro «Guía de Sevilla»",
}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--servidor", default="http://127.0.0.1:8080")
    ap.add_argument("--correo", help="cuenta con catalogo.articulos_modificar (p. ej. administración o compras)")
    ap.add_argument("--simular", action="store_true", help="no sube nada; dice qué foto pondría")
    ap.add_argument("--sobrescribir", action="store_true", help="cambia también las fotos que ya hay")
    ap.add_argument("--exportar", type=Path, help="guarda las ilustraciones en esta carpeta y termina")
    ap.add_argument("--ts", type=Path, help="regenera las fotos del simulado (mock-fotos.ts) y termina")
    args = ap.parse_args()

    if args.exportar or args.ts:
        if args.exportar:
            exportar(args.exportar)
        if args.ts:
            generar_ts(args.ts, ARTICULOS_SIMULADO)
        return
    if not args.correo:
        sys.exit("Falta --correo (cuenta con la que entrar en el servidor).")

    clave = os.environ.get("AMASON_POBLAR_CONTRASENA") or getpass.getpass(f"Contraseña de {args.correo}: ")
    api = Api(args.servidor)
    try:
        cuerpo = json.dumps({"correo": args.correo, "contrasena": clave, "tipo": "aplicacion"}).encode()
        sesion = api.peticion("POST", "/ident/sesion", cuerpo)
    except ErrorApi as e:
        sys.exit(f"No se pudo entrar: {e}")
    if sesion.get("debe_cambiar_contrasena"):
        sys.exit("Esa cuenta debe cambiar su contraseña inicial: entra antes en la aplicación.")
    api.token = sesion["token"]

    puestas, saltadas, fallos = 0, 0, []
    try:
        articulos = api.articulos()
        for a in articulos:
            if a.get("imagen") and not args.sobrescribir:
                saltadas += 1
                continue
            dibujo, svg = elegir(a["nombre"])
            print(f"  {a['codigo']:<14} {a['nombre'][:50]:<50} -> {dibujo}")
            if args.simular:
                puestas += 1
                continue
            try:
                api.peticion(
                    "PUT",
                    f"/catalogo/articulos/{urllib.parse.quote(a['id'])}/imagen",
                    svg.encode("utf-8"),
                    tipo="image/svg+xml",
                    consulta={"texto_alternativo": f"Ilustración: {a['nombre']}"[:255]},
                )
                puestas += 1
            except ErrorApi as e:
                fallos.append(f"{a['codigo']}: {e}")
    finally:
        try:
            api.peticion("DELETE", "/ident/sesion")
        except ErrorApi:
            pass

    verbo = "pondría" if args.simular else "puestas"
    print(f"\nFotos {verbo}: {puestas}. Ya tenían foto: {saltadas}. Fallos: {len(fallos)}.")
    for f in fallos:
        print("  " + f)
    if fallos:
        sys.exit(1)


if __name__ == "__main__":
    main()
