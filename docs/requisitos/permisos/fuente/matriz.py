"""Matriz de permisos (PI-67), aprobada por el Product Owner el 13 dic 2026. Genera matriz-permisos.md y matriz-permisos.csv.

Uso: python3 matriz.py   (desde esta carpeta; escribe en la carpeta superior)

Cada fila: (codigo, descripcion, sensible, concesiones, nota)
  concesiones: «ROL:ambito» separados por espacios.
    T  = datos de cualquier departamento
    D  = solo datos de su departamento
    T[CONT,VENT] = datos de cualquier departamento, pero solo para quien tiene el rol en esos
    P  = solo los ligados a pedidos de su departamento (P-09)
    S  = solo lo suyo (permisos «mis_...» de clientes, comercios, repartidores y fichas propias)
  El superadministrador no figura: lo puede todo (RF-11, P-07).
"""

import csv
import pathlib

ROLES = [
    ("AD", "ADMIN", "Administrador"),
    ("AV", "ADMINISTRATIVO", "Administrativo"),
    ("JF", "JEFE_DEPTO", "Jefe de departamento"),
    ("CO", "COMPRAS", "Compras"),
    ("VE", "VENTAS", "Ventas"),
    ("CT", "CONTABILIDAD", "Contabilidad"),
    ("LG", "LOGISTICA", "Logística"),
    ("AL", "ALMACEN", "Almacén"),
    ("RP", "REPARTIDOR", "Repartidor"),
    ("CL", "CLIENTE", "Cliente"),
    ("CM", "COMERCIO", "Comercio"),
]
INTERNOS = "AD AV JF CO VE CT LG AL RP"


def todos(ambito, roles=INTERNOS):
    return " ".join(f"{r}:{ambito}" for r in roles.split())


def abmb(prefijo, nombre, ver, gestionar, eliminar="AD:T JF:D", sensible=False, req=""):
    """Las cinco acciones de P-01 sobre un tipo de dato."""
    r = f" ({req})" if req else ""
    return [
        (f"{prefijo}_ver", f"Consultar {nombre}{r}", sensible, ver, ""),
        (f"{prefijo}_crear", f"Crear {nombre}", sensible, gestionar, ""),
        (f"{prefijo}_modificar", f"Modificar {nombre}", sensible, gestionar, ""),
        (f"{prefijo}_dar_baja", f"Dar de baja y reactivar {nombre} (PI-98)", sensible, gestionar, ""),
        (f"{prefijo}_eliminar", f"Eliminar definitivamente {nombre} (PI-98, P-08)", sensible, eliminar, ""),
    ]


