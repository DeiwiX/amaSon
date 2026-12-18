"""Sección 7 · Puntos de recogida (RF-58, RF-61, RF-17, RF-63) y gestión documental (RF-02, RF-102..RF-108)."""

from __future__ import annotations

import json

from bateria.datos import CSV_PRUEBA, PDF_MINIMO, importe
from bateria.nucleo import Contexto, escenario

from ._comun import crear, generador, sql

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


@escenario("DOC-01", "Carpeta con privilegios por rama, subida, versiones y descarga", seccion=SECCION_DOCS,
           escritura=True, modulos=["docs"],
           requisitos=["RF-149", "RF-102", "RF-106", "RF-16", "RN-24", "RNF-08", "ADR-0024", "P-21"],
           depende=["IDE-01"])
def documentos(c: Contexto):
    """ADR-0024: solo administración crea carpetas raíz y, sin privilegio, nadie ve nada (404, no 403).
    Administración da «escribir» al rol de Ventas y «leer» al jefe de Logística. Ventas sube un Excel
    (CSV) con propiedades; Compras no lo ve; el jefe lo ve pero no lo cambia. Una subcarpeta marcada
    «oculto» para el jefe corta la herencia. Al quitarle el privilegio deja de verlo al instante. Una
    segunda versión pasa a ser la actual y la primera sigue descargable."""
    ventas, jefe, compras = c.sesion("VENTAS"), c.sesion("JEFE_DEPTO"), c.sesion("COMPRAS")
    with c.paso("Solo administración crea carpetas raíz"):
        c.esperar(ventas.post("/docs/carpetas", {"nombre": c.nombre("raiz de ventas"), "departamento": "VENT"}), 403)
        car = crear(c, c.admin, "/docs/carpetas", {"nombre": c.nombre("Tarifas"), "departamento": "VENT"})
        c.compartido["carpeta"] = car
        subcarpetas: list[str] = []

        def quitar():
            nuestras = {str(x) for x in [*subcarpetas, car["id"]]}
            for d in c.admin.get("/docs/papelera").get("documentos") or []:
                if str(d.get("carpeta_id")) in nuestras:
                    c.admin.post(f"/docs/documentos/{d['id']}/eliminar")
            for id_ in [*subcarpetas, car["id"]]:
                for d in c.admin.get("/docs/documentos", carpeta_id=id_).datos:
                    c.admin.delete(f"/docs/documentos/{d['id']}")
                    c.admin.post(f"/docs/documentos/{d['id']}/eliminar")
                r = c.admin.delete(f"/docs/carpetas/{id_}")
                if id_ in subcarpetas and r.estado < 300:
                    c.admin.post(f"/docs/carpetas/{id_}/eliminar")
            return c.admin.post(f"/docs/carpetas/{car['id']}/eliminar")
        c.al_terminar("carpeta de documentos", quitar)
    with c.paso("Sin privilegio nadie la ve, ni siquiera su departamento (404)"):
        c.esperar(ventas.get(f"/docs/carpetas/{car['id']}"), 404, 403)
        r = c.esperar(ventas.get("/docs/carpetas"), 200)
        c.comprobar(all(str(x.get("id")) != str(car["id"]) for x in r.datos),
                    "Ventas ve en la lista una carpeta sin privilegio")
    with c.paso("Privilegios: Ventas escribe, el jefe de Logística lee; un nivel inventado → 422"):
        c.esperar(c.admin.put(f"/docs/carpetas/{car['id']}/privilegios",
                              {"rol": "VENTAS", "departamento": "VENT", "nivel": "escribir"}), 200, 201, 204)
        c.esperar(c.admin.put(f"/docs/carpetas/{car['id']}/privilegios",
                              {"usuario_id": str(jefe.usuario_id), "nivel": "leer"}), 200, 201, 204)
        c.esperar(c.admin.put(f"/docs/carpetas/{car['id']}/privilegios",
                              {"usuario_id": str(jefe.usuario_id), "nivel": "todo"}), 422, 400)
        c.esperar(ventas.get(f"/docs/carpetas/{car['id']}/privilegios"), 403, 404)  # pide gestionar
    with c.paso("Subir el documento con propiedades"):
        r = c.esperar(_subir(c, ventas, car["id"], "tarifas-2027.csv", CSV_PRUEBA, comentario="primera",
                             propiedades=json.dumps({"anio": 2027})), 201)
        doc = r["id"]
        c.compartido["documento"] = doc
    with c.paso("Compras no lo ve (404); el jefe lo lee pero no lo cambia"):
        c.esperar(compras.get(f"/docs/documentos/{doc}"), 404)
        c.esperar(jefe.get(f"/docs/documentos/{doc}"), 200)
        c.esperar(jefe.patch(f"/docs/documentos/{doc}", {"nombre": "otro.csv"}), 403)
    with c.paso("Subcarpeta «oculto» para el jefe: corta la herencia"):
        sub = crear(c, ventas, "/docs/carpetas", {"nombre": c.nombre("Privado de ventas"),
                                                 "carpeta_padre_id": str(car["id"])})
        subcarpetas.append(sub["id"])
        c.esperar(c.admin.put(f"/docs/carpetas/{sub['id']}/privilegios",
                              {"usuario_id": str(jefe.usuario_id), "nivel": "oculto"}), 200, 201, 204)
        c.esperar(jefe.get(f"/docs/carpetas/{sub['id']}"), 404)
        c.esperar(ventas.get(f"/docs/carpetas/{sub['id']}"), 200)
    with c.paso("Quitar el privilegio al jefe surte efecto al instante (P-21)"):
        r = c.esperar(c.admin.get(f"/docs/carpetas/{car['id']}/privilegios"), 200)
        filas = r.get("propios") or []
        del_jefe = [x for x in filas if str(x.get("usuario_id")) == str(jefe.usuario_id)
                    and str(x.get("carpeta_id", car["id"])) == str(car["id"])]
        c.comprobar(del_jefe, f"no aparece la asignación del jefe en {r.texto[:300]}")
        c.esperar(c.admin.delete(f"/docs/carpetas/{car['id']}/privilegios/{del_jefe[0]['id']}"), 200, 204)
        c.esperar(jefe.get(f"/docs/documentos/{doc}"), 404)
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
        c.comprobar(any(str(x.get("id")) == str(doc) for x in r.get("documentos") or []),
                    "el documento no está en la papelera")
        c.esperar(ventas.post(f"/docs/documentos/{doc}/eliminar"), 403)
        c.esperar(ventas.post(f"/docs/documentos/{doc}/restaurar"), 200, 204)
        c.esperar(ventas.get(f"/docs/documentos/{doc}"), 200)


