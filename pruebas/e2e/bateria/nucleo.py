"""Registro de escenarios, contexto compartido y ejecución.

Un escenario es una función decorada con `@escenario(...)`. Declara:

- `id` (p. ej. «PED-03») y `titulo`, que salen en el informe;
- `seccion`, para agruparlos;
- `modulos`: códigos de módulo que necesita activos (si falta uno, se salta con aviso);
- `requisitos`: IDs activos de requisitos.md que comprueba (RF, RNF, RN, PI);
- `escritura`: crea o cambia datos (sin `--escritura` se salta);
- `irreversible`: deja rastro que no se puede borrar por la API (facturas con número, auditoría,
  correo enviado...). Con `--entorno real` se salta;
- `depende`: IDs de escenarios que tienen que haber salido bien antes.

Dentro, el escenario usa el `Contexto`: `c.paso(...)`, `c.esperar(respuesta, 201)`,
`c.comprobar(condicion, mensaje)`, `c.aviso(...)`, `c.hallazgo(...)`, `c.saltar(...)` y
`c.al_terminar(...)` para dejar la limpieza apuntada.
"""

from __future__ import annotations

import contextlib
import datetime as dt
import inspect
import re
import time
import traceback
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable, Iterator

from .cliente import Cliente, ErrorConexion, Respuesta, Sesion, recortar

OK, AVISO, FALLO, ERROR, SALTADO = "OK", "AVISO", "FALLO", "ERROR", "SALTADO"
ORDEN_ESTADOS = [ERROR, FALLO, AVISO, OK, SALTADO]


class Fallo(Exception):
    """El sistema no hace lo que dicen los requisitos."""


class ErrorServidor(Fallo):
    """El servidor respondió 5xx: siempre es un defecto."""


class Salto(Exception):
    """El escenario no se puede ejecutar aquí (falta algo); no es un fallo."""


@dataclass
class Escenario:
    id: str
    titulo: str
    seccion: str
    funcion: Callable[["Contexto"], Any]
    modulos: list[str]
    requisitos: list[str]
    escritura: bool
    irreversible: bool
    depende: list[str]
    descripcion: str
    orden: int


REGISTRO: list[Escenario] = []


def escenario(id: str, titulo: str, *, seccion: str, modulos: list[str] | None = None,
              requisitos: list[str] | None = None, escritura: bool = False, irreversible: bool = False,
              depende: list[str] | None = None):
    def decorador(f):
        if any(e.id == id for e in REGISTRO):
            raise ValueError(f"escenario repetido: {id}")
        REGISTRO.append(Escenario(id, titulo, seccion, f, modulos or [], requisitos or [], escritura,
                                  irreversible, depende or [], inspect.getdoc(f) or "", len(REGISTRO)))
        return f
    return decorador


@dataclass
class Paso:
    texto: str
    estado: str = OK
    detalle: str = ""
    ms: float = 0.0


@dataclass
class Resultado:
    escenario: Escenario
    estado: str = OK
    motivo: str = ""
    pasos: list[Paso] = field(default_factory=list)
    peticiones: list[dict] = field(default_factory=list)
    avisos: list[str] = field(default_factory=list)
    traza: str = ""
    ms: float = 0.0
    inicio: str = ""
    adjuntos: list[tuple[str, str]] = field(default_factory=list)  # (título, ruta relativa al informe)


@dataclass
class Hallazgo:
    """Algo que no es un fallo de una prueba concreta pero conviene revisar."""
    escenario: str
    texto: str
    requisitos: list[str]
    gravedad: str  # «alta», «media», «baja»


