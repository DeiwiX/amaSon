"""Sección 4 · Pedidos comerciales y flujo de facturación (§7.4; RF-18, RF-07, RF-122..RF-127, RF-85)."""

from __future__ import annotations

from bateria.nucleo import Contexto, escenario

from ._comun import crear, modificar

SECCION = "4 · Pedidos y facturación"


def nuevo_pedido(c: Contexto, quien, cliente: dict, lineas: list[dict], canal: str = "telefono") -> dict:
    p = crear(c, quien, "/pedidos/pedidos", {"cliente_id": cliente["id"], "canal": canal, "lineas": lineas,
                                             "observaciones": c.nombre("pedido de prueba")}, "alta del pedido")

    def quitar():
        # Un pedido facturado no se borra (RNF-08); el resto se cancela y se elimina.
        c.admin.post(f"/pedidos/pedidos/{p['id']}/cancelar", motivo="Limpieza E2E")
        r = c.admin.post(f"/pedidos/pedidos/{p['id']}/eliminar")
        return None if r.estado in (409, 422) else r
    c.al_terminar(f"pedido {p.get('codigo', p['id'])}", quitar)
    return p


def centimos(x) -> int:
    return int((x or {}).get("centimos", 0))


@escenario("PED-01", "Pedido de varios artículos con descuento, impuestos y total", seccion=SECCION,
           escritura=True, modulos=["pedidos", "catalogo", "terceros"], requisitos=["RF-18", "RN-22", "PI-10"],
           depende=["CAT-02", "TER-02"])
def pedido(c: Contexto):
    """Ventas registra por teléfono un pedido de dos artículos (uno con 10 % de descuento). El pedido
    copia precio e impuesto del catálogo, calcula base, cuota y total, y se encuentra con los filtros
    combinables. Una línea sin unidades y un cliente que no existe se rechazan."""
    ventas, cli = c.sesion("VENTAS"), c.compartido["cliente_empresa"]
    caja, libro = c.compartido["articulo_caja"], c.compartido["articulo_libro"]
    with c.paso("Línea con 0 unidades → 422"):
        c.esperar(ventas.post("/pedidos/pedidos", {"cliente_id": cli["id"], "canal": "telefono",
                                                   "lineas": [{"articulo_id": caja["id"], "cantidad": 0}]}), 422)
    with c.paso("Cliente inexistente → 404/422"):
        c.esperar(ventas.post("/pedidos/pedidos", {"cliente_id": "999999999", "canal": "telefono",
                                                   "lineas": [{"articulo_id": caja["id"], "cantidad": 1}]}), 404, 422)
    with c.paso("Alta del pedido"):
        p = nuevo_pedido(c, ventas, cli, [{"articulo_id": caja["id"], "cantidad": 4, "descuento_pct": 10},
                                          {"articulo_id": libro["id"], "cantidad": 2}])
        c.compartido["pedido_empresa"] = p
    with c.paso("Importes: precio del catálogo, descuento, IVA y total"):
        lineas = p.get("lineas", [])
        c.igual(len(lineas), 2, "número de líneas")
        pc, pl = centimos(caja["precio_venta"]), centimos(libro["precio_venta"])
        base = round(pc * 4 * 0.9) + pl * 2
        cuota = round(pc * 4 * 0.9 * 0.21) + round(pl * 2 * 0.10)
        total = centimos((p.get("importes") or {}).get("total"))
        c.comprobar(abs(total - (base + cuota)) <= 2,
                    f"total {total} distinto de base {base} + cuota {cuota} (con redondeo de ±2 céntimos)")
    with c.paso("Filtros: cliente + canal + estado"):
        r = c.esperar(ventas.get("/pedidos/pedidos", cliente_id=cli["id"], canal="telefono",
                                 estado=p.get("estado")), 200)
        c.comprobar(any(x["id"] == p["id"] for x in r.datos), "los filtros combinados no encuentran el pedido")
    with c.paso("Almacén ve el pedido y no lo modifica"):
        c.esperar(c.sesion("ALMACEN").get(f"/pedidos/pedidos/{p['id']}"), 200)
        c.esperar(c.sesion("ALMACEN").patch(f"/pedidos/pedidos/{p['id']}", {"observaciones": "No"}), 403)


@escenario("PED-02", "Estados del pedido, cancelación y reactivación", seccion=SECCION, escritura=True,
           modulos=["pedidos"], requisitos=["RF-18", "RF-74", "PI-12", "RNF-08"], depende=["PED-01"])
