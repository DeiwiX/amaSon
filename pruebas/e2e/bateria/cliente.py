"""Cliente HTTP de la batería: solo biblioteca estándar (RNF-03).

Nunca lanza excepción por un código HTTP: devuelve siempre una `Respuesta` y deja que el
escenario decida qué esperaba. Cada petición queda apuntada (método, ruta, código, tiempo,
`x-request-id` y cuerpos recortados) para que el informe enseñe la evidencia de cada fallo.
Las contraseñas y los tokens se tapan antes de apuntar nada.
"""

from __future__ import annotations

import json
import ssl
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field
from typing import Any, Callable

# Claves que nunca se guardan en el informe.
CLAVES_SECRETAS = ("contrasena", "contrasena_actual", "contrasena_nueva", "contrasena_inicial",
                   "token", "clave", "secreto", "password")
MAX_CUERPO_INFORME = 4000


class ErrorConexion(Exception):
    """El servidor no contesta (caído, red, tiempo agotado)."""


def tapar(valor: Any) -> Any:
    """Copia del valor con los secretos sustituidos por «***»."""
    if isinstance(valor, dict):
        return {k: ("***" if k.lower() in CLAVES_SECRETAS and v else tapar(v)) for k, v in valor.items()}
    if isinstance(valor, list):
        return [tapar(v) for v in valor]
    return valor


def recortar(texto: str, maximo: int = MAX_CUERPO_INFORME) -> str:
    if len(texto) <= maximo:
        return texto
    return texto[:maximo] + f"… [{len(texto) - maximo} caracteres más]"


@dataclass
class Respuesta:
    metodo: str
    ruta: str
    estado: int
    cabeceras: dict[str, str]
    bruto: bytes
    ms: float
    cuerpo_enviado: Any = None
    quien: str = ""

    @property
    def texto(self) -> str:
        return self.bruto.decode("utf-8", "replace")

    @property
    def json(self) -> Any:
        if not self.bruto:
            return None
        try:
            return json.loads(self.bruto)
        except ValueError:
            return None

    @property
    def request_id(self) -> str:
        return self.cabeceras.get("x-request-id", "")

    @property
    def tipo(self) -> str:
        return self.cabeceras.get("content-type", "")

    def get(self, clave: str, defecto: Any = None) -> Any:
        """Atajo: un campo del cuerpo JSON (o `defecto`)."""
        j = self.json
        return j.get(clave, defecto) if isinstance(j, dict) else defecto

    def __getitem__(self, clave: str) -> Any:
        j = self.json
        if not isinstance(j, dict) or clave not in j:
            raise KeyError(f"la respuesta de {self.metodo} {self.ruta} ({self.estado}) no trae «{clave}»: "
                           f"{recortar(self.texto, 300)}")
        return j[clave]

    @property
    def datos(self) -> list:
        """Elementos de un listado, sea paginado (`{datos: [...]}`) o una lista sin más."""
        j = self.json
        if isinstance(j, list):
            return j
        if isinstance(j, dict) and isinstance(j.get("datos"), list):
            return j["datos"]
        return []

    def es_ruta_inexistente(self) -> bool:
        """404 de «ruta no encontrada»: la ruta no está implementada en este servidor."""
        return self.estado in (404, 405) and ("ruta" in self.texto or not self.bruto)

    def evidencia(self) -> dict:
        return {
            "metodo": self.metodo,
            "ruta": self.ruta,
            "estado": self.estado,
            "ms": round(self.ms, 1),
            "request_id": self.request_id,
            "quien": self.quien,
            "enviado": recortar(json.dumps(tapar(self.cuerpo_enviado), ensure_ascii=False))
            if isinstance(self.cuerpo_enviado, (dict, list)) else
            (f"<{len(self.cuerpo_enviado)} bytes>" if isinstance(self.cuerpo_enviado, bytes) else None),
            "recibido": recortar(json.dumps(tapar(self.json), ensure_ascii=False))
            if self.json is not None else (recortar(self.texto) if "text" in self.tipo or "json" in self.tipo
                                           else f"<{len(self.bruto)} bytes, {self.tipo}>"),
        }


