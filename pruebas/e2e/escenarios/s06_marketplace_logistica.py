"""Sección 6 · Procesos de §7 de punta a punta: compra, envío, reparto, cancelación y devolución.

Marketplace [PROPUESTA · RL2] → orden de envío (RF-143) → Logística → reparto automático (ADR-0023)
→ app del repartidor → entrega → seguimiento del cliente; cancelación en reparto (§7.3) y
devolución (§7.2). Depende de PI-09, PI-119, PI-120, PI-122, PI-36, PI-38 y PI-110 (abiertos): lo
que se comprueba aquí es lo implementado hoy, marcado como provisional en el código.

Dos pasos no tienen todavía ruta en la API y se hacen con `--mysql` contra la BD de PRUEBAS (si no,
el escenario se salta y queda el hallazgo):
- vincular la cuenta del cliente a su ficha (registro propio del cliente, PI-68);
- marcar los paquetes como preparados en el almacén (lo hará el simulador, ADR-0023).
"""

from __future__ import annotations

import datetime as dt

from bateria.datos import HOY
from bateria.nucleo import Contexto, escenario

from ._comun import aplanar, clave_nueva, crear, entrar, esperar_aviso, generador, sql

# Firma ficticia: PNG de 1×1 en base64 (RN-02).
FIRMA_FICTICIA = ("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==")

SECCION = "6 · Marketplace, envío y reparto (§7)"


def _fecha_reparto(c: Contexto, desplazamiento: int = 0) -> str:
    """Un día laborable lejano y sin rutas todavía: un día solo se planifica una vez. Cada llamada de
    la misma ejecución devuelve un día distinto."""
    usadas = c.compartido.setdefault("fechas_reparto", set())
    d = HOY + dt.timedelta(days=90 + int(c.ejecucion[-5:]) % 600 + desplazamiento)
    for _ in range(60):
        if d.weekday() < 5 and d.isoformat() not in usadas:
            r = c.sesion("LOGISTICA").get("/reparto/rutas", fecha=d.isoformat())
            if r.estado == 200 and not r.datos:
                usadas.add(d.isoformat())
                return d.isoformat()
        d += dt.timedelta(days=1)
    c.saltar("no se encuentra un día sin rutas planificadas en los próximos dos meses")
    return ""


def _centro_logistico(c: Contexto) -> dict:
    """El centro logístico es el primer almacén de alta (ADR-0023, plan de reparto §1)."""
    r = c.esperar(c.admin.get("/almacen/almacenes", tam=200), 200)
    de_alta = sorted((a for a in r.datos if a.get("estado", "alta") == "alta"), key=lambda a: int(a["id"]))
    c.comprobar(de_alta, "no hay ningún almacén de alta")
    return de_alta[0]


def _mover(c: Contexto, orden_id: str, *estados: str) -> dict:
    log = c.sesion("LOGISTICA")
    r = None
    for e in estados:
        r = c.esperar(log.post(f"/envios/ordenes/{orden_id}/estado", {"estado": e}), 200, que=f"orden a «{e}»")
    return r.json if r else {}


def _orden_por_codigo(c: Contexto, codigo: str) -> dict:
    r = c.esperar(c.sesion("LOGISTICA").get("/envios/ordenes", q=codigo), 200)
    o = next((x for x in r.datos if x.get("codigo") == codigo), None)
    c.comprobar(o, f"la orden {codigo} no está en la bandeja de Logística")
    return o


def _preparar_paquetes(c: Contexto, orden_codigo: str, comprobar: bool = False) -> None:
    """Almacén marca la orden como preparada (POST /envios/ordenes/{id}/preparada, RF-37). Con
    `comprobar`, además: Ventas no puede (403) y marcarla otra vez da 409. Si el servidor aún no tiene
    la ruta, se apunta el hallazgo y se hace con --mysql en la BD de pruebas."""
    if c.ruta_existe("POST", "/envios/ordenes/{id}/preparada"):
        o = _orden_por_codigo(c, orden_codigo)
        alm = c.sesion("ALMACEN")
        if comprobar:
            c.esperar(c.sesion("VENTAS").post(f"/envios/ordenes/{o['id']}/preparada"), 403)
        r = c.esperar(alm.post(f"/envios/ordenes/{o['id']}/preparada"), 200)
        if comprobar:
            c.comprobar(r.get("preparada_en"), f"la ficha no trae preparada_en: {r.texto[:200]}")
            c.igual(r.get("estado"), "en_preparacion", "la orden sigue en preparación")
            c.esperar(alm.post(f"/envios/ordenes/{o['id']}/preparada"), 409)
        return
    c.hallazgo("No hay ruta en la API para que Almacén marque los paquetes de una orden como preparados: "
               "con el simulador apagado el reparto automático no encuentra nada que planificar. Con el "
               "simulador encendido (ADR-0023) lo hace él; la batería lo hace con --mysql en la BD de pruebas "
               "para no depender de sus tiempos.", ["RF-37", "RF-51", "PI-110"], "media")
    sql(c, "UPDATE envios_paquete p JOIN envios_envio e ON e.id = p.envio_id JOIN envios_orden o ON "
           f"o.id = e.orden_id SET p.preparado_en = UTC_TIMESTAMP(3) WHERE o.codigo = '{orden_codigo}' "
           "AND p.preparado_en IS NULL")


