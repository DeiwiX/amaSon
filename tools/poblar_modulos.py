#!/usr/bin/env python3
"""Puebla RR. HH., flota y facturación con datos FICTICIOS pero verosímiles, por la API.

Va por la API del servidor (no por SQL) para que todo pase por las validaciones, la numeración
sin huecos de las facturas y la auditoría. Se apoya en lo que ya hay en la base de datos
(clientes, artículos, pedidos y cuentas demo poblados el 15 dic 2026) y no toca nada más.

- RR. HH. [PROVISIONAL · PI-112]: personas inventadas; DNI con letra válida pero ficticio;
  correos @amason.es inventados; las bajas médicas solo llevan tipo y fechas.
- Flota (RF-36, RF-137): talleres ficticios, furgonetas, historial de taller y asignaciones a
  los repartidores. Las ITV próximas generan avisos internos a Logística (notif), no correos.
- Facturación (RF-07, RF-85, RF-122, RF-123, RF-124; PI-66): cobros que emiten factura,
  albaranes con entregas parciales, condiciones de cobro acumulado, una rectificativa, un
  reembolso y reclamaciones. Facturas y cobros salen con la fecha de hoy: la API no deja
  fecharlos en el pasado. Los cobros con tarjeta son ficticios (PI-112).
- «Mi ficha» y «Mi vehículo» (RF-36; PI-112): cada cuenta interna activa queda enlazada a una
  ficha (la de su correo o una nueva ficticia) con horario; las que ven «Mi vehículo»
  (repartidores y superadministración) reciben una furgoneta libre de ejemplo (RN-01).
- No se envía ningún correo al exterior.

Repetible: lo que ya existe (mismo correo, matrícula o taller, pedido ya cobrado o servido) se
salta. Solo usa la biblioteca estándar de Python (RNF-03).

Uso, en el equipo del servidor (o en cualquiera de la red local):

    python tools/poblar_modulos.py --servidor http://127.0.0.1:8080 --correo admin@amason.es

La contraseña se pide por teclado y no se muestra (o en la variable AMASON_POBLAR_CONTRASENA).
Con --simular solo consulta y cuenta lo que crearía.
"""

from __future__ import annotations

import argparse
import datetime as dt
import getpass
import json
import os
import random
import sys
import urllib.error
import urllib.parse
import urllib.request

HOY = dt.date.today()
random.seed(20261216)


# --------------------------------------------------------------------------- utilidades


class ErrorApi(Exception):
    def __init__(self, estado: int, cuerpo: str, ruta: str):
        super().__init__(f"{ruta} -> {estado}: {cuerpo[:300]}")
        self.estado = estado
        self.cuerpo = cuerpo


class Api:
    def __init__(self, base: str, simular: bool):
        self.base = base.rstrip("/") + "/api/v1"
        self.token: str | None = None
        self.simular = simular
        self.creados: dict[str, int] = {}
        self.avisos: list[str] = []

    def _peticion(self, metodo: str, ruta: str, cuerpo=None, consulta=None):
        url = self.base + ruta
        if consulta:
            url += "?" + urllib.parse.urlencode({k: v for k, v in consulta.items() if v is not None})
        datos = None if cuerpo is None else json.dumps(cuerpo).encode()
        pet = urllib.request.Request(url, data=datos, method=metodo)
        pet.add_header("content-type", "application/json")
        if self.token:
            pet.add_header("authorization", "Bearer " + self.token)
        try:
            with urllib.request.urlopen(pet, timeout=60) as r:
                texto = r.read()
                return json.loads(texto) if texto else None
        except urllib.error.HTTPError as e:
            raise ErrorApi(e.code, e.read().decode("utf-8", "replace"), f"{metodo} {ruta}") from None

    def get(self, ruta, **consulta):
        return self._peticion("GET", ruta, consulta=consulta)

    def todos(self, ruta, **consulta):
        """Recorre un listado paginado `{datos, pagina, tam, total}`."""
        pagina, salida = 1, []
        while True:
            r = self.get(ruta, pagina=pagina, tam=100, **consulta)
            if isinstance(r, list):
                return r
            salida += r["datos"]
            if len(salida) >= r["total"] or not r["datos"]:
                return salida
            pagina += 1

    def escribir(self, metodo, ruta, cuerpo=None, que="", consulta=None):
        """POST/PUT/PATCH; en modo simulación no envía nada y devuelve un id falso."""
        if que:
            self.creados[que] = self.creados.get(que, 0) + 1
        if self.simular:
            return {"id": f"sim-{que}-{self.creados.get(que, 0)}"}
        return self._peticion(metodo, ruta, cuerpo, consulta)

    def intentar(self, metodo, ruta, cuerpo=None, que="", consulta=None):
        """Como `escribir`, pero un 409/422 se apunta como aviso y no para el script."""
        try:
            return self.escribir(metodo, ruta, cuerpo, que, consulta)
        except ErrorApi as e:
            # 500: un fallo del servidor en ese elemento (p. ej. reembolsos con tarjeta antes de
            # la versión que lo corrige); se apunta y se sigue con lo demás.
            if e.estado in (409, 422, 500):
                if que:
                    self.creados[que] -= 1
                try:
                    detalle = json.loads(e.cuerpo).get("detail", e.cuerpo)
                except ValueError:
                    detalle = e.cuerpo
                self.avisos.append(f"{ruta}: {detalle}")
                return None
            raise


