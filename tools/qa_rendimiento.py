#!/usr/bin/env python3
"""QA · Medición ligera de rendimiento de la API de amaSón (RNF-03, RNF-04).

RNF-03 y RNF-04 no tienen criterios medibles (requisitos §5): este script solo mide y
señala, no aprueba ni suspende nada. Solo usa la biblioteca estándar de Python.

Siembra datos ficticios (RF-06) en un servidor que use una BD de PRUEBAS, nunca la
proporcionada, y mide:
  1. p50 y p95 de los listados, con y sin filtros, sobre el volumen sembrado.
  2. N usuarios simultáneos (50 por defecto, RNF-04) que inician sesión y consultan
     listados a la vez: tiempos y errores.

Uso (con el servidor en marcha, compilado en release y con un superadministrador):
    python3 tools/qa_rendimiento.py --url http://127.0.0.1:8080 \
        --correo super@amason.example --clientes 5000 --usuarios 50 --correos 2000
La contraseña del superadministrador se pide por la entrada estándar.

Los datos sembrados llevan el prefijo `prueba-rend-` y no se borran solos: usa una BD
de pruebas que puedas vaciar.
"""

import argparse
import getpass
import json
import statistics
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor

LETRAS_DNI = "TRWAGMYFPDXBNJZSQVHLCKE"
CLAVE = "clave-de-rendimiento-qa"


def dni(numero: int) -> str:
    return f"{numero:08d}{LETRAS_DNI[numero % 23]}"


class Api:
    def __init__(self, url: str, token: str | None = None):
        self.url = url.rstrip("/") + "/api/v1"
        self.token = token

    def pedir(self, metodo: str, ruta: str, cuerpo=None):
        datos = json.dumps(cuerpo).encode() if cuerpo is not None else None
        peticion = urllib.request.Request(self.url + ruta, data=datos, method=metodo)
        if datos is not None:
            peticion.add_header("Content-Type", "application/json")
        if self.token:
            peticion.add_header("Authorization", f"Bearer {self.token}")
        inicio = time.perf_counter()
        try:
            with urllib.request.urlopen(peticion, timeout=60) as r:
                estado, contenido = r.status, r.read()
        except urllib.error.HTTPError as e:
            estado, contenido = e.code, e.read()
        ms = (time.perf_counter() - inicio) * 1000
        try:
            valor = json.loads(contenido) if contenido else None
        except ValueError:
            valor = None
        return estado, valor, ms

    def entrar(self, correo: str, clave: str) -> "Api":
        estado, cuerpo, _ = self.pedir(
            "POST", "/ident/sesion", {"correo": correo, "contrasena": clave, "tipo": "aplicacion"}
        )
        if estado != 200:
            sys.exit(f"No se pudo iniciar sesión con {correo}: {estado} {cuerpo}")
        if cuerpo.get("debe_cambiar_contrasena"):
            sys.exit(f"{correo} tiene que cambiar la contraseña inicial antes de medir.")
        return Api(self.url[: -len("/api/v1")], cuerpo["token"])


def percentiles(tiempos):
    tiempos = sorted(tiempos)
    p95 = tiempos[min(len(tiempos) - 1, int(len(tiempos) * 0.95))]
    return statistics.median(tiempos), p95, tiempos[-1]


def en_paralelo(n, funcion, hilos=8):
    with ThreadPoolExecutor(max_workers=hilos) as ex:
        return list(ex.map(funcion, range(n)))


def sembrar(api: Api, clientes: int, usuarios: int, correos: int):
    t = time.perf_counter()

    def cliente(i):
        estado, cuerpo, _ = api.pedir("POST", "/terceros/clientes", {
            "tipo": "particular", "nombre": f"Cliente {i}", "apellidos": "Rendimiento",
            "documento_fiscal": dni(60_000_000 + i), "email": f"prueba-rend-cliente{i}@externo.example",
            "telefono": f"6{i:08d}",
            "direccion": {"linea1": f"Calle QA rend {i}", "codigo_postal": "28001",
                          "localidad": "Madrid", "provincia": "Madrid"},
        })
        return estado

    estados = en_paralelo(clientes, cliente)
    print(f"  clientes: {estados.count(201)}/{clientes} nuevos, {estados.count(409)} ya existían, "
          f"en {time.perf_counter() - t:.1f} s")

    t = time.perf_counter()
    cuentas = []

    def usuario(i):
        correo = f"prueba-rend-u{i}@amason.example"
        estado, cuerpo, _ = api.pedir("POST", "/ident/usuarios", {
            "correo": correo, "nombre_visible": f"Usuario {i}", "tipo": "interno",
            "rol": "VENTAS", "departamento": "VENT", "contrasena_inicial": CLAVE + "-ini",
        })
        if estado not in (201, 409):
            print(f"  alta de {correo}: {estado} {cuerpo}")
            return None
        api_u = Api(api.url[: -len("/api/v1")])
        e, c, _ = api_u.pedir("POST", "/ident/sesion",
                             {"correo": correo, "contrasena": CLAVE + "-ini", "tipo": "aplicacion"})
        if e == 200:
            propia = Api(api.url[: -len("/api/v1")], c["token"])
            propia.pedir(
                "POST", "/ident/sesion/cambiar-contrasena",
                {"contrasena_actual": CLAVE + "-ini", "contrasena_nueva": CLAVE})
            # Una cuenta solo puede estar abierta en un equipo a la vez (RF-152): se cierra
            # para que la medición pueda volver a entrar con ella.
            propia.pedir("DELETE", "/ident/sesion")
        return correo

    cuentas = [c for c in en_paralelo(usuarios, usuario, hilos=4) if c]
    print(f"  usuarios: {len(cuentas)}/{usuarios} en {time.perf_counter() - t:.1f} s")

    t = time.perf_counter()
    if cuentas:
        remitente = Api(api.url[: -len("/api/v1")]).entrar(cuentas[0], CLAVE)

        def correo(i):
            estado, _, _ = remitente.pedir("POST", "/correo/mensajes", {
                # Nunca a sí mismo (el servidor lo rechaza con 422).
                "para": [cuentas[1 + i % (len(cuentas) - 1)] if len(cuentas) > 1 else cuentas[0]], "asunto": f"Rendimiento {i}", "cuerpo": "Texto " * 50,
            })
            return estado == 201

        ok = sum(en_paralelo(correos, correo))
        remitente.pedir("DELETE", "/ident/sesion")
        print(f"  correos: {ok}/{correos} en {time.perf_counter() - t:.1f} s")
    return cuentas


