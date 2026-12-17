"""Sección 7 · Puntos de recogida (RF-58, RF-61, RF-17, RF-63) y gestión documental (RF-02, RF-102..RF-108)."""

from __future__ import annotations

import json

from bateria.datos import CSV_PRUEBA, importe
from bateria.nucleo import Contexto, escenario

from ._comun import crear, generador

SECCION_PUNTOS = "7 · Puntos de recogida"
SECCION_DOCS = "8 · Gestión documental"


@escenario("PUN-01", "Un comercio pide ser punto de recogida y administración lo da de alta", seccion=SECCION_PUNTOS,
           escritura=True, irreversible=True, modulos=["puntos", "terceros", "correo"],
           requisitos=["RF-61", "RF-17", "RF-58", "RN-13", "RF-98"], depende=["IDE-01"])
def alta_punto(c: Contexto):
    """El comercio escribe por la entrada pública; su solicitud se acepta como punto con capacidad,
    horario partido, días de custodia y comisión. Logística no puede darlo de alta y un horario que
    cierra antes de abrir se rechaza. Se vincula la cuenta del comercio, que ve «Mi punto»."""
    admin, g = c.sesion("ADMIN"), generador(c)
    email = f"{c.prefijo.lower()}.tienda@example.com"
    with c.paso("El comercio escribe"):
        c.esperar(c.sin_sesion().post("/correo/entrada", {
            "nombre": c.nombre("Papelería La Esquina"), "email": email, "para": "info@amason.es",
            "asunto": "Queremos ser punto de recogida", "cuerpo": "Tenemos un local en el centro (ficticio).",
            "telefono": "952123456"}), 200, 201, 202, 204)
        r = c.esperar(admin.get("/terceros/solicitudes", buscar=email), 200)
        sol = next((x for x in r.datos if email in str(x)), None)
        c.comprobar(sol, "la solicitud del comercio no está en la cola")
    alta = {"solicitud_id": sol["id"], "documento_fiscal": g.cif(), "direccion": g.direccion(1),
            "capacidad_maxima": 40, "dias_custodia": 3, "comision": importe(50),
            "nombre_comercio": c.nombre("Papelería La Esquina"), "persona_contacto": "Rosa (ficticia)",
            "horarios": [{"dia_semana": 1, "apertura": "09:30", "cierre": "14:00"},
                         {"dia_semana": 1, "apertura": "17:00", "cierre": "20:30"}]}
    with c.paso("Logística no da de alta puntos; horario al revés → 422"):
        c.esperar(c.sesion("LOGISTICA").post("/puntos/puntos", alta), 403)
        r = c.esperar(admin.post("/puntos/puntos", {**alta, "horarios": [{"dia_semana": 2, "apertura": "14:00",
                                                                           "cierre": "09:00"}]}), 422)
        c.igual(r.get("campo"), "horarios", "campo")
    with c.paso("Alta del punto"):
        p = crear(c, admin, "/puntos/puntos", alta)
        c.compartido["punto"] = p
        c.igual(p.get("activo"), True, "activo tras el alta")

        def quitar():
            c.admin.delete(f"/puntos/puntos/{p['id']}/cuenta")
            c.admin.delete(f"/puntos/puntos/{p['id']}", motivo="Limpieza E2E")
            r = c.admin.post(f"/puntos/puntos/{p['id']}/eliminar")
            return None if r.estado in (409, 422) else r
        c.al_terminar("punto de recogida", quitar)
    with c.paso("Vincular la cuenta del comercio; una cuenta interna no vale"):
        c.esperar(admin.post(f"/puntos/puntos/{p['id']}/cuenta", {"usuario_id": c.sesion("VENTAS").usuario_id}), 422)
        c.esperar(admin.post(f"/puntos/puntos/{p['id']}/cuenta", {"usuario_id": c.sesion("COMERCIO").usuario_id}),
                  200, 201, 204)
        r = c.esperar(c.sesion("COMERCIO").get("/puntos/mi-punto"), 200)
        c.igual(str(r.get("id")), str(p["id"]), "«Mi punto»")


@escenario("PUN-02", "Los clientes ven los puntos activos y no los desactivados", seccion=SECCION_PUNTOS,
           escritura=True, modulos=["puntos"], requisitos=["RF-63", "RF-58"], depende=["PUN-01"])
def disponibles(c: Contexto):
    """Sin sesión, la consulta por código postal encuentra el punto activo; al desactivarlo deja de salir
    y al activarlo vuelve. [PROPUESTA] consulta pública (decisión del 17 dic, D-01)."""
    admin, p = c.sesion("ADMIN"), c.compartido["punto"]
    cp = p["direccion"]["codigo_postal"]
    def aparece() -> bool:
        r = c.esperar(c.sin_sesion().get("/puntos/disponibles", codigo_postal=cp), 200)
        return any(x.get("codigo") == p.get("codigo") for x in r.datos)
    with c.paso("Sale en los disponibles"):
        c.comprobar(aparece(), "el punto activo no sale en /puntos/disponibles")
    with c.paso("Desactivado no sale"):
        c.esperar(admin.post(f"/puntos/puntos/{p['id']}/desactivar"), 200, 204)
        c.comprobar(not aparece(), "un punto desactivado sigue saliendo")
    with c.paso("Activado vuelve"):
        c.esperar(admin.post(f"/puntos/puntos/{p['id']}/activar"), 200, 204)
        c.comprobar(aparece(), "al activarlo no vuelve a salir")


def _subir(c: Contexto, quien, carpeta: str, nombre: str, contenido: bytes, **extra):
    return quien.subir("POST", "/docs/documentos", contenido, "text/csv", carpeta_id=carpeta, nombre=nombre, **extra)