def _comprar(c: Contexto, unidades: int) -> dict:
    cli = c.sesion("CLIENTE")
    r = c.esperar(cli.post("/marketplace/compras", {"lineas": [{"articulo_id": c.compartido["articulo_caja"]["id"],
                                                               "cantidad": unidades}]}), 201)
    compra = r.json
    c.al_terminar(f"orden {compra.get('orden_codigo')}",
                  lambda: _cancelar_si_abierta(c, compra.get("orden_codigo")))
    return compra


def _cancelar_si_abierta(c: Contexto, codigo: str | None):
    if not codigo:
        return None
    r = c.admin.get("/envios/ordenes", q=codigo)
    for o in r.datos:
        if o.get("codigo") == codigo and o.get("estado") not in ("entregada", "cancelada", "devuelta"):
            return c.admin.post(f"/envios/ordenes/{o['id']}/estado", {"estado": "cancelada",
                                                                     "nota": "Limpieza E2E"})
    return None


@escenario("MKT-01", "Escaparate público con precio, impuesto y disponibilidad", seccion=SECCION,
           escritura=True, modulos=["marketplace", "almacen", "catalogo"], requisitos=["RF-142", "RF-114"],
           depende=["ALM-02"])
def escaparate(c: Contexto):
    """Se dejan 20 cajas en el centro logístico. Sin sesión, el escaparate encuentra la caja con su
    precio, su impuesto y disponibilidad; la ficha pública no enseña datos internos (proveedores ni
    precio de compra)."""
    alm_s, a = c.sesion("ALMACEN"), c.compartido["articulo_caja"]
    with c.paso("Stock en el centro logístico"):
        centro = _centro_logistico(c)
        c.compartido["centro"] = centro
        propio = c.compartido.get("almacen")
        if propio and str(propio["id"]) != str(centro["id"]):
            # El stock de ALM-02 está en otro almacén: se saca para que la compra salga del centro.
            for e in c.admin.get("/almacen/existencias", almacen_id=propio["id"], articulo_id=a["id"]).datos:
                if e.get("cantidad"):
                    c.esperar(alm_s.post("/almacen/movimientos", {"almacen_id": propio["id"], "articulo_id": a["id"],
                                                                  "tipo": "salida", "cantidad": e["cantidad"]}), 201)
        c.esperar(alm_s.post("/almacen/movimientos", {"almacen_id": centro["id"], "articulo_id": a["id"],
                                                      "tipo": "entrada", "cantidad": 20,
                                                      "observaciones": "Stock E2E para el Marketplace"}), 201)

        def sacar():
            for e in c.admin.get("/almacen/existencias", almacen_id=centro["id"], articulo_id=a["id"]).datos:
                if e.get("cantidad"):
                    c.admin.post("/almacen/movimientos", {"almacen_id": centro["id"], "articulo_id": a["id"],
                                                          "tipo": "salida", "cantidad": e["cantidad"],
                                                          "observaciones": "Limpieza E2E"})
        c.al_terminar("stock de prueba del centro logístico", sacar)
    with c.paso("Búsqueda sin sesión"):
        r = c.esperar(c.sin_sesion().get("/marketplace/escaparate", q=c.prefijo), 200)
        x = next((x for x in r.datos if str(x.get("id", x.get("articulo_id"))) == str(a["id"])), None)
        c.comprobar(x, "la caja no sale en el escaparate")
    with c.paso("Ficha pública sin datos internos"):
        r = c.esperar(c.sin_sesion().get(f"/marketplace/escaparate/{a['id']}"), 200)
        texto = r.texto.lower()
        c.comprobar("precio_compra" not in texto and "proveedor" not in texto,
                    "la ficha pública enseña proveedores o precio de compra")


@escenario("MKT-02", "Una clienta se registra en el portal y administración acepta su alta", seccion=SECCION,
           escritura=True, modulos=["marketplace", "terceros"], requisitos=["RF-26", "RF-70", "PI-68", "RN-21", "RF-98"],
           depende=["IDE-01"])
