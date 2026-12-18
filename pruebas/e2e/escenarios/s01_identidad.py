"""Sección 1 · Identidad, perfiles y permisos (RF-11, RF-14, RF-16, RF-94, RNF-05, §8.1)."""

from __future__ import annotations

from bateria.nucleo import Contexto, escenario

from ._comun import (PERFILES, clave_nueva, correo_perfil, entrar, listados_del_contrato, matriz, aplica,
                     permiso_de, es_publica)

SECCION = "1 · Identidad y permisos"


@escenario("IDE-01", "Alta de una cuenta de cada perfil y primer acceso", seccion=SECCION, escritura=True,
           requisitos=["RF-11", "RF-94", "RF-14", "PI-68", "PI-69"])
def cuentas(c: Contexto):
    """El superadministrador da de alta una cuenta de cada perfil de §8 (empleados de cada departamento,
    clientes y comercio). Cada una entra con la contraseña inicial, el servidor le obliga a cambiarla y
    vuelve a entrar con la nueva. Estas cuentas son las que usan el resto de escenarios."""
    admin = c.admin
    for clave, rol, tipo, dpto in PERFILES:
        correo = correo_perfil(c, clave)
        inicial, nueva = clave_nueva(), clave_nueva()
        with c.paso(f"Alta de {clave} ({rol}{'@' + dpto if dpto else ''}, {tipo})"):
            r = c.esperar(admin.post("/ident/usuarios", {
                "correo": correo, "nombre_visible": c.nombre(f"{clave.title()}"), "tipo": tipo, "rol": rol,
                "departamento": dpto, "contrasena_inicial": inicial}), 201)
            uid = r["id"]
            c.al_terminar(f"cuenta {correo}", lambda uid=uid: _borrar_usuario(c, uid))
        with c.paso(f"{clave}: primer acceso obliga a cambiar la contraseña"):
            s = entrar(c, correo, inicial, clave)
            c.comprobar(s.debe_cambiar, "la contraseña inicial no obliga a cambiarla (PI-69)")
            c.esperar(s.post("/ident/sesion/cambiar-contrasena",
                             {"contrasena_actual": inicial, "contrasena_nueva": nueva}), 204, 200)
            s = entrar(c, correo, nueva, clave)
            c.comprobar(not s.debe_cambiar, "tras cambiarla sigue pidiendo el cambio")
            c.sesiones[clave] = s
            c.compartido[f"clave_{clave}"] = nueva


def _borrar_usuario(c: Contexto, uid: str):
    admin = c.admin
    admin.delete(f"/ident/usuarios/{uid}", motivo="Limpieza de la batería E2E")
    r = admin.post(f"/ident/usuarios/{uid}/eliminar")
    if r.estado in (409, 422):  # con historial no se elimina: queda de baja, que es lo esperado (RNF-08)
        return None
    return r


@escenario("IDE-02", "La sesión informa de roles y permisos y se puede cerrar", seccion=SECCION,
           requisitos=["RF-94", "RNF-05"], depende=["IDE-01"], escritura=True)
def sesion(c: Contexto):
    """GET /ident/sesion devuelve los roles y permisos efectivos. Una segunda sesión del mismo usuario
    se cierra y su token deja de valer; la primera sigue viva."""
    s = c.sesion("VENTAS")
    with c.paso("GET /ident/sesion"):
        r = c.esperar(s.get("/ident/sesion"), 200)
        c.comprobar(any(x.get("rol") == "VENTAS" for x in r.get("roles", [])), "no trae el rol VENTAS")
        c.comprobar(r.get("permisos"), "no trae la lista de permisos")
    with c.paso("Abrir y cerrar una segunda sesión"):
        otra = entrar(c, s.correo, c.compartido["clave_VENTAS"], "VENTAS (2ª)")
        c.esperar(otra.delete("/ident/sesion"), 204, 200)
        c.esperar(otra.get("/ident/sesion"), 401)
        c.esperar(s.get("/ident/sesion"), 200)


