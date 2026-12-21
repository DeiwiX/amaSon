"""Sección 13 · Lo que faltaba según la hoja del cliente (21 dic 2026).

Bloque breve que comprueba las cinco cosas que se añadieron ese día:

1. Vehículos con tipo (furgoneta o monovolumen) y base, y servicios de reparto numerados por base y
   tipo (`MLG-F-000001`). Amplía PI-24.
2. Contadores de la ficha del punto de recogida: servicios, entregados y recogidos (RF-64).
3. Documentos (también por SFTP): con «escribir» solo se borra lo propio; lo de otros pide
   «gestionar» (RF-149, RNF-05).
4. Entrega fallida: foto del justificante y aviso a Flota por la campana y por el correo interno
   (RF-136, RNF-08).
5. Exportar la auditoría a CSV y a PDF (RF-106).

Se lanza solo con `--solo "HOJ-*"` (más sus dependencias, que la batería añade sola).
"""

from __future__ import annotations

import re

from bateria.nucleo import Contexto, escenario

from ._comun import crear, esperar_aviso, generador

SECCION = "16 · Hoja del cliente (21 dic)"
CODIGO_SERVICIO = re.compile(r"^[A-Z0-9]{2,10}-[FM]-\d{6}$")
CSV_PRUEBA = b"articulo;precio\nHOJA-1;10\n"


@escenario("HOJ-01", "Vehículo con tipo y base; el tipo inventado se rechaza", seccion=SECCION, escritura=True,
           modulos=["flota"], requisitos=["PI-24", "PI-34", "RF-35"], depende=["FLO-01"])
def tipo_y_base(c: Contexto):
    """Un vehículo sin tipo es furgoneta de la base MLG. Se da de alta un monovolumen; «camión» y una
    base con espacios dan 422. El tipo se puede cambiar después."""
    log, g = c.sesion("LOGISTICA"), generador(c)
    with c.paso("La furgoneta de la prueba es «furgoneta» de la base MLG por defecto"):
        r = c.esperar(log.get(f"/flota/vehiculos/{c.compartido['vehiculo']['id']}"), 200)
        c.igual(r.get("tipo"), "furgoneta", "tipo por defecto")
        c.igual(r.get("base"), "MLG", "base por defecto")
    with c.paso("Tipo inventado o base mal escrita → 422"):
        c.esperar(log.post("/flota/vehiculos", {"matricula": g.matricula(), "tipo": "camion"}), 422)
        c.esperar(log.post("/flota/vehiculos", {"matricula": g.matricula(), "base": "M L G"}), 422)
    with c.paso("Alta de un monovolumen"):
        mat = g.matricula()
        v = crear(c, log, "/flota/vehiculos", {"matricula": mat, "marca": "Dacia", "modelo": "Jogger",
                                                "tipo": "monovolumen", "base": "mlg", "carga_max_kg": 300})
        c.al_terminar(f"monovolumen {mat}", lambda: (c.admin.delete(f"/flota/vehiculos/{v['id']}",
                                                                    motivo="Limpieza E2E"),
                                                     c.admin.post(f"/flota/vehiculos/{v['id']}/eliminar"))[1])
        r = c.esperar(log.get(f"/flota/vehiculos/{v['id']}"), 200)
        c.igual(r.get("tipo"), "monovolumen", "tipo guardado")
        c.igual(r.get("base"), "MLG", "base en mayúsculas")
    with c.paso("Cambiar el tipo"):
        c.esperar(log.patch(f"/flota/vehiculos/{v['id']}", {"tipo": "furgoneta"}), 200, 204)
        c.igual(c.esperar(log.get(f"/flota/vehiculos/{v['id']}"), 200).get("tipo"), "furgoneta", "tipo cambiado")


@escenario("HOJ-02", "Cada ruta es un servicio numerado por base y tipo de vehículo", seccion=SECCION,
           modulos=["reparto", "flota"], requisitos=["PI-24", "RF-37", "ADR-0023"], depende=["REP-01", "HOJ-01"])