def estados(c: Contexto):
    """Un pedido se modifica mientras se prepara; al pasar a «preparado» ya no se edita y no puede
    saltar a «recibido». Se cancela con motivo, no se cancela dos veces, se reactiva y, cancelado de
    nuevo, solo el administrador lo elimina."""
    ventas, cli, caja = c.sesion("VENTAS"), c.compartido["cliente_empresa"], c.compartido["articulo_caja"]
    p = nuevo_pedido(c, ventas, cli, [{"articulo_id": caja["id"], "cantidad": 1}])
    ruta = f"/pedidos/pedidos/{p['id']}"
    with c.paso("Modificar las líneas mientras se prepara"):
        r = modificar(c, ventas, ruta, {"lineas": [{"articulo_id": caja["id"], "cantidad": 3}]})
        c.igual(sum(int(x.get("cantidad", 0)) for x in r.get("lineas", [])), 3, "unidades tras modificar")
    with c.paso("Pasar a «preparado»: ya no se modifica y no salta a «recibido»"):
        c.esperar(ventas.post(f"{ruta}/estado", {"estado": "preparado"}), 200, 204)
        c.esperar(ventas.patch(ruta, {"observaciones": "Tarde"}), 409)
        c.esperar(ventas.post(f"{ruta}/estado", {"estado": "recibido"}), 409, 422)
    with c.paso("Cancelar con motivo; dos veces → 409"):
        c.esperar(ventas.post(f"{ruta}/cancelar", motivo="El cliente ya no lo quiere"), 200, 204)
        c.esperar(ventas.post(f"{ruta}/cancelar", motivo="Otra vez"), 409)
    with c.paso("Reactivar"):
        c.esperar(ventas.post(f"{ruta}/reactivar"), 200, 204)
        r = c.esperar(ventas.get(ruta), 200)
        c.comprobar(r.get("estado") != "cancelado", "sigue cancelado tras reactivar")
    with c.paso("Cancelado de nuevo: Ventas no elimina, el administrador sí"):
        c.esperar(ventas.post(f"{ruta}/cancelar", motivo="Definitivo"), 200, 204)
        c.esperar(ventas.post(f"{ruta}/eliminar"), 403)
        c.esperar(c.sesion("ADMIN").post(f"{ruta}/eliminar"), 200, 204)
        c.esperar(ventas.get(ruta), 404)


@escenario("FAC-01", "Condiciones de cobro: el cobro acumulado lo autoriza quien puede", seccion=SECCION,
           escritura=True, modulos=["facturacion", "terceros"], requisitos=["RF-86", "RF-124", "RN-12", "PI-63"],
           depende=["TER-02"])
def condiciones(c: Contexto):
    """Contabilidad (sin ser jefe) no puede pasar a un cliente a cobro acumulado; el administrador sí.
    El cobro acumulado sin día de cobro se rechaza (RN-12)."""
    cli = c.compartido["cliente_empresa"]
    ruta = f"/facturacion/clientes/{cli['id']}/condiciones"
    acumulado = {"modalidad_pago": "acumulado", "periodo_facturacion": "mensual", "dia_cobro": 5,
                 "vencimiento_dias": 30}
    with c.paso("Contabilidad no autoriza el cobro acumulado"):
        c.esperar(c.sesion("CONTABILIDAD").patch(ruta, acumulado), 403)
    with c.paso("Sin día de cobro → 422"):
        c.esperar(c.sesion("ADMIN").patch(ruta, {**acumulado, "dia_cobro": None}), 422)
    with c.paso("El administrador lo autoriza"):
        r = modificar(c, c.sesion("ADMIN"), ruta, acumulado)
        c.igual(r.get("modalidad_pago"), "acumulado", "modalidad")


@escenario("FAC-02", "Pedido → albaranes → factura agrupada → cobros → rectificativa", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["facturacion", "pedidos"],
           requisitos=["RF-07", "RF-122", "RF-123", "RF-85", "RF-124", "RF-71", "RN-22", "PI-66", "PI-104"],
           depende=["PED-01", "FAC-01"])