def dia(desplazamiento: int) -> str:
    return (HOY + dt.timedelta(days=desplazamiento)).isoformat()


def momento(desplazamiento_dias: int, hora: int = 8) -> str:
    d = HOY + dt.timedelta(days=desplazamiento_dias)
    return f"{d.isoformat()}T{hora:02d}:00:00Z"


def proximo_lunes() -> dt.date:
    return HOY + dt.timedelta(days=(7 - HOY.weekday()) % 7 or 7)


def dni(numero: int) -> str:
    return f"{numero:08d}" + "TRWAGMYFPDXBNJZSQVHLCKE"[numero % 23]


def nie(prefijo: str, numero: int) -> str:
    n = int("XYZ".index(prefijo).__str__() + f"{numero:07d}")
    return f"{prefijo}{numero:07d}" + "TRWAGMYFPDXBNJZSQVHLCKE"[n % 23]


def cif(letra: str, cuerpo: int) -> str:
    digitos = f"{cuerpo:07d}"
    pares = sum(int(d) for d in digitos[1::2])
    impares = sum(sum(divmod(int(d) * 2, 10)) for d in digitos[0::2])
    control = (10 - (pares + impares) % 10) % 10
    return f"{letra}{digitos}{control}"


def direccion(linea1, cp, localidad, linea2=None):
    return {"linea1": linea1, "linea2": linea2, "codigo_postal": cp, "localidad": localidad,
            "provincia": "Málaga", "pais": "ES"}


# --------------------------------------------------------------------------- datos ficticios

# (nombre, apellidos, dpto., puesto, sector, reparte, permiso, cuenta demo que se enlaza)
EMPLEADOS = [
    ("Marta", "Ruiz Benítez", "ADM", "Directora de administración", None, False, None, None),
    ("Javier", "Moreno Castillo", "ADM", "Técnico de sistemas", None, False, None, None),
    ("Lorena", "Gil Navas", "ADM", "Auxiliar administrativa", None, False, None, None),
    ("Álvaro", "Núñez Prieto", "COMP", "Jefe de compras", None, False, None, None),
    ("Cristina", "Santos Vera", "COMP", "Técnica de compras", None, False, None, None),
    ("Pablo", "Herrera Luque", "VENT", "Responsable de ventas", None, False, None, "ventas.demo@amason.es"),
    ("Nuria", "Campos Ortega", "VENT", "Comercial", "Empresas", False, None, None),
    ("Daniel", "Vega Rosales", "VENT", "Atención al cliente", "Particulares", False, None, None),
    ("Isabel", "Romero Fuentes", "CONT", "Responsable de contabilidad", None, False, None, None),
    ("Raúl", "Delgado Pineda", "CONT", "Administrativo contable", None, False, None, None),
    ("Sergio", "Méndez Aguilar", "LOG", "Jefe de logística", None, False, "B", "logistica.demo@amason.es"),
    ("Elena", "Márquez Toledo", "LOG", "Planificadora de rutas", None, False, "B", None),
    ("Antonio", "Ramos Gallardo", "LOG", "Repartidor", "Málaga centro", True, "B", "repartidor.demo@amason.es"),
    ("Francisco", "Cabello Ruiz", "LOG", "Repartidor", "Málaga este", True, "B", None),
    ("Rocío", "Torres Montiel", "LOG", "Repartidora", "Málaga oeste", True, "B", None),
    ("Miguel Ángel", "Sánchez Lara", "LOG", "Repartidor", "Torremolinos y Benalmádena", True, "C1", None),
    ("Youssef", "El Amrani", "LOG", "Repartidor", "Vélez-Málaga y Axarquía", True, "B", None),
    ("Laura", "Peña Carmona", "LOG", "Repartidora", "Fuengirola y Mijas", True, "B", None),
    ("José Manuel", "Ortiz Reina", "LOG", "Repartidor (refuerzo)", "Campaña de Navidad", True, "B", None),
    ("Carmen", "Jiménez Blanco", "ALM", "Jefa de almacén", None, False, "B", "almacen.demo@amason.es"),
    ("David", "Molina Rubio", "ALM", "Mozo de almacén", "Recepción", False, None, None),
    ("Andrea", "Castro León", "ALM", "Preparadora de pedidos", "Picking", False, None, None),
    ("Rubén", "Guerrero Soto", "ALM", "Carretillero", "Expedición", False, "B", None),
    ("Silvia", "Lozano Prados", "ALM", "Preparadora de pedidos", "Devoluciones", False, None, None),
    ("Beatriz", "Navarro Doña", "ADM", "Técnica de RR. HH.", "Personal", False, None, None),
]