@escenario("DOC-01", "Carpeta de departamento, subida, versiones y descarga", seccion=SECCION_DOCS, escritura=True,
           modulos=["docs"], requisitos=["RF-02", "RF-102", "RF-106", "RF-16", "RN-24", "RNF-08"], depende=["IDE-01"])
def documentos(c: Contexto):
    """Ventas crea una carpeta de su departamento y sube un Excel (CSV) con propiedades. Compras no puede
    crear carpetas en Ventas ni ver su documento. Una segunda versión pasa a ser la actual y la primera
    sigue descargable."""
    ventas = c.sesion("VENTAS")
    with c.paso("Carpeta de Ventas; Compras no puede crearla allí"):
        car = crear(c, ventas, "/docs/carpetas", {"nombre": c.nombre("Tarifas"), "departamento": "VENT"})
        c.compartido["carpeta"] = car
        c.esperar(c.sesion("COMPRAS").post("/docs/carpetas", {"nombre": c.nombre("ajena"), "departamento": "VENT"}), 403)

        def quitar():
            for d in c.admin.get("/docs/documentos", carpeta_id=car["id"]).datos:
                c.admin.delete(f"/docs/documentos/{d['id']}")
                c.admin.post(f"/docs/documentos/{d['id']}/eliminar")
            c.admin.delete(f"/docs/carpetas/{car['id']}")
            return c.admin.post(f"/docs/carpetas/{car['id']}/eliminar")
        c.al_terminar("carpeta de documentos", quitar)
    with c.paso("Subir el documento con propiedades"):
        r = c.esperar(_subir(c, ventas, car["id"], "tarifas-2027.csv", CSV_PRUEBA, comentario="primera",
                             propiedades=json.dumps({"anio": 2027})), 201)
        doc = r["id"]
        c.compartido["documento"] = doc
    with c.paso("Compras no lo ve; el jefe de otro departamento sí, pero no lo modifica (RF-108)"):
        c.esperar(c.sesion("COMPRAS").get(f"/docs/documentos/{doc}"), 403, 404)
        c.esperar(c.sesion("JEFE_DEPTO").get(f"/docs/documentos/{doc}"), 200)
        c.esperar(c.sesion("JEFE_DEPTO").patch(f"/docs/documentos/{doc}", {"nombre": "otro.csv"}), 403)
    with c.paso("Segunda versión y descarga de las dos"):
        nueva = CSV_PRUEBA + b"E2E-2;5\n"
        c.esperar(ventas.subir("POST", f"/docs/documentos/{doc}/versiones", nueva, "text/csv", comentario="segunda"),
                  201, 200)
        c.igual(c.esperar(ventas.get(f"/docs/documentos/{doc}/contenido"), 200).bruto, nueva, "versión actual")
        c.igual(c.esperar(ventas.get(f"/docs/documentos/{doc}/contenido", version=1), 200).bruto, CSV_PRUEBA,
                "versión 1")


@escenario("DOC-02", "Vincular a un cliente, buscar por propiedades y papelera", seccion=SECCION_DOCS,
           escritura=True, modulos=["docs", "terceros"], requisitos=["RF-102", "RF-103", "PI-93", "P-08"],
           depende=["DOC-01", "TER-01"])
def vinculos(c: Contexto):
    """El documento se vincula al cliente y se encuentra por la relación y por la propiedad. Enviado a la
    papelera, se ve allí con su fecha límite y se restaura. Ventas no lo elimina definitivamente."""
    ventas, doc = c.sesion("VENTAS"), c.compartido["documento"]
    cli = c.compartido["cliente_particular"]
    with c.paso("Vincular al cliente; repetido → 409; entidad inventada → 422"):
        c.esperar(ventas.post(f"/docs/documentos/{doc}/vinculos", {"entidad": "terceros_cliente",
                                                                    "entidad_id": cli["id"]}), 201)
        c.esperar(ventas.post(f"/docs/documentos/{doc}/vinculos", {"entidad": "terceros_cliente",
                                                                    "entidad_id": cli["id"]}), 409)
        c.esperar(ventas.post(f"/docs/documentos/{doc}/vinculos", {"entidad": "Clientes", "entidad_id": "1"}), 422)
    with c.paso("Buscar por relación y por propiedad"):
        r = c.esperar(ventas.get("/docs/documentos", entidad="terceros_cliente", entidad_id=cli["id"]), 200)
        c.comprobar(any(str(x["id"]) == str(doc) for x in r.datos), "no se encuentra por el cliente")
        r = c.esperar(ventas.get("/docs/documentos", propiedad="anio", valor="2027", buscar=c.prefijo[:3]), 200)
        if not any(str(x["id"]) == str(doc) for x in r.datos):
            r = c.esperar(ventas.get("/docs/documentos", propiedad="anio", valor="2027"), 200)
            c.comprobar(any(str(x["id"]) == str(doc) for x in r.datos), "no se encuentra por la propiedad")
    with c.paso("Papelera y restauración"):
        c.esperar(ventas.delete(f"/docs/documentos/{doc}"), 200, 204)
        r = c.esperar(ventas.get("/docs/papelera"), 200)
        c.comprobar(str(doc) in r.texto, "el documento no está en la papelera")
        c.esperar(ventas.post(f"/docs/documentos/{doc}/eliminar"), 403)
        c.esperar(ventas.post(f"/docs/documentos/{doc}/restaurar"), 200, 204)
        c.esperar(ventas.get(f"/docs/documentos/{doc}"), 200)