class Contexto:
    """Estado compartido por todos los escenarios de una ejecución."""

    def __init__(self, args, cliente: Cliente, contrato: dict | None):
        self.args = args
        self.cliente = cliente
        self.contrato = contrato or {}
        self.ejecucion = dt.datetime.now().strftime("%Y%m%d%H%M%S")
        # Prefijo de todo lo que crea la batería: se reconoce y se puede borrar a mano si hiciera falta.
        self.prefijo = f"E2E{self.ejecucion[2:]}"
        self.compartido: dict[str, Any] = {}
        self.sesiones: dict[str, Sesion] = {}
        self.modulos_activos: set[str] = set()
        self.hallazgos: list[Hallazgo] = []
        self.limpiezas: list[tuple[str, str, Callable[[], Any]]] = []
        self.resultados_limpieza: list[dict] = []
        self.todas_peticiones: list[Respuesta] = []
        self.actual: Resultado | None = None
        self._paso: Paso | None = None
        # Carpeta del informe de esta ejecución (la fija ejecutar.py): capturas y otros adjuntos.
        self.carpeta: Path | None = None
        cliente.al_responder = self._apuntar

    # ------------------------------------------------------------------ registro de peticiones

    def _apuntar(self, r: Respuesta) -> None:
        self.todas_peticiones.append(r)
        if self.actual is not None:
            self.actual.peticiones.append(r.evidencia())

    # ------------------------------------------------------------------ ayudas para escenarios

    @contextlib.contextmanager
    def paso(self, texto: str) -> Iterator[Paso]:
        p = Paso(texto)
        assert self.actual is not None
        self.actual.pasos.append(p)
        anterior, self._paso = self._paso, p
        inicio = time.perf_counter()
        try:
            yield p
        except Salto as e:
            p.estado, p.detalle = SALTADO, str(e)
            raise
        except ErrorServidor as e:
            p.estado, p.detalle = ERROR, str(e)
            raise
        except Fallo as e:
            p.estado, p.detalle = FALLO, str(e)
            raise
        except Exception as e:  # noqa: BLE001
            p.estado, p.detalle = ERROR, f"{type(e).__name__}: {e}"
            raise
        finally:
            p.ms = (time.perf_counter() - inicio) * 1000
            self._paso = anterior

    def esperar(self, r: Respuesta, *codigos: int, que: str = "") -> Respuesta:
        """Exige uno de los códigos HTTP. Un 5xx siempre es ERROR; una ruta que no existe, SALTADO."""
        if r.estado in codigos:
            return r
        etiqueta = f"{que + ': ' if que else ''}{r.metodo} {r.ruta}"
        detalle = r.get("detail") or recortar(r.texto, 400)
        if r.estado >= 500:
            raise ErrorServidor(f"{etiqueta} respondió {r.estado} (esperado {codigos}) · {detalle} "
                                f"· x-request-id {r.request_id}")
        if r.es_ruta_inexistente() and 404 not in codigos:
            raise Salto(f"{etiqueta}: la ruta no existe en este servidor (módulo sin implementar o "
                        f"versión anterior)")
        raise Fallo(f"{etiqueta} respondió {r.estado}, se esperaba {' o '.join(map(str, codigos))} · {detalle}")

    def comprobar(self, condicion: Any, mensaje: str) -> None:
        if not condicion:
            raise Fallo(mensaje)

    def igual(self, obtenido: Any, esperado: Any, que: str) -> None:
        if obtenido != esperado:
            raise Fallo(f"{que}: se esperaba {esperado!r} y llegó {obtenido!r}")

    def aviso(self, texto: str) -> None:
        """No para el escenario, pero lo deja en AVISO para que alguien lo mire."""
        assert self.actual is not None
        self.actual.avisos.append(texto)

    def adjuntar(self, titulo: str, nombre: str, contenido: bytes) -> None:
        """Guarda un fichero (p. ej. una captura de pantalla) junto al informe y lo enlaza en el
        escenario actual."""
        assert self.actual is not None
        if self.carpeta is None:
            return
        destino = self.carpeta / "adjuntos" / nombre
        destino.parent.mkdir(parents=True, exist_ok=True)
        destino.write_bytes(contenido)
        self.actual.adjuntos.append((titulo, f"adjuntos/{nombre}"))

    def hallazgo(self, texto: str, requisitos: list[str] | None = None, gravedad: str = "media") -> None:
        if any(h.texto == texto for h in self.hallazgos):  # el mismo hallazgo se apunta una vez
            self.aviso(texto)
            return
        self.hallazgos.append(Hallazgo(self.actual.escenario.id if self.actual else "-", texto,
                                       requisitos or [], gravedad))
        self.aviso(texto)

    def saltar(self, motivo: str) -> None:
        raise Salto(motivo)

    def al_terminar(self, descripcion: str, funcion: Callable[[], Any]) -> None:
        """Apunta una limpieza; se ejecutan todas al final, de la última a la primera."""
        self.limpiezas.append((self.actual.escenario.id if self.actual else "-", descripcion, funcion))

    def nombre(self, texto: str) -> str:
        """Texto ficticio con el prefijo de la ejecución."""
        return f"{self.prefijo} {texto}"

    def sesion(self, rol: str) -> Sesion:
        s = self.sesiones.get(rol)
        if s is None:
            raise Salto(f"no hay sesión de {rol} (falló o se saltó el alta de cuentas de prueba)")
        return s

    @property
    def admin(self) -> Sesion:
        return self.sesion("SUPERADMIN")

    def sin_sesion(self) -> Sesion:
        return Sesion(self.cliente, "(sin sesión)", None, rol="anónimo")

    def modulo_activo(self, codigo: str) -> bool:
        return codigo in self.modulos_activos

    def ruta_existe(self, metodo: str, plantilla: str) -> bool:
        """Según el contrato OpenAPI del repositorio."""
        rutas = self.contrato.get("paths", {})
        return metodo.lower() in (rutas.get(plantilla) or rutas.get("/api/v1" + plantilla) or {})


