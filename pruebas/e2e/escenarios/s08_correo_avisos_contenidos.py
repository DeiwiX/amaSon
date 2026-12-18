"""Sección 9 · Correo corporativo (RF-93..RF-100), avisos (notif) y textos editables (RF-139, RF-140)."""

from __future__ import annotations

from bateria.datos import CSV_PRUEBA
from bateria.nucleo import Contexto, escenario

from ._comun import esperar_aviso

SECCION_CORREO = "9 · Correo interno"
SECCION_AVISOS = "10 · Avisos y textos de la aplicación"


def _buscar(c: Contexto, quien, carpeta: str, asunto: str, segundos: float = 8.0) -> dict | None:
    """El correo interno viaja por el SMTP propio (ADR-0017): puede tardar un momento en llegar."""
    import time
    fin = time.monotonic() + segundos
    while True:
        r = c.esperar(quien.get("/correo/mensajes", carpeta=carpeta, buscar=asunto), 200)
        m = next((x for x in r.datos if x.get("asunto") == asunto), None)
        if m or time.monotonic() > fin:
            return m
        time.sleep(1)


@escenario("COR-01", "Correo entre trabajadores: enviar, leer, responder y archivar", seccion=SECCION_CORREO,
           escritura=True, irreversible=True, modulos=["correo"], requisitos=["RF-93", "RF-95", "RF-100", "PI-90"],
           depende=["IDE-01"])
def interno(c: Contexto):
    """Ventas escribe a Contabilidad. Llega a su bandeja de entrada sin leer; al abrirlo queda leído;
    la respuesta va en el mismo hilo; se destaca, se archiva, se manda a la papelera y se recupera."""
    ventas, cont = c.sesion("VENTAS"), c.sesion("CONTABILIDAD")
    asunto = c.nombre("¿Facturamos el pedido de la caja?")
    with c.paso("Enviar"):
        c.esperar(ventas.post("/correo/mensajes", {"para": [cont.correo], "asunto": asunto,
                                                   "cuerpo": "Hola:\n\n¿puedes revisarlo? (ficticio)"}), 201, 200)
        c.comprobar(_buscar(c, ventas, "enviados", asunto), "no queda en Enviados")
    with c.paso("Llega a la bandeja de entrada sin leer"):
        m = _buscar(c, cont, "entrada", asunto)
        c.comprobar(m, "no llega a la bandeja de entrada del destinatario")
        c.igual(m.get("leido"), False, "leído al llegar")
        r = c.esperar(cont.get(f"/correo/mensajes/{m['id']}"), 200)
        c.igual((r.get("de") or {}).get("correo"), ventas.correo, "remitente")
    with c.paso("Marcar leído y destacado"):
        c.esperar(cont.patch(f"/correo/mensajes/{m['id']}", {"leido": True, "destacado": True}), 200, 204)
    with c.paso("Responder en el mismo hilo"):
        c.esperar(cont.post("/correo/mensajes", {"para": [ventas.correo], "asunto": "Re: " + asunto,
                                                 "cuerpo": "Sí, lo hago hoy.", "responde_a": m["id"]}), 201, 200)
        r = c.esperar(cont.get(f"/correo/mensajes/{m['id']}/hilo"), 200)
        c.comprobar(len(r.datos or r.get("mensajes", [])) >= 2, "el hilo no tiene la respuesta")
    with c.paso("Archivar, papelera y restaurar"):
        c.esperar(cont.post(f"/correo/mensajes/{m['id']}/mover", {"carpeta": "archivo"}), 200, 204)
        c.comprobar(_buscar(c, cont, "archivo", asunto, 1), "no está en Archivo")
        c.esperar(cont.delete(f"/correo/mensajes/{m['id']}"), 200, 204)
        c.comprobar(_buscar(c, cont, "papelera", asunto, 1), "no está en la papelera")
        c.esperar(cont.post(f"/correo/mensajes/{m['id']}/restaurar"), 200, 204)
    with c.paso("Otro trabajador no puede leerlo"):
        c.esperar(c.sesion("ALMACEN").get(f"/correo/mensajes/{m['id']}"), 404, 403)


@escenario("COR-02", "Validaciones y correo al exterior solo para rangos superiores", seccion=SECCION_CORREO,
           modulos=["correo"], requisitos=["RF-93", "RF-95", "RF-96", "ADR-0017", "PI-86"], depende=["IDE-01"])