CALLES = [
    ("Calle Mármoles 41", "29007", "Málaga"), ("Avenida de la Aurora 12", "29002", "Málaga"),
    ("Calle Héroe de Sostoa 88", "29002", "Málaga"), ("Calle Victoria 23", "29012", "Málaga"),
    ("Avenida Juan Sebastián Elcano 140", "29017", "Málaga"), ("Calle Cómpeta 7", "29004", "Málaga"),
    ("Paseo de los Tilos 18", "29006", "Málaga"), ("Calle Alcalde Gómez Gómez 5", "29006", "Málaga"),
    ("Avenida de Andalucía 30", "29620", "Torremolinos"), ("Calle Real 54", "29630", "Benalmádena"),
    ("Avenida de Mijas 9", "29640", "Fuengirola"), ("Calle Canalejas 15", "29700", "Vélez-Málaga"),
    ("Calle Granada 3", "29590", "Campanillas"), ("Avenida Europa 77", "29003", "Málaga"),
    ("Calle Teatinos 21", "29010", "Málaga"),
]

# Turnos (hora de entrada, salida, días 1=lunes..7=domingo)
TURNOS = {
    "oficina": ("08:00", "15:00", range(1, 6)),
    "reparto": ("08:00", "16:00", range(1, 6)),
    "reparto_sabado": ("09:00", "14:00", [1, 2, 3, 4, 5, 6]),
    "almacen_manana": ("06:00", "14:00", range(1, 6)),
    "almacen_tarde": ("14:00", "22:00", range(1, 6)),
}

TALLERES = [
    ("Talleres Guadalhorce Motor S.L.", 2913874, "952 31 47 20", "taller@guadalhorce-motor.example"),
    ("Neumáticos y Mecánica Carretera de Cádiz S.L.", 2928451, "952 17 63 08", "citas@mecanicacadiz.example"),
    ("Electro Auto Costa del Sol S.L.", 2937720, "952 44 19 75", "recepcion@electroautocosta.example"),
    ("ITV Málaga Polígono Guadalhorce (estación ficticia)", 2941108, "952 24 80 10", None),
]

# (matrícula, marca, modelo, kg, m3, características, km iniciales, km actuales)
VEHICULOS = [
    ("4821 LKM", "Renault", "Kangoo Van E-Tech (eléctrica)", 600, 3.9, [], 18000, 41250),
    ("5307 LKN", "Renault", "Kangoo Van E-Tech (eléctrica)", 600, 3.9, [], 15000, 37980),
    ("2194 MBC", "Citroën", "ë-Berlingo Van (eléctrica)", 750, 4.4, [], 9000, 26410),
    ("7740 KZT", "Ford", "Transit Custom 280 L1", 1100, 6.0, [], 61000, 98730),
    ("3086 KZV", "Ford", "Transit Custom 280 L1", 1100, 6.0, ["refrigerado"], 58000, 102440),
    ("6512 LCD", "Mercedes-Benz", "Sprinter 314 CDI L2H2", 1300, 10.5, ["rampa"], 42000, 77310),
    ("1459 MDF", "Peugeot", "Partner Pro (híbrida)", 800, 3.3, [], 5000, 14620),
    ("8823 JWR", "Fiat", "Ducato Maxi 35", 1400, 13.0, ["rampa"], 120000, 163850),
    ("9374 LHP", "Volkswagen", "Caddy Cargo", 650, 3.1, ["isotermo"], 22000, 49100),
    ("0618 MGS", "Nissan", "Townstar EV (eléctrica)", 700, 3.9, [], 2000, 8730),
]

TEXTOS_AVERIA = [
    "Cambio de pastillas y discos de freno delanteros",
    "Sustitución de batería de 12 V",
    "Pinchazo: cambio de neumático trasero derecho",
    "Testigo de motor encendido: sensor NOx sustituido",
    "Reparación de cierre del portón lateral",
    "Retrovisor derecho roto en maniobra de carga",
]


# --------------------------------------------------------------------------- RR. HH.