# ---------------------------------------------------------------------- ejecución


def _a_plantilla(contrato: dict) -> list[tuple[re.Pattern, str]]:
    salida = []
    for ruta in contrato.get("paths", {}):
        patron = "^" + re.sub(r"\\\{[^}]+\\\}", r"[^/]+", re.escape(ruta.removeprefix("/api/v1"))) + "$"
        salida.append((re.compile(patron), ruta))
    # Las rutas fijas antes que las de parámetros (p. ej. /mis-pedidos antes de /{id}).
    salida.sort(key=lambda x: x[1].count("{"))
    return salida


def cobertura(ctx: Contexto) -> dict:
    """Qué operaciones del contrato ha tocado la batería y cuáles no."""
    plantillas = _a_plantilla(ctx.contrato)
    usadas: dict[str, set[int]] = {}
    for r in ctx.todas_peticiones:
        if r.ruta.startswith("http"):
            continue
        for patron, ruta in plantillas:
            if patron.match(r.ruta):
                usadas.setdefault(f"{r.metodo} {ruta}", set()).add(r.estado)
                break
    todas = [f"{m.upper()} {ruta}" for ruta, ops in ctx.contrato.get("paths", {}).items()
             for m in ops if m in ("get", "post", "put", "patch", "delete")]
    return {
        "total": len(todas),
        "usadas": sorted(k for k in todas if k in usadas),
        "sin_usar": sorted(k for k in todas if k not in usadas),
        "codigos": {k: sorted(v) for k, v in usadas.items()},
    }


def _motivo_para_saltar(ctx: Contexto, e: Escenario, estados: dict[str, str]) -> str | None:
    faltan = [m for m in e.modulos if not ctx.modulo_activo(m)]
    if faltan:
        return f"módulo no activo en el servidor: {', '.join(faltan)}"
    if e.escritura and not ctx.args.escritura:
        return "crea o cambia datos y la ejecución es de solo lectura (añade --escritura)"
    if e.irreversible and ctx.args.entorno == "real":
        return "deja rastro que no se puede borrar (numeración, auditoría o correo); solo con --entorno pruebas"
    for d in e.depende:
        if estados.get(d) not in (OK, AVISO):
            return f"depende de {d}, que terminó en {estados.get(d, 'no ejecutado')}"
    return None


def ejecutar(ctx: Contexto, escenarios: list[Escenario], al_progresar: Callable[[Resultado], None]) -> list[Resultado]:
    resultados: list[Resultado] = []
    estados: dict[str, str] = {}
    for e in escenarios:
        res = Resultado(e, inicio=dt.datetime.now().strftime("%H:%M:%S"))
        motivo = _motivo_para_saltar(ctx, e, estados)
        if motivo:
            res.estado, res.motivo = SALTADO, motivo
        else:
            ctx.actual = res
            inicio = time.perf_counter()
            try:
                e.funcion(ctx)
                res.estado = AVISO if res.avisos else OK
            except Salto as x:
                res.estado, res.motivo = SALTADO, str(x)
            except ErrorServidor as x:
                res.estado, res.motivo = ERROR, str(x)
            except Fallo as x:
                res.estado, res.motivo = FALLO, str(x)
            except ErrorConexion as x:
                res.estado, res.motivo = ERROR, f"sin respuesta del servidor: {x}"
            except Exception as x:  # noqa: BLE001 - un fallo de la propia batería también se informa
                res.estado, res.motivo = ERROR, f"{type(x).__name__}: {x}"
                res.traza = traceback.format_exc()
            res.ms = (time.perf_counter() - inicio) * 1000
            ctx.actual = None
        estados[e.id] = res.estado
        resultados.append(res)
        al_progresar(res)
    return resultados


def limpiar(ctx: Contexto) -> None:
    """Ejecuta las limpiezas apuntadas, de la última a la primera."""
    while ctx.limpiezas:
        esc, desc, f = ctx.limpiezas.pop()
        try:
            r = f()
            ya_hecho = isinstance(r, Respuesta) and (r.estado == 404 or (r.estado == 409 and "ya est" in (r.get("detail") or "")))
            if isinstance(r, Respuesta) and r.estado >= 400 and not ya_hecho:
                ctx.resultados_limpieza.append({"escenario": esc, "que": desc, "ok": False,
                                                "detalle": f"{r.metodo} {r.ruta} → {r.estado}: "
                                                           f"{r.get('detail') or recortar(r.texto, 200)}"})
            else:
                ctx.resultados_limpieza.append({"escenario": esc, "que": desc, "ok": True, "detalle": ""})
        except Exception as x:  # noqa: BLE001
            ctx.resultados_limpieza.append({"escenario": esc, "que": desc, "ok": False,
                                            "detalle": f"{type(x).__name__}: {x}"})