# (codigo del modulo, nombre, departamento responsable de sus datos, estado, filas)
MODULOS = [
    ("ident", "Identidad y acceso", "El del usuario (según su rol)", "", [
        ("ident.usuarios_ver", "Consultar usuarios y sus perfiles", False, "AD:T AV:T JF:D", ""),
        ("ident.usuarios_crear", "Dar de alta usuarios (PI-68)", False, "AD:T JF:D", "El jefe solo da altas en su departamento. Los clientes del portal se registran ellos mismos (PI-68)."),
        ("ident.usuarios_modificar", "Modificar datos de usuarios", False, "AD:T JF:D", ""),
        ("ident.usuarios_dar_baja", "Dar de baja y reactivar usuarios (PI-98, P-13)", False, "AD:T", "El jefe lo solicita a administración (P-13)."),
        ("ident.usuarios_eliminar", "Eliminar definitivamente usuarios (P-08)", False, "AD:T", "Los jefes no: las bajas de usuario son de administración (P-13)."),
        ("ident.contrasenas_restablecer", "Restablecer la contraseña de otro usuario (PI-69)", True, "AD:T", ""),
        ("ident.roles_asignar", "Asignar y retirar roles a usuarios, con fecha de fin opcional (P-12, P-19)", False, "AD:T JF:D", "El jefe solo asigna roles de empleado de su departamento (P-12)."),
        ("ident.roles_gestionar", "Crear, modificar y dar de baja roles que no son de sistema (P-20)", False, "AD:T", ""),
        ("ident.permisos_ver", "Consultar roles, departamentos y permisos", False, "AD:T JF:D", ""),
        ("ident.permisos_gestionar", "Conceder y retirar permisos a roles y departamentos (RF-14, RN-17, P-04)", True, "AD:T", ""),
        ("ident.auditoria_ver", "Consultar y exportar la auditoría (RF-106, PI-94, P-11)", True, "AD:T", "Solo administración, aunque se conceda a otro rol (P-11 cambiada en la hoja del cliente, 21 dic 2026)."),
        ("ident.parametros_gestionar", "Cambiar los parámetros del sistema (P-07)", True, "", "Solo el superadministrador."),
        ("ident.contenidos_gestionar", "Modificar los textos e imágenes de la aplicación, ver su historial y restaurarlos (RF-140, PI-115)", False, "AD:T", "Administrador y superadministrador (PI-115, 14 dic 2026)."),
    ]),
    ("docs", "Documentos", "El propietario de la carpeta (P-16)", "", [
        ("docs.documentos_ver", "Consultar y descargar carpetas y documentos (RF-16, RN-24)", False, "AD:T AV:D JF:T CO:D VE:D CT:D LG:D AL:D", "Los jefes consultan los de todos los departamentos (P-03)."),
        ("docs.documentos_crear", "Crear carpetas y subir documentos", False, "AD:T AV:D JF:D CO:D VE:D CT:D LG:D AL:D", ""),
        ("docs.documentos_modificar", "Editar, renombrar, mover y versionar documentos (PI-92)", False, "AD:T AV:D JF:D CO:D VE:D CT:D LG:D AL:D", "Un jefe modifica los de otro departamento solo si el superadministrador le da un rol en él (P-03)."),
        ("docs.documentos_dar_baja", "Enviar a la papelera y restaurar durante una semana (PI-93)", False, "AD:T AV:D JF:D CO:D VE:D CT:D LG:D AL:D", ""),
        ("docs.documentos_eliminar", "Eliminar definitivamente o vaciar la papelera antes de plazo (P-08)", False, "AD:T JF:D", ""),
        ("docs.mi_zona_usar", "Subir y consultar sus propios archivos en la parte pública de su zona de documentos (RF-150, RN-28)", False, "CL:S", "Ve solo lo que ha subido él; lo cambia o lo borra durante 30 minutos (RN-28)."),
    ]),
    ("notif", "Notificaciones", "—", "", [
        ("notif.mis_avisos_ver", "Consultar y marcar como leídos sus propios avisos (PI-77)", False, todos("S") + " CL:S CM:S", "Cada usuario ve solo los suyos."),
    ]),
    ("terceros", "Clientes, proveedores y solicitudes", "Clientes: Ventas · Proveedores: Compras · Solicitudes: Administración", "", [
        *abmb("terceros.clientes", "clientes", "AD:T AV:T JF:T VE:D CT:T LG:T", "AD:T AV:T JF:D VE:D", req="RF-17"),
        ("terceros.clientes_condiciones_modificar", "Cambiar el periodo de facturación y el vencimiento de un cliente (PI-103, P-17)", False, "AD:T JF:T[CONT,VENT]", "Solo los jefes de contabilidad y de ventas."),
        *abmb("terceros.proveedores", "proveedores", "AD:T AV:T JF:T CO:D CT:T AL:T", "AD:T JF:D CO:D"),
        ("terceros.solicitudes_ver", "Consultar las solicitudes de colaboración, incluido el correo de remitentes no registrados (RF-98, RN-13, RN-21)", False, "AD:T JF:T", "Solo administración y jefes: incluyen el correo de remitentes no registrados (RN-20; decisión del 13 dic 2026)."),
        ("terceros.solicitudes_resolver", "Responder al solicitante y aceptar o rechazar solicitudes de colaboración (RF-98, RN-13, PI-89)", False, "AD:T JF:T", "PI-89: administración, jefes de departamento y superadministrador. Es la vía por la que los rangos superiores reciben el correo de remitentes no registrados (RN-20)."),
    ]),
    ("rrhh", "Recursos humanos", "El del empleado; lo gestiona administración (P-18)", "Provisional: RF-118 depende de PI-112 (validación legal).", [
        *abmb("rrhh.empleados", "fichas de empleado, contratos y nóminas archivados", "AD:T", "AD:T", eliminar="AD:T", sensible=True, req="RF-118, PI-101"),
        ("rrhh.horarios_ver", "Consultar horarios y calendario de vacaciones", False, "AD:T JF:D", ""),
        ("rrhh.horarios_gestionar", "Crear y cambiar horarios", False, "AD:T JF:D", ""),
        ("rrhh.ausencias_ver", "Consultar ausencias y sus motivos", True, "AD:T", "Los motivos pueden incluir datos de salud."),
        ("rrhh.ausencias_gestionar", "Registrar y aprobar vacaciones y ausencias", True, "AD:T", ""),
        ("rrhh.mi_ficha_ver", "Consultar su propia ficha, horario y vacaciones", False, todos("S"), ""),
        ("rrhh.mis_ausencias_solicitar", "Pedir sus propias vacaciones y permisos, que aprueba administración", False, todos("S"), "Añadido el 16 dic 2026 por decisión del Product Owner."),
    ]),
    ("correo", "Correo corporativo (mensajería interna)", "El del buzón", "Correo simulado (PI-86).", [
        ("correo.mi_buzon_usar", "Usar su buzón: correo con otros trabajadores y con colaboradores validados (RF-95, RF-96, RF-100, RN-19)", False, todos("S"), "Todos los trabajadores escriben a colaboradores validados y reciben sus respuestas (aclaración del 13 dic 2026)."),
        ("correo.buzon_departamento_usar", "Leer y enviar desde el buzón de su departamento (RF-93)", False, "AD:T AV:D JF:D CO:D VE:D CT:D LG:D AL:D", ""),
        ("correo.externo_usar", "Escribir a contactos del círculo de confianza que no son colaboradores (RF-96, RN-20)", False, "AD:T JF:D", "Rangos superiores: administración y cada jefe con los contactos de su departamento. A otra persona se le concede a mano (PI-87)."),
        ("correo.cuentas_gestionar", "Crear y dar de baja buzones internos y externos (PI-87)", False, "AD:T", ""),
        ("correo.contactos_confianza_gestionar", "Administrar el círculo de confianza (PI-87, PI-89)", False, "AD:T JF:D", ""),
        ("correo.reglas_gestionar", "Configurar filtros y reglas contra el spam (RF-99, PI-88)", False, "AD:T", ""),
        ("correo.programa_enviar", "Enviar desde su propio programa de correo por SMTP (RNF-17, RF-95)", False, "AD:T JF:D", "Administración, superadministración y jefes de departamento (pedido del usuario, 14 dic 2026). Los demás escriben desde la aplicación. Valen las mismas reglas de destinatarios que en la aplicación."),
    ]),
    ("catalogo", "Catálogo de artículos", "Compras", "", [
        *abmb("catalogo.articulos", "artículos y sus proveedores", "AD:T AV:T JF:T CO:D VE:T CT:T LG:T AL:T", "AD:T JF:D CO:D"),
        ("catalogo.impuestos_gestionar", "Mantener los tipos de impuesto", False, "AD:T JF:T[CONT] CT:T", ""),
    ]),
    ("almacen", "Almacén e inventario", "Almacén", "", [
        ("almacen.existencias_ver", "Consultar existencias, ubicaciones y movimientos", False, "AD:T JF:T CO:T VE:T CT:T LG:T AL:D", ""),
        ("almacen.movimientos_crear", "Registrar entradas, salidas y ajustes", False, "AD:T JF:D AL:D", "Los movimientos no se modifican ni se eliminan: se corrigen con otro movimiento (RNF-08)."),
        ("almacen.ubicaciones_gestionar", "Crear y cambiar almacenes y ubicaciones", False, "AD:T JF:D", ""),
        ("almacen.alertas_gestionar", "Configurar y atender alertas de existencias mínimas", False, "AD:T JF:D AL:D", ""),
    ]),
    ("pedidos", "Pedidos comerciales", "Ventas", "", [
        *abmb("pedidos.pedidos", "pedidos comerciales", "AD:T AV:T JF:T CO:T VE:D CT:T LG:T AL:T", "AD:T JF:D VE:D", req="RF-18, RN-22"),
        ("pedidos.mis_pedidos_ver", "Consultar sus propios pedidos (RF-26, RF-70)", False, "CL:S", ""),
    ]),
    ("compras", "Compras a proveedores", "Pedidos de compra: Compras · Facturas y pagos: Contabilidad", "", [
        *abmb("compras.pedidos", "pedidos de compra", "AD:T JF:T CO:D CT:T AL:T", "AD:T JF:D CO:D"),
        ("compras.facturas_ver", "Consultar facturas de proveedor", False, "AD:T JF:T CO:T CT:D", ""),
        ("compras.facturas_gestionar", "Registrar y corregir facturas de proveedor", False, "AD:T JF:D CT:D", ""),
        ("compras.pagos_ver", "Consultar pagos a proveedores", True, "AD:T JF:D CT:D", ""),
        ("compras.pagos_registrar", "Registrar pagos a proveedores", True, "AD:T JF:D CT:D", ""),
    ]),
    ("puntos", "Puntos físicos de recogida", "Logística", "", [
        ("puntos.puntos_ver", "Consultar puntos de recogida y horarios", False, "AD:T AV:T JF:T VE:T LG:D AL:T", ""),
        ("puntos.puntos_crear", "Dar de alta un comercio colaborador como punto (RN-13)", False, "AD:T", "RN-13: lo da de alta un administrador."),
        ("puntos.puntos_modificar", "Modificar datos y horarios de un punto", False, "AD:T JF:D LG:D", ""),
        ("puntos.puntos_dar_baja", "Dar de baja y reactivar un punto", False, "AD:T", ""),
        ("puntos.puntos_eliminar", "Eliminar definitivamente un punto (P-08)", False, "AD:T JF:D", ""),
        ("puntos.mi_punto_gestionar", "Ver y registrar los paquetes de su punto: código, destinatario y estado (P-14)", False, "CM:S", "Sin teléfono, dirección ni contenido."),
    ]),
    ("envios", "Envíos, devoluciones e incidencias", "Logística", "", [
        *abmb("envios.envios", "envíos y paquetes", "AD:T AV:T JF:T VE:T CT:T LG:D AL:T", "AD:T JF:D LG:D"),
        ("envios.tarifas_gestionar", "Mantener tipos de paquete y tarifas", False, "AD:T JF:D", ""),
        ("envios.devoluciones_gestionar", "Tramitar devoluciones y cancelaciones (RN-07, RN-08, RN-10)", False, "AD:T JF:D LG:D", ""),
        ("envios.incidencias_gestionar", "Registrar y resolver incidencias", False, "AD:T JF:D LG:D AL:T", ""),
        ("envios.mis_envios_ver", "Consultar sus propios envíos y su historial (RF-26, RF-70)", False, "CL:S", "El cliente no registrado consulta con un código de un solo uso (PI-70, PI-71)."),
        ("envios.mis_envios_cancelar_devolver", "Cancelar o devolver sus propios envíos (PI-70)", False, "CL:S", "Plazos y coste pendientes de validación legal (PI-112)."),
        ("envios.ordenes_ver", "Consultar las órdenes de envío y su historial (RF-143, RL2 §4)", False, "AD:T JF:T LG:D AL:T", "[PROPUESTA · RL2] Bandeja de Logística con las órdenes que llegan del Marketplace."),
        ("envios.ordenes_gestionar", "Cambiar el estado de las órdenes de envío: admisión, transporte, ruteo y entrega (RF-143, RF-144)", False, "AD:T JF:D LG:D AL:T", "[PROPUESTA · RL2] Cada cambio avisa al comprador (RF-144, PI-122)."),
        ("envios.mis_envios_contratar", "Contratar y pagar sus propios envíos directos (RF-145)", False, "CL:S", "[PROPUESTA · RL2] Recogida y entrega a domicilio; pago simulado sin pasarela (PI-112, RNF-18)."),
        ("envios.credenciales_api_gestionar", "Emitir y revocar las claves de la API para empresas (RF-147, PI-123)", True, "AD:T JF:D", "[PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123] La clave se enseña una vez; se revoca, no se borra (RNF-08)."),
    ]),
    ("flota", "Flota", "Logística", "", [
        *abmb("flota.vehiculos", "vehículos y talleres", "AD:T JF:T LG:D", "AD:T JF:D LG:D"),
        ("flota.mantenimientos_gestionar", "Registrar mantenimientos", False, "AD:T JF:D LG:D", ""),
        ("flota.asignaciones_gestionar", "Asignar vehículos a repartidores (RN-01)", False, "AD:T JF:D LG:D", ""),
        ("flota.mi_vehiculo_ver", "Consultar el vehículo que tiene asignado", False, "RP:S", ""),
    ]),
    ("reparto", "Rutas y reparto", "Logística", "Seguimiento simulado (RF-40, RF-48).", [
        *abmb("reparto.rutas", "rutas y paradas", "AD:T JF:T LG:D", "AD:T JF:D LG:D", req="RN-25"),
        ("reparto.zonas_gestionar", "Mantener las zonas de reparto", False, "AD:T JF:D", ""),
        ("reparto.alertas_gestionar", "Configurar y atender alertas de desviación (RN-14)", False, "AD:T JF:D LG:D", ""),
        ("reparto.posiciones_ver", "Ver la posición de los repartidores en ruta", True, "AD:T JF:D LG:D", "Geolocalización de trabajadores: validación legal pendiente (PI-112)."),
        ("reparto.pruebas_entrega_ver", "Consultar DNI y firma de las entregas y la foto de las entregas fallidas (RN-02)", True, "AD:T JF:D", "DNI, firma y foto del justificante: validación legal pendiente (PI-112). Sin él, abrir la foto da 403 (hoja del cliente, 21 dic 2026)."),
        ("reparto.mis_rutas_ver", "Consultar sus rutas y entregas asignadas y su historial (P-15)", False, "RP:S", "No ve las de otros repartidores."),
        ("reparto.mis_entregas_registrar", "Registrar entregas, recogidas, intentos, pausas y mensajes de sus rutas (RN-15)", False, "RP:S", ""),
        ("reparto.mi_seguimiento_ver", "Ver el seguimiento de su envío cuando quedan menos de siete paradas (RN-26)", False, "CL:S", ""),
    ]),
    ("facturacion", "Albaranes, facturas y cobros", "Contabilidad", "Plazos y reglas de facturación con validación legal pendiente (PI-112).", [
        ("facturacion.albaranes_ver", "Consultar albaranes (RF-18, P-09)", False, "AD:T AV:T JF:T VE:P CT:D AL:T", "Ventas consulta los de los pedidos de su departamento, sin gestionarlos (P-09)."),
        ("facturacion.albaranes_gestionar", "Crear, corregir y anular albaranes (PI-102)", False, "AD:T JF:D CT:D", ""),
        ("facturacion.facturas_ver", "Consultar facturas emitidas", False, "AD:T AV:T JF:T CT:D", ""),
        ("facturacion.facturas_emitir", "Emitir facturas y agrupar albaranes (RN-23)", False, "AD:T JF:D CT:D", ""),
        ("facturacion.facturas_rectificar", "Anular o rectificar facturas emitidas", False, "AD:T JF:D CT:D", "Una factura emitida no se elimina: se anula o se rectifica."),
        ("facturacion.pagos_ver", "Consultar cobros y saldos de clientes", True, "AD:T JF:D CT:D", ""),
        ("facturacion.pagos_registrar", "Registrar cobros y aplicarlos a facturas", True, "AD:T JF:D CT:D", ""),
        ("facturacion.pagos_aplazados_autorizar", "Autorizar pagos aplazados (RN-12, PI-64, P-17)", False, "AD:T JF:T[CONT,VENT]", "Solo los jefes de contabilidad y de ventas."),
        ("facturacion.reclamaciones_gestionar", "Registrar y seguir reclamaciones de cobro", False, "AD:T JF:D CT:D", ""),
        ("facturacion.mis_facturas_ver", "Consultar y descargar sus propias facturas (RF-26)", False, "CL:S", ""),
        ("facturacion.mis_pagos_realizar", "Pagar sus propias facturas y envíos", False, "CL:S", ""),
    ]),
    ("marketplace", "Marketplace", "Ventas", "[PROPUESTA · RL2] Reabre PI-09. El escaparate es público y no necesita permiso (RF-142).", [
        ("marketplace.comprar", "Confirmar compras en el Marketplace y consultar las suyas (RF-142, RF-143, RF-144)", False, "CL:S", "[PROPUESTA · RL2] Pago ficticio, sin pasarela (PI-112)."),
        ("marketplace.mis_productos_proponer", "Proponer productos propios para vender en el Marketplace y seguir su revisión (RF-146)", False, "CL:S", "[PROPUESTA] El cliente dado de alta rellena la ficha del producto; lo publica administración (18 dic 2026)."),
        ("marketplace.productos_publicar", "Revisar, publicar, rechazar y retirar los productos que proponen los clientes (RF-146)", False, "AD:T", "[PROPUESTA] Administración por bloque (PI-119). Al publicar, el cliente queda como proveedor del artículo [PROVISIONAL · PI-119]."),
    ]),
]

