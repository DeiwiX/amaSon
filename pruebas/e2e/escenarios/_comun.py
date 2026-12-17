"""Ayudas compartidas por los escenarios (no registra ninguno)."""

from __future__ import annotations

import csv
import re
import secrets
import shlex
import subprocess
from pathlib import Path

from bateria.cliente import Respuesta, Sesion
from bateria.datos import Generador
from bateria.nucleo import Contexto, Fallo, Salto

RAIZ = Path(__file__).resolve().parents[3]

# Perfiles de requisitos.md §8 con los que se prueba: clave de sesión, rol, tipo y departamento.
PERFILES = [
    ("ADMIN", "ADMIN", "interno", "ADM"),
    ("ADMINISTRATIVO", "ADMINISTRATIVO", "interno", "ADM"),
    ("JEFE_DEPTO", "JEFE_DEPTO", "interno", "LOG"),
    ("COMPRAS", "COMPRAS", "interno", "COMP"),
    ("VENTAS", "VENTAS", "interno", "VENT"),
    ("CONTABILIDAD", "CONTABILIDAD", "interno", "CONT"),
    ("LOGISTICA", "LOGISTICA", "interno", "LOG"),
    ("ALMACEN", "ALMACEN", "interno", "ALM"),
    ("REPARTIDOR", "REPARTIDOR", "interno", "LOG"),
    ("CLIENTE", "CLIENTE", "cliente", None),
    ("CLIENTE2", "CLIENTE", "cliente", None),
    ("COMERCIO", "COMERCIO", "comercio", None),
]

# Columnas de docs/requisitos/permisos/matriz-permisos.csv → rol.
COLUMNAS_MATRIZ = {
    "Administrador": "ADMIN", "Administrativo": "ADMINISTRATIVO", "Jefe de departamento": "JEFE_DEPTO",
    "Compras": "COMPRAS", "Ventas": "VENTAS", "Contabilidad": "CONTABILIDAD", "Logística": "LOGISTICA",
    "Almacén": "ALMACEN", "Repartidor": "REPARTIDOR", "Cliente": "CLIENTE", "Comercio": "COMERCIO",
}


def generador(c: Contexto) -> Generador:
    g = c.compartido.get("generador")
    if g is None:
        g = c.compartido["generador"] = Generador(int(c.ejecucion[2:]))
    return g


def clave_nueva() -> str:
    """Contraseña aleatoria que cumple la política (10-128 caracteres)."""
    return "E2e-" + secrets.token_urlsafe(12)


def correo_perfil(c: Contexto, perfil: str) -> str:
    return f"e2e.{c.ejecucion[2:]}.{perfil.lower()}@amason.es"


def entrar(c: Contexto, correo: str, clave: str, rol: str, tipo: str = "aplicacion") -> Sesion:
    r = c.cliente.peticion("POST", "/ident/sesion", json_={"correo": correo, "contrasena": clave, "tipo": tipo},
                           quien=rol)
    c.esperar(r, 200, que=f"inicio de sesión de {rol}")
    s = Sesion(c.cliente, correo, r["token"], r["usuario"]["id"], rol, r["sesion"].get("permisos", []))
    s.debe_cambiar = r.get("debe_cambiar_contrasena")  # type: ignore[attr-defined]
    return s


def matriz() -> dict[str, dict[str, str]]:
    """{permiso: {rol: «Todos»|«Su dpto.»|«Lo suyo»|...}} según la matriz aprobada."""
    ruta = RAIZ / "docs" / "requisitos" / "permisos" / "matriz-permisos.csv"
    salida: dict[str, dict[str, str]] = {}
    with ruta.open(encoding="utf-8-sig", newline="") as f:
        for fila in csv.DictReader(f, delimiter=";"):
            salida[fila["Permiso"]] = {rol: (fila.get(col) or "").strip() for col, rol in COLUMNAS_MATRIZ.items()}
    return salida


