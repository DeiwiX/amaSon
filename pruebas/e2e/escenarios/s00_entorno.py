"""Sección 0 · Entorno: el servidor contesta, qué módulos tiene y si el contrato se cumple."""

from __future__ import annotations

from bateria.nucleo import Contexto, escenario

from ._comun import es_publica, listados_del_contrato

SECCION = "0 · Entorno y contrato"

# Módulos que tendrá el sistema completo (requisitos §3 y guía de módulos). «compras» lo
# desarrolla Pablo; si no está activo, la batería lo avisa y salta su sección.
MODULOS_ESPERADOS = ["ident", "docs", "terceros", "catalogo", "almacen", "pedidos", "envios", "facturacion",
                     "marketplace", "notif", "correo", "puntos", "rrhh", "flota", "reparto", "compras"]


@escenario("ENT-01", "El servidor y la base de datos responden", seccion=SECCION, requisitos=["RNF-08", "RNF-18"])
def salud(c: Contexto):
    """`/salud` responde «ok» con la base de datos; `?bd=no` (lo que usan las apps para encontrar el
    servidor en la red local, ADR-0022) responde sin consultarla."""
    with c.paso("GET /salud con base de datos"):
        r = c.esperar(c.sin_sesion().get("/salud"), 200)
        c.igual(r.get("estado"), "ok", "estado")
        c.igual(r.get("bd"), "ok", "base de datos")
    with c.paso("GET /salud?bd=no"):
        c.esperar(c.sin_sesion().get("/salud", bd="no"), 200)


@escenario("ENT-02", "Están activos todos los módulos del sistema", seccion=SECCION, requisitos=["RF-01"])
def modulos(c: Contexto):
    """Compara `/modulos` con los módulos que tendrá el sistema completo. Lo que falte se avisa: sus
    escenarios se saltarán."""
    with c.paso("GET /modulos"):
        r = c.esperar(c.sin_sesion().get("/modulos"), 200)
        activos = {m["codigo"] for m in r.json}
    faltan = [m for m in MODULOS_ESPERADOS if m not in activos]
    if faltan:
        c.hallazgo(f"Módulos sin activar en este servidor: {', '.join(faltan)}. Sus escenarios se saltan; "
                   "si ya están hechos, añádelos a AMASON_MODULOS y publica la versión.", ["RF-01"], "media")
    extra = sorted(activos - set(MODULOS_ESPERADOS))
    if extra:
        c.aviso(f"Módulos activos que la batería no conoce todavía: {', '.join(extra)} (añade su sección)")


@escenario("ENT-03", "Todos los listados del contrato responden sin errores", seccion=SECCION,
           requisitos=["RF-114", "RNF-04"])
def listados(c: Contexto):
    """Recorre como superadministrador cada GET del contrato sin parámetros en la ruta (de los módulos
    activos). Ninguno puede dar 5xx ni faltar en el servidor; todos llevan `x-request-id`."""
    s = c.admin
    malos, sin_ruta, sin_id = [], [], []
    for ruta, op in listados_del_contrato(c):
        if ruta in ("/app/escritorio/instalador",):
            continue
        r = s.get(ruta)
        if r.estado >= 500:
            malos.append(f"{ruta} → {r.estado}")
        elif r.es_ruta_inexistente():
            sin_ruta.append(ruta)
        if not r.request_id:
            sin_id.append(ruta)
    with c.paso("Sin respuestas 5xx en los listados"):
        c.comprobar(not malos, "listados con error del servidor: " + "; ".join(malos))
    if sin_ruta:
        c.hallazgo("Rutas del contrato del repositorio que este servidor no tiene (¿versión antigua?): "
                   + ", ".join(sin_ruta), ["RNF-04"], "media")
    with c.paso("Todas las respuestas llevan x-request-id"):
        c.comprobar(not sin_id, "sin x-request-id: " + ", ".join(sin_id))


@escenario("ENT-04", "Errores con formato RFC 9457 y sin detalles internos", seccion=SECCION,
           requisitos=["RNF-05", "RNF-01"])
def errores(c: Contexto):
    """Una ruta que no existe, un id que no existe y un id mal formado devuelven 404/422 con
    `application/problem+json`, título en castellano y sin SQL ni trazas."""
    s = c.admin
    casos = [("/no-existe-e2e", (404,)), ("/terceros/clientes/999999999", (404,)),
             ("/terceros/clientes/abc", (404, 422)), ("/catalogo/articulos/-1", (404, 422)),
             ("/terceros/clientes?tam=0", (422,)), ("/terceros/clientes?pagina=0", (422,))]
    for ruta, codigos in casos:
        if ruta.split("/")[1].split("?")[0] not in c.modulos_activos and not ruta.startswith("/no-existe"):
            continue
        with c.paso(f"GET {ruta}"):
            r = s.get(ruta)
            c.esperar(r, *codigos)
            c.comprobar("problem+json" in r.tipo, f"tipo de contenido {r.tipo!r}, se esperaba application/problem+json")
            cuerpo = r.texto.lower()
            for prohibido in ("select ", "sqlx", "panicked", "src/", ".rs:", "mysql"):
                c.comprobar(prohibido not in cuerpo, f"el error deja ver detalles internos ({prohibido!r})")
            titulo = (r.get("title") or "")
            if titulo in ("Not Found", "Unprocessable Entity", "Bad Request", "Forbidden", "Unauthorized",
                          "Conflict", "Internal Server Error"):
                c.aviso(f"{ruta}: el título del error está en inglés ({titulo!r}); la interfaz lo enseña (RNF-01)")


@escenario("ENT-05", "Sin sesión no se entra en nada protegido", seccion=SECCION, requisitos=["RNF-05", "RF-16"])
def sin_sesion(c: Contexto):
    """Cada GET protegido del contrato responde 401 sin sesión, y uno con un token inventado también."""
    anon = c.sin_sesion()
    abiertas = []
    for ruta, op in listados_del_contrato(c):
        if es_publica(op):
            continue
        r = anon.get(ruta)
        if r.estado != 401:
            abiertas.append(f"{ruta} → {r.estado}")
    with c.paso("Todas las rutas protegidas piden sesión"):
        c.comprobar(not abiertas, "responden sin sesión: " + "; ".join(abiertas))
    with c.paso("Un token inventado no vale"):
        r = c.cliente.peticion("GET", "/ident/sesion", token="0" * 64, quien="token falso")
        c.esperar(r, 401)