@dataclass
class Cliente:
    """Habla con `<servidor>/api/v1`. `al_responder` recibe cada `Respuesta` (para el informe)."""

    servidor: str
    tiempo_max: float = 60.0
    al_responder: Callable[[Respuesta], None] | None = None
    reintentos_429: int = 3
    _contexto_tls: ssl.SSLContext | None = field(default=None, repr=False)

    @property
    def base(self) -> str:
        return self.servidor.rstrip("/") + "/api/v1"

    def peticion(self, metodo: str, ruta: str, *, json_: Any = None, datos: bytes | None = None,
                 tipo: str | None = None, token: str | None = None, consulta: dict | None = None,
                 cabeceras: dict | None = None, quien: str = "") -> Respuesta:
        url = ruta if ruta.startswith("http") else self.base + ruta
        if consulta:
            limpia = {k: v for k, v in consulta.items() if v is not None}
            url += ("&" if "?" in url else "?") + urllib.parse.urlencode(limpia)
        cuerpo: bytes | None = None
        if json_ is not None:
            cuerpo = json.dumps(json_).encode()
            tipo = tipo or "application/json"
        elif datos is not None:
            cuerpo = datos
            tipo = tipo or "application/octet-stream"
        intento = 0
        while True:
            pet = urllib.request.Request(url, data=cuerpo, method=metodo)
            if tipo:
                pet.add_header("content-type", tipo)
            pet.add_header("accept", "application/json, */*")
            if token:
                pet.add_header("authorization", "Bearer " + token)
            for k, v in (cabeceras or {}).items():
                pet.add_header(k, v)
            inicio = time.perf_counter()
            try:
                with urllib.request.urlopen(pet, timeout=self.tiempo_max, context=self._contexto_tls) as r:
                    estado, cab, bruto = r.status, dict(r.headers.items()), r.read()
            except urllib.error.HTTPError as e:
                estado, cab, bruto = e.code, dict(e.headers.items()), e.read()
            except (urllib.error.URLError, TimeoutError, ConnectionError, OSError) as e:
                raise ErrorConexion(f"{metodo} {url}: {e}") from None
            ms = (time.perf_counter() - inicio) * 1000
            cab = {k.lower(): v for k, v in cab.items()}
            # Límite de peticiones (QA-01..QA-03): se espera lo que pide el servidor y se repite.
            if estado == 429 and intento < self.reintentos_429:
                intento += 1
                espera = min(float(cab.get("retry-after", "20") or 20), 65.0)
                time.sleep(espera)
                continue
            r = Respuesta(metodo, ruta.split("?")[0] if not ruta.startswith("http") else ruta,
                          estado, cab, bruto, ms, json_ if json_ is not None else datos, quien)
            if self.al_responder:
                self.al_responder(r)
            return r


@dataclass
class Sesion:
    """Una cuenta con sesión iniciada. Los métodos son atajos de `Cliente.peticion` con su token."""

    cliente: Cliente
    correo: str
    token: str | None
    usuario_id: str | None = None
    rol: str = ""
    permisos: list[str] = field(default_factory=list)

    @property
    def nombre(self) -> str:
        return self.rol or self.correo

    def _p(self, metodo: str, ruta: str, cuerpo: Any = None, consulta: dict | None = None) -> Respuesta:
        return self.cliente.peticion(metodo, ruta, json_=cuerpo, token=self.token, quien=self.nombre,
                                     consulta=consulta or None)

    def get(self, ruta: str, **consulta) -> Respuesta:
        return self._p("GET", ruta, consulta=consulta)

    def post(self, ruta: str, cuerpo: Any = None, **consulta) -> Respuesta:
        """`consulta` va en la URL (p. ej. `motivo=...`)."""
        return self._p("POST", ruta, cuerpo, consulta)

    def put(self, ruta: str, cuerpo: Any = None, **consulta) -> Respuesta:
        return self._p("PUT", ruta, cuerpo, consulta)

    def patch(self, ruta: str, cuerpo: Any = None, **consulta) -> Respuesta:
        return self._p("PATCH", ruta, cuerpo, consulta)

    def delete(self, ruta: str, **consulta) -> Respuesta:
        return self._p("DELETE", ruta, consulta=consulta)

    def subir(self, metodo: str, ruta: str, datos: bytes, tipo_contenido: str, **consulta) -> Respuesta:
        return self.cliente.peticion(metodo, ruta, datos=datos, tipo=tipo_contenido, token=self.token,
                                     consulta=consulta or None, quien=self.nombre)

    def todos(self, ruta: str, maximo: int = 2000, **consulta) -> list:
        """Recorre un listado paginado entero (hasta `maximo` elementos)."""
        pagina, salida = 1, []
        while len(salida) < maximo:
            r = self.get(ruta, pagina=pagina, tam=200, **consulta)
            if r.estado != 200:
                return salida
            j = r.json
            if isinstance(j, list):
                return j
            lote = j.get("datos", []) if isinstance(j, dict) else []
            salida += lote
            if not lote or len(salida) >= int(j.get("total", 0) or 0):
                return salida
            pagina += 1
        return salida