@escenario("IDE-03", "Contraseñas: política y errores que no revelan cuentas", seccion=SECCION,
           requisitos=["RNF-05", "PI-69"], depende=["IDE-01"])
def contrasenas(c: Contexto):
    """Una contraseña corta se rechaza con 422 y `campo`. Una contraseña mal y una cuenta que no existe
    dan la misma respuesta (no se revela si la cuenta existe)."""
    s = c.sesion("ALMACEN")
    with c.paso("Contraseña nueva demasiado corta"):
        r = c.esperar(s.post("/ident/sesion/cambiar-contrasena",
                             {"contrasena_actual": c.compartido["clave_ALMACEN"], "contrasena_nueva": "corta"}), 422)
        c.comprobar(r.get("campo"), "el error no indica el campo")
    with c.paso("Contraseña equivocada frente a cuenta inexistente"):
        a = c.cliente.peticion("POST", "/ident/sesion", json_={"correo": s.correo, "contrasena": "Mala-clave-123",
                                                               "tipo": "aplicacion"}, quien="anónimo")
        b = c.cliente.peticion("POST", "/ident/sesion", json_={"correo": f"nadie.{c.prefijo.lower()}@amason.es",
                                                               "contrasena": "Mala-clave-123", "tipo": "aplicacion"},
                               quien="anónimo")
        c.igual(a.estado, b.estado, "código de una contraseña mal frente a una cuenta inexistente")
        c.igual(a.get("detail"), b.get("detail"), "mensaje de una contraseña mal frente a una cuenta inexistente")
        c.comprobar(a.estado == 401, f"una contraseña mal da {a.estado}, se esperaba 401")


@escenario("IDE-04", "Los permisos de cada perfil coinciden con la matriz aprobada", seccion=SECCION,
           requisitos=["RF-14", "RF-16", "RNF-05"], depende=["IDE-01"])
def permisos_matriz(c: Contexto):
    """Compara los permisos efectivos de cada cuenta de prueba (los que da el servidor al iniciar sesión)
    con `docs/requisitos/permisos/matriz-permisos.csv`. En la BD de pruebas una diferencia es un fallo; en
    la real puede ser una concesión manual (RF-14) y se avisa."""
    m = matriz()
    diferencias = []
    for clave, rol, _t, dpto in PERFILES:
        if clave == "CLIENTE2":
            continue
        s = c.sesion(clave)
        tiene = set(s.permisos)
        espera = {p for p, roles in m.items() if aplica(roles.get(rol, ""), dpto)
                  and p.split(".")[0] in c.modulos_activos | {"notif"}}
        de_mas, de_menos = sorted(tiene - espera), sorted(espera - tiene)
        if de_mas or de_menos:
            diferencias.append(f"{rol}: sobran {de_mas or '—'}; faltan {de_menos or '—'}")
    with c.paso("Permisos efectivos frente a la matriz"):
        if diferencias:
            texto = " | ".join(diferencias)
            if c.args.entorno == "pruebas":
                c.comprobar(False, "permisos distintos de la matriz: " + texto)
            c.hallazgo("Permisos distintos de la matriz aprobada (¿concesiones manuales?): " + texto,
                       ["RF-14"], "media")


@escenario("IDE-05", "Cada perfil entra en sus listados y recibe 403 en los demás", seccion=SECCION,
           requisitos=["RNF-05", "RF-16", "RF-14"], depende=["IDE-01"])
