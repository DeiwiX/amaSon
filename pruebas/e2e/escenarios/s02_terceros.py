"""Sección 2 · Clientes, proveedores y solicitudes de colaboración (RF-03, RF-112, RF-114, RF-98)."""

from __future__ import annotations

from bateria.nucleo import Contexto, escenario

from ._comun import correo_perfil, crear, generador, modificar

SECCION = "2 · Clientes y proveedores"


def nuevo_cliente(c: Contexto, quien, tipo: str = "particular", sufijo: str = "") -> dict:
    g = generador(c)
    cuerpo = {
        "tipo": tipo,
        "nombre": c.nombre(f"{'Empresa' if tipo == 'empresa' else 'Cliente'}{sufijo}"),
        "apellidos": None if tipo == "empresa" else "Ficticio Prueba",
        "documento_fiscal": g.cif() if tipo == "empresa" else g.dni(),
        "email": f"{c.prefijo.lower()}.{tipo}{sufijo}.{g.siguiente()}@example.com",
        "telefono": g.telefono(),
        "direccion": g.direccion(),
    }
    ficha = crear(c, quien, "/terceros/clientes", cuerpo, "alta de cliente")
    c.al_terminar(f"cliente {cuerpo['nombre']}", lambda: c.admin.delete(f"/terceros/clientes/{ficha['id']}",
                                                                        motivo="Limpieza E2E"))
    return ficha


@escenario("TER-01", "Ciclo de vida de un cliente con validaciones y filtros", seccion=SECCION, escritura=True,
           modulos=["terceros"], requisitos=["RF-03", "RF-114", "PI-98", "RNF-08"], depende=["IDE-01"])
def cliente(c: Contexto):
    """Ventas da de alta un cliente particular; un documento repetido y un correo mal escrito se
    rechazan indicando el campo; el cliente se encuentra con el buscador, se modifica, se da de baja
    con motivo (sin perder la ficha) y se reactiva."""
    ventas = c.sesion("VENTAS")
    with c.paso("Alta de un cliente particular"):
        ficha = nuevo_cliente(c, ventas)
        c.igual(ficha.get("estado"), "alta", "estado tras el alta")
        c.compartido["cliente_particular"] = ficha
    with c.paso("Documento fiscal repetido → 409 o 422"):
        r = ventas.post("/terceros/clientes", {**{k: ficha.get(k) for k in ("tipo", "nombre", "apellidos",
                                                                            "documento_fiscal", "telefono")},
                                                "email": f"otro.{c.prefijo.lower()}@example.com",
                                                "direccion": generador(c).direccion()})
        c.esperar(r, 409, 422)
    with c.paso("Correo mal escrito → 422 con campo «email»"):
        r = c.esperar(ventas.patch(f"/terceros/clientes/{ficha['id']}", {"email": "sin-arroba"}), 422)
        c.igual(r.get("campo"), "email", "campo del error")
    with c.paso("Buscar por nombre"):
        r = c.esperar(ventas.get("/terceros/clientes", buscar=c.prefijo), 200)
        c.comprobar(any(x["id"] == ficha["id"] for x in r.datos), "el buscador no encuentra el cliente")
    with c.paso("Modificar teléfono"):
        r = modificar(c, ventas, f"/terceros/clientes/{ficha['id']}", {"telefono": "+34 611 222 333"})
        c.igual(r.get("telefono"), "+34611222333", "teléfono normalizado")
    with c.paso("Baja con motivo: la ficha se conserva (RNF-08)"):
        c.esperar(ventas.delete(f"/terceros/clientes/{ficha['id']}", motivo="Prueba de baja E2E"), 200, 204)
        r = c.esperar(ventas.get(f"/terceros/clientes/{ficha['id']}"), 200)
        c.igual(r.get("estado"), "baja", "estado tras la baja")
        c.igual(r.get("nombre"), ficha["nombre"], "nombre conservado tras la baja")
        c.igual(r.get("motivo_baja"), "Prueba de baja E2E", "motivo de la baja")
    with c.paso("Reactivar"):
        c.esperar(ventas.post(f"/terceros/clientes/{ficha['id']}/reactivar"), 200, 204)
        c.igual(c.esperar(ventas.get(f"/terceros/clientes/{ficha['id']}"), 200).get("estado"), "alta",
                "estado tras reactivar")


@escenario("TER-02", "Cliente de empresa para la facturación y los pedidos", seccion=SECCION, escritura=True,
           modulos=["terceros"], requisitos=["RF-03"], depende=["IDE-01"])
def empresa(c: Contexto):
    """Administración da de alta un cliente de empresa (CIF ficticio con control válido) que usan los
    escenarios de pedidos y facturación."""
    with c.paso("Alta de un cliente de empresa"):
        c.compartido["cliente_empresa"] = nuevo_cliente(c, c.sesion("ADMINISTRATIVO"), "empresa")