def vincular(c: Contexto):
    """Registro propio del portal (PI-68): sin sesión pide el alta con su contraseña; queda en la cola
    de solicitudes; Ventas no la puede aceptar y administración sí, lo que crea su ficha y su cuenta ya
    vinculadas. La clienta entra con la contraseña que eligió y ve «Mis compras». Desde aquí es la
    clienta de los escenarios del Marketplace y del reparto.

    Si el servidor aún no tiene el registro propio, se vincula la cuenta de IDE-01 a una ficha con
    --mysql en la BD de pruebas y se apunta el hallazgo."""
    g = generador(c)
    if not c.ruta_existe("POST", "/terceros/solicitudes/alta-cliente"):
        return _vincular_por_sql(c)
    correo = f"e2e.{c.ejecucion[2:]}.lucia@amason.es"
    clave = clave_nueva()
    cuerpo = {"tipo": "particular", "nombre": c.nombre("Lucía"), "apellidos": "Compradora Ficticia",
              "documento_fiscal": g.dni(), "email": correo, "telefono": g.telefono(), "direccion": g.direccion(7),
              "contrasena": clave, "comentario": "Alta de prueba de la batería E2E"}
    with c.paso("Pide el alta sin sesión; datos incompletos → 422"):
        c.esperar(c.sin_sesion().post("/terceros/solicitudes/alta-cliente", {**cuerpo, "email": "no-es-correo"}), 422)
        sol = c.esperar(c.sin_sesion().post("/terceros/solicitudes/alta-cliente", cuerpo), 201)["id"]
    with c.paso("Antes de aceptarla no puede entrar"):
        r = c.cliente.peticion("POST", "/ident/sesion", json_={"correo": correo, "contrasena": clave,
                                                               "tipo": "aplicacion"}, quien="CLIENTA")
        c.comprobar(r.estado in (401, 403, 422), f"entra antes de aceptar el alta ({r.estado})")
    with c.paso("Ventas no la acepta; administración sí"):
        c.esperar(c.sesion("VENTAS").post(f"/terceros/solicitudes/{sol}/aprobar-alta", {}), 403)
        r = c.esperar(c.admin.post(f"/terceros/solicitudes/{sol}/aprobar-alta", {}), 200)
        c.esperar(c.admin.post(f"/terceros/solicitudes/{sol}/aprobar-alta", {}), 409)
        ficha_id = r.get("ficha_id")
        c.comprobar(ficha_id, f"la respuesta no dice qué ficha se ha creado: {r.texto[:300]}")
        ficha = aplanar(c.esperar(c.admin.get(f"/terceros/clientes/{ficha_id}"), 200).json, ficha_id)
        c.compartido["ficha_cliente"] = ficha
        c.al_terminar("ficha de la clienta", lambda: c.admin.delete(f"/terceros/clientes/{ficha_id}",
                                                                    motivo="Limpieza E2E"))
    with c.paso("Entra con su contraseña y ve «Mis compras»"):
        s = entrar(c, correo, clave, "CLIENTE")
        c.al_terminar("cuenta de la clienta", lambda: c.admin.delete(f"/ident/usuarios/{s.usuario_id}",
                                                                     motivo="Limpieza E2E"))
        c.esperar(s.get("/marketplace/mis-compras"), 200)
        c.sesiones["CLIENTE"] = s
        c.compartido["clave_CLIENTE"] = clave


def _vincular_por_sql(c: Contexto):
    s, g = c.sesion("CLIENTE"), generador(c)
    with c.paso("Ficha de cliente con el correo de la cuenta"):
        ficha = crear(c, c.sesion("VENTAS"), "/terceros/clientes", {
            "tipo": "particular", "nombre": c.nombre("Lucía"), "apellidos": "Compradora Ficticia",
            "documento_fiscal": g.dni(), "email": s.correo, "telefono": g.telefono(), "direccion": g.direccion(7)})
        c.compartido["ficha_cliente"] = ficha
        c.al_terminar("ficha de la clienta", lambda: c.admin.delete(f"/terceros/clientes/{ficha['id']}",
                                                                    motivo="Limpieza E2E"))
    c.hallazgo("El servidor no tiene el registro propio de clientes del portal (POST /terceros/solicitudes/"
               "alta-cliente): una cuenta de cliente no se puede vincular a su ficha por la API.",
               ["PI-68", "RF-70", "RF-142"], "alta")
    with c.paso("Vincular en la BD de pruebas (--mysql)"):
        sql(c, f"UPDATE terceros_cliente SET usuario_id = {int(s.usuario_id)} WHERE id = {int(ficha['id'])}")
        c.esperar(s.get("/marketplace/mis-compras"), 200)


@escenario("MKT-03", "Compra en el Marketplace: pedido y orden de envío a la vez", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["marketplace", "envios", "pedidos"],
           requisitos=["RF-142", "RF-143", "RF-144", "RF-18", "RN-22", "RF-19"], depende=["MKT-01", "MKT-02"])