def poblar_rrhh(api: Api) -> dict[str, str]:
    """Devuelve {correo corporativo: id de la ficha} de todos los empleados del script."""
    existentes = {
        e["email_corporativo"].lower(): e
        for estado in ("alta", "baja")
        for e in api.todos("/rrhh/empleados", estado=estado)
        if e.get("email_corporativo")
    }
    usuarios = {u["correo"].lower(): u["id"] for u in api.todos("/ident/usuarios")}
    enlazados = {e.get("usuario_id") for e in existentes.values() if e.get("usuario_id")}
    ids: dict[str, str] = {}
    lunes = proximo_lunes().isoformat()

    for n, (nombre, apellidos, dpto, puesto, sector, reparte, permiso, cuenta) in enumerate(EMPLEADOS):
        correo = (
            nombre.split()[0].lower().translate(str.maketrans("áéíóúñ", "aeioun"))
            + "." + apellidos.split()[0].lower().translate(str.maketrans("áéíóúñ", "aeioun"))
            + "@amason.es"
        )
        if correo in existentes:
            ids[correo] = existentes[correo]["id"]
            continue
        calle = CALLES[n % len(CALLES)]
        usuario_id = usuarios.get(cuenta) if cuenta else None
        if usuario_id in enlazados:
            usuario_id = None
        cuerpo = {
            "nombre": nombre, "apellidos": apellidos,
            # DNI ficticio con letra válida (PI-112); uno con NIE para variar.
            "documento_identidad": nie("Y", 4718203 + n) if nombre == "Youssef" else dni(71830000 + n * 3917),
            "email_corporativo": correo,
            "telefono": f"6{(41000000 + n * 271933) % 100000000:08d}",
            "direccion": direccion(calle[0], calle[1], calle[2], f"{1 + n % 6}º {'ABCD'[n % 4]}"),
            "departamento": dpto, "puesto": puesto, "sector": sector,
            "es_repartidor": reparte, "permiso_conducir": permiso, "usuario_id": usuario_id,
        }
        r = api.intentar("POST", "/rrhh/empleados", cuerpo, que="empleados")
        if not r:
            continue
        ids[correo] = r["id"]
        # Horario semanal desde el próximo lunes (la API no deja fechas pasadas).
        if reparte:
            clave = "reparto_sabado" if n % 3 == 0 else "reparto"
        elif dpto == "ALM":
            clave = "almacen_tarde" if n % 2 else "almacen_manana"
        else:
            clave = "oficina"
        ini, fin, dias = TURNOS[clave]
        turnos = [{"dia_semana": d, "hora_inicio": ini, "hora_fin": fin} for d in dias]
        api.intentar("PUT", f"/rrhh/empleados/{r['id']}/horario",
                     {"vigente_desde": lunes, "turnos": turnos}, que="horarios")

    # Ausencias registradas por administración (quedan aprobadas).
    correos = list(ids)
    ausencias = [
        (0, "vacaciones", -120, -106), (3, "vacaciones", -95, -85), (8, "vacaciones", -60, -53),
        (20, "baja_medica", -41, -34), (13, "permiso", -22, -22), (6, "permiso", -9, -8),
        (23, "baja_medica", -3, 4), (1, "vacaciones", 8, 15), (9, "vacaciones", 9, 21),
        (2, "vacaciones", 13, 17), (24, "vacaciones", 15, 21), (11, "vacaciones", 29, 33),
        (14, "permiso", 3, 3), (5, "otro", 6, 6), (21, "vacaciones", 46, 55), (19, "vacaciones", 60, 74),
        (16, "permiso", 20, 21), (4, "vacaciones", 38, 45),
    ]
    if not api.simular:
        ya = {(a.get("empleado_id"), a.get("desde")) for a in api.todos("/rrhh/ausencias")}
    else:
        ya = set()
    for idx, tipo, desde, hasta in ausencias:
        if idx >= len(correos):
            continue
        emp = ids[correos[idx]]
        if (emp, dia(desde)) in ya:
            continue
        api.intentar("POST", "/rrhh/ausencias",
                     {"empleado_id": emp, "tipo": tipo, "desde": dia(desde), "hasta": dia(hasta)},
                     que="ausencias")
    return ids


# --------------------------------------------------------------------------- flota


