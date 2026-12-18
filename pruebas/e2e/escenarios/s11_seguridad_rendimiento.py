"""Sección 13 · Seguridad transversal, auditoría y tiempos (RNF-05, RNF-08, RNF-13, RF-106, RNF-03, RNF-04)."""

from __future__ import annotations

import statistics
import threading
import time

from bateria.nucleo import Contexto, escenario

from ._comun import clave_nueva, correo_perfil, entrar, listados_del_contrato

SECCION_SEG = "13 · Seguridad y auditoría"
SECCION_REND = "14 · Tiempos de respuesta"

TEXTOS_RAROS = ["%", "_", "'", "\\", "\"; DROP TABLE x; --", "' OR '1'='1", "ñandú 漢字 🚚", "\u0000", "a" * 300]


@escenario("SEG-01", "CORS: un origen ajeno no recibe permiso", seccion=SECCION_SEG, requisitos=["RNF-05", "ADR-0014"])
def cors(c: Contexto):
    """Ni la petición previa (OPTIONS) ni la normal devuelven Access-Control-Allow-Origin para un origen
    que no es de la aplicación."""
    malo = "https://sitio-ajeno.example.com"
    with c.paso("Petición previa"):
        r = c.cliente.peticion("OPTIONS", "/terceros/clientes", cabeceras={
            "Origin": malo, "Access-Control-Request-Method": "GET"}, quien="origen ajeno")
        c.comprobar(r.cabeceras.get("access-control-allow-origin") not in (malo, "*"),
                    "la petición previa da permiso a un origen ajeno")
    with c.paso("Petición normal"):
        r = c.cliente.peticion("GET", "/salud", cabeceras={"Origin": malo}, quien="origen ajeno")
        c.comprobar(r.cabeceras.get("access-control-allow-origin") not in (malo, "*"),
                    "la respuesta da permiso a un origen ajeno")


@escenario("SEG-02", "Textos raros en los buscadores nunca rompen el servidor", seccion=SECCION_SEG,
           requisitos=["RNF-05", "RF-114"], depende=["IDE-01"])
def inyeccion(c: Contexto):
    """Cada listado del contrato con parámetro `buscar` (o `q`) recibe comodines, comillas, SQL, Unicode y
    un texto largo: nunca 5xx."""
    malos = []
    for ruta, op in listados_del_contrato(c):
        nombres = {p.get("name") for p in op.get("parameters", [])}
        param = "buscar" if "buscar" in nombres else ("q" if "q" in nombres else None)
        if not param:
            continue
        for texto in TEXTOS_RAROS:
            r = c.admin.get(ruta, **{param: texto})
            if r.estado >= 500:
                malos.append(f"{ruta}?{param}={texto[:20]!r} → {r.estado}")
    with c.paso("Sin 5xx"):
        c.comprobar(not malos, "; ".join(malos))


@escenario("SEG-03", "Dar de baja a un usuario le cierra la sesión y no le deja entrar", seccion=SECCION_SEG,
           escritura=True, requisitos=["RNF-05", "PI-98", "RNF-08"], depende=["IDE-01"])
def baja_usuario(c: Contexto):
    """Una cuenta temporal con sesión abierta: tras la baja, su token deja de valer y no puede iniciar
    sesión; reactivada, conserva su rol."""
    admin = c.sesion("ADMIN")
    correo, inicial = correo_perfil(c, "baja"), clave_nueva()
    with c.paso("Cuenta temporal con sesión"):
        r = c.esperar(c.admin.post("/ident/usuarios", {"correo": correo, "nombre_visible": c.nombre("baja"),
                                                       "tipo": "interno", "rol": "ALMACEN", "departamento": "ALM",
                                                       "contrasena_inicial": inicial}), 201)
        uid = r["id"]
        c.al_terminar(f"cuenta {correo}", lambda: c.admin.post(f"/ident/usuarios/{uid}/eliminar"))
        s = entrar(c, correo, inicial, "temporal")
    with c.paso("Baja"):
        c.esperar(admin.delete(f"/ident/usuarios/{uid}", motivo="Prueba E2E"), 200, 204)
        c.esperar(s.get("/ident/sesion"), 401)
        r = c.cliente.peticion("POST", "/ident/sesion", json_={"correo": correo, "contrasena": inicial,
                                                               "tipo": "aplicacion"}, quien="temporal")
        c.comprobar(r.estado in (401, 403), f"una cuenta de baja inicia sesión ({r.estado})")
    with c.paso("Reactivar conserva el rol"):
        c.esperar(admin.post(f"/ident/usuarios/{uid}/reactivar"), 200, 204)
        s = entrar(c, correo, inicial, "temporal")
        c.comprobar("almacen.existencias_ver" in s.permisos, "tras reactivar no conserva los permisos de su rol")
        c.esperar(admin.delete(f"/ident/usuarios/{uid}", motivo="Fin de la prueba"), 200, 204)


@escenario("SEG-04", "La auditoría recoge lo hecho por las cuentas de prueba, también lo denegado",
           seccion=SECCION_SEG, requisitos=["RF-106", "RNF-13", "PI-94", "P-11"], depende=["IDE-05"])