def aplica(celda: str, departamento: str | None) -> bool:
    """Una celda de la matriz da el permiso a ese perfil y departamento («Solo CONT y VENT» limita)."""
    if not celda:
        return False
    if celda.lower().startswith("solo"):
        codigos = re.findall(r"\b[A-Z]{2,5}\b", celda)
        return bool(codigos) and departamento in codigos
    return True


def permiso_de(operacion: dict) -> str | None:
    """Permiso que declara una operación del contrato en su resumen: «(permiso `x.y`)»."""
    texto = f"{operacion.get('summary', '')} {operacion.get('description', '')}"
    i = texto.find("permiso `")
    if i < 0:
        return None
    i += len("permiso `")
    return texto[i:texto.find("`", i)]


def listados_del_contrato(c: Contexto) -> list[tuple[str, dict]]:
    """GET sin parámetros en la ruta, de módulos activos: (ruta sin /api/v1, operación)."""
    salida = []
    for ruta, ops in c.contrato.get("paths", {}).items():
        op = ops.get("get")
        if not op or "{" in ruta:
            continue
        corta = ruta.removeprefix("/api/v1")
        modulo = corta.strip("/").split("/")[0]
        if modulo in ("contenidos", "salud", "modulos", "eventos", "app") or modulo in c.modulos_activos:
            salida.append((corta, op))
    return salida


def es_publica(op: dict) -> bool:
    return not op.get("security")


def primero(r: Respuesta, **filtro) -> dict | None:
    for x in r.datos:
        if all(x.get(k) == v for k, v in filtro.items()):
            return x
    return None


def sql(c: Contexto, consulta: str) -> str:
    """Solo con --entorno pruebas y --mysql: ejecuta SQL en la BD de PRUEBAS (lo que la API no deja)."""
    if not c.args.mysql or c.args.entorno != "pruebas":
        raise Salto("hace falta --mysql (solo con --entorno pruebas) para lo que la API todavía no permite")
    orden = shlex.split(c.args.mysql, posix=True) + ["-N", "-B", "-e", consulta]
    p = subprocess.run(orden, capture_output=True, text=True, timeout=30)
    if p.returncode != 0:
        raise Fallo(f"mysql devolvió {p.returncode}: {p.stderr.strip()[:300]}")
    return p.stdout.strip()


def crear(c: Contexto, quien: Sesion, ruta: str, cuerpo: dict, que: str = "") -> dict:
    """POST de alta (201) y GET de la ficha completa: las altas solo devuelven `id` y `codigo`."""
    r = c.esperar(quien.post(ruta, cuerpo), 201, que=que or f"alta en {ruta}")
    nuevo = r.json or {}
    if "id" not in nuevo:
        return nuevo
    ficha = quien.get(f"{ruta}/{nuevo['id']}")
    return {**nuevo, **aplanar(ficha.json, nuevo["id"])} if ficha.estado == 200 else nuevo


def aplanar(ficha: dict | None, id_: str) -> dict:
    """Algunas fichas vienen anidadas ({"albaran": {...}, "lineas": [...]}): sube la principal."""
    ficha = dict(ficha or {})
    for v in list(ficha.values()):
        if isinstance(v, dict) and str(v.get("id")) == str(id_):
            ficha = {**ficha, **v}
    return ficha


def modificar(c: Contexto, quien: Sesion, ruta: str, cambios: dict) -> dict:
    """PATCH (200 o 204) y GET de la ficha resultante."""
    c.esperar(quien.patch(ruta, cambios), 200, 204, que=f"modificación de {ruta}")
    return c.esperar(quien.get(ruta), 200).json


def esperar_aviso(c: Contexto, quien: Sesion, evento: str, segundos: float = 8.0, **filtro) -> dict | None:
    """Los avisos se generan con los eventos, que pueden ir con un pequeño retraso: se consulta unas veces."""
    import time
    limite = time.monotonic() + segundos
    while True:
        r = quien.get("/notif/avisos", evento=evento, **filtro)
        if r.estado == 200 and r.datos:
            return r.datos[0]
        if time.monotonic() > limite:
            return None
        time.sleep(1)