def poblar_flota(api: Api, empleados: dict[str, str]):
    talleres = {t["nombre"]: t["id"] for t in api.todos("/flota/talleres")} if not api.simular else {}
    for nombre, cuerpo_cif, tel, correo in TALLERES:
        if nombre in talleres:
            continue
        r = api.intentar("POST", "/flota/talleres",
                         {"nombre": nombre, "documento_fiscal": cif("B", cuerpo_cif),
                          "telefono": tel, "email": correo}, que="talleres")
        if r:
            talleres[nombre] = r["id"]
    ids_taller = list(talleres.values())
    itv_id = talleres.get(TALLERES[3][0])

    vehiculos = {_mat(v["matricula"]): v for v in api.todos("/flota/vehiculos")} if not api.simular else {}
    nuevos = []
    for n, (mat, marca, modelo, kg, m3, carac, km0, km1) in enumerate(VEHICULOS):
        if _mat(mat) in vehiculos:
            continue
        r = api.intentar("POST", "/flota/vehiculos", {
            "matricula": mat, "marca": marca, "modelo": modelo, "carga_max_kg": kg,
            "volumen_max_m3": m3, "caracteristicas": carac, "kilometros": km0,
            "taller_id": ids_taller[n % 3] if ids_taller else None,
        }, que="vehiculos")
        if r:
            nuevos.append((r["id"], n, km0, km1))

    # Historial de taller: en orden de fechas y con kilómetros que solo suben.
    for vid, n, km0, km1 in nuevos:
        paso = (km1 - km0) // 4
        historial = [
            ("revision", -300 + n * 7, 2, km0 + paso, 18900 + n * 1350, "Revisión anual: aceite, filtros y niveles"),
            ("itv", -200 + n * 5, 0, km0 + 2 * paso, 4290, "ITV periódica favorable"),
        ]
        if n in (3, 4, 7, 8):
            historial.append(("averia", -70 + n * 3, 3, km0 + 3 * paso, 21500 + n * 4100,
                              TEXTOS_AVERIA[n % len(TEXTOS_AVERIA)]))
        for tipo, entrada, dias_taller, km, coste, texto in historial:
            taller = itv_id if tipo == "itv" and itv_id else (ids_taller[n % 3] if ids_taller else None)
            api.intentar("POST", "/flota/mantenimientos", {
                "vehiculo_id": vid, "tipo": tipo, "taller_id": taller,
                "entrada": dia(entrada), "salida": dia(entrada + dias_taller),
                "kilometros": km, "coste_cent": coste, "descripcion": texto,
            }, que="mantenimientos")
        # Próximas fechas: dos vehículos con ITV dentro del plazo de aviso (15 días) y uno en el
        # taller ahora mismo por una avería sin cerrar.
        proxima_itv = dia(6) if n == 7 else dia(12) if n == 4 else dia(40 + n * 23)
        proxima_rev = dia(9) if n == 5 else dia(60 + n * 17)
        if n == 8:
            api.intentar("POST", "/flota/mantenimientos", {
                "vehiculo_id": vid, "tipo": "averia", "taller_id": ids_taller[2] if ids_taller else None,
                "entrada": dia(-1), "kilometros": km1,
                "descripcion": "Fallo del equipo de frío del isotermo; pendiente de pieza",
                "proxima_itv": proxima_itv, "proxima_revision": proxima_rev,
            }, que="mantenimientos")
        else:
            api.intentar("PATCH", f"/flota/vehiculos/{vid}",
                         {"kilometros": km1, "proxima_itv": proxima_itv, "proxima_revision": proxima_rev})

    # Asignaciones a los repartidores (RN-01): la de la campaña de Navidad tiene fecha de fin.
    if api.simular:
        api.creados["asignaciones"] = 7
        return
    vehiculos = {_mat(v["matricula"]): v["id"] for v in api.todos("/flota/vehiculos")}
    activas = {a.get("vehiculo_id") for a in api.todos("/flota/asignaciones")
               if not a.get("hasta") or a.get("hasta") > momento(0)}
    repartidores = [c for c, d in zip(_correos(), EMPLEADOS) if d[5]]
    plan = [
        (0, "4821 LKM", -45, None), (1, "7740 KZT", -120, None), (2, "2194 MBC", -60, None),
        (3, "6512 LCD", -200, None), (4, "5307 LKN", -30, None), (5, "1459 MDF", -15, None),
        (6, "3086 KZV", -7, 23),
    ]
    for idx, mat, desde, hasta in plan:
        mat = _mat(mat)
        if idx >= len(repartidores) or repartidores[idx] not in empleados or mat not in vehiculos:
            continue
        if vehiculos[mat] in activas:
            continue
        api.intentar("POST", "/flota/asignaciones", {
            "vehiculo_id": vehiculos[mat], "empleado_id": empleados[repartidores[idx]],
            "desde": momento(desde, 7), "hasta": momento(hasta, 20) if hasta else None,
        }, que="asignaciones")


def _mat(matricula: str) -> str:
    """La API guarda la matrícula sin espacios y en mayúsculas."""
    return matricula.replace(" ", "").replace("-", "").upper()


def _correos():
    return [
        n.split()[0].lower().translate(str.maketrans("áéíóúñ", "aeioun")) + "."
        + a.split()[0].lower().translate(str.maketrans("áéíóúñ", "aeioun")) + "@amason.es"
        for n, a, *_ in EMPLEADOS
    ]


# --------------------------------------------------------------------------- «Mi ficha» y «Mi vehículo»