def auditoria(c: Contexto):
    """Tras recorrer los perfiles, la auditoría tiene intentos denegados y altas con quién y resultado.
    No se puede escribir en ella por la API. Ventas no la consulta."""
    admin = c.sesion("ADMIN")
    with c.paso("Hay intentos denegados y operaciones correctas"):
        filas = admin.todos("/ident/auditoria", maximo=1000)
        c.comprobar(filas, "la auditoría está vacía")
        resultados = {str(f.get("resultado")) for f in filas}
        c.comprobar(any("deneg" in x for x in resultados), f"no hay intentos denegados ({resultados})")
        c.comprobar(any(f.get("usuario_id") or f.get("usuario") for f in filas), "las filas no dicen quién")
    with c.paso("No se puede escribir ni borrar"):
        c.esperar(admin.post("/ident/auditoria", {"accion": "falsa"}), 404, 405)
    with c.paso("Ventas no la consulta"):
        c.esperar(c.sesion("VENTAS").get("/ident/auditoria"), 403)


@escenario("SEG-05", "Seguimiento público: número inventado y sin datos personales", seccion=SECCION_SEG,
           modulos=["envios"], requisitos=["RF-26", "PI-71", "RNF-05"])
def seguimiento_publico(c: Contexto):
    """Un número inventado da 404 sin pistas; la respuesta pública de un pedido real (si la batería ha
    creado uno) no incluye nombre, dirección ni teléfono."""
    with c.paso("Número inventado"):
        c.esperar(c.sin_sesion().get("/envios/seguimiento/PED-0000-999999"), 404)
    compra = c.compartido.get("compra")
    if compra:
        with c.paso("Sin datos personales"):
            r = c.esperar(c.sin_sesion().get(f"/envios/seguimiento/{compra['pedido_codigo']}"), 200)
            ficha = c.compartido.get("ficha_cliente", {})
            for dato in (ficha.get("telefono"), (ficha.get("direccion") or {}).get("linea1"), ficha.get("apellidos")):
                if dato:
                    c.comprobar(str(dato) not in r.texto, f"el seguimiento público enseña «{dato}»")


@escenario("RND-01", "Tiempo de los listados (mediana de 5 llamadas)", seccion=SECCION_REND,
           requisitos=["RNF-03", "RNF-04"], depende=["IDE-01"])
def tiempos(c: Contexto):
    """Cada listado del contrato se pide 5 veces. Se avisa de los que tienen una mediana de más de
    800 ms. RNF-03 no fija cifra: el informe enseña los tiempos (§7) para comparar entre ejecuciones."""
    lentos = []
    for ruta, _op in listados_del_contrato(c):
        if "instalador" in ruta:
            continue
        ms = []
        for _ in range(5):
            r = c.admin.get(ruta)
            ms.append(r.ms)
        m = statistics.median(ms)
        if m > 800:
            lentos.append(f"{ruta} {m:.0f} ms")
    if lentos:
        c.aviso("listados lentos (mediana > 800 ms): " + ", ".join(lentos))


@escenario("RND-02", "20 usuarios a la vez sin errores", seccion=SECCION_REND, requisitos=["RNF-03", "RNF-04"],
           depende=["IDE-01"])
def concurrencia(c: Contexto):
    """Cuatro perfiles piden a la vez sus pantallas principales (20 hilos, 100 peticiones). Ninguna puede
    dar 5xx ni tardar más de 5 s."""
    perfiles = [c.sesion(p) for p in ("VENTAS", "CONTABILIDAD", "LOGISTICA", "ALMACEN") if p in c.sesiones]
    rutas = {"VENTAS": "/pedidos/pedidos", "CONTABILIDAD": "/facturacion/facturas", "LOGISTICA": "/envios/ordenes",
             "ALMACEN": "/almacen/existencias"}
    errores, tiempos = [], []
    cerrojo = threading.Lock()

    def trabajo(i: int):
        s = perfiles[i % len(perfiles)]
        for _ in range(5):
            ruta = rutas.get(s.rol, "/ident/sesion")
            if ruta.split("/")[1] not in c.modulos_activos and ruta != "/ident/sesion":
                ruta = "/ident/sesion"
            inicio = time.perf_counter()
            r = s.get(ruta)
            ms = (time.perf_counter() - inicio) * 1000
            with cerrojo:
                tiempos.append(ms)
                if r.estado >= 500 or ms > 5000:
                    errores.append(f"{s.rol} {ruta} → {r.estado} en {ms:.0f} ms")
    hilos = [threading.Thread(target=trabajo, args=(i,)) for i in range(20)]
    with c.paso("100 peticiones en 20 hilos"):
        for h in hilos:
            h.start()
        for h in hilos:
            h.join()
        c.comprobar(not errores, "; ".join(errores[:10]))
    if tiempos and max(tiempos) > 2000:
        c.aviso(f"mediana {statistics.median(tiempos):.0f} ms, máximo {max(tiempos):.0f} ms")