def validaciones(c: Contexto):
    """Sin destinatario o con una dirección mal escrita se rechaza indicando «para». Un empleado de
    ventas no escribe a un externo no registrado; el destinatario debe estar dado de alta (PI-86)."""
    ventas = c.sesion("VENTAS")
    with c.paso("Sin destinatario → 422 «para»"):
        r = c.esperar(ventas.post("/correo/mensajes", {"para": [], "cuerpo": "Hola"}), 422)
        c.igual(r.get("campo"), "para", "campo")
    with c.paso("Dirección mal escrita → 422"):
        c.esperar(ventas.post("/correo/mensajes", {"para": ["sin-arroba"], "cuerpo": "Hola"}), 422)
    with c.paso("Externo no registrado → 403/422"):
        c.esperar(ventas.post("/correo/mensajes", {"para": [f"{c.prefijo.lower()}.nadie@example.com"],
                                                   "cuerpo": "Hola"}), 403, 422)
    with c.paso("Destinatarios que puede elegir"):
        r = c.esperar(ventas.get("/correo/destinatarios"), 200)
        c.comprobar(c.sesion("CONTABILIDAD").correo in r.texto, "un compañero no sale entre los destinatarios")


@escenario("COR-03", "Borrador con adjunto y envío", seccion=SECCION_CORREO, escritura=True, irreversible=True,
           modulos=["correo", "docs"], requisitos=["RF-93", "RF-02"], depende=["IDE-01"])
def borrador(c: Contexto):
    """Compras guarda un borrador, le adjunta un CSV y lo envía a Almacén, que descarga el adjunto."""
    compras, alm = c.sesion("COMPRAS"), c.sesion("ALMACEN")
    asunto = c.nombre("Previsión de recepción")
    with c.paso("Borrador y adjunto"):
        r = c.esperar(compras.post("/correo/borradores", {"para": [alm.correo], "cc": [], "asunto": asunto,
                                                          "cuerpo": "Te adjunto la previsión (ficticia)."}), 201)
        bid = r["id"]
        c.esperar(compras.subir("POST", f"/correo/borradores/{bid}/adjuntos", CSV_PRUEBA, "text/csv",
                                nombre="prevision.csv"), 201, 200)
        c.comprobar(_buscar(c, compras, "borradores", asunto, 1), "no está en Borradores")
    with c.paso("Enviar el borrador"):
        c.esperar(compras.post(f"/correo/borradores/{bid}/enviar"), 200, 201, 204)
    with c.paso("Almacén lo recibe y descarga el adjunto"):
        m = _buscar(c, alm, "entrada", asunto)
        c.comprobar(m, "no llega")
        r = c.esperar(alm.get(f"/correo/mensajes/{m['id']}"), 200)
        adj = (r.get("adjuntos") or [{}])[0]
        c.comprobar(adj, "el correo llega sin adjunto")
        doc = adj.get("documento_id") or adj.get("id") or adj.get("documento")
        d = c.esperar(alm.get(f"/correo/mensajes/{m['id']}/adjuntos/{doc}"), 200)
        c.igual(d.bruto, CSV_PRUEBA, "contenido del adjunto")


@escenario("COR-04", "Reglas del filtro de correo (solo administración)", seccion=SECCION_CORREO, escritura=True,
           modulos=["correo"], requisitos=["RF-99"], depende=["IDE-01"])
def reglas(c: Contexto):
    """El administrador crea una regla que manda a spam un remitente, la desactiva y la borra; Ventas no
    puede gestionar reglas."""
    admin = c.sesion("ADMIN")
    cuerpo = {"nombre": c.nombre("spam de prueba"), "accion": "a_spam", "activa": True, "prioridad": 50,
              "condicion": {"dominio": f"{c.prefijo.lower()}-spam.example.com"}}
    with c.paso("Ventas no gestiona reglas"):
        c.esperar(c.sesion("VENTAS").post("/correo/reglas", cuerpo), 403)
    with c.paso("Crear, desactivar y borrar"):
        r = c.esperar(admin.post("/correo/reglas", cuerpo), 201)
        rid = r["id"]
        c.al_terminar("regla de correo", lambda: c.admin.delete(f"/correo/reglas/{rid}"))
        c.esperar(admin.patch(f"/correo/reglas/{rid}", {"activa": False}), 200, 204)
        c.esperar(admin.delete(f"/correo/reglas/{rid}"), 200, 204)


@escenario("NOT-01", "Avisos: resumen, leer y confirmar", seccion=SECCION_AVISOS, escritura=True, modulos=["notif"],
           requisitos=["RF-88", "RF-130", "PI-77"], depende=["FLO-01"])