def servicios_numerados(c: Contexto):
    """Las rutas del día de la prueba llevan un código `BASE-T-NNNNNN` distinto cada una, con la letra
    del tipo de su vehículo y la base de su vehículo."""
    log = c.sesion("LOGISTICA")
    r = c.esperar(log.get("/reparto/rutas", fecha=c.compartido["fecha_reparto"]), 200)
    rutas = r.json if isinstance(r.json, list) else r.datos
    with c.paso("Todas las rutas tienen código de servicio con el formato"):
        c.comprobar(rutas, "no hay rutas ese día")
        malos = [x.get("codigo_servicio") for x in rutas if not CODIGO_SERVICIO.match(str(x.get("codigo_servicio")))]
        c.comprobar(not malos, f"códigos de servicio con mal formato: {malos}")
    with c.paso("No se repiten"):
        codigos = [x.get("codigo_servicio") for x in rutas]
        c.comprobar(len(codigos) == len(set(codigos)), f"códigos repetidos: {codigos}")
    with c.paso("La letra y la base son las del vehículo"):
        for x in rutas:
            v = c.esperar(log.get(f"/flota/vehiculos/{x['vehiculo_id']}"), 200)
            base, letra, _ = str(x["codigo_servicio"]).split("-")
            c.igual(base, v.get("base"), f"base del servicio {x['codigo_servicio']}")
            c.igual(letra, "M" if v.get("tipo") == "monovolumen" else "F", f"letra del servicio {x['codigo_servicio']}")


@escenario("HOJ-03", "La ficha del punto trae servicios, entregados y recogidos", seccion=SECCION,
           modulos=["puntos", "envios"], requisitos=["RF-64", "RF-58"], depende=["PUN-01"])
def contadores_punto(c: Contexto):
    """Administración y el propio comercio ven los tres contadores en la ficha del punto y son números
    enteros. Desde el bloque 1 de la hoja (21 dic) son columnas del punto que mantienen disparadores:
    servicios = pasos de un vehículo por el punto, entregados = pedidos llegados al punto y recogidos =
    pedidos recogidos en él (por el cliente o por Logística en su origen), así que no tienen por qué
    ir uno dentro de otro."""
    p = c.compartido["punto"]
    for quien, ruta in (("ADMIN", f"/puntos/puntos/{p['id']}"), ("COMERCIO", "/puntos/mi-punto")):
        with c.paso(f"{quien}: contadores en la ficha"):
            r = c.esperar(c.sesion(quien).get(ruta), 200)
            k = r.get("contadores")
            c.comprobar(isinstance(k, dict), f"la ficha no trae «contadores»: {r.texto[:200]}")
            for campo in ("servicios", "entregados", "recogidos"):
                c.comprobar(isinstance(k.get(campo), int) and k[campo] >= 0, f"contador {campo} no válido: {k}")


@escenario("HOJ-04", "Con «escribir» solo se borran los documentos propios", seccion=SECCION, escritura=True,
           modulos=["docs"], requisitos=["RF-149", "RNF-05", "PI-93"], depende=["DOC-02"])
def borrar_solo_lo_propio(c: Contexto):
    """Ventas sube un documento en la carpeta de la prueba. El jefe de Logística, con «escribir» en la
    carpeta, no puede mandarlo a la papelera (403) pero sí uno suyo. Con «gestionar» ya puede.
    Administración puede siempre."""
    ventas, jefe, car = c.sesion("VENTAS"), c.sesion("JEFE_DEPTO"), c.compartido["carpeta"]
    with c.paso("El jefe recibe «escribir» en la carpeta"):
        c.esperar(c.admin.put(f"/docs/carpetas/{car['id']}/privilegios",
                              {"usuario_id": str(jefe.usuario_id), "nivel": "escribir"}), 200, 201, 204)
    with c.paso("Ventas sube un documento"):
        de_ventas = c.esperar(ventas.subir("POST", "/docs/documentos", CSV_PRUEBA, "text/csv",
                                           carpeta_id=car["id"], nombre=c.nombre("de-ventas") + ".csv"), 201)["id"]
    with c.paso("El jefe no lo puede borrar (403)"):
        c.esperar(jefe.delete(f"/docs/documentos/{de_ventas}"), 403)
    with c.paso("El jefe sí borra uno suyo"):
        suyo = c.esperar(jefe.subir("POST", "/docs/documentos", CSV_PRUEBA, "text/csv",
                                    carpeta_id=car["id"], nombre=c.nombre("del-jefe") + ".csv"), 201)["id"]
        c.esperar(jefe.delete(f"/docs/documentos/{suyo}"), 200, 204)
    with c.paso("Con «gestionar» el jefe ya puede"):
        c.esperar(c.admin.put(f"/docs/carpetas/{car['id']}/privilegios",
                              {"usuario_id": str(jefe.usuario_id), "nivel": "gestionar"}), 200, 201, 204)
        c.esperar(jefe.delete(f"/docs/documentos/{de_ventas}"), 200, 204)
    with c.paso("El intento denegado queda en la auditoría"):
        r = c.esperar(c.admin.get("/ident/auditoria", entidad="docs_documento", entidad_id=str(de_ventas),
                                  resultado="denegado"), 200)
        c.comprobar(r.datos, "el borrado denegado no está en la auditoría")