def completar_cuentas(api: Api):
    """Deja «Mi ficha» y «Mi vehículo» con datos de ejemplo para TODAS las cuentas internas activas.

    Las cuentas reales (administración, superadministración, compañeros…) se crearon antes que
    RR. HH. y flota y no tenían ficha, así que esas pantallas decían «Tu cuenta no está enlazada».
    A cada cuenta interna sin ficha se le enlaza la ficha de alta que tenga su mismo correo o, si no
    hay, una ficha nueva con datos FICTICIOS [PROVISIONAL · PI-112] y horario desde el próximo lunes.
    A las cuentas que ven «Mi vehículo» (repartidores y superadministración) se les asigna, como
    ejemplo, una furgoneta libre (RF-36); su ficha pasa a repartidor con permiso B (RN-01).
    """
    cuentas = [u for u in api.todos("/ident/usuarios", estado="activo") if u.get("tipo") == "interno"]
    fichas = api.todos("/rrhh/empleados", estado="alta")
    por_cuenta = {str(e["usuario_id"]): e for e in fichas if e.get("usuario_id")}
    por_correo = {e["email_corporativo"].lower(): e for e in fichas
                  if e.get("email_corporativo") and not e.get("usuario_id")}
    departamentos = {d["codigo"] for d in api.todos("/ident/departamentos") if d.get("estado", "alta") == "alta"}
    vehiculos = [v for v in api.todos("/flota/vehiculos") if v.get("estado", "alta") == "alta"]
    con_vehiculo = {str(v["conductor"]["empleado_id"]) for v in vehiculos if v.get("conductor")}
    libres = [v["id"] for v in vehiculos if not v.get("conductor") and v.get("situacion") != "en_taller"]
    lunes = proximo_lunes().isoformat()
    ini, fin, dias_semana = TURNOS["oficina"]
    turnos = [{"dia_semana": d, "hora_inicio": ini, "hora_fin": fin} for d in dias_semana]
    # «Mi vehículo» solo lo ven los repartidores y el superadministrador (matriz de permisos).
    roles_vehiculo = {"REPARTIDOR", "SUPERADMIN"}

    for n, u in enumerate(sorted(cuentas, key=lambda c: int(c["id"]) if str(c["id"]).isdigit() else 0)):
        lleva = any(r.get("rol") in roles_vehiculo for r in u.get("roles", []))
        ficha = por_cuenta.get(str(u["id"]))
        nueva = False
        if ficha:
            if lleva and not ficha.get("es_repartidor"):
                cambio = {"es_repartidor": True, "permiso_conducir": ficha.get("permiso_conducir") or "B"}
                api.intentar("PATCH", f"/rrhh/empleados/{ficha['id']}", cambio, que="fichas preparadas")
        elif u["correo"].lower() in por_correo:
            ficha = por_correo.pop(u["correo"].lower())
            cambio = {"usuario_id": str(u["id"])}
            if lleva and not ficha.get("es_repartidor"):
                cambio |= {"es_repartidor": True, "permiso_conducir": ficha.get("permiso_conducir") or "B"}
            api.intentar("PATCH", f"/rrhh/empleados/{ficha['id']}", cambio, que="fichas enlazadas")
        else:
            partes = (u.get("nombre_visible") or u["correo"].split("@")[0]).split()
            nombre, apellidos = partes[0], " ".join(partes[1:]) or "Ejemplo"
            dpto = next((r["departamento"] for r in u.get("roles", [])
                         if r.get("departamento") in departamentos), "ADM")
            calle = CALLES[(n + 7) % len(CALLES)]
            ficha = api.intentar("POST", "/rrhh/empleados", {
                "nombre": nombre, "apellidos": apellidos,
                "documento_identidad": dni(52740000 + n * 4127),
                "email_corporativo": u["correo"],
                "telefono": f"6{(52000000 + n * 318211) % 100000000:08d}",
                "direccion": direccion(calle[0], calle[1], calle[2], f"{1 + n % 5}º {'ABCD'[n % 4]}"),
                "departamento": dpto, "puesto": "Repartidor" if lleva and dpto == "LOG" else "Personal de " + dpto,
                "sector": None, "usuario_id": str(u["id"]),
                "es_repartidor": lleva, "permiso_conducir": "B" if lleva else None,
            }, que="fichas creadas para cuentas")
            nueva = True
        if not ficha:
            continue
        if nueva:
            api.intentar("PUT", f"/rrhh/empleados/{ficha['id']}/horario",
                         {"vigente_desde": lunes, "turnos": turnos}, que="horarios")
        if not lleva or str(ficha["id"]) in con_vehiculo:
            continue
        if not libres:
            api.avisos.append(f"{u['correo']}: no queda ninguna furgoneta libre para «Mi vehículo»")
            continue
        r = api.intentar("POST", "/flota/asignaciones", {
            "vehiculo_id": libres.pop(0), "empleado_id": ficha["id"],
            "desde": momento(0, 0), "hasta": None,
        }, que="vehículos asignados a cuentas")
        if r:
            con_vehiculo.add(str(ficha["id"]))


# --------------------------------------------------------------------------- facturación