def compra(c: Contexto):
    """La clienta compra 2 cajas: se crean el pedido (canal marketplace, con el precio y el IVA del
    catálogo) y la orden de envío. Sin sesión da 401, el personal 403, 0 unidades 422 y la gestión no
    puede crear pedidos de canal marketplace. «Mis compras» la enseña."""
    cli, a = c.sesion("CLIENTE"), c.compartido["articulo_caja"]
    carrito = {"lineas": [{"articulo_id": a["id"], "cantidad": 2}]}
    with c.paso("Sin sesión 401; personal 403; 0 unidades 422"):
        c.esperar(c.sin_sesion().post("/marketplace/compras", carrito), 401)
        c.esperar(c.sesion("VENTAS").post("/marketplace/compras", carrito), 403)
        c.esperar(cli.post("/marketplace/compras", {"lineas": [{"articulo_id": a["id"], "cantidad": 0}]}), 422)
    with c.paso("Compra de 2 cajas"):
        compra = _comprar(c, 2)
        c.compartido["compra"] = compra
        c.comprobar(str(compra.get("pedido_codigo", "")).startswith("PED-"), f"código de pedido {compra}")
        c.comprobar(str(compra.get("orden_codigo", "")).startswith("ENV-"), f"código de orden {compra}")
        esperado = round(a["precio_venta"]["centimos"] * 2 * 1.21)
        c.comprobar(abs((compra.get("total") or {}).get("centimos", 0) - esperado) <= 1,
                    f"total {compra.get('total')} y se esperaba {esperado} (2 × precio + 21 %)")
    if c.args.mysql and c.args.entorno == "pruebas":
        with c.paso("Correo de confirmación con la factura en PDF en la cola de salida (ADR-0025)"):
            uid = int(c.sesion("CLIENTE").usuario_id)
            filas = sql(c, "SELECT c.adjunto_tipo FROM notif_correo c JOIN notif_notificacion n ON "
                           f"n.id = c.notificacion_id WHERE n.usuario_id = {uid} "
                           "AND n.evento = 'marketplace.compra_confirmada'")
            c.comprobar(filas.strip(), "no hay correo de confirmación de la compra para la clienta")
            c.comprobar("pdf" in filas.lower(), f"el correo de confirmación no lleva la factura en PDF: {filas!r}")
    with c.paso("La gestión no crea pedidos del canal marketplace"):
        r = c.esperar(c.sesion("VENTAS").post("/pedidos/pedidos", {
            "cliente_id": c.compartido["ficha_cliente"]["id"], "canal": "marketplace",
            "lineas": [{"articulo_id": a["id"], "cantidad": 1}]}), 422)
        c.igual(r.get("campo"), "canal", "campo")
    with c.paso("«Mis compras» y «Mis pedidos»"):
        r = c.esperar(cli.get("/marketplace/mis-compras"), 200)
        c.comprobar(any(x.get("pedido_codigo") == compra["pedido_codigo"] for x in r.datos), "no sale en Mis compras")
        c.esperar(cli.get("/pedidos/mis-pedidos"), 200)
        c.esperar(c.sesion("CLIENTE2").get("/marketplace/mis-compras"), 200, 404, 409)


@escenario("LOG-01", "Logística recibe la orden y la prepara", seccion=SECCION, escritura=True, irreversible=True,
           modulos=["envios"], requisitos=["RF-20", "RF-25", "RF-143", "PI-12"], depende=["MKT-03"])
def bandeja(c: Contexto):
    """La orden aparece en la bandeja de Logística con sus pasos siguientes. Ventas no la mueve (403) y
    no se salta pasos (recibida → entregada da 409). Pasa a «en preparación» y sus paquetes quedan
    preparados en el almacén."""
    compra = c.compartido["compra"]
    with c.paso("En la bandeja de Logística"):
        o = _orden_por_codigo(c, compra["orden_codigo"])
        c.compartido["orden"] = o
        c.igual(o.get("estado"), "recibida", "estado inicial")
        r = c.esperar(c.sesion("LOGISTICA").get(f"/envios/ordenes/{o['id']}"), 200)
        c.comprobar("en_preparacion" in (r.get("siguientes") or []), f"siguientes: {r.get('siguientes')}")
    with c.paso("Ventas no la mueve; no se salta pasos"):
        c.esperar(c.sesion("VENTAS").post(f"/envios/ordenes/{o['id']}/estado", {"estado": "en_preparacion"}), 403)
        c.esperar(c.sesion("LOGISTICA").post(f"/envios/ordenes/{o['id']}/estado", {"estado": "entregada"}), 409)
    with c.paso("A preparación"):
        _mover(c, o["id"], "en_preparacion")
    with c.paso("Paquetes preparados en el almacén"):
        _preparar_paquetes(c, compra["orden_codigo"], comprobar=True)


@escenario("REP-01", "Reparto automático del día con la furgoneta y el repartidor", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["reparto", "flota"],
           requisitos=["RF-37", "RF-38", "RF-44", "RF-49", "RN-01", "PI-28", "PI-36"],
           depende=["LOG-01", "FLO-02", "RRH-02"])
