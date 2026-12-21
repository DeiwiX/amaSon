"""Sección 3 · Catálogo, impuestos, almacén e inventario (RF-05, RF-113, RF-114, RF-30, RF-31, RF-117)."""

from __future__ import annotations

from bateria.datos import importe
from bateria.nucleo import Contexto, escenario

from ._comun import crear, generador, modificar

SECCION = "3 · Catálogo y almacén"


def nuevo_articulo(c: Contexto, quien, nombre: str, centimos: int, impuesto: str = "IVA21", **extra) -> dict:
    cuerpo = {"nombre": c.nombre(nombre), "impuesto": impuesto, "precio_venta": importe(centimos),
              "descripcion": "Artículo ficticio de la batería E2E", "peso_g": 1200, "largo_mm": 300,
              "ancho_mm": 200, "alto_mm": 150, **extra}
    a = crear(c, quien, "/catalogo/articulos", cuerpo, f"alta del artículo {nombre}")

    def quitar():
        c.admin.delete(f"/catalogo/articulos/{a['id']}", motivo="Limpieza E2E")
        r2 = c.admin.post(f"/catalogo/articulos/{a['id']}/eliminar")
        return None if r2.estado in (409, 422) else r2  # con pedidos o movimientos se queda de baja
    c.al_terminar(f"artículo {cuerpo['nombre']}", quitar)
    return a


@escenario("CAT-01", "Tipos de impuesto vigentes", seccion=SECCION, modulos=["catalogo"],
           requisitos=["RF-18", "RF-126", "PI-104"], depende=["IDE-01"])
def impuestos(c: Contexto):
    """Hay tipos de IVA vigentes con su porcentaje; Ventas los consulta y no los puede cambiar."""
    with c.paso("Listar impuestos"):
        r = c.esperar(c.sesion("COMPRAS").get("/catalogo/impuestos"), 200)
        lista = r.datos or r.json or []
        codigos = {x.get("codigo") for x in lista}
        c.comprobar({"IVA21", "IVA10"} <= codigos, f"faltan IVA21/IVA10 entre {sorted(codigos)}")
    with c.paso("Ventas no puede crear impuestos"):
        c.esperar(c.sesion("VENTAS").post("/catalogo/impuestos", {"codigo": "E2EX", "nombre": "No", "porcentaje": 1,
                                                                   "vigente_desde": "2026-01-01"}), 403)


@escenario("CAT-02", "Alta de artículos, validaciones, filtros combinables y precio", seccion=SECCION,
           escritura=True, modulos=["catalogo"], requisitos=["RF-05", "RF-113", "RF-114"], depende=["IDE-01"])
def articulos(c: Contexto):
    """Compras da de alta tres artículos (uno con stock propio y mínimo, otro sin gestión de stock y
    otro con IVA reducido). Un precio negativo o un impuesto inexistente se rechazan con su campo. Los
    filtros por impuesto, precio y texto se combinan. Se cambia un precio y queda reflejado."""
    compras = c.sesion("COMPRAS")
    with c.paso("Precio negativo → 422 «precio_venta»"):
        r = c.esperar(compras.post("/catalogo/articulos", {"nombre": c.nombre("mal"), "impuesto": "IVA21",
                                                           "precio_venta": importe(-1)}), 422)
        c.igual(r.get("campo"), "precio_venta", "campo")
    with c.paso("Impuesto inexistente → 422 «impuesto»"):
        r = c.esperar(compras.post("/catalogo/articulos", {"nombre": c.nombre("mal"), "impuesto": "NOEXISTE",
                                                           "precio_venta": importe(100)}), 422)
        c.igual(r.get("campo"), "impuesto", "campo")
    with c.paso("Alta de tres artículos"):
        caja = nuevo_articulo(c, compras, "Caja de cartón reforzada", 1250, stock_minimo=10)
        sin = nuevo_articulo(c, compras, "Etiqueta térmica (dropshipping)", 300, gestiona_stock=False)
        libro = nuevo_articulo(c, compras, "Manual de embalaje", 1890, "IVA10")
        c.compartido.update(articulo_caja=caja, articulo_sin_stock=sin, articulo_libro=libro)
        c.igual(caja.get("estado"), "alta", "estado")
        c.igual((caja.get("precio_venta") or {}).get("centimos"), 1250, "precio guardado")
    with c.paso("Filtros combinables: texto + impuesto + precio"):
        r = c.esperar(compras.get("/catalogo/articulos", buscar=c.prefijo, impuesto="IVA21",
                                  precio_desde=1000, precio_hasta=1500), 200)
        ids = [x["id"] for x in r.datos]
        c.igual(ids, [caja["id"]], "resultado del filtro combinado")
        r = c.esperar(compras.get("/catalogo/articulos", buscar=c.prefijo, gestiona_stock="false"), 200)
        c.comprobar([x["id"] for x in r.datos] == [sin["id"]], "el filtro gestiona_stock=false no acierta")
    with c.paso("Cambio de precio (RF-05)"):
        r = modificar(c, compras, f"/catalogo/articulos/{caja['id']}", {"precio_venta": importe(1399)})
        c.igual(r["precio_venta"]["centimos"], 1399, "precio tras modificarlo")
        c.compartido["articulo_caja"] = r
    with c.paso("Almacén ve el catálogo pero no lo cambia"):
        c.esperar(c.sesion("ALMACEN").get(f"/catalogo/articulos/{caja['id']}"), 200)
        c.esperar(c.sesion("ALMACEN").patch(f"/catalogo/articulos/{caja['id']}", {"nombre": "No"}), 403)


