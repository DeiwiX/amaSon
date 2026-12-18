"""Sección 12 · Compras a proveedores (RF-113, RF-114, RN-22; PI-99, PI-101, PI-113).

Sigue el contrato del módulo `compras` (backend/openapi/openapi.json, 18 dic 2026). Lo que el propio
módulo marca como provisional se respeta como está:

- las recepciones las registra quien modifica pedidos de compra (`compras.pedidos_modificar`)
  [PROVISIONAL · D-01];
- la reposición automática solo crea borradores [PROVISIONAL · D-02];
- la exportación para la gestoría [PROVISIONAL · D-06] y el margen [PROVISIONAL · PI-99];
- solo euros [PROVISIONAL · PI-113].

Según la matriz, Compras pide y recibe; Contabilidad registra las facturas del proveedor y sus pagos.
"""

from __future__ import annotations

from bateria.datos import dia, importe
from bateria.nucleo import Contexto, escenario

from ._comun import crear, listados_del_contrato

SECCION = "12 · Compras"


def _existencias(c: Contexto, quien, almacen: str, articulo: str) -> int:
    r = c.esperar(quien.get("/almacen/existencias", almacen_id=almacen, articulo_id=articulo), 200)
    return sum(int(e.get("cantidad", e.get("existencias", 0)) or 0) for e in r.datos
               if str(e.get("articulo_id", articulo)) == str(articulo))


def _pedido(c: Contexto, quien, id_: str) -> dict:
    r = c.esperar(quien.get(f"/compras/pedidos/{id_}"), 200)
    return r.get("pedido") or r.json


@escenario("COM-01", "Los listados de compras responden y respetan los permisos", seccion=SECCION,
           modulos=["compras"], requisitos=["RF-113", "RF-114", "RNF-05"], depende=["IDE-01"])
def listados(c: Contexto):
    """Cada GET de /compras del contrato responde a Compras sin errores y el repartidor no entra."""
    rutas = [r for r, _op in listados_del_contrato(c) if r.startswith("/compras/")]
    if not rutas:
        c.saltar("el contrato del repositorio aún no tiene rutas de /compras")
    anio = int(dia(0)[:4])
    for ruta in rutas:
        consulta = {"anio": anio, "trimestre": 1} if ruta.endswith("/iva") else {}
        with c.paso(f"GET {ruta}"):
            c.esperar(c.sesion("COMPRAS").get(ruta, **consulta), 200)
            c.esperar(c.sesion("REPARTIDOR").get(ruta, **consulta), 403)


@escenario("COM-02", "Pedido a proveedor → recepciones → entrada en almacén → factura y pago", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["compras", "almacen", "catalogo"],
           requisitos=["RF-113", "RF-31", "RN-22", "RNF-08", "PI-99", "PI-101"], depende=["CAT-03", "ALM-01"])