def planificar(c: Contexto):
    """Logística planifica un día: la orden entra en la ruta de la furgoneta del repartidor con su hora
    estimada y pasa a «en tránsito». Ventas no puede planificar y el mismo día no se planifica dos
    veces. El repartidor ve su ruta en «Mis rutas»."""
    log, o = c.sesion("LOGISTICA"), c.compartido["orden"]
    fecha = _fecha_reparto(c)
    c.compartido["fecha_reparto"] = fecha
    with c.paso("Las zonas de Málaga existen"):
        r = c.esperar(log.get("/reparto/zonas"), 200)
        c.comprobar(any(str(z.get("codigo", "")).startswith("MLG-") for z in (r.datos or r.json or [])),
                    "no hay zonas MLG-*")
    with c.paso("Ventas no planifica; fecha mal escrita → 422"):
        c.esperar(c.sesion("VENTAS").post("/reparto/planificar", {"fecha": fecha}), 403)
        c.esperar(log.post("/reparto/planificar", {"fecha": "17/12/2026"}), 422)
    with c.paso(f"Planificar el {fecha}"):
        r = c.esperar(log.post("/reparto/planificar", {"fecha": fecha}), 201, 200)
        c.comprobar(r.get("paradas", 0) >= 1, f"la planificación no crea paradas: {r.texto[:300]}")
        if r.get("sin_hueco"):
            c.aviso(f"paquetes sin hueco en ninguna furgoneta: {r.get('sin_hueco')}")
    with c.paso("El mismo día otra vez → 409"):
        c.esperar(log.post("/reparto/planificar", {"fecha": fecha}), 409)
    with c.paso("La orden va en una ruta con hora estimada"):
        r = c.esperar(log.get("/reparto/rutas", fecha=fecha), 200)
        rutas = r.json if isinstance(r.json, list) else r.datos
        ruta = next((x for x in rutas if any(str(p.get("orden_id")) == str(o["id"]) for p in x.get("paradas", []))),
                    None)
        c.comprobar(ruta, "la orden no está en ninguna ruta del día")
        parada = next(p for p in ruta["paradas"] if str(p.get("orden_id")) == str(o["id"]))
        c.comprobar(parada.get("hora_estimada"), "la parada no tiene hora estimada (RF-28)")
        c.compartido.update(ruta=ruta, parada=parada)
        c.igual(_orden_por_codigo(c, o["codigo"]).get("estado"), "en_transito", "estado de la orden")
        if str(ruta.get("vehiculo_id")) != str(c.compartido["vehiculo"]["id"]):
            c.aviso("la orden no va en la furgoneta de la prueba (había otras disponibles)")
    with c.paso("El repartidor ve su ruta; Ventas no"):
        if str(ruta.get("vehiculo_id")) == str(c.compartido["vehiculo"]["id"]):
            r = c.esperar(c.sesion("REPARTIDOR").get("/reparto/mis-rutas"), 200)
            c.comprobar(str(ruta["id"]) in r.texto, "la ruta no sale en «Mis rutas»")
        c.esperar(c.sesion("VENTAS").get(f"/reparto/rutas/{ruta['id']}"), 403)


@escenario("REP-02", "Seguimiento del cliente y público durante el reparto", seccion=SECCION,
           modulos=["reparto", "envios"], requisitos=["RF-26", "RF-28", "RF-135", "PI-71"], depende=["REP-01"])
def seguimiento(c: Contexto):
    """La clienta ve su envío con las paradas que faltan y la hora estimada, sin la posición exacta;
    otra clienta no lo ve (404) y el personal de ventas tampoco (403). El seguimiento público por número
    de pedido responde sin sesión."""
    numero = c.compartido["compra"]["pedido_codigo"]
    with c.paso("La clienta"):
        r = c.esperar(c.sesion("CLIENTE").get(f"/reparto/seguimiento/{numero}"), 200)
        c.comprobar(r.get("hora_estimada"), "sin hora estimada")
        c.comprobar("latitud" not in (r.json or {}) or r.get("paradas_antes", 99) < 7,
                    "enseña la posición con 7 o más paradas por delante (RF-135)")
    with c.paso("Otra clienta → 404; Ventas → 403"):
        c.esperar(c.sesion("CLIENTE2").get(f"/reparto/seguimiento/{numero}"), 404)
        c.esperar(c.sesion("VENTAS").get(f"/reparto/seguimiento/{numero}"), 403)
    with c.paso("Seguimiento público por número de pedido"):
        r = c.esperar(c.sin_sesion().get(f"/envios/seguimiento/{numero}"), 200)
        c.comprobar("en_transito" in r.texto or "transito" in r.texto, f"estado público: {r.texto[:200]}")


