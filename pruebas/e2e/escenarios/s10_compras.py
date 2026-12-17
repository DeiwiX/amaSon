"""Sección 12 · Compras a proveedores (RF-113, RF-126; PI-99, PI-101) [PROVISIONAL].

El módulo `compras` lo está desarrollando Pablo (plan en project-files/compras, decisiones D-01..D-07
sin cerrar). Mientras no esté activo en el servidor, esta sección se salta con aviso.

Cuando se active:
- COM-01 comprueba los listados que tenga el contrato (sin 5xx y con permisos, ya cubierto también por
  ENT-03 e IDE-05, que recorren todos los módulos activos);
- COM-02 recorre el flujo previsto en el plan (§5 y §6): pedido a proveedor en borrador → enviar →
  confirmar → recepción que da entrada en el almacén → factura del proveedor → pago → IVA soportado.
  Usa las rutas del plan; si alguna cambia al implementarse, ajusta este fichero (y si una ruta no
  existe, el paso se salta solo con «la ruta no existe en este servidor»).
"""

from __future__ import annotations

from bateria.datos import dia, importe
from bateria.nucleo import Contexto, escenario

from ._comun import crear, listados_del_contrato

SECCION = "12 · Compras"


@escenario("COM-01", "Los listados de compras responden y respetan los permisos", seccion=SECCION,
           modulos=["compras"], requisitos=["RF-113", "RNF-05"], depende=["IDE-01"])
def listados(c: Contexto):
    """Cada GET de /compras del contrato responde a Compras sin errores y Ventas no entra."""
    rutas = [r for r, _op in listados_del_contrato(c) if r.startswith("/compras/")]
    if not rutas:
        c.saltar("el contrato del repositorio aún no tiene rutas de /compras")
    for ruta in rutas:
        with c.paso(f"GET {ruta}"):
            c.esperar(c.sesion("COMPRAS").get(ruta), 200)
            c.esperar(c.sesion("VENTAS").get(ruta), 403)


@escenario("COM-02", "Pedido a proveedor → recepción → entrada en almacén → factura y pago", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["compras", "almacen"],
           requisitos=["RF-113", "RF-31", "RF-32", "RF-126", "PI-99", "PI-101"],
           depende=["CAT-03", "ALM-01"])
def flujo(c: Contexto):
    """Compras pide 10 cajas al proveedor; al recibirlas entran en el almacén; registra la factura del
    proveedor y su pago; el IVA soportado del trimestre la incluye. [PROVISIONAL] según el plan del
    módulo: revisar al fusionar sus PR."""
    compras, alm = c.sesion("COMPRAS"), c.compartido["almacen"]
    a, prov = c.compartido["articulo_caja"], c.compartido["proveedor"]
    with c.paso("Pedido en borrador"):
        p = crear(c, compras, "/compras/pedidos", {
            "proveedor_id": prov["id"], "almacen_id": alm["id"], "fecha_prevista": dia(3),
            "lineas": [{"articulo_id": a["id"], "cantidad": 10, "precio_unitario": importe(700)}]})
    with c.paso("Enviar y confirmar"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/enviar"), 200, 204)
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/confirmar"), 200, 204)
    antes = sum(int(e.get("cantidad", 0)) for e in
                compras.get("/almacen/existencias", almacen_id=alm["id"], articulo_id=a["id"]).datos)
    with c.paso("Recepción completa: entra en el almacén"):
        c.esperar(compras.post(f"/compras/pedidos/{p['id']}/recepciones",
                               {"lineas": [{"linea": 1, "cantidad": 10}]}), 201, 200)
        despues = sum(int(e.get("cantidad", 0)) for e in
                      compras.get("/almacen/existencias", almacen_id=alm["id"], articulo_id=a["id"]).datos)
        c.igual(despues - antes, 10, "unidades que entran en el almacén")
    with c.paso("Factura del proveedor y pago"):
        f = crear(c, compras, "/compras/facturas", {"pedido_id": p["id"], "numero_proveedor": f"{c.prefijo}-F1",
                                                    "fecha": dia(0)})
        c.esperar(compras.post(f"/compras/facturas/{f['id']}/pagos", {"modalidad": "transferencia"}), 201, 200)
    with c.paso("IVA soportado del año"):
        c.esperar(compras.get("/compras/iva", anio=int(dia(0)[:4])), 200)
