"""Sección 5 · RR. HH. y flota (RF-04, RF-118, RF-35, RF-36, RF-137) [PROVISIONAL · PI-112].

Los datos de personas son inventados: DNI con letra válida pero ficticio, correos @amason.es de la
ejecución y bajas médicas solo con tipo y fechas (PI-112: validación legal pendiente).
"""

from __future__ import annotations

from bateria.datos import PDF_MINIMO, dia
from bateria.nucleo import Contexto, escenario

from ._comun import correo_perfil, crear, esperar_aviso, generador

SECCION = "5 · RR. HH. y flota"


def alta_empleado(c: Contexto, perfil: str, nombre: str, dpto: str, repartidor: bool = False) -> dict:
    g = generador(c)
    s = c.sesion(perfil)
    e = crear(c, c.sesion("ADMIN"), "/rrhh/empleados", {
        "nombre": nombre, "apellidos": c.nombre("Ficticio"), "documento_identidad": g.dni(),
        "email_corporativo": correo_perfil(c, perfil), "telefono": g.telefono(), "direccion": g.direccion(),
        "departamento": dpto, "puesto": "Repartidor" if repartidor else "Técnico", "es_repartidor": repartidor,
        "permiso_conducir": "B" if repartidor else None, "usuario_id": s.usuario_id}, f"ficha de {perfil}")

    def quitar():
        c.admin.delete(f"/rrhh/empleados/{e['id']}", motivo="Limpieza E2E")
        r = c.admin.post(f"/rrhh/empleados/{e['id']}/eliminar")
        return None if r.estado in (409, 422) else r
    c.al_terminar(f"empleado {nombre}", quitar)
    return e


@escenario("RRH-01", "Fichas de empleado vinculadas a sus cuentas", seccion=SECCION, escritura=True,
           modulos=["rrhh"], requisitos=["RF-04", "RF-118", "PI-112"], depende=["IDE-01"])
def empleados(c: Contexto):
    """Administración da de alta las fichas del repartidor y de un empleado de almacén, enlazadas a sus
    cuentas. Un DNI con la letra mal se rechaza. Cada uno ve «Mi ficha»; el jefe no ve las fichas."""
    admin = c.sesion("ADMIN")
    with c.paso("DNI con letra incorrecta → 422"):
        r = admin.post("/rrhh/empleados", {"nombre": "X", "apellidos": "Y", "documento_identidad": "12345678A",
                                           "email_corporativo": correo_perfil(c, "dni-mal"), "telefono": "600000000",
                                           "direccion": generador(c).direccion(), "departamento": "ALM",
                                           "es_repartidor": False})
        c.esperar(r, 422)
    with c.paso("Ficha del repartidor (Logística, con permiso B)"):
        c.compartido["empleado_repartidor"] = alta_empleado(c, "REPARTIDOR", "Antonio", "LOG", repartidor=True)
    with c.paso("Ficha del empleado de almacén"):
        c.compartido["empleado_almacen"] = alta_empleado(c, "ALMACEN", "Carmen", "ALM")
    with c.paso("«Mi ficha» del repartidor"):
        r = c.esperar(c.sesion("REPARTIDOR").get("/rrhh/mi-ficha"), 200)
        c.igual(str((r.get("empleado") or {}).get("id")), str(c.compartido["empleado_repartidor"]["id"]), "ficha propia")
    with c.paso("El jefe de departamento no ve las fichas completas"):
        c.esperar(c.sesion("JEFE_DEPTO").get("/rrhh/empleados"), 403)
    with c.paso("Filtro de repartidores"):
        r = c.esperar(admin.get("/rrhh/empleados", es_repartidor="true", buscar=c.prefijo), 200)
        c.comprobar([str(x["id"]) for x in r.datos] == [str(c.compartido["empleado_repartidor"]["id"])],
                    "el filtro es_repartidor no acierta")


@escenario("RRH-02", "Horario, vacaciones pedidas por el empleado y aprobadas", seccion=SECCION,
           escritura=True, modulos=["rrhh"], requisitos=["RF-118", "PI-112"], depende=["RRH-01"])