def avisos(c: Contexto):
    """El repartidor tiene el aviso de la furgoneta asignada; el resumen cuenta los no leídos, se marca
    uno como leído y después todos. Otro usuario no puede leer un aviso ajeno."""
    rep = c.sesion("REPARTIDOR")
    with c.paso("Aviso de la asignación"):
        a = esperar_aviso(c, rep, "flota.vehiculo_asignado")
        c.comprobar(a, "no llega el aviso de vehículo asignado")
    with c.paso("Resumen y leer"):
        r = c.esperar(rep.get("/notif/avisos/resumen"), 200)
        c.comprobar(r.get("no_leidos", 0) >= 1, "el resumen no cuenta los no leídos")
        c.esperar(rep.post(f"/notif/avisos/{a['id']}/leer"), 200, 204)
        c.esperar(rep.post("/notif/avisos/leer-todos"), 200, 204)
        c.igual(c.esperar(rep.get("/notif/avisos/resumen"), 200).get("no_leidos"), 0, "no leídos tras leer todos")
    with c.paso("Un aviso ajeno → 404"):
        c.esperar(c.sesion("VENTAS").get(f"/notif/avisos/{a['id']}"), 404, 403)


@escenario("CON-01", "Textos de la aplicación servidos desde la base de datos", seccion=SECCION_AVISOS,
           requisitos=["RF-139", "RN-27"], depende=["IDE-01"])
def textos(c: Contexto):
    """Las pantallas piden sus textos al servidor sin sesión. Administración ve el inventario de
    pantallas y textos; Ventas no."""
    admin = c.sesion("ADMIN")
    with c.paso("Inventario de pantallas y textos"):
        r = c.esperar(admin.get("/contenidos/gestion/textos", tam=5), 200)
        c.comprobar(r.datos, "no hay textos sembrados")
        c.compartido["texto"] = r.datos[0]
        c.esperar(admin.get("/contenidos/gestion/pantallas"), 200)
    with c.paso("Una pantalla pide sus textos sin sesión"):
        pantalla = c.compartido["texto"]["pantalla"]
        r = c.esperar(c.sin_sesion().get("/contenidos", pantalla=pantalla), 200)
        if not (r.get("textos") or {}):
            c.hallazgo(f"GET /contenidos?pantalla={pantalla} devuelve los textos vacíos aunque la gestión los "
                       "tiene: las pantallas no podrán mostrarlos (RF-139).", ["RF-139"], "media")
    with c.paso("Ventas no gestiona textos"):
        c.esperar(c.sesion("VENTAS").get("/contenidos/gestion/textos"), 403)


@escenario("CON-02", "Cambiar un texto, ver su historial y restaurarlo", seccion=SECCION_AVISOS, escritura=True,
           irreversible=True, requisitos=["RF-140", "RF-106", "PI-115"], depende=["CON-01"])
def editar_texto(c: Contexto):
    """El administrador cambia un texto (con la versión que tenía), un segundo cambio con la versión
    vieja da 409, el historial tiene las dos versiones y se restaura la original."""
    admin, t = c.sesion("ADMIN"), c.compartido["texto"]
    clave, original, version = t["clave"], t["valor"], t["version"]
    nuevo = (original + " ·")[: t.get("longitud_max") or 200]
    with c.paso("Cambiar"):
        c.esperar(admin.put(f"/contenidos/textos/{clave}", {"valor": nuevo, "version": version,
                                                           "motivo": "Prueba E2E"}), 200, 204)
        c.al_terminar(f"texto {clave}", lambda: _restaurar(c, clave, version))
    with c.paso("Versión vieja → 409"):
        c.esperar(admin.put(f"/contenidos/textos/{clave}", {"valor": "x", "version": version}), 409)
    with c.paso("Historial y restauración"):
        r = c.esperar(admin.get(f"/contenidos/textos/{clave}/versiones"), 200)
        c.comprobar(len(r.datos or r.json or []) >= 2, "el historial no tiene las dos versiones")
        _restaurar(c, clave, version)
        r = c.esperar(admin.get("/contenidos/gestion/textos", buscar=clave), 200)
        x = next((x for x in r.datos if x["clave"] == clave), {})
        c.igual(x.get("valor"), original, "texto tras restaurar")


def _restaurar(c: Contexto, clave: str, version: int):
    r = c.admin.get("/contenidos/gestion/textos", buscar=clave)
    x = next((x for x in r.datos if x["clave"] == clave), None)
    if not x or x.get("version") == version:
        return None
    return c.admin.post(f"/contenidos/textos/{clave}/versiones/{version}/restaurar",
                        {"version": x["version"], "motivo": "Restaurado por la batería E2E"})