TEXTO_AMBITO = {"T": "Todos", "D": "Su dpto.", "S": "Lo suyo", "P": "Sus pedidos"}


def celdas(concesiones):
    d = {}
    for c in concesiones.split():
        rol, ambito = c.split(":", 1)
        assert rol in {r[0] for r in ROLES}, rol
        assert rol not in d, (rol, concesiones)
        d[rol] = ambito
    return d


def texto(ambito):
    if not ambito:
        return "—"
    if ambito.startswith("T["):
        return "Solo " + ambito[2:-1].replace(",", " y ")
    return TEXTO_AMBITO[ambito]


def comprobar():
    vistos = set()
    for codigo, _, _, _, filas in MODULOS:
        for f in filas:
            assert f[0].startswith(codigo + "."), f[0]
            assert f[0].count(".") == 1 and f[0] == f[0].lower(), f[0]
            assert f[0] not in vistos, f[0]
            vistos.add(f[0])
            celdas(f[3])
    return len(vistos)


def generar_md(total):
    s = []
    s.append("# Matriz de permisos\n")
    s.append("> **Estado: aprobada por el Product Owner el 13 dic 2026.** Desarrolla las reglas del §8.1 de los requisitos (P-01 a P-23) y cierra PI-67. Los cambios posteriores entran por PR, editando la fuente y regenerando.\n")
    s.append("> Se genera desde `fuente/matriz.py`; no editar a mano. La misma tabla, para abrir con Excel, está en `matriz-permisos.csv`.\n")
    s.append("## Cómo leerla\n")
    s.append("- Cada fila es un permiso (`modulo.dato_accion`). Sobre cada tipo de dato se distinguen cinco acciones: ver, crear, modificar, dar de baja y eliminar (P-01), más las acciones propias de cada módulo.")
    s.append("- **Todos**: vale para datos de cualquier departamento. **Su dpto.**: solo para datos del departamento en el que la persona tiene el rol (P-02). **Solo CONT y VENT**: solo quien tiene el rol en uno de esos departamentos. **Sus pedidos**: solo lo ligado a pedidos de su departamento. **Lo suyo**: solo sus propios datos (sus pedidos, sus rutas, su punto, su ficha). **—**: sin permiso.")
    s.append("- El **superadministrador** no aparece: lo puede todo (RF-11, P-07). El administrador no puede crear ni modificar superadministradores ni cambiar los parámetros del sistema.")
    s.append("- Lo que no figura está denegado. Los permisos se conceden y retiran a mano (RN-17) y solo los cambian el administrador y el superadministrador (P-04); un cambio surte efecto al instante (P-21).")
    s.append("- Una persona puede tener varios roles, cada uno en un departamento, y sus permisos se suman (P-10). No hay permisos sueltos por persona (P-06): una excepción se resuelve con otro rol o con un rol nuevo (P-20).")
    s.append("- **S** marca los permisos **sensibles** (P-05): no entran en el acceso transversal de los jefes, se conceden expresamente y cada uso queda en la auditoría.")
    s.append("- Departamentos: ADM administración (incluye recursos humanos, P-18), COMP compras, VENT ventas, CONT contabilidad, LOG logística, ALM almacén.\n")
    s.append(f"Total: {total} permisos en {len(MODULOS)} módulos.\n")
    cab = "| Permiso | S | " + " | ".join(r[2] for r in ROLES) + " |"
    sep = "|---|:-:|" + ":-:|" * len(ROLES)
    for codigo, nombre, depto, estado, filas in MODULOS:
        s.append(f"## {nombre} (`{codigo}`)\n")
        s.append(f"Departamento responsable de los datos: {depto}." + (f" {estado}" if estado else "") + "\n")
        s.append(cab)
        s.append(sep)
        notas = []
        for cod, desc, sens, conc, nota in filas:
            c = celdas(conc)
            s.append(f"| `{cod}`<br>{desc} | {'S' if sens else ''} | " + " | ".join(texto(c.get(r[0])) for r in ROLES) + " |")
            if nota:
                notas.append(f"- `{cod}`: {nota}")
        s.append("")
        if notas:
            s.extend(notas)
            s.append("")
    s.append("## Criterios aplicados al rellenarla\n")
    s.extend([
        "1. **Consulta entre departamentos.** P-02 deja a cada empleado en los datos de su departamento. La matriz añade las consultas que cada puesto necesita para trabajar (por ejemplo, logística y almacén consultan pedidos; ventas consulta existencias y envíos).",
        "2. **Jefes y datos de otros departamentos.** RN-24 y P-03 hablan de documentos. La matriz extiende la consulta de los jefes a los datos no sensibles de los demás departamentos; modificar, solo los del suyo.",
        "3. **Eliminación definitiva (P-08).** La tienen el administrador y cada jefe en su departamento. No existe para movimientos de almacén ni para facturas emitidas, que se corrigen con otro movimiento o con una rectificativa (RNF-08).",
        "4. **Datos sensibles (P-05).** Fichas de empleado, ausencias, pagos, DNI y firma, posición de repartidores, contraseñas, permisos y auditoría. Empiezan concedidos al mínimo; todo lo de RR. HH., DNI, firma y geolocalización sigue pendiente de validación legal (PI-112).",
        "5. **Recursos humanos (P-18).** Al quedar dentro de administración, sus datos los protege solo el permiso sensible: el administrativo no los ve salvo concesión expresa.",
        "6. **Correo con el exterior (RF-95, RF-96, RF-98).** Aclarado el 13 dic 2026: todos los trabajadores escriben a los colaboradores validados desde su buzón; el correo de remitentes no registrados entra como solicitud y lo resuelven administración y los jefes; escribir a contactos de confianza que no son colaboradores queda para los rangos superiores o para quien se autorice a mano (PI-87).",
        "7. **Facturas y ventas.** Ventas consulta albaranes de sus pedidos (P-09) pero no facturas ni cobros.",
        "8. **Prueba de entrega.** DNI y firma solo los consultan administración y el jefe de logística.",
        "",
    ])
    return "\n".join(s)


def generar_csv(ruta):
    with open(ruta, "w", newline="", encoding="utf-8-sig") as f:
        w = csv.writer(f, delimiter=";")
        w.writerow(["Módulo", "Permiso", "Descripción", "Sensible"] + [r[2] for r in ROLES] + ["Nota"])
        for codigo, nombre, _, _, filas in MODULOS:
            for cod, desc, sens, conc, nota in filas:
                c = celdas(conc)
                w.writerow([nombre, cod, desc, "Sí" if sens else ""] + [texto(c.get(r[0])).replace("—", "") for r in ROLES] + [nota])


if __name__ == "__main__":
    total = comprobar()
    base = pathlib.Path(__file__).resolve().parent.parent
    (base / "matriz-permisos.md").write_text(generar_md(total), encoding="utf-8")
    generar_csv(base / "matriz-permisos.csv")
    print("permisos:", total)