@escenario("REP-03", "El repartidor sale, falla un intento y entrega en el segundo", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["reparto", "envios"],
           requisitos=["RF-49", "RF-52", "RF-51", "RF-39", "RF-88", "PI-49", "PI-50"], depende=["REP-01"])
def entrega(c: Contexto):
    """El repartidor inicia la ruta (la orden pasa a «en reparto»), registra «ausente» (la parada se
    repite al final), no puede volver a registrar la misma parada y entrega en el segundo intento. Un
    resultado inventado se rechaza. La clienta recibe avisos del cambio de estado.
    [PROVISIONAL · PI-112] La verificación con DNI y firma (RF-52) aún no se pide."""
    rep, ruta, parada = c.sesion("REPARTIDOR"), c.compartido["ruta"], c.compartido["parada"]
    o = c.compartido["orden"]
    if str(ruta.get("vehiculo_id")) != str(c.compartido["vehiculo"]["id"]):
        c.saltar("la orden fue a otra furgoneta: el repartidor de prueba no puede registrar la entrega")
    with c.paso("Iniciar la ruta; dos veces → 409"):
        c.esperar(c.sesion("VENTAS").post(f"/reparto/rutas/{ruta['id']}/iniciar"), 403)
        c.esperar(rep.post(f"/reparto/rutas/{ruta['id']}/iniciar"), 200)
        c.esperar(rep.post(f"/reparto/rutas/{ruta['id']}/iniciar"), 409)
        c.igual(_orden_por_codigo(c, o["codigo"]).get("estado"), "en_reparto", "estado de la orden")
    with c.paso("Resultado inventado → 422"):
        c.esperar(rep.post(f"/reparto/paradas/{parada['id']}/intentos", {"resultado": "perdido"}), 422)
    with c.paso("Foto del justificante que no es una imagen → 422 (hoja del cliente, 21 dic)"):
        c.esperar(rep.post(f"/reparto/paradas/{parada['id']}/intentos",
                           {"resultado": "ausente", "justificante": "data:image/gif;base64,R0lGODlh"}), 422)
    with c.paso("Primer intento: ausente, con la foto del justificante"):
        r = c.esperar(rep.post(f"/reparto/paradas/{parada['id']}/intentos",
                               {"resultado": "ausente", "observaciones": "No contesta (ficticio)",
                                "justificante": FIRMA_FICTICIA}), 200)
        c.compartido["fallida_con_foto"] = True
        segunda = next((p for p in r.get("paradas", []) if str(p.get("orden_id")) == str(o["id"])
                        and p.get("estado") == "pendiente"), None)
        c.comprobar(segunda, "tras «ausente» no queda un segundo intento pendiente (PI-49)")
    with c.paso("La misma parada otra vez → 409"):
        c.esperar(rep.post(f"/reparto/paradas/{parada['id']}/intentos", {"resultado": "entregado"}), 409)
    with c.paso("Entregar sin DNI ni firma → 422 (RN-02)"):
        c.esperar(rep.post(f"/reparto/paradas/{segunda['id']}/intentos", {"resultado": "entregado"}), 422)
    with c.paso("Segundo intento: entregado con DNI y firma [PROVISIONAL · PI-112]"):
        prueba = {"nombre": "Destinataria Ficticia", "es_destinatario": True, "documento_tipo": "dni",
                  "documento_numero": "12345678Z", "firma": FIRMA_FICTICIA}
        c.esperar(rep.post(f"/reparto/paradas/{segunda['id']}/intentos",
                           {"resultado": "entregado", "prueba": prueba}), 200)
        c.igual(_orden_por_codigo(c, o["codigo"]).get("estado"), "entregada", "estado de la orden")
    with c.paso("«Mis compras» refleja la entrega y deja devolver"):
        r = c.esperar(c.sesion("CLIENTE").get("/marketplace/mis-compras"), 200)
        x = next((x for x in r.datos if x.get("pedido_codigo") == c.compartido["compra"]["pedido_codigo"]), {})
        c.igual(x.get("estado_envio"), "entregada", "estado del envío en Mis compras")
        c.comprobar(x.get("puede_devolver"), "no deja devolver una compra recién entregada (RF-73, RF-78)")
    with c.paso("La clienta tiene avisos del envío (RF-88)"):
        if not esperar_aviso(c, c.sesion("CLIENTE"), "envios.estado_cambiado", 20):
            c.aviso("la clienta no tiene avisos de los cambios de estado (RF-88; con el Marketplace "
                    "configurado llegan por el aviso firmado de ADR-0018)")


@escenario("REP-04", "Cerrar la ruta", seccion=SECCION, escritura=True, irreversible=True, modulos=["reparto"],
           requisitos=["RF-39", "RN-08", "RN-10"], depende=["REP-03"])