def flujo_facturacion(c: Contexto):
    """Proceso §7.4 de un cliente con cobro acumulado: dos albaranes del mismo pedido (parcial y resto),
    una factura que los agrupa a petición del cliente, cobro en dos veces (efectivo y tarjeta), filtro
    de pagadas, PDF, y una rectificativa que la anula por completo."""
    cont, p = c.sesion("CONTABILIDAD"), c.compartido["pedido_empresa"]
    ventas = cont  # los albaranes los gestiona Contabilidad (matriz: facturacion.albaranes_gestionar)
    with c.paso("Albarán parcial: 2 unidades de la línea 1"):
        a1 = crear(c, ventas, "/facturacion/albaranes", {"pedido_id": p["id"], "lineas": [{"linea": 1, "cantidad": 2}]})
    with c.paso("Albarán con lo que queda"):
        a2 = crear(c, ventas, "/facturacion/albaranes", {"pedido_id": p["id"], "lineas": []})
    with c.paso("No queda nada por servir → 409"):
        c.esperar(ventas.post("/facturacion/albaranes", {"pedido_id": p["id"], "lineas": []}), 409, 422)
    with c.paso("Factura que agrupa los dos albaranes (RF-122)"):
        r = c.esperar(cont.post("/facturacion/facturas", {"albaranes": [a1["id"], a2["id"]],
                                                          "a_peticion_del_cliente": True}), 201)
        fid = (r.get("factura") or {}).get("id") or r.get("id")
        f = c.esperar(cont.get(f"/facturacion/facturas/{fid}"), 200).json
        fac = f.get("factura", f)
        c.compartido["factura"] = fac
        total = centimos(fac.get("total"))
        c.igual(total, centimos((p.get("importes") or {}).get("total")), "total de la factura frente al del pedido")
    with c.paso("Los mismos albaranes no se facturan dos veces"):
        c.esperar(cont.post("/facturacion/facturas", {"albaranes": [a1["id"]], "a_peticion_del_cliente": False}), 409)
    with c.paso("Los albaranes apuntan a la factura"):
        r = c.esperar(cont.get("/facturacion/albaranes", pedido_id=p["id"]), 200)
        c.comprobar(all(str(x.get("factura_id")) == str(fid) for x in r.datos), "albaranes sin la factura")
    with c.paso("Cobro parcial en efectivo → «parcial»"):
        c.esperar(cont.post(f"/facturacion/facturas/{fid}/cobros", {"modalidad": "efectivo",
                                                                    "importe_cent": total // 2}), 201, 200)
        f = c.esperar(cont.get(f"/facturacion/facturas/{fid}"), 200).json
        c.igual(f.get("factura", f).get("estado_pago"), "parcial", "estado de cobro")
    with c.paso("Cobro del resto con tarjeta → «pagada»"):
        c.esperar(cont.post(f"/facturacion/facturas/{fid}/cobros", {"modalidad": "tarjeta",
                                                                    "referencia": f"{c.prefijo}-TPV"}), 201, 200)
        f = c.esperar(cont.get(f"/facturacion/facturas/{fid}"), 200).json
        c.igual(f.get("factura", f).get("estado_pago"), "pagada", "estado de cobro")
        c.compartido["cobros_factura"] = f.get("cobros", [])
    with c.paso("Cobrar una factura pagada → 409"):
        c.esperar(cont.post(f"/facturacion/facturas/{fid}/cobros", {"modalidad": "efectivo"}), 409)
    with c.paso("Filtro de facturas pagadas del cliente (RF-85)"):
        r = c.esperar(cont.get("/facturacion/facturas", cliente_id=p["cliente_id"], estado_pago="pagada"), 200)
        c.comprobar(any(str(x["id"]) == str(fid) for x in r.datos), "no sale en el filtro de pagadas")
    with c.paso("PDF de la factura"):
        r = c.esperar(cont.get(f"/facturacion/facturas/{fid}/pdf"), 200)
        c.comprobar(r.bruto.startswith(b"%PDF"), f"no es un PDF ({r.tipo})")
    with c.paso("Rectificativa que la anula; una segunda → 409"):
        c.esperar(cont.post(f"/facturacion/facturas/{fid}/rectificar", {"motivo": ""}), 422)
        r = c.esperar(cont.post(f"/facturacion/facturas/{fid}/rectificar",
                                {"motivo": "Prueba E2E: datos ficticios"}), 201, 200)
        rect = r.json.get("factura", r.json)
        c.comprobar(centimos(rect.get("total")) == -total, f"la rectificativa no anula el total ({rect.get('total')})")
        c.esperar(cont.post(f"/facturacion/facturas/{fid}/rectificar", {"motivo": "Otra"}), 409)


@escenario("FAC-03", "Al registrar el pago se emite sola la factura", seccion=SECCION, escritura=True,
           irreversible=True, modulos=["facturacion", "pedidos"], requisitos=["RF-123", "RF-07", "PI-66", "RF-83"],
           depende=["TER-01", "CAT-02"])
def cobro_pedido(c: Contexto):
    """Un cliente particular paga con tarjeta su pedido: se emite la factura vinculada al pedido, ya
    pagada; un albarán posterior apunta a ella. Una modalidad inventada se rechaza y Compras no cobra."""
    ventas, cont = c.sesion("VENTAS"), c.sesion("CONTABILIDAD")
    p = nuevo_pedido(c, ventas, c.compartido["cliente_particular"],
                     [{"articulo_id": c.compartido["articulo_libro"]["id"], "cantidad": 1}], canal="portal")
    ruta = f"/facturacion/pedidos/{p['id']}/cobro"
    with c.paso("Modalidad inventada → 422; Compras → 403"):
        c.esperar(cont.post(ruta, {"modalidad": "trueque"}), 422)
        c.esperar(c.sesion("COMPRAS").post(ruta, {"modalidad": "tarjeta"}), 403)
    with c.paso("Cobro con tarjeta: factura pagada y vinculada al pedido"):
        r = c.esperar(cont.post(ruta, {"modalidad": "tarjeta", "referencia": f"{c.prefijo}-PED"}), 201, 200)
        fid = (r.get("factura") or {}).get("id")
        c.comprobar(fid, "el cobro no devuelve la factura emitida")
        f = c.esperar(cont.get(f"/facturacion/facturas/{fid}"), 200).json
        fac = f.get("factura", f)
        c.igual(str(fac.get("pedido_id")), str(p["id"]), "pedido de la factura")
        c.igual(fac.get("estado_pago"), "pagada", "estado de cobro")
        c.compartido["factura_particular"] = fac
        c.compartido["cobro_tarjeta"] = {"id": r.get("pago_id")} if r.get("pago_id") else (f.get("cobros") or [{}])[0]
    with c.paso("Un albarán posterior apunta a la factura"):
        a = crear(c, cont, "/facturacion/albaranes", {"pedido_id": p["id"], "lineas": []})
        c.igual(str(a.get("factura_id")), str(fac.get("id")), "factura del albarán")
    with c.paso("Reembolso parcial del cobro (RF-127); más de lo cobrado → 409/422"):
        cobro = c.compartido["cobro_tarjeta"]
        c.comprobar(cobro.get("id"), "la respuesta del cobro no trae el pago")
        c.esperar(cont.post(f"/facturacion/pagos/{cobro['id']}/reembolsos",
                            {"importe_cent": 10 ** 9, "motivo": "De más"}), 409, 422)
        c.esperar(cont.post(f"/facturacion/pagos/{cobro['id']}/reembolsos",
                            {"importe_cent": 100, "motivo": "Compensación por retraso (ficticio)"}), 201, 200)


@escenario("FAC-04", "Reclamaciones: abrir, revisar y resolver", seccion=SECCION, escritura=True,
           irreversible=True, modulos=["facturacion"], requisitos=["RF-127", "RF-70"], depende=["FAC-03"])
def reclamaciones(c: Contexto):
    """Contabilidad abre una reclamación de la factura, la pasa a revisión y la resuelve; una vez
    resuelta no vuelve a abrirse. Un tipo inventado se rechaza."""
    cont, fac = c.sesion("CONTABILIDAD"), c.compartido["factura_particular"]
    with c.paso("Tipo inventado → 422"):
        c.esperar(cont.post("/facturacion/reclamaciones", {"cliente_id": fac["cliente_id"], "tipo": "queja",
                                                          "descripcion": "x"}), 422)
    with c.paso("Abrir"):
        r = c.esperar(cont.post("/facturacion/reclamaciones", {
            "cliente_id": fac["cliente_id"], "tipo": "reclamacion", "factura_id": fac["id"],
            "descripcion": c.nombre("El paquete llegó con la caja abollada (ficticio)")}), 201)
        rid = r["id"]
    with c.paso("En revisión y resuelta"):
        c.esperar(cont.post(f"/facturacion/reclamaciones/{rid}/estado", {"estado": "en_revision"}), 200, 204)
        c.esperar(cont.post(f"/facturacion/reclamaciones/{rid}/estado",
                            {"estado": "resuelta", "resolucion": "Se compensa con un reembolso parcial."}), 200, 204)
    with c.paso("Resuelta no se reabre"):
        c.esperar(cont.post(f"/facturacion/reclamaciones/{rid}/estado", {"estado": "abierta"}), 409, 422)
    with c.paso("Filtro por estado"):
        r = c.esperar(cont.get("/facturacion/reclamaciones", cliente_id=fac["cliente_id"], estado="resuelta"), 200)
        c.comprobar(any(str(x["id"]) == str(rid) for x in r.datos), "no sale en el filtro de resueltas")


@escenario("FAC-05", "Resumen de IVA del año", seccion=SECCION, modulos=["facturacion"],
           requisitos=["RF-126", "RF-09"], depende=["IDE-01"])
def iva(c: Contexto):
    """El resumen de IVA por trimestres responde para el año en curso y Ventas no lo ve."""
    import datetime as dt
    with c.paso("Contabilidad consulta el IVA del año"):
        c.esperar(c.sesion("CONTABILIDAD").get("/facturacion/iva", anio=dt.date.today().year), 200)
    with c.paso("Almacén no"):
        c.esperar(c.sesion("ALMACEN").get("/facturacion/iva", anio=dt.date.today().year), 403)