def ausencias(c: Contexto):
    """El jefe de Logística pone el horario del repartidor. El repartidor pide vacaciones desde «Mi
    ficha»; administración las aprueba y salen en el calendario del departamento. Unas fechas al revés
    se rechazan."""
    rep, admin = c.sesion("REPARTIDOR"), c.sesion("ADMIN")
    emp = c.compartido["empleado_repartidor"]
    with c.paso("Horario de lunes a viernes"):
        turnos = [{"dia_semana": d, "hora_inicio": "08:00", "hora_fin": "15:00"} for d in range(1, 6)]
        c.esperar(c.sesion("JEFE_DEPTO").put(f"/rrhh/empleados/{emp['id']}/horario",
                                             {"vigente_desde": dia(1), "turnos": turnos}), 200, 204)
        r = c.esperar(admin.get(f"/rrhh/empleados/{emp['id']}/horario", fecha=dia(2)), 200)
        c.comprobar(r.json, "el horario no se guarda")
    with c.paso("Fechas al revés → 422"):
        c.esperar(rep.post("/rrhh/mi-ficha/ausencias", {"tipo": "vacaciones", "desde": dia(40), "hasta": dia(35)}), 422)
    with c.paso("El repartidor pide vacaciones"):
        r = c.esperar(rep.post("/rrhh/mi-ficha/ausencias", {"tipo": "vacaciones", "desde": dia(60), "hasta": dia(64)}),
                      201)
        aid = r["id"]
    with c.paso("Administración las aprueba; dos veces → 409"):
        c.esperar(admin.post(f"/rrhh/ausencias/{aid}/aprobar"), 200, 204)
        c.esperar(admin.post(f"/rrhh/ausencias/{aid}/aprobar"), 409)
    with c.paso("Salen en el calendario de Logística"):
        r = c.esperar(admin.get("/rrhh/calendario", departamento="LOG", desde=dia(59), hasta=dia(65)), 200)
        c.comprobar(str(emp["id"]) in r.texto, "las vacaciones aprobadas no salen en el calendario")
    with c.paso("El repartidor recibe el aviso de la aprobación"):
        if not esperar_aviso(c, rep, "rrhh.ausencia_resuelta"):
            c.aviso("el repartidor no tiene ningún aviso tras aprobarle las vacaciones (RF-88/notif)")


@escenario("RRH-03", "Nómina archivada en la ficha y descarga", seccion=SECCION, escritura=True,
           modulos=["rrhh"], requisitos=["RF-118", "RF-02", "PI-112"], depende=["RRH-01"])
def nomina(c: Contexto):
    """Administración sube una nómina (PDF ficticio) a la ficha del empleado de almacén; sin mes se
    rechaza; la descarga devuelve el mismo contenido."""
    admin, emp = c.sesion("ADMIN"), c.compartido["empleado_almacen"]
    ruta = f"/rrhh/empleados/{emp['id']}/documentos"
    with c.paso("Sin periodo → 422"):
        c.esperar(admin.subir("POST", ruta, PDF_MINIMO, "application/pdf", tipo="nomina", nombre="nomina.pdf"), 422)
    with c.paso("Subir la nómina de noviembre"):
        r = c.esperar(admin.subir("POST", ruta, PDF_MINIMO, "application/pdf", tipo="nomina", nombre="nomina.pdf",
                                  periodo="2026-11"), 201)
        doc = r.get("documento_id") or r.get("id")
    with c.paso("Descargarla"):
        r = c.esperar(admin.get(f"{ruta}/{doc}/contenido"), 200)
        c.igual(r.bruto, PDF_MINIMO, "contenido descargado")


@escenario("FLO-01", "Vehículo, taller y asignación al repartidor", seccion=SECCION, escritura=True,
           modulos=["flota", "rrhh"], requisitos=["RF-35", "RF-36", "RF-38"], depende=["RRH-01"])