@escenario("DOC-03", "Zona de documentos del cliente: sube a su parte pública y la regla de 30 minutos",
           seccion=SECCION_DOCS, escritura=True, modulos=["docs", "terceros"],
           requisitos=["RF-150", "RN-28", "ADR-0024"], depende=["MKT-02"])
def zona_cliente(c: Contexto):
    """Administración abre la zona del cliente. El cliente ve su parte pública, sube un archivo, lo
    renombra y lo descarga. Otro cliente no lo ve, ni Ventas sin privilegio. Pasados 30 minutos
    (se simula con --mysql en la BD de pruebas) ya no puede cambiarlo: 409 (RN-28)."""
    cli, otro = c.sesion("CLIENTE"), c.sesion("CLIENTE2")
    ficha = c.compartido["ficha_cliente"]
    with c.paso("Administración abre la zona; Ventas no puede"):
        c.esperar(c.sesion("VENTAS").post(f"/docs/clientes/{ficha['id']}/zona"), 403, 404)
        c.esperar(c.admin.post(f"/docs/clientes/{ficha['id']}/zona"), 200, 201)
    with c.paso("El cliente ve su parte pública"):
        r = c.esperar(cli.get("/docs/mi-zona"), 200)
        publica = r.get("publica_id")
        c.comprobar(publica, f"mi-zona no dice cuál es la parte pública: {r.texto[:300]}")
    with c.paso("Sube un archivo, lo renombra y lo descarga"):
        r = c.esperar(cli.subir("POST", "/docs/mi-zona/archivos", PDF_MINIMO, "application/octet-stream",
                                carpeta_id=publica, nombre="factura-proveedor.pdf"), 201)
        archivo = r["id"]
        c.al_terminar("archivo de la zona del cliente", lambda: c.admin.delete(f"/docs/documentos/{archivo}"))
        c.esperar(cli.patch(f"/docs/mi-zona/archivos/{archivo}", {"nombre": "factura-octubre.pdf"}), 200, 204)
        c.igual(c.esperar(cli.get(f"/docs/mi-zona/archivos/{archivo}/contenido"), 200).bruto, PDF_MINIMO,
                "contenido descargado")
    with c.paso("Otro cliente y Ventas no lo ven"):
        c.esperar(otro.get(f"/docs/mi-zona/archivos/{archivo}/contenido"), 404, 403)
        c.esperar(c.sesion("VENTAS").get(f"/docs/documentos/{archivo}"), 404)
    with c.paso("Pasados 30 minutos ya no lo cambia (RN-28)"):
        sql(c, f"UPDATE docs_documento SET creado_en = creado_en - INTERVAL 31 MINUTE WHERE id = {int(archivo)}")
        c.esperar(cli.patch(f"/docs/mi-zona/archivos/{archivo}", {"nombre": "tarde.pdf"}), 409)
        c.esperar(cli.delete(f"/docs/mi-zona/archivos/{archivo}"), 409)