@escenario("HOJ-05", "Entrega fallida: foto del justificante y aviso a Flota", seccion=SECCION,
           modulos=["reparto", "notif", "correo"], requisitos=["RF-136", "RNF-08", "RF-41"], depende=["REP-03"])
def entrega_fallida(c: Contexto):
    """Tras el «ausente» con foto de REP-03, Logística (quien gestiona la flota) tiene el aviso
    «reparto.entrega_fallida» en la campana y un correo «Entrega fallida» en su buzón interno que
    dice que hay foto del justificante."""
    if not c.compartido.get("fallida_con_foto"):
        c.saltar("REP-03 no llegó a registrar la entrega fallida con foto")
    log = c.sesion("LOGISTICA")
    with c.paso("Aviso en la campana de Logística"):
        a = esperar_aviso(c, log, "reparto.entrega_fallida", 15)
        c.comprobar(a, "Logística no tiene el aviso de la entrega fallida")
    with c.paso("Correo interno «Entrega fallida» en el buzón de Logística"):
        r = c.esperar(log.get("/correo/mensajes", carpeta="entrada", buscar="Entrega fallida"), 200)
        c.comprobar(r.datos, "no ha llegado el correo de la entrega fallida")
        m = c.esperar(log.get(f"/correo/mensajes/{r.datos[0]['id']}"), 200)
        c.comprobar("Foto del justificante: documento" in m.texto, "el correo no menciona la foto del justificante")
        c.comprobar(re.search(r"Servicio: [A-Z0-9]+-[FM]-\d{6}", m.texto), "el correo no lleva el número de servicio")


@escenario("HOJ-06", "Exportar la auditoría a CSV y a PDF", seccion=SECCION, modulos=["ident"],
           requisitos=["RF-106", "RNF-01"], depende=["IDE-01"])
def exportar_auditoria(c: Contexto):
    """Administración descarga la auditoría filtrada en CSV (con BOM, `;` y cabecera) y en PDF. Un formato
    inventado da 422 y Ventas no puede exportar (403). La descarga queda apuntada como «descarga»."""
    with c.paso("CSV"):
        r = c.esperar(c.admin.get("/ident/auditoria/exportar", formato="csv", modulo="ident"), 200)
        c.comprobar(r.tipo.startswith("text/csv"), f"tipo {r.tipo}")
        c.comprobar(r.bruto.startswith(b"\xef\xbb\xbfid;momento_utc;"), "el CSV no empieza por BOM y cabecera")
        c.comprobar("attachment" in r.cabeceras.get("content-disposition", ""), "sin content-disposition")
    with c.paso("PDF"):
        r = c.esperar(c.admin.get("/ident/auditoria/exportar", formato="pdf"), 200)
        c.comprobar(r.tipo.startswith("application/pdf"), f"tipo {r.tipo}")
        c.comprobar(r.bruto.startswith(b"%PDF-1.4") and r.bruto.rstrip().endswith(b"%%EOF"), "no es un PDF")
    with c.paso("Formato inventado → 422; Ventas → 403"):
        c.esperar(c.admin.get("/ident/auditoria/exportar", formato="xml"), 422)
        c.esperar(c.sesion("VENTAS").get("/ident/auditoria/exportar", formato="csv"), 403)
    with c.paso("La exportación queda en la auditoría"):
        r = c.esperar(c.admin.get("/ident/auditoria", accion="descarga", entidad="nucleo_auditoria"), 200)
        c.comprobar(r.datos, "la descarga no queda apuntada")