@escenario("CAT-03", "Proveedores de un artículo con precio de compra", seccion=SECCION, escritura=True,
           modulos=["catalogo", "terceros"], requisitos=["RF-113", "RF-112"], depende=["CAT-02", "TER-03"])
def proveedores_articulo(c: Contexto):
    """Compras vincula el proveedor al artículo con su precio de compra y plazo, lo marca como
    preferente y el filtro por proveedor encuentra el artículo."""
    compras, a, p = c.sesion("COMPRAS"), c.compartido["articulo_caja"], c.compartido["proveedor"]
    with c.paso("Vincular proveedor"):
        c.esperar(compras.post(f"/catalogo/articulos/{a['id']}/proveedores", {
            "proveedor_id": p["id"], "precio_compra": importe(700), "plazo_entrega_dias": 3,
            "preferente": True, "referencia_proveedor": "E2E-REF-1"}), 201, 200)
    with c.paso("La ficha muestra el proveedor y el filtro lo encuentra"):
        r = c.esperar(compras.get(f"/catalogo/articulos/{a['id']}"), 200)
        c.comprobar(any(str(x.get("proveedor_id")) == str(p["id"]) for x in r.get("proveedores", [])),
                    "la ficha no lista el proveedor")
        r = c.esperar(compras.get("/catalogo/articulos", proveedor_id=p["id"]), 200)
        c.comprobar(any(x["id"] == a["id"] for x in r.datos), "el filtro por proveedor no encuentra el artículo")


@escenario("ALM-01", "Almacén con ubicaciones", seccion=SECCION, escritura=True, modulos=["almacen"],
           requisitos=["RF-30", "PI-19"], depende=["IDE-01"])
def almacen(c: Contexto):
    """Administración crea un centro con ubicaciones de artículos, paquetes, devoluciones y muelle; un
    código repetido se rechaza."""
    admin, g = c.sesion("ADMIN"), generador(c)
    codigo = f"E2E-{c.ejecucion[-6:]}"
    with c.paso("Crear el almacén"):
        alm = crear(c, admin, "/almacen/almacenes", {"codigo": codigo, "nombre": c.nombre("Centro logístico"),
                                                     "direccion": g.direccion(0)})
        c.compartido["almacen"] = alm
        c.al_terminar(f"almacén {codigo}", lambda: c.admin.delete(f"/almacen/almacenes/{alm['id']}",
                                                                  motivo="Limpieza E2E"))
    with c.paso("Ubicaciones de cada tipo"):
        for cod, tipo in [("A-01-01", "articulos"), ("P-01", "paquetes"), ("D-01", "devoluciones"),
                          ("C-01", "cancelados"), ("M-01", "muelle")]:
            c.esperar(admin.post(f"/almacen/almacenes/{alm['id']}/ubicaciones",
                                 {"codigo": cod, "tipo": tipo, "capacidad": 500}), 201, 200)
        r = c.esperar(admin.get(f"/almacen/almacenes/{alm['id']}"), 200)
        c.igual(len(r.get("ubicaciones", [])), 5, "número de ubicaciones")
        c.compartido["ubicacion_articulos"] = next(u for u in r["ubicaciones"] if u.get("tipo") == "articulos")
    with c.paso("Código de ubicación repetido → 409"):
        c.esperar(admin.post(f"/almacen/almacenes/{alm['id']}/ubicaciones", {"codigo": "A-01-01", "tipo": "muelle"}),
                  409, 422)


