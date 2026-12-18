#!/usr/bin/env python3
"""Batería de pruebas de extremo a extremo de amaSón.

Recorre por la API (y, si se pide, por las pantallas) los procesos de requisitos.md §7 y cada
módulo, con cuentas de prueba de cada perfil, y deja un informe en
`pruebas/e2e/informes/<fecha-hora>/` (informe.html, fallos.md y resultados.json).

Solo usa la biblioteca estándar de Python 3.10+ (RNF-03). Ejemplos, desde la raíz del repositorio:

    python pruebas/e2e/ejecutar.py --lista
    python pruebas/e2e/ejecutar.py --servidor http://127.0.0.1:8090 --correo super@amason.es --entorno pruebas --escritura
    python pruebas/e2e/ejecutar.py --servidor http://127.0.0.1:8080 --correo admin@amason.es --entorno real

La contraseña se pide por teclado (o en la variable AMASON_E2E_CONTRASENA). Detalle en README.md.
"""

from __future__ import annotations

import argparse
import datetime as dt
import getpass
import json
import os
import subprocess
import sys
import time
import webbrowser
from pathlib import Path

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
sys.path.insert(0, str(AQUI))

from bateria import nucleo  # noqa: E402
from bateria.cliente import Cliente, ErrorConexion, Sesion  # noqa: E402
from bateria.informe import COLORES, TEXTO_ESTADO, fecha_hora, generar  # noqa: E402
from bateria.nucleo import REGISTRO, Contexto  # noqa: E402
import escenarios  # noqa: E402,F401  (registra los escenarios al importarse)

ANSI = {"OK": "32", "AVISO": "33", "FALLO": "31", "ERROR": "35", "SALTADO": "90"}


def pintar(texto: str, estado: str) -> str:
    if not sys.stdout.isatty() or os.environ.get("NO_COLOR"):
        return texto
    return f"\033[{ANSI[estado]}m{texto}\033[0m"


def argumentos() -> argparse.Namespace:
    p = argparse.ArgumentParser(
        prog="ejecutar.py", add_help=False,
        description="Batería de pruebas de extremo a extremo de amaSón (requisitos v0.4).")
    p.add_argument("--ayuda", "-h", action="help", help="muestra esta ayuda y termina")
    p.add_argument("--servidor", default=os.environ.get("AMASON_E2E_SERVIDOR", "http://127.0.0.1:8080"),
                   help="dirección del servidor (por defecto http://127.0.0.1:8080)")
    p.add_argument("--correo", default=os.environ.get("AMASON_E2E_CORREO"),
                   help="cuenta de superadministrador con la que se preparan las cuentas de prueba")
    p.add_argument("--entorno", choices=["pruebas", "real"],
                   help="«pruebas»: base de datos de pruebas, se permite todo. «real»: la base de datos de "
                        "trabajo; se saltan los escenarios que dejan rastro imborrable (facturas, auditoría, correo)")
    p.add_argument("--escritura", action="store_true",
                   help="permite crear y cambiar datos (todo con prefijo E2E y limpieza al final). "
                        "Sin esta opción solo se hacen consultas")
    p.add_argument("--si", action="store_true", help="no pide confirmación con --entorno real --escritura")
    p.add_argument("--solo", nargs="*", default=[], metavar="ID|SECCION",
                   help="ejecuta solo estos escenarios o secciones (más sus dependencias)")
    p.add_argument("--excepto", nargs="*", default=[], metavar="ID|SECCION", help="no ejecuta estos")
    p.add_argument("--lista", action="store_true", help="lista los escenarios y termina")
    p.add_argument("--informes", type=Path, default=AQUI / "informes", help="carpeta de los informes")
    p.add_argument("--abrir", action="store_true", help="abre el informe en el navegador al terminar")
    p.add_argument("--sin-limpieza", action="store_true",
                   help="no borra los datos de prueba al terminar (para inspeccionarlos)")
    p.add_argument("--tiempo-max", type=float, default=60.0, help="segundos máximos por petición")
    # Capa de pantallas (opcional, necesita Playwright para Python).
    p.add_argument("--web", help="dirección del frontend web (p. ej. http://localhost:4200) para probar "
                                  "las pantallas con Playwright; sin ella se salta esa sección")
    # Protocolos (RNF-17): puertos del servidor; el host es el de --servidor.
    p.add_argument("--puerto-smtp", type=int, default=1587)
    p.add_argument("--puerto-pop3", type=int, default=1100)
    p.add_argument("--puerto-imap", type=int, default=1430)
    p.add_argument("--puerto-sftp", type=int, default=2222)
    p.add_argument("--puerto-telnet", type=int, default=2323)
    # Solo para la base de datos de pruebas: orden de consola de MariaDB para lo que la API no deja.
    p.add_argument("--mysql", default=os.environ.get("AMASON_E2E_MYSQL"),
                   help="[solo --entorno pruebas] orden del cliente mysql contra la BD de PRUEBAS, p. ej. "
                        "\"mysql -h 127.0.0.1 -u e2e -pe2e amason_e2e\". Se usa para vincular la cuenta de "
                        "cliente a su ficha, que la API todavía no permite (PI-68)")
    return p.parse_args()