@escenario("TER-03", "Ciclo de vida de un proveedor", seccion=SECCION, escritura=True, modulos=["terceros"],
           requisitos=["RF-112", "RF-114", "PI-98"], depende=["IDE-01"])
def proveedor(c: Contexto):
    """Compras da de alta un proveedor con condiciones, lo busca, lo modifica, lo da de baja y lo
    reactiva. Ventas no puede crear proveedores."""
    compras, g = c.sesion("COMPRAS"), generador(c)
    cuerpo = {"razon_social": c.nombre("Suministros SL"), "documento_fiscal": g.cif(),
              "email": f"{c.prefijo.lower()}.proveedor@example.com", "telefono": g.telefono(),
              "direccion": g.direccion(), "condiciones": "Pago a 30 días."}
    with c.paso("Ventas no puede crear proveedores"):
        c.esperar(c.sesion("VENTAS").post("/terceros/proveedores", cuerpo), 403)
    with c.paso("Alta por Compras"):
        p = crear(c, compras, "/terceros/proveedores", cuerpo)
        c.compartido["proveedor"] = p
        c.al_terminar(f"proveedor {cuerpo['razon_social']}",
                      lambda: c.admin.delete(f"/terceros/proveedores/{p['id']}", motivo="Limpieza E2E"))
    with c.paso("Buscar y modificar"):
        r = c.esperar(compras.get("/terceros/proveedores", buscar=c.prefijo), 200)
        c.comprobar(any(x["id"] == p["id"] for x in r.datos), "el buscador no encuentra el proveedor")
        r = modificar(c, compras, f"/terceros/proveedores/{p['id']}", {"condiciones": "Pago a 60 días."})
        c.igual(r.get("condiciones"), "Pago a 60 días.", "condiciones tras modificar")
    with c.paso("Baja y reactivación"):
        c.esperar(compras.delete(f"/terceros/proveedores/{p['id']}", motivo="Prueba E2E"), 200, 204)
        c.igual(c.esperar(compras.get(f"/terceros/proveedores/{p['id']}"), 200).get("estado"), "baja",
                "estado tras la baja")
        c.esperar(compras.post(f"/terceros/proveedores/{p['id']}/reactivar"), 200, 204)
        c.igual(c.esperar(compras.get(f"/terceros/proveedores/{p['id']}"), 200).get("estado"), "alta",
                "estado tras reactivar")


@escenario("TER-04", "Un remitente no registrado entra como solicitud de colaboración", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["terceros", "correo"],
           requisitos=["RF-95", "RF-96", "RF-98", "RN-20"], depende=["IDE-01"])
def solicitud(c: Contexto):
    """Un externo escribe por la entrada pública a un trabajador: el correo no llega a su buzón, entra
    en la cola de solicitudes; administración la ve, responde y la rechaza con motivo."""
    email = f"{c.prefijo.lower()}.externo@example.com"
    destino = correo_perfil(c, "ventas")
    with c.paso("El externo escribe por la entrada pública"):
        c.esperar(c.sin_sesion().post("/correo/entrada", {
            "nombre": c.nombre("Empresa externa"), "email": email, "para": destino,
            "asunto": "Queremos colaborar con amaSón", "cuerpo": "Hola, somos una empresa ficticia de prueba."}),
            200, 201, 202, 204)
    with c.paso("No llega al buzón del trabajador"):
        r = c.esperar(c.sesion("VENTAS").get("/correo/mensajes", carpeta="entrada"), 200)
        c.comprobar(not any(email in str(m) for m in r.datos), "el correo del no registrado llegó al buzón (RF-95)")
    with c.paso("Aparece en la cola de solicitudes"):
        r = c.esperar(c.sesion("ADMIN").get("/terceros/solicitudes", buscar=email), 200)
        sol = next((x for x in r.datos if email in str(x)), None)
        c.comprobar(sol, "la solicitud no está en la cola")
        c.compartido["solicitud_rechazar"] = sol
    with c.paso("Ventas (sin rango superior) no ve la cola"):
        c.esperar(c.sesion("VENTAS").get("/terceros/solicitudes"), 403)
    with c.paso("Responder y rechazar con motivo"):
        c.esperar(c.sesion("ADMIN").post(f"/terceros/solicitudes/{sol['id']}/responder",
                                         {"texto": "Gracias, lo estudiamos."}), 200, 201, 204)
        r = c.esperar(c.sesion("ADMIN").post(f"/terceros/solicitudes/{sol['id']}/rechazar",
                                             {"motivo": "Prueba E2E: no procede"}), 200, 204)
        r = c.esperar(c.sesion("ADMIN").get(f"/terceros/solicitudes/{sol['id']}"), 200)
        c.comprobar("rechaz" in str(r.get("estado")), f"estado tras rechazar: {r.get('estado')}")