def cerrar(c: Contexto):
    """El repartidor (o Logística) cierra la ruta terminada; cerrarla dos veces da 409."""
    rep, ruta = c.sesion("REPARTIDOR"), c.compartido["ruta"]
    with c.paso("Cerrar"):
        c.esperar(rep.post(f"/reparto/rutas/{ruta['id']}/cerrar"), 200)
        r = c.esperar(c.sesion("LOGISTICA").get(f"/reparto/rutas/{ruta['id']}"), 200)
        c.igual(r.get("estado"), "finalizada", "estado de la ruta")
    with c.paso("Otra vez → 409"):
        c.esperar(rep.post(f"/reparto/rutas/{ruta['id']}/cerrar"), 409)


@escenario("REP-05", "Cancelación durante el reparto: aviso al repartidor y sin entrega (§7.3)",
           seccion=SECCION, escritura=True, irreversible=True, modulos=["reparto", "envios", "marketplace", "notif"],
           requisitos=["RF-74", "RF-55", "RF-82", "RN-10"], depende=["REP-04"])
def cancelacion(c: Contexto):
    """Una segunda compra sale a reparto otro día. La clienta la cancela con la furgoneta en la calle
    (otra clienta no puede; dos veces da 409): el repartidor recibe un aviso que debe confirmar, la
    parada queda anulada y no se puede entregar; al cerrar la ruta la mercancía vuelve al almacén.
    Si el servidor aún no tiene la cancelación del cliente, la hace Logística y se apunta el hallazgo."""
    log, rep = c.sesion("LOGISTICA"), c.sesion("REPARTIDOR")
    with c.paso("Segunda compra, preparada y planificada"):
        compra = _comprar(c, 1)
        o = _orden_por_codigo(c, compra["orden_codigo"])
        _mover(c, o["id"], "en_preparacion")
        _preparar_paquetes(c, compra["orden_codigo"])
        fecha = _fecha_reparto(c, 1)
        c.esperar(log.post("/reparto/planificar", {"fecha": fecha}), 201, 200)
        rutas = c.esperar(log.get("/reparto/rutas", fecha=fecha), 200)
        rutas = rutas.json if isinstance(rutas.json, list) else rutas.datos
        ruta = next((x for x in rutas if any(str(p.get("orden_id")) == str(o["id"]) for p in x.get("paradas", []))),
                    None)
        c.comprobar(ruta, "la segunda orden no entra en ninguna ruta")
        if str(ruta.get("vehiculo_id")) != str(c.compartido["vehiculo"]["id"]):
            c.saltar("la orden fue a otra furgoneta")
        parada = next(p for p in ruta["paradas"] if str(p.get("orden_id")) == str(o["id"]))
        c.esperar(rep.post(f"/reparto/rutas/{ruta['id']}/iniciar"), 200)
    if c.ruta_existe("POST", "/envios/mis-envios/{pedido_id}/cancelacion"):
        cli, pedido = c.sesion("CLIENTE"), compra["pedido_id"]
        ruta_cancelar = f"/envios/mis-envios/{pedido}/cancelacion"
        with c.paso("Otra clienta no la ve (404); motivo de más de 255 caracteres → 422"):
            c.esperar(c.sesion("CLIENTE2").post(ruta_cancelar, {"motivo": "No es mía"}), 404)
            c.esperar(cli.post(ruta_cancelar, {"motivo": "x" * 256}), 422)
        with c.paso("La clienta cancela con la furgoneta en reparto (RF-74)"):
            r = c.esperar(cli.post(ruta_cancelar, {"motivo": "Ya no lo necesito (ficticio)"}), 200)
            c.comprobar(r.get("durante_reparto") is True, f"no dice que fue durante el reparto: {r.texto[:200]}")
            c.igual(r.get("anterior"), "en_reparto", "estado anterior")
            c.esperar(cli.post(ruta_cancelar, {}), 409)
            c.igual(_orden_por_codigo(c, compra["orden_codigo"]).get("estado"), "cancelada", "estado de la orden")
    else:
        c.hallazgo("El cliente no tiene ruta para cancelar su pedido (existe el permiso "
                   "envios.mis_envios_cancelar_devolver pero ninguna operación lo usa): la cancela Logística.",
                   ["RF-74", "RF-55"], "media")
        with c.paso("Logística cancela con la furgoneta en reparto"):
            c.esperar(log.post(f"/envios/ordenes/{o['id']}/estado",
                               {"estado": "cancelada", "nota": "La clienta ya no lo quiere (ficticio)"}), 200)
    with c.paso("El repartidor recibe un aviso que debe confirmar (RF-55)"):
        aviso = esperar_aviso(c, rep, "reparto.pedido_cancelado")
        c.comprobar(aviso, "el repartidor no recibe el aviso de la cancelación")
        c.comprobar(aviso.get("requiere_confirmacion"), "el aviso de cancelación no pide confirmación")
        c.esperar(rep.post(f"/notif/avisos/{aviso['id']}/confirmar"), 200, 204)
    with c.paso("No se puede entregar (RF-82)"):
        c.esperar(rep.post(f"/reparto/paradas/{parada['id']}/intentos", {"resultado": "entregado"}), 409)
    with c.paso("Cerrar la ruta: vuelve al almacén"):
        c.esperar(rep.post(f"/reparto/rutas/{ruta['id']}/cerrar"), 200)