def medir_listados(api: Api, repeticiones: int):
    rutas = [
        "/terceros/clientes?pagina=1&tam=50",
        "/terceros/clientes?pagina=50&tam=50",
        "/terceros/clientes?buscar=Cliente%20499&tam=50",
        "/terceros/clientes?estado=alta&tipo=particular&buscar=Rendimiento&tam=200",
        "/ident/usuarios?pagina=1&tam=50",
        "/ident/usuarios?buscar=prueba-rend&tam=200",
        "/ident/auditoria?pagina=1&tam=50",
        "/ident/auditoria?accion=alta&tam=200",
        "/correo/mensajes?pagina=1&tam=50",
    ]
    print(f"\n1. Listados ({repeticiones} repeticiones cada uno, en serie)")
    print(f"  {'ruta':62} {'p50 ms':>8} {'p95 ms':>8} {'máx ms':>8} {'total':>7}")
    for ruta in rutas:
        tiempos, total = [], "?"
        for _ in range(repeticiones):
            estado, cuerpo, ms = api.pedir("GET", ruta)
            if estado != 200:
                print(f"  {ruta}: {estado} {cuerpo}")
                break
            tiempos.append(ms)
            total = (cuerpo or {}).get("total", "?")
        if tiempos:
            p50, p95, mx = percentiles(tiempos)
            print(f"  {ruta:62} {p50:8.1f} {p95:8.1f} {mx:8.1f} {total!s:>7}")


def medir_concurrencia(url: str, cuentas, n: int):
    print(f"\n2. {n} usuarios simultáneos: inicio de sesión y 5 listados cada uno")
    if not cuentas:
        print("  sin cuentas sembradas")
        return
    barrera = threading.Barrier(n)
    resultados = []
    candado = threading.Lock()

    def usuario(i):
        api = Api(url)
        barrera.wait()
        tiempos, errores = [], 0
        estado, cuerpo, ms = api.pedir("POST", "/ident/sesion", {
            "correo": cuentas[i % len(cuentas)], "contrasena": CLAVE, "tipo": "aplicacion"})
        tiempos.append(("sesion", ms))
        if estado != 200:
            errores += 1
        else:
            api.token = cuerpo["token"]
            for ruta in ["/correo/buzon", "/correo/mensajes?tam=50", "/ident/sesion",
                         "/correo/mensajes?carpeta=enviados", "/correo/destinatarios?buscar=usuario"]:
                e, _, ms = api.pedir("GET", ruta)
                tiempos.append(("listado", ms))
                errores += e >= 400
        with candado:
            resultados.append((tiempos, errores))

    inicio = time.perf_counter()
    hilos = [threading.Thread(target=usuario, args=(i,)) for i in range(n)]
    for h in hilos:
        h.start()
    for h in hilos:
        h.join()
    duracion = time.perf_counter() - inicio
    sesiones = [ms for t, _ in resultados for k, ms in t if k == "sesion"]
    listados = [ms for t, _ in resultados for k, ms in t if k == "listado"]
    errores = sum(e for _, e in resultados)
    for nombre, tiempos in [("inicio de sesión", sesiones), ("listados", listados)]:
        p50, p95, mx = percentiles(tiempos)
        print(f"  {nombre:18} p50 {p50:7.1f} ms · p95 {p95:7.1f} ms · máx {mx:7.1f} ms · {len(tiempos)} peticiones")
    print(f"  errores: {errores} · duración total: {duracion:.1f} s")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--url", default="http://127.0.0.1:8080")
    p.add_argument("--correo", required=True, help="Superadministrador de la BD de pruebas")
    p.add_argument("--clientes", type=int, default=5000)
    p.add_argument("--usuarios", type=int, default=50)
    p.add_argument("--correos", type=int, default=2000)
    p.add_argument("--repeticiones", type=int, default=30)
    p.add_argument("--sin-siembra", action="store_true", help="Medir sin sembrar (reutiliza datos)")
    a = p.parse_args()
    clave = getpass.getpass("Contraseña del superadministrador: ") if sys.stdin.isatty() else sys.stdin.readline().strip()
    raiz = Api(a.url).entrar(a.correo, clave)
    if a.sin_siembra:
        _, cuerpo, _ = raiz.pedir("GET", "/ident/usuarios?buscar=prueba-rend&tam=200")
        cuentas = [u["correo"] for u in (cuerpo or {}).get("datos", [])][: a.usuarios]
    else:
        print("Sembrando datos ficticios…")
        cuentas = sembrar(raiz, a.clientes, a.usuarios, a.correos)
    medir_listados(raiz, a.repeticiones)
    medir_concurrencia(a.url, cuentas, a.usuarios)


if __name__ == "__main__":
    main()