def acceso_por_perfil(c: Contexto):
    """Para cada perfil y cada listado del contrato que declara permiso: 200 si el perfil lo tiene,
    403 si no. Comprueba que la interfaz no es quien protege, sino el servidor."""
    errores = []
    for clave, _rol, _t, _d in PERFILES:
        if clave == "CLIENTE2":
            continue
        s = c.sesion(clave)
        for ruta, op in listados_del_contrato(c):
            permiso = permiso_de(op)
            if es_publica(op) or not permiso:
                continue
            r = s.get(ruta)
            esperado = 200 if permiso in s.permisos else 403
            # «Mi ficha», «mi vehículo», «mis rutas»...: 404 si la cuenta no tiene ese dato, no es error.
            propio = "/mi-" in ruta or "/mis-" in ruta
            if esperado == 200 and propio and r.estado == 404 and not r.es_ruta_inexistente():
                continue
            if r.estado != esperado:
                errores.append(f"{clave} GET {ruta} ({permiso}) → {r.estado}, se esperaba {esperado}")
    with c.paso("Acceso a los listados según el permiso"):
        c.comprobar(not errores, f"{len(errores)} accesos incorrectos: " + " | ".join(errores[:25]))


@escenario("IDE-06", "Rol propio: crear, conceder permiso, asignar y retirar con efecto inmediato",
           seccion=SECCION, escritura=True, requisitos=["RF-14", "RN-17", "P-12", "P-19"], depende=["IDE-01"])
def roles(c: Contexto):
    """El administrador crea un rol, le concede `terceros.proveedores_ver` y se lo asigna al repartidor.
    El repartidor entra en proveedores; al retirarle el rol, deja de entrar sin volver a iniciar sesión."""
    admin, rep = c.sesion("ADMIN"), c.sesion("REPARTIDOR")
    codigo = f"E2E_{c.ejecucion[-6:]}"
    with c.paso("El repartidor no ve proveedores"):
        c.esperar(rep.get("/terceros/proveedores"), 403)
    with c.paso("Crear el rol y concederle el permiso"):
        c.esperar(admin.post("/ident/roles", {"codigo": codigo, "nombre": c.nombre("rol de prueba"),
                                              "descripcion": "Rol temporal de la batería E2E"}), 201)
        c.al_terminar(f"rol {codigo}", lambda: admin.delete(f"/ident/roles/{codigo}"))
        c.esperar(admin.post(f"/ident/roles/{codigo}/permisos",
                             {"permiso": "terceros.proveedores_ver", "ambito": "todos"}), 201, 200)
    with c.paso("Asignarlo al repartidor con fecha de fin"):
        r = c.esperar(admin.post(f"/ident/usuarios/{rep.usuario_id}/roles",
                                 {"rol": codigo, "hasta": "2099-12-31"}), 201, 200)
        asignacion = r.get("id") or r.get("asignacion_id")
    with c.paso("Ahora el repartidor ve proveedores"):
        c.esperar(rep.get("/terceros/proveedores"), 200)
    with c.paso("Retirar el rol: efecto inmediato"):
        c.comprobar(asignacion, "el alta de la asignación no devuelve su id")
        c.esperar(admin.delete(f"/ident/usuarios/{rep.usuario_id}/roles/{asignacion}"), 204, 200)
        c.esperar(rep.get("/terceros/proveedores"), 403)


@escenario("IDE-07", "El jefe de departamento solo da altas en su departamento", seccion=SECCION,
           escritura=True, requisitos=["RF-14", "P-21", "RNF-05"], depende=["IDE-01"])
def jefe(c: Contexto):
    """El jefe de Logística no puede dar de alta a alguien de Ventas ni un administrador, y sí a un
    empleado de Logística."""
    jefe = c.sesion("JEFE_DEPTO")
    base = {"nombre_visible": c.nombre("alta del jefe"), "tipo": "interno", "contrasena_inicial": clave_nueva()}
    with c.paso("Alta en otro departamento → 403"):
        c.esperar(jefe.post("/ident/usuarios", {**base, "correo": correo_perfil(c, "jefe-vent"), "rol": "VENTAS",
                                                "departamento": "VENT"}), 403)
    with c.paso("Alta de un administrador → 403"):
        c.esperar(jefe.post("/ident/usuarios", {**base, "correo": correo_perfil(c, "jefe-adm"), "rol": "ADMIN",
                                                "departamento": "LOG"}), 403)
    with c.paso("Alta de un empleado de Logística → 201"):
        r = c.esperar(jefe.post("/ident/usuarios", {**base, "correo": correo_perfil(c, "jefe-log"),
                                                    "rol": "LOGISTICA", "departamento": "LOG"}), 201)
        uid = r["id"]
        c.al_terminar("cuenta dada de alta por el jefe", lambda: _borrar_usuario(c, uid))