def poblar_facturacion(api: Api, pedidos_nuevos: int):
    clientes = api.todos("/terceros/clientes")
    articulos = [a for a in api.todos("/catalogo/articulos") if a.get("estado", "alta") in ("alta", "activo")]
    empresas = [c for c in clientes if c.get("tipo") == "empresa"]
    particulares = [c for c in clientes if c.get("tipo") != "empresa"]
    if not clientes or not articulos:
        api.avisos.append("No hay clientes o artículos en la BD: no se puebla facturación.")
        return

    # 1) Condiciones de cobro: dos empresas a mes vencido (RN-12) y una trimestral.
    condiciones = [
        {"modalidad_pago": "acumulado", "periodo_facturacion": "mensual", "dia_cobro": 5, "vencimiento_dias": 30},
        {"modalidad_pago": "acumulado", "periodo_facturacion": "mensual", "dia_cobro": 10, "vencimiento_dias": 60},
        {"modalidad_pago": "plazos", "periodo_facturacion": "trimestral", "dia_cobro": 1, "vencimiento_dias": 30},
    ]
    con_acumulado = set()
    for c, cond in zip(empresas, condiciones):
        if api.intentar("PATCH", f"/facturacion/clientes/{c['id']}/condiciones", cond, que="condiciones") is not None \
                or api.simular:
            con_acumulado.add(c["id"])

    # 2) Pedidos nuevos de Ventas (teléfono, correo y portal) para dar volumen. Si ya hay
    #    reclamaciones, el script ya se pasó: no se repiten los pedidos.
    if not api.simular and len(api.todos("/facturacion/reclamaciones")) >= 3:
        pedidos_nuevos = 0
    canales = ["telefono", "correo", "portal", "telefono", "portal", "correo"]
    for i in range(pedidos_nuevos):
        cliente = empresas[i % len(empresas)] if (i % 3 != 2 and empresas) else particulares[i % len(particulares)]
        lineas = [
            {"articulo_id": a["id"], "cantidad": random.choice([1, 1, 2, 3, 5, 10, 12])}
            for a in random.sample(articulos, min(len(articulos), random.choice([1, 2, 2, 3, 4])))
        ]
        if cliente.get("tipo") == "empresa" and random.random() < 0.4:
            lineas[0]["descuento_pct"] = random.choice([5, 10])
        api.intentar("POST", "/pedidos/pedidos", {
            "cliente_id": cliente["id"], "canal": canales[i % len(canales)], "lineas": lineas,
            "observaciones": random.choice([None, None, "Entregar por la mañana",
                                            "Llamar antes de llegar", "Muelle de carga 2"]),
        }, que="pedidos")
    if api.simular:
        api.creados.update({"cobros (con factura)": 14, "albaranes": 18, "facturas a petición": 2,
                            "rectificativas": 1, "reembolsos": 1, "reclamaciones": 3})
        return

    # 3) Cobros y albaranes de todos los pedidos no cancelados que aún no tengan nada.
    pedidos = sorted(api.todos("/pedidos/pedidos"), key=lambda p: int(p["id"]))
    servidos = {a["pedido_id"] for a in api.todos("/facturacion/albaranes")}
    facturados = {f.get("pedido_id") for f in api.todos("/facturacion/facturas") if f.get("pedido_id")}
    pendientes_a_peticion = []
    facturas_cobradas = []
    for n, p in enumerate(pedidos):
        if p.get("estado") == "cancelado" or p["id"] in servidos:
            continue
        detalle = api.get(f"/pedidos/pedidos/{p['id']}")
        cliente_id = detalle.get("cliente_id") or p.get("cliente_id")
        lineas = detalle.get("lineas", [])
        periodico = cliente_id in con_acumulado
        if not periodico and p["id"] not in facturados and n % 7 != 6:
            # Particulares y empresas sin aplazamiento pagan al pedir (factura al momento, PI-66).
            r = api.intentar("POST", f"/facturacion/pedidos/{p['id']}/cobro",
                             {"modalidad": "tarjeta" if n % 4 else "efectivo"}, que="cobros (con factura)")
            if r:
                facturas_cobradas.append(r)
        # Albaranes con fecha de salida en los últimos días; algunos en dos entregas.
        parcial = [l for l in lineas if l.get("cantidad", 0) >= 2]
        salida = -((len(pedidos) - n) % 20) - 1
        if parcial and n % 4 == 1:
            l = parcial[0]
            num = l.get("linea") or 1
            primera = api.intentar("POST", "/facturacion/albaranes", {
                "pedido_id": p["id"], "fecha": dia(salida),
                "lineas": [{"linea": num, "cantidad": l["cantidad"] // 2}]}, que="albaranes")
            if primera:
                api.intentar("POST", f"/facturacion/albaranes/{primera['id']}/entregar")
            segunda = api.intentar("POST", "/facturacion/albaranes",
                                   {"pedido_id": p["id"], "fecha": dia(min(salida + 3, 0)), "lineas": []},
                                   que="albaranes")
            albaranes = [x for x in (primera, segunda) if x]
        else:
            r = api.intentar("POST", "/facturacion/albaranes",
                             {"pedido_id": p["id"], "fecha": dia(salida), "lineas": []}, que="albaranes")
            albaranes = [r] if r else []
            if r and salida < -2:
                api.intentar("POST", f"/facturacion/albaranes/{r['id']}/entregar")
        if not periodico and n % 7 == 6 and albaranes:
            pendientes_a_peticion.append([a["id"] for a in albaranes])

    # 4) Facturas a petición del cliente con sus albaranes (RF-123); una se cobra a medias.
    for i, albs in enumerate(pendientes_a_peticion[:2]):
        f = api.intentar("POST", "/facturacion/facturas",
                         {"albaranes": albs, "a_peticion_del_cliente": True}, que="facturas a petición")
        if f and i == 0:
            fid = f.get("id") or f.get("factura", {}).get("id")
            detalle = api.get(f"/facturacion/facturas/{fid}")
            total = _centimos(detalle.get("factura", detalle).get("total"))
            if total:
                api.intentar("POST", f"/facturacion/facturas/{fid}/cobros",
                             {"importe_cent": total // 2, "modalidad": "efectivo",
                              "referencia": "Entrega a cuenta en oficina"}, que="cobros parciales")

    # 5) Una rectificativa, un reembolso parcial y tres reclamaciones.
    facturas = api.todos("/facturacion/facturas")
    ordinarias = [f for f in facturas if f.get("tipo") != "rectificativa"]
    if len(ordinarias) >= 3 and not any(f.get("tipo") == "rectificativa" for f in facturas):
        api.intentar("POST", f"/facturacion/facturas/{ordinarias[2]['id']}/rectificar",
                     {"motivo": "El cliente rechazó el pedido en la entrega: se anula la factura entera"},
                     que="rectificativas")
    pagos = api.todos("/facturacion/pagos")
    cobros = [p for p in pagos if p.get("tipo") == "cobro" and p.get("modalidad") == "tarjeta"]
    if len(cobros) >= 2 and not any(p.get("tipo") == "reembolso" for p in pagos):
        api.intentar("POST", f"/facturacion/pagos/{cobros[1]['id']}/reembolsos",
                     {"importe_cent": min(1500, _centimos(cobros[1].get("importe"))),
                      "motivo": "Compensación por retraso en la entrega"}, que="reembolsos")
    reclamaciones = [
        ("reclamacion", "El paquete llegó con la caja abierta y falta un accesorio.", "en_revision", None),
        ("pago_pendiente", "El cliente dice que pagó por transferencia y la factura sigue pendiente.", "abierta", None),
        ("cancelacion", "Pide anular el pedido porque lo compró dos veces por error.", "resuelta",
         "Se comprueba el duplicado y se anula el segundo pedido."),
    ]
    ya = api.todos("/facturacion/reclamaciones")
    if len(ya) < 3:
        for (tipo, texto, estado, resolucion), f in zip(reclamaciones, ordinarias[3:]):
            r = api.intentar("POST", "/facturacion/reclamaciones", {
                "cliente_id": f["cliente_id"], "tipo": tipo, "descripcion": texto,
                "factura_id": f["id"], "pedido_id": f.get("pedido_id")}, que="reclamaciones")
            if r and estado != "abierta":
                api.intentar("POST", f"/facturacion/reclamaciones/{r['id']}/estado",
                             {"estado": estado, "resolucion": resolucion})


def _centimos(valor):
    if isinstance(valor, dict):
        return valor.get("centimos")
    return valor


# --------------------------------------------------------------------------- principal


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--servidor", default="http://127.0.0.1:8080")
    ap.add_argument("--correo", required=True, help="cuenta de administración con la que entrar")
    ap.add_argument("--pedidos", type=int, default=12, help="pedidos nuevos de Ventas (0 = ninguno)")
    ap.add_argument("--solo", choices=["rrhh", "flota", "facturacion", "cuentas"], action="append",
                    help="poblar solo estos módulos (se puede repetir)")
    ap.add_argument("--simular", action="store_true", help="no escribe nada; dice qué crearía")
    args = ap.parse_args()

    clave = os.environ.get("AMASON_POBLAR_CONTRASENA") or getpass.getpass(f"Contraseña de {args.correo}: ")
    api = Api(args.servidor, args.simular)
    try:
        sesion = api._peticion("POST", "/ident/sesion",
                               {"correo": args.correo, "contrasena": clave, "tipo": "aplicacion"})
    except ErrorApi as e:
        sys.exit(f"No se pudo entrar: {e}")
    if sesion.get("debe_cambiar_contrasena"):
        sys.exit("Esa cuenta debe cambiar su contraseña inicial: entra antes en la aplicación.")
    api.token = sesion["token"]
    modulos = {m.get("codigo") if isinstance(m, dict) else m for m in (api.get("/modulos") or [])} \
        if True else set()
    solo = set(args.solo or ["rrhh", "flota", "facturacion", "cuentas"])
    necesarios = (solo - {"cuentas"}) | ({"rrhh", "flota"} if "cuentas" in solo else set())
    faltan = [m for m in necesarios if modulos and m not in modulos]
    if faltan:
        sys.exit(f"El servidor no tiene activos: {', '.join(faltan)} (AMASON_MODULOS).")

    empleados = {}
    if "rrhh" in solo:
        print("RR. HH.…")
        empleados = poblar_rrhh(api)
    if "flota" in solo:
        print("Flota…")
        if not empleados and not api.simular:
            todos = {e["email_corporativo"].lower(): e["id"] for e in api.todos("/rrhh/empleados")}
            empleados = {c: todos[c] for c in _correos() if c in todos}
        poblar_flota(api, empleados)
    if "cuentas" in solo:
        print("Mi ficha y Mi vehículo de las cuentas…")
        completar_cuentas(api)
    if "facturacion" in solo:
        print("Facturación…")
        poblar_facturacion(api, args.pedidos)

    print("\n" + ("Se crearía:" if args.simular else "Creado:"))
    for que, n in api.creados.items():
        print(f"  {que}: {n}")
    if api.avisos:
        print("\nAvisos (no se creó ese elemento):")
        for a in api.avisos:
            print("  -", a)
    try:
        api._peticion("DELETE", "/ident/sesion")
    except ErrorApi:
        pass


if __name__ == "__main__":
    main()