@escenario("ALM-02", "Entradas, salidas, inventario y alerta de existencias bajas", seccion=SECCION,
           escritura=True, modulos=["almacen", "catalogo"], requisitos=["RF-31", "RF-32", "RF-117", "RF-114"],
           depende=["ALM-01", "CAT-02"])
def movimientos(c: Contexto):
    """Almacén registra una entrada de 30, una salida de 25 (quedan 5, por debajo del mínimo de 10 → alerta
    abierta), una salida que dejaría el stock en negativo (se rechaza) y un recuento. La alerta se
    atiende y los movimientos se filtran por tipo."""
    alm_s, alm, a = c.sesion("ALMACEN"), c.compartido["almacen"], c.compartido["articulo_caja"]
    ub = c.compartido["ubicacion_articulos"]
    base = {"almacen_id": alm["id"], "articulo_id": a["id"], "ubicacion_id": ub["id"]}
    with c.paso("Entrada de 30"):
        r = c.esperar(alm_s.post("/almacen/movimientos", {**base, "tipo": "entrada", "cantidad": 30,
                                                          "observaciones": "Recepción E2E"}), 201)
        c.igual(r.get("existencias"), 30, "existencias tras la entrada")
    with c.paso("Salida de 25 → quedan 5 y salta la alerta"):
        r = c.esperar(alm_s.post("/almacen/movimientos", {**base, "tipo": "salida", "cantidad": 25}), 201)
        c.igual(r.get("existencias"), 5, "existencias tras la salida")
        r = c.esperar(alm_s.get("/almacen/alertas", articulo_id=a["id"], estado="abierta"), 200)
        c.comprobar(r.datos, "no hay alerta abierta de existencias bajas (RF-117)")
        alerta = r.datos[0]
    with c.paso("Salida mayor que las existencias → 409/422"):
        c.esperar(alm_s.post("/almacen/movimientos", {**base, "tipo": "salida", "cantidad": 50}), 409, 422)
    with c.paso("Existencias con alerta en el listado"):
        r = c.esperar(alm_s.get("/almacen/existencias", articulo_id=a["id"], con_alerta="true"), 200)
        c.comprobar(r.datos and r.datos[0].get("bajo_minimo"), "el filtro con_alerta no devuelve el artículo bajo mínimo")
    with c.paso("Atender la alerta"):
        c.esperar(alm_s.post(f"/almacen/alertas/{alerta['id']}/atender"), 200, 204)
    with c.paso("Recuento de inventario (+3) y filtro por tipo"):
        c.esperar(alm_s.post("/almacen/movimientos", {**base, "tipo": "inventario", "cantidad": 8}), 201)
        r = c.esperar(alm_s.get("/almacen/movimientos", articulo_id=a["id"], tipo="entrada"), 200)
        c.igual(len(r.datos), 1, "movimientos de entrada")
    with c.paso("Ventas no puede mover stock"):
        c.esperar(c.sesion("VENTAS").post("/almacen/movimientos", {**base, "tipo": "entrada", "cantidad": 1}), 403)
    # Para la limpieza: el almacén no se da de baja con existencias; se dejan a cero.
    def vaciar():
        r = c.admin.get("/almacen/existencias", almacen_id=alm["id"])
        for e in r.datos:
            if e.get("cantidad"):
                c.admin.post("/almacen/movimientos", {"almacen_id": alm["id"], "articulo_id": e["articulo_id"],
                                                      "ubicacion_id": ub["id"], "tipo": "salida",
                                                      "cantidad": e["cantidad"], "observaciones": "Limpieza E2E"})
    c.al_terminar("existencias del almacén de prueba a cero", vaciar)