@escenario("IDE-08", "Restablecer una contraseña cierra sesiones y queda auditado", seccion=SECCION,
           escritura=True, requisitos=["RF-106", "PI-69", "PI-94", "RNF-13"], depende=["IDE-01"])
def restablecer(c: Contexto):
    """El administrador restablece la contraseña de una cuenta: su sesión abierta deja de valer, tiene
    que cambiarla al entrar y la auditoría lo registra (quién, qué y resultado) sin la contraseña."""
    admin, superadmin = c.sesion("ADMIN"), c.admin
    correo = correo_perfil(c, "restablecer")
    inicial = clave_nueva()
    with c.paso("Cuenta temporal con sesión abierta"):
        r = c.esperar(superadmin.post("/ident/usuarios", {"correo": correo, "nombre_visible": c.nombre("restablecer"),
                                                          "tipo": "interno", "rol": "VENTAS", "departamento": "VENT",
                                                          "contrasena_inicial": inicial}), 201)
        uid = r["id"]
        c.al_terminar(f"cuenta {correo}", lambda: _borrar_usuario(c, uid))
        s = entrar(c, correo, inicial, "temporal")
        nueva = clave_nueva()
        c.esperar(s.post("/ident/sesion/cambiar-contrasena", {"contrasena_actual": inicial,
                                                              "contrasena_nueva": nueva}), 204, 200)
        s = entrar(c, correo, nueva, "temporal")
    with c.paso("Restablecer la contraseña"):
        otra = clave_nueva()
        c.esperar(admin.post(f"/ident/usuarios/{uid}/restablecer-contrasena", {"contrasena_nueva": otra}), 204, 200)
        c.esperar(s.get("/ident/sesion"), 401)
        s2 = entrar(c, correo, otra, "temporal")
        c.comprobar(s2.debe_cambiar, "tras restablecerla no obliga a cambiarla")
    with c.paso("La auditoría lo registra sin la contraseña"):
        r = c.esperar(admin.get("/ident/auditoria", tam=50), 200)
        texto = r.texto
        c.comprobar(otra not in texto and nueva not in texto, "la auditoría contiene una contraseña en claro")
        c.comprobar(any(str(uid) in str(x) and "contrasena" in str(x).lower() for x in r.datos),
                    "no aparece el restablecimiento en la auditoría")


@escenario("IDE-09", "Solo el superadministrador cambia los parámetros del sistema", seccion=SECCION,
           requisitos=["P-07", "RNF-05"], depende=["IDE-01"], escritura=True)
def parametros(c: Contexto):
    """El administrador consulta los parámetros pero no los cambia (403); el superadministrador sí
    (se vuelve a guardar el mismo valor para no alterar nada)."""
    with c.paso("Consultar los parámetros"):
        r = c.esperar(c.admin.get("/ident/parametros"), 200)
        lista = r.datos or (r.json if isinstance(r.json, list) else [])
        c.comprobar(lista, "no hay parámetros")
        p = lista[0]
    with c.paso("El administrador no puede cambiarlos"):
        c.esperar(c.sesion("ADMIN").patch(f"/ident/parametros/{p['clave']}", {"valor": str(p.get("valor"))}), 403)
    with c.paso("El superadministrador guarda el mismo valor"):
        c.esperar(c.admin.patch(f"/ident/parametros/{p['clave']}", {"valor": str(p.get("valor"))}), 200, 204)