def vehiculo(c: Contexto):
    """Logística da de alta un taller y una furgoneta refrigerada con su carga y volumen, se la asigna al
    repartidor (que la ve en «Mi vehículo») y no deja asignar la misma furgoneta a otro a la vez.
    Una matrícula mal formada se rechaza."""
    log, g = c.sesion("LOGISTICA"), generador(c)
    with c.paso("Taller"):
        t = crear(c, log, "/flota/talleres", {"nombre": c.nombre("Taller Sur"), "telefono": "952000000",
                                               "documento_fiscal": g.cif()})
        c.compartido["taller"] = t
        c.al_terminar("taller", lambda: c.admin.delete(f"/flota/talleres/{t['id']}", motivo="Limpieza E2E"))
    with c.paso("Matrícula mal formada → 422"):
        c.esperar(log.post("/flota/vehiculos", {"matricula": "XX", "caracteristicas": []}), 422)
    with c.paso("Furgoneta refrigerada"):
        mat = g.matricula()
        v = crear(c, log, "/flota/vehiculos", {"matricula": mat, "marca": "Renault", "modelo": "Kangoo E-Tech",
                                                "carga_max_kg": 650.5, "volumen_max_m3": 3.6, "kilometros": 12000,
                                                "caracteristicas": ["refrigerado"], "proxima_itv": dia(300),
                                                "taller_id": t["id"]})
        c.compartido["vehiculo"] = v
        c.igual(v.get("caracteristicas"), ["refrigerado"], "características")

        def quitar():
            for a in c.admin.get("/flota/asignaciones", vehiculo_id=v["id"], sin_terminar="true").datos:
                c.admin.post(f"/flota/asignaciones/{a['id']}/terminar")
            c.admin.delete(f"/flota/vehiculos/{v['id']}", motivo="Limpieza E2E")
            r = c.admin.post(f"/flota/vehiculos/{v['id']}/eliminar")
            return None if r.estado in (409, 422) else r
        c.al_terminar(f"furgoneta {mat}", quitar)
    with c.paso("Asignación al repartidor"):
        emp = c.compartido["empleado_repartidor"]
        crear(c, log, "/flota/asignaciones", {"vehiculo_id": v["id"], "empleado_id": emp["id"]})
    with c.paso("La misma furgoneta a otro a la vez → 409"):
        c.esperar(log.post("/flota/asignaciones", {"vehiculo_id": v["id"],
                                                   "empleado_id": c.compartido["empleado_almacen"]["id"]}), 409, 422)
    with c.paso("El repartidor ve «Mi vehículo»"):
        r = c.esperar(c.sesion("REPARTIDOR").get("/flota/mi-vehiculo"), 200)
        c.comprobar(mat.replace(" ", "") in r.texto, "«Mi vehículo» no enseña la furgoneta asignada")


@escenario("FLO-02", "Avería en taller y vuelta al servicio", seccion=SECCION, escritura=True, modulos=["flota"],
           requisitos=["RF-137", "RF-35"], depende=["FLO-01"])
def mantenimiento(c: Contexto):
    """Se registra una avería: la furgoneta pasa a «en taller» y no se puede poner disponible a mano.
    Una salida anterior a la entrada se rechaza. Al cerrar el mantenimiento con coste, kilómetros y
    próxima ITV, vuelve a estar disponible; se adjunta la factura del taller."""
    log, v, t = c.sesion("LOGISTICA"), c.compartido["vehiculo"], c.compartido["taller"]
    with c.paso("Avería"):
        m = c.esperar(log.post("/flota/mantenimientos", {"vehiculo_id": v["id"], "taller_id": t["id"],
                                                         "tipo": "averia", "entrada": dia(0),
                                                         "descripcion": "Ruido en el embrague (ficticio)"}), 201)
        mid = m["id"]
        r = c.esperar(log.get(f"/flota/vehiculos/{v['id']}"), 200)
        c.igual(r.get("situacion"), "en_taller", "situación con la avería abierta")
    with c.paso("No se pone disponible a mano con la avería abierta"):
        c.esperar(log.patch(f"/flota/vehiculos/{v['id']}", {"situacion": "disponible"}), 409)
    with c.paso("Salida antes de la entrada → 422"):
        c.esperar(log.patch(f"/flota/mantenimientos/{mid}", {"salida": dia(-1)}), 422)
    with c.paso("Cerrar con coste, kilómetros y próxima ITV"):
        c.esperar(log.patch(f"/flota/mantenimientos/{mid}", {"salida": dia(0), "kilometros": 12500,
                                                             "coste_cent": 18000, "proxima_itv": dia(200)}), 200, 204)
        r = c.esperar(log.get(f"/flota/vehiculos/{v['id']}"), 200)
        c.igual(r.get("situacion"), "disponible", "situación tras cerrar la avería")
    with c.paso("Factura del taller adjunta"):
        c.esperar(log.subir("POST", f"/flota/mantenimientos/{mid}/factura", PDF_MINIMO, "application/pdf",
                            nombre="factura-taller.pdf"), 200, 201)
        r = c.esperar(log.get(f"/flota/mantenimientos/{mid}/factura"), 200)
        c.igual(r.bruto, PDF_MINIMO, "factura descargada")