def seleccionar(args) -> list[nucleo.Escenario]:
    todos = list(REGISTRO)
    if args.solo:
        pedidos = set(args.solo)
        elegidos = {e.id for e in todos if e.id in pedidos or e.seccion in pedidos
                    or any(e.id.startswith(p.rstrip("*")) for p in pedidos if p.endswith("*"))}
        # Añade las dependencias, recursivamente.
        cambio = True
        while cambio:
            cambio = False
            for e in todos:
                if e.id in elegidos:
                    for d in e.depende:
                        if d not in elegidos:
                            elegidos.add(d)
                            cambio = True
        todos = [e for e in todos if e.id in elegidos]
    if args.excepto:
        fuera = set(args.excepto)
        todos = [e for e in todos if e.id not in fuera and e.seccion not in fuera]
    return todos


def commit_bateria() -> str:
    try:
        return subprocess.run(["git", "-C", str(RAIZ), "rev-parse", "--short", "HEAD"], capture_output=True,
                              text=True, timeout=5).stdout.strip() or "?"
    except (OSError, subprocess.SubprocessError):
        return "?"


def main() -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if os.name == "nt":
        os.system("")  # activa los colores ANSI en la consola de Windows
    args = argumentos()
    elegidos = seleccionar(args)

    if args.lista:
        seccion = None
        for e in elegidos:
            if e.seccion != seccion:
                seccion = e.seccion
                print(f"\n== {seccion}")
            marcas = ("E" if e.escritura else " ") + ("I" if e.irreversible else " ")
            print(f"  {e.id:<8} {marcas} {e.titulo}  [{', '.join(e.requisitos)}]")
        print(f"\n{len(elegidos)} escenarios · E = escribe datos · I = irreversible (solo --entorno pruebas)")
        return 0

    if not args.entorno:
        print("Falta --entorno pruebas|real. Usa «pruebas» con una base de datos de pruebas y «real» "
              "con la de trabajo (ver README.md).")
        return 2
    if not args.correo:
        print("Falta --correo con la cuenta de superadministrador.")
        return 2
    if args.mysql and args.entorno != "pruebas":
        print("--mysql solo se admite con --entorno pruebas.")
        return 2
    if args.entorno == "real" and args.escritura and not args.si:
        print(f"Vas a CREAR datos de prueba (prefijo E2E, se borran al final) en {args.servidor}, "
              "con la base de datos real. Las facturas, la auditoría y el correo se saltan.")
        if input("Escribe SI para seguir: ").strip().upper() != "SI":
            print("Cancelado.")
            return 1

    contrasena = os.environ.get("AMASON_E2E_CONTRASENA") or getpass.getpass(f"Contraseña de {args.correo}: ")
    contrato_ruta = RAIZ / "backend" / "openapi" / "openapi.json"
    contrato = json.loads(contrato_ruta.read_text(encoding="utf-8")) if contrato_ruta.exists() else {}
    cliente = Cliente(args.servidor, tiempo_max=args.tiempo_max)
    ctx = Contexto(args, cliente, contrato)
    ctx.compartido["contrasena_admin"] = contrasena  # solo en memoria; no va al informe

    # Comprobaciones previas: el servidor contesta y la cuenta entra.
    try:
        salud = cliente.peticion("GET", "/salud")
    except ErrorConexion as x:
        print(f"El servidor no contesta en {args.servidor}: {x}")
        return 3
    modulos = cliente.peticion("GET", "/modulos")
    ctx.modulos_activos = {m["codigo"] for m in (modulos.json or [])} if modulos.estado == 200 else set()
    r = cliente.peticion("POST", "/ident/sesion", json_={"correo": args.correo, "contrasena": contrasena,
                                                         "tipo": "aplicacion"})
    if r.estado != 200:
        print(f"No se pudo iniciar sesión con {args.correo}: {r.estado} {r.get('detail') or r.texto[:200]}")
        return 3
    if r.get("debe_cambiar_contrasena"):
        print("La cuenta tiene que cambiar la contraseña inicial: entra una vez en la aplicación y cámbiala.")
        return 3
    sesion = r["sesion"]
    if not sesion.get("es_superadministrador"):
        print("Aviso: la cuenta no es de superadministrador; algunas altas de cuentas de prueba pueden fallar.")
    ctx.sesiones["SUPERADMIN"] = Sesion(cliente, args.correo, r["token"], r["usuario"]["id"], "SUPERADMIN",
                                        sesion.get("permisos", []))
    ctx.todas_peticiones.clear()

    inicio = dt.datetime.now()
    carpeta = args.informes / inicio.strftime("%Y-%m-%d_%H%M%S")
    ctx.carpeta = carpeta
    print(f"Servidor {args.servidor} · versión {salud.get('version', '?')} · BD {salud.get('bd', '?')} · "
          f"{len(ctx.modulos_activos)} módulos activos · entorno {args.entorno} · "
          f"{'con' if args.escritura else 'SIN'} escritura · prefijo {ctx.prefijo}")
    print(f"{len(elegidos)} escenarios\n")

    def progreso(res: nucleo.Resultado) -> None:
        estado = pintar(f"{res.estado:<7}", res.estado)
        extra = f" · {res.motivo}" if res.motivo and res.estado != "OK" else ""
        if res.estado == "AVISO":
            extra = " · " + " | ".join(res.avisos)[:200]
        print(f"  {estado} {res.escenario.id:<8} {res.escenario.titulo}{extra[:220]}")

    t0 = time.perf_counter()
    try:
        resultados = nucleo.ejecutar(ctx, elegidos, progreso)
    except KeyboardInterrupt:
        print("\nInterrumpido: se limpian los datos creados hasta ahora y se genera el informe parcial.")
        resultados = []
    if not args.sin_limpieza and ctx.limpiezas:
        print(f"\nLimpiando {len(ctx.limpiezas)} elementos de prueba…")
        nucleo.limpiar(ctx)
    duracion = time.perf_counter() - t0
    info = {
        "Inicio": inicio.strftime("%d/%m/%Y %H:%M:%S"),
        "Fin": fecha_hora(),
        "Duración": f"{duracion:.0f} s",
        "Servidor": args.servidor,
        "Versión del servidor": salud.get("version", "?"),
        "Base de datos": salud.get("bd", "?"),
        "Entorno": args.entorno + (" · con escritura" if args.escritura else " · solo lectura"),
        "Módulos activos": ", ".join(sorted(ctx.modulos_activos)) or "ninguno",
        "Cuenta": args.correo,
        "Prefijo de los datos": ctx.prefijo,
        "Commit de la batería": commit_bateria(),
        "Equipo": os.environ.get("COMPUTERNAME") or (os.uname().nodename if hasattr(os, "uname") else "?"),
        "Python": sys.version.split()[0],
    }
    rutas = generar(ctx, resultados, carpeta, info)
    cuenta = {s: sum(1 for r in resultados if r.estado == s) for s in COLORES}
    print("\n" + " · ".join(pintar(f"{TEXTO_ESTADO[s]}: {n}", s) for s, n in cuenta.items()))
    no_limpio = [x for x in ctx.resultados_limpieza if not x["ok"]]
    if no_limpio:
        print(f"{len(no_limpio)} elementos de prueba no se pudieron limpiar (ver §9 del informe).")
    print(f"Informe: {rutas['html']}\nFallos:  {rutas['md']}")
    if args.abrir:
        webbrowser.open(rutas["html"].as_uri())
    return 1 if cuenta["FALLO"] or cuenta["ERROR"] else 0


if __name__ == "__main__":
    sys.exit(main())