@escenario("DEV-01", "Devolución de una compra entregada (§7.2)", seccion=SECCION, escritura=True,
           irreversible=True, modulos=["marketplace", "envios"],
           requisitos=["RF-73", "RF-75", "RF-78", "RF-57", "RF-56", "RN-07", "RN-08", "PI-55"], depende=["REP-03"])
def devolucion(c: Contexto):
    """La clienta pide la devolución dentro de los 14 días: se crea una orden de devolución
    independiente con el envío de vuelta pagado (simulado). Otra clienta no puede devolverla (404), el
    personal tampoco (403) y no se pide dos veces. Logística la lleva hasta «devuelta» y «Mis compras» lo
    refleja. [PROVISIONAL · PI-112]"""
    cli, compra = c.sesion("CLIENTE"), c.compartido["compra"]
    pedido = compra.get("pedido_id") or compra.get("id")
    if not pedido:
        pedido = next(x.get("pedido_id") for x in cli.get("/marketplace/mis-compras").datos
                      if x.get("pedido_codigo") == compra["pedido_codigo"])
    ruta = f"/marketplace/compras/{pedido}/devolucion"
    with c.paso("Otra clienta → 404; personal → 403"):
        c.esperar(c.sesion("CLIENTE2").post(ruta, {"motivo": "No es mía"}), 404, 409)
        c.esperar(c.sesion("VENTAS").post(ruta, {"motivo": "No"}), 403)
    with c.paso("Pedir la devolución"):
        r = c.esperar(cli.post(ruta, {"motivo": "Una caja llegó abollada (ficticio)"}), 201)
        codigo = r.get("devolucion_codigo")
        c.comprobar(str(codigo).startswith("DEV-"), f"código de devolución: {codigo}")
        c.comprobar(r.get("pago_vuelta"), "no indica el pago del envío de vuelta (RF-57)")
    with c.paso("Dos veces → 409"):
        c.esperar(cli.post(ruta, {"motivo": "Otra vez"}), 409)
    with c.paso("Logística la ve aparte y la lleva al centro"):
        r = c.esperar(c.sesion("LOGISTICA").get("/envios/ordenes", tipo="devolucion", q=codigo), 200)
        o = next((x for x in r.datos if x.get("codigo") == codigo), None)
        c.comprobar(o, "la devolución no está en la bandeja de Logística")
        _mover(c, o["id"], "recogida_pendiente", "recogida", "en_transito", "en_centro", "devuelta")
    with c.paso("«Mis compras» la da por devuelta"):
        r = c.esperar(cli.get("/marketplace/mis-compras"), 200)
        x = next((x for x in r.datos if x.get("pedido_codigo") == compra["pedido_codigo"]), {})
        c.igual(x.get("estado_devolucion"), "devuelta", "estado de la devolución")


@escenario("SIM-01", "Simulador del reparto: consultar, encender y apagar", seccion=SECCION, escritura=True,
           modulos=["reparto"], requisitos=["RF-40", "RF-48", "ADR-0023", "PI-110"], depende=["REP-05", "DEV-01"])
def simulador(c: Contexto):
    """Logística ve el estado del simulador pero no lo cambia (es un parámetro del sistema). La
    administración lo enciende con una velocidad, lo ve encendido y lo deja como estaba. Va al final
    de la sección para no mover las órdenes de los escenarios anteriores."""
    log = c.sesion("LOGISTICA")
    with c.paso("Logística lo consulta pero no lo cambia"):
        antes = c.esperar(log.get("/reparto/simulador"), 200).json
        c.esperar(log.put("/reparto/simulador", {"activo": True}), 403)
    with c.paso("Velocidad absurda → 422"):
        c.esperar(c.admin.put("/reparto/simulador", {"velocidad": -5}), 422)
    with c.paso("Encender y volver a dejarlo como estaba"):
        c.al_terminar("estado del simulador", lambda: c.admin.put(
            "/reparto/simulador", {"activo": bool(antes.get("activo")), "velocidad": antes.get("velocidad")}))
        c.esperar(c.admin.put("/reparto/simulador", {"activo": True, "velocidad": 10}), 200)
        r = c.esperar(log.get("/reparto/simulador"), 200)
        c.comprobar(r.get("activo") is True, f"no sale encendido: {r.texto[:200]}")
        c.esperar(c.admin.put("/reparto/simulador", {"activo": bool(antes.get("activo"))}), 200)