def flujo(c: Contexto):
    """Compras pide 10 cajas al proveedor (el precio se copia del catálogo), lo envía y el proveedor lo
    confirma. Llegan 6 y luego 4: el pedido pasa a recibido parcial y a recibido, y las 10 entran en el
    almacén. Contabilidad registra la factura del proveedor con su IVA y la paga; Compras no puede.
    La factura sale en el IVA soportado del trimestre y en la exportación para la gestoría."""
    compras, cont = c.sesion("COMPRAS"), c.sesion("CONTABILIDAD")
    alm, a, prov = c.compartido["almacen"], c.compartido["articulo_caja"], c.compartido["proveedor"]
    ub = c.compartido.get("ubicacion_articulos", {}).get("id")
    with c.paso("Pedido en borrador con el precio del proveedor; sin líneas → 422"):
        c.esperar(compras.post("/compras/pedidos", {"proveedor_id": prov["id"], "almacen_destino_id": alm["id"],
                                                    "lineas": []}), 422)
        p = crear(c, compras, "/compras/pedidos", {"proveedor_id": prov["id"], "almacen_destino_id": alm["id"],
                                                   "lineas": [{"articulo_id": a["id"], "cantidad": 8}]})
        c.compartido["pedido_compra"] = p
        c.esperar(compras.patch(f"/compras/pedidos/{p['id']}",
                                {"lineas": [{"articulo_id": a["id"], "cantidad": 10}]}), 204, 200)
        ficha = _pedido(c, compras, p["id"])
        c.igual(ficha.get("estado"), "borrador", "estado inicial")
        linea = (ficha.get("lineas") or [{}])[0]
        c.igual(int(linea.get("cantidad", 0)), 10, "cantidad tras modificar")
        precio = (linea.get("precio_unitario") or {}).get("centimos")
        c.igual(precio, 700, "precio de compra copiado del proveedor (CAT-03)")
    with c.paso("Ventas no ve los pedidos de compra"):
        c.esperar(c.sesion("VENTAS").get(f"/compras/pedidos/{p['id']}"), 403)
    with c.paso("Enviar y confirmar; recibir un borrador → 409"):
        otro = crear(c, compras, "/compras/pedidos", {"proveedor_id": prov["id"], "almacen_destino_id": alm["id"],
                                                      "lineas": [{"articulo_id": a["id"], "cantidad": 1}]})

        def quitar_otro():
            compras.post(f"/compras/pedidos/{otro['id']}/cancelar", motivo="E2E")
            return c.admin.post(f"/compras/pedidos/{otro['id']}/eliminar")
        c.al_terminar("pedido de compra en borrador", quitar_otro)
        c.esperar(compras.post(f"/compras/pedidos/{otro['id']}/recepciones",
                               {"albaran_proveedor": "X", "lineas": [{"linea": 1, "cantidad": 1}]}), 409, 422)
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/enviar"), 204, 200)
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/confirmar"), 204, 200)
    antes = _existencias(c, c.sesion("ALMACEN"), alm["id"], a["id"])
    linea_n = int(linea.get("linea") or linea.get("numero") or 1)
    with c.paso("Llegan 6: recibido parcial"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/recepciones", {
            "albaran_proveedor": f"{c.prefijo}-A1", "lineas": [{"linea": linea_n, "cantidad": 6, "ubicacion_id": ub}]}),
            201)
        c.igual(_pedido(c, compras, p["id"]).get("estado"), "recibido_parcial", "estado tras la primera entrega")
    with c.paso("Llegan 4 más: recibido; más de lo pedido → 409/422"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/recepciones", {
            "albaran_proveedor": f"{c.prefijo}-A2", "lineas": [{"linea": linea_n, "cantidad": 4, "ubicacion_id": ub}]}),
            201)
        c.igual(_pedido(c, compras, p["id"]).get("estado"), "recibido", "estado tras la segunda entrega")
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/recepciones", {
            "albaran_proveedor": f"{c.prefijo}-A3", "lineas": [{"linea": linea_n, "cantidad": 1}]}), 409, 422)
    with c.paso("Las 10 cajas están en el almacén"):
        c.igual(_existencias(c, c.sesion("ALMACEN"), alm["id"], a["id"]) - antes, 10, "unidades que entran")
        # Para poder dar de baja el almacén de prueba al final, se sacan otra vez.
        c.al_terminar("cajas recibidas del proveedor", lambda: c.sesion("ALMACEN").post("/almacen/movimientos", {
            "almacen_id": alm["id"], "articulo_id": a["id"], "ubicacion_id": ub, "tipo": "salida", "cantidad": 10,
            "observaciones": "Limpieza E2E"}))
    with c.paso("Ya recibido no se cancela"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/cancelar", motivo="E2E"), 409)
    cuerpo = {"proveedor_id": prov["id"], "pedido_id": p["id"], "numero_proveedor": f"{c.prefijo}-F1",
              "fecha": dia(0), "vencimiento": dia(30), "total": importe(8470),
              "impuestos": [{"porcentaje": 21, "base_cent": 7000, "cuota_cent": 1470}]}
    mes = int(dia(0)[5:7])
    trimestre = {"anio": int(dia(0)[:4]), "trimestre": (mes - 1) // 3 + 1}
    cuota_antes = int(c.esperar(cont.get("/compras/iva", **trimestre), 200).get("cuota_cent") or 0)
    with c.paso("Compras no registra facturas; Contabilidad sí; repetida → 409"):
        c.esperar(compras.post("/compras/facturas", cuerpo), 403)
        r = c.esperar(cont.post("/compras/facturas", cuerpo), 201)
        factura = r["id"]
        c.esperar(cont.post("/compras/facturas", cuerpo), 409)
        f = c.esperar(cont.get(f"/compras/facturas/{factura}"), 200)
        f = f.get("factura") or f.json
        c.igual((f.get("total") or {}).get("centimos"), 8470, "total de la factura")
    with c.paso("Pago por transferencia; después ya no se corrige la factura"):
        c.esperar(compras.post(f"/compras/facturas/{factura}/pagos",
                               {"importe": importe(8470), "metodo": "transferencia"}), 403)
        c.esperar(cont.post(f"/compras/facturas/{factura}/pagos",
                            {"importe": importe(8470), "metodo": "transferencia", "referencia": f"{c.prefijo}-T1"}), 201)
        r = c.esperar(cont.get(f"/compras/facturas/{factura}/pagos"), 200)
        c.comprobar(r.datos, "el pago no aparece")
        c.esperar(cont.put(f"/compras/facturas/{factura}", {**cuerpo, "total": importe(9000)}), 409)
    with c.paso("IVA soportado del trimestre y exportación para la gestoría"):
        r = c.esperar(cont.get("/compras/iva", **trimestre), 200)
        c.igual(int(r.get("cuota_cent") or 0) - cuota_antes, 1470, "cuota de IVA soportado que suma la factura")
        r = c.esperar(cont.get("/compras/exportar/facturas", anio=int(dia(0)[:4])), 200)
        c.comprobar(r.bruto.startswith(b"\xef\xbb\xbf"), "el CSV no lleva BOM (Excel no lo abriría bien)")
        c.comprobar(f"{c.prefijo}-F1".encode() in r.bruto, "la factura no sale en la exportación")


@escenario("COM-03", "Cancelar, reactivar y eliminar un pedido de compra", seccion=SECCION, escritura=True,
           modulos=["compras"], requisitos=["RF-113", "RNF-08"], depende=["CAT-03", "ALM-01"])
def ciclo(c: Contexto):
    """Un borrador se cancela con motivo, se reactiva (vuelve a borrador), se vuelve a cancelar y se
    elimina. Compras no puede eliminar (solo quien tiene `compras.pedidos_eliminar`)."""
    compras = c.sesion("COMPRAS")
    alm, a, prov = c.compartido["almacen"], c.compartido["articulo_caja"], c.compartido["proveedor"]
    p = crear(c, compras, "/compras/pedidos", {"proveedor_id": prov["id"], "almacen_destino_id": alm["id"],
                                               "lineas": [{"articulo_id": a["id"], "cantidad": 2}]})
    c.al_terminar("pedido de compra", lambda: c.admin.post(f"/compras/pedidos/{p['id']}/eliminar"))
    with c.paso("Cancelar y reactivar"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/cancelar", motivo="Proveedor sin existencias"), 204)
        c.igual(_pedido(c, compras, p["id"]).get("estado"), "cancelado", "estado")
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/reactivar"), 204)
        c.igual(_pedido(c, compras, p["id"]).get("estado"), "borrador", "estado tras reactivar")
    with c.paso("Eliminar: Compras no puede, el jefe sí"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/cancelar", motivo="E2E"), 204)
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/eliminar"), 403)
        c.esperar(c.admin.post(f"/compras/pedidos/{p['id']}/eliminar"), 204)
        c.esperar(compras.get(f"/compras/pedidos/{p['id']}"), 404)


@escenario("COM-04", "Reposición sin duplicar y margen por pedido", seccion=SECCION, escritura=True,
           modulos=["compras"], requisitos=["PI-99", "RF-113"], depende=["IDE-01"])
def reposicion(c: Contexto):
    """Revisar la reposición dos veces no crea borradores repetidos [PROVISIONAL · D-02]. El margen del
    periodo responde [PROVISIONAL · PI-99]."""
    compras = c.sesion("COMPRAS")
    with c.paso("Dos revisiones seguidas"):
        c.esperar(compras.post("/compras/reposicion"), 200)
        antes = len(compras.todos("/compras/pedidos", 500, estado="borrador"))
        c.esperar(compras.post("/compras/reposicion"), 200)
        despues = len(compras.todos("/compras/pedidos", 500, estado="borrador"))
        c.igual(despues, antes, "borradores tras revisar otra vez")
    with c.paso("Margen del mes"):
        c.esperar(c.admin.get("/compras/margen", desde=dia(-30), hasta=dia(0)), 200)
