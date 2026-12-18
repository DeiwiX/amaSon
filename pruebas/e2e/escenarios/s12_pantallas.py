"""Sección 15 · Pantallas de la aplicación (RNF-01, RNF-03, RNF-05, RF-139, RN-27).

Abre el frontend web en un navegador (Playwright) con cada perfil de prueba y recorre las pantallas
de `frontend/src/app/app.routes.ts` que su permiso le deja ver. En cada una apunta:

- errores de JavaScript y de la consola del navegador;
- respuestas 5xx de la API mientras se carga;
- claves de texto sin traducir a la vista (RF-139: los textos salen de la base de datos);
- tiempo hasta que la pantalla deja de pedir datos (RNF-03);
- que las pantallas sin permiso no se muestran (la interfaz solo oculta; quien protege es el servidor).

Es opcional: necesita `--web` con la dirección del frontend y Playwright para Python
(`pip install playwright`); usa el Chromium de Playwright o, si no está, el Edge o el Chrome del
equipo. Sin `--web` o sin Playwright, se salta con aviso.

Con el ejecutable web conectado o con `npm run start:servidor` (que redirige /api al servidor), basta
con `--web`. Además se deja la dirección de `--servidor` en la pantalla «Servidor» (clave
`amason.servidor.manual`) por si la web es la compilación conectada (ADR-0014).
"""

from __future__ import annotations

import os
import re
import time
import urllib.error
import urllib.request

from bateria.nucleo import Contexto, escenario

from ._comun import RAIZ, matriz

PERMISOS = set(matriz())

SECCION = "15 · Pantallas"

# Pantallas que se abren sin sesión.
PUBLICAS = ["paquete", "login", "marketplace", "servidor"]
# Una captura por pantalla con este perfil (el que más ve); del resto solo si algo falla.
PERFIL_CAPTURAS = "ADMIN"
# Pantallas que tardan más de esto en dejar de pedir datos se apuntan como aviso (RNF-03).
LENTA_MS = 3000
# Claves `pantalla.elemento` sin traducir: dos o más palabras en minúscula unidas por puntos. Se
# miran palabras enteras (no trozos de correos o direcciones) y no cuentan los códigos de permiso,
# que «Mi panel» enseña a propósito.
PALABRA = re.compile(r"[\w.@/:-]+")
CLAVE = re.compile(r"[a-z][a-z_]*(?:\.[a-z][a-z0-9_]*){1,3}")
NO_CLAVE = re.compile(r"\.(es|com|net|org|json|pdf|csv|png|jpg|txt|md|xlsx|docx|zip|local|test)$")


def rutas_del_frontend() -> list[tuple[str, list[str]]]:
    """[(ruta, permisos)] de las rutas sin parámetros de app.routes.ts. Permisos vacíos = sin guarda
    de permiso (basta la sesión o es pública)."""
    fichero = RAIZ / "frontend" / "src" / "app" / "app.routes.ts"
    texto = fichero.read_text(encoding="utf-8")
    salida: list[tuple[str, list[str]]] = []
    # Cada ruta es un objeto { path: '...', ... }: se corta por «path:» y se mira hasta el siguiente.
    trozos = re.split(r"(?=\bpath:\s*')", texto)
    for trozo in trozos[1:]:
        ruta = re.match(r"path:\s*'([^']*)'", trozo).group(1)  # type: ignore[union-attr]
        if not ruta or ":" in ruta or "*" in ruta or "redirectTo" in trozo.split("}", 1)[0]:
            continue
        m = re.search(r"permission:\s*(\[[^\]]*\]|'[^']*')", trozo)
        permisos = re.findall(r"'([^']+)'", m.group(1)) if m else []
        salida.append((ruta, permisos))
    return salida


def _playwright(c: Contexto):
    if not c.args.web:
        c.saltar("sin --web: no se prueban las pantallas (p. ej. --web http://localhost:4200)")
    try:
        urllib.request.urlopen(c.args.web, timeout=10).close()
    except urllib.error.HTTPError:
        pass  # responde, aunque sea con un error: la web está ahí
    except OSError as e:
        c.saltar(f"la web de --web ({c.args.web}) no responde: {e}")
    try:
        from playwright.sync_api import sync_playwright  # type: ignore[import-not-found]
    except ImportError:
        c.saltar("falta Playwright para Python (pip install playwright y python -m playwright install chromium)")
    return sync_playwright


def _lanzar(c: Contexto, p):
    """Chromium de Playwright; si no está instalado, el Edge o el Chrome del equipo (en Windows Edge
    siempre está, así no hace falta `playwright install`). AMASON_E2E_NAVEGADOR fija un ejecutable."""
    propio = os.environ.get("AMASON_E2E_NAVEGADOR")
    intentos = [{"executable_path": propio}] if propio else []
    intentos += [{}, {"channel": "msedge"}, {"channel": "chrome"}]
    ultimo: Exception | None = None
    for opciones in intentos:
        try:
            return p.chromium.launch(**opciones)
        except Exception as e:  # noqa: BLE001
            ultimo = e
    c.saltar(f"no se puede abrir ningún navegador ({str(ultimo).splitlines()[0][:150]}); "
             "instala uno con «python -m playwright install chromium»")


class Visor:
    """Un navegador con un contexto limpio por perfil, que apunta lo que pasa en cada pantalla."""

    def __init__(self, c: Contexto, navegador):
        self.c = c
        self.web = c.args.web.rstrip("/")
        self.contexto = navegador.new_context(viewport={"width": 1366, "height": 768}, locale="es-ES")
        servidor = c.args.servidor.rstrip("/")
        self.contexto.add_init_script(
            f"try {{ localStorage.setItem('amason.servidor.manual', {servidor!r}); }} catch (e) {{}}")
        self.pagina = self.contexto.new_page()
        self.errores: list[str] = []
        self.fallos_api: list[str] = []
        self.pagina.on("pageerror", lambda e: self.errores.append(f"JavaScript: {e}"))
        self.pagina.on("console", self._consola)
        self.pagina.on("response", self._respuesta)

    def _consola(self, m) -> None:
        # «Failed to load resource» es el navegador avisando de un 4xx/5xx: los 4xx son respuestas
        # esperadas (sin sesión, sin datos propios) y los 5xx ya se apuntan en _respuesta.
        if m.type == "error" and not m.text.startswith("Failed to load resource"):
            self.errores.append(f"consola: {m.text[:300]}")

    def _respuesta(self, r) -> None:
        if "/api/" in r.url and r.status >= 500:
            self.fallos_api.append(f"{r.status} {r.request.method} {r.url.split('/api/', 1)[1][:120]}")

    def abrir(self, ruta: str) -> tuple[float, str]:
        """Abre /ruta, espera a que deje de pedir datos y devuelve (ms, dirección final)."""
        self.errores.clear()
        self.fallos_api.clear()
        t0 = time.perf_counter()
        self.pagina.goto(f"{self.web}/{ruta}", wait_until="domcontentloaded", timeout=30000)
        try:
            self.pagina.wait_for_load_state("networkidle", timeout=15000)
        except Exception:  # noqa: BLE001 — hay pantallas con sondeo continuo (correo, avisos)
            pass
        ms = (time.perf_counter() - t0) * 1000
        return ms, self.pagina.url

    def texto(self) -> str:
        try:
            return self.pagina.inner_text("body", timeout=5000)
        except Exception:  # noqa: BLE001
            return ""

    def claves_sin_traducir(self) -> list[str]:
        vistas = {w.rstrip(".:") for w in PALABRA.findall(self.texto())}
        claves = {w for w in vistas if CLAVE.fullmatch(w) and not NO_CLAVE.search(w) and w not in PERMISOS}
        return sorted(claves)[:10]

    def captura(self, titulo: str, nombre: str) -> None:
        try:
            self.c.adjuntar(titulo, nombre, self.pagina.screenshot(type="png"))
        except Exception:  # noqa: BLE001
            pass

    def entrar(self, correo: str, clave: str) -> None:
        self.abrir("login")
        self.pagina.fill("#email", correo)
        self.pagina.fill("#password", clave)
        self.pagina.click("button[type=submit]")
        try:
            self.pagina.wait_for_url(lambda u: "/login" not in u, timeout=20000)
        except Exception:  # noqa: BLE001
            self.captura(f"No pudo entrar {correo}", f"login-{correo.split('@')[0]}.png")
            self.c.comprobar(False, f"{correo} no pasa de la pantalla de entrada: {self.texto()[:200]}")

    def cerrar(self) -> None:
        self.contexto.close()


def _revisar(c: Contexto, v: Visor, perfil: str, ruta: str, ms: float, problemas: list[str]) -> None:
    sufijo = f"{perfil.lower()}-{ruta.replace('/', '_') or 'inicio'}.png"
    malos = []
    if v.errores:
        malos.append("; ".join(dict.fromkeys(v.errores))[:400])
    if v.fallos_api:
        malos.append("API con error 5xx: " + "; ".join(dict.fromkeys(v.fallos_api))[:300])
    claves = v.claves_sin_traducir()
    if claves:
        c.aviso(f"/{ruta} ({perfil}): textos sin traducir {', '.join(claves)} (RF-139)")
    if ms > LENTA_MS:
        c.aviso(f"/{ruta} ({perfil}) tarda {ms:.0f} ms en cargar (RNF-03)")
    if malos:
        problemas.append(f"/{ruta} ({perfil}): " + " | ".join(malos))
        v.captura(f"/{ruta} con {perfil} (con errores)", sufijo)
    elif perfil == PERFIL_CAPTURAS:
        v.captura(f"/{ruta} con {perfil}", sufijo)


@escenario("PAN-01", "Pantallas públicas: seguimiento, entrada y escaparate sin sesión", seccion=SECCION,
           requisitos=["RNF-01", "RNF-03", "RF-139", "PI-71"])
def publicas(c: Contexto):
    """Sin sesión se abren la búsqueda de paquete, la entrada, el escaparate del Marketplace y la
    pantalla «Servidor», sin errores; una pantalla con guarda manda a la entrada."""
    sync_playwright = _playwright(c)
    problemas: list[str] = []
    with sync_playwright() as p:
        navegador = _lanzar(c, p)
        try:
            v = Visor(c, navegador)
            for ruta in PUBLICAS:
                with c.paso(f"/{ruta}"):
                    ms, _ = v.abrir(ruta)
                    _revisar(c, v, "SIN_SESION", ruta, ms, problemas)
                    v.captura(f"/{ruta} sin sesión", f"publica-{ruta}.png")
            with c.paso("Una pantalla con guarda manda a la entrada"):
                _, url = v.abrir("pedidos")
                c.comprobar("/login" in url or "/paquete" in url, f"sin sesión /pedidos acaba en {url}")
            with c.paso("Seguimiento con un número inventado"):
                ms, _ = v.abrir("seguimiento/ENV-NOEXISTE-0000")
                _revisar(c, v, "SIN_SESION", "seguimiento", ms, problemas)
            v.cerrar()
        finally:
            navegador.close()
    c.comprobar(not problemas, "pantallas con errores: " + " · ".join(problemas))


@escenario("PAN-02", "Cada perfil recorre sus pantallas sin errores y no ve las ajenas", seccion=SECCION,
           requisitos=["RNF-01", "RNF-03", "RNF-05", "RF-14", "RF-16", "RF-139", "RN-27"], depende=["IDE-01"])
def por_perfil(c: Contexto):
    """Con cada perfil de prueba: entra por la pantalla de entrada, abre todas las pantallas que sus
    permisos le dejan ver y comprueba que las demás no se muestran (redirigen a su inicio)."""
    sync_playwright = _playwright(c)
    rutas = rutas_del_frontend()
    c.comprobar(rutas, "no se han podido leer las rutas de frontend/src/app/app.routes.ts")
    problemas: list[str] = []
    ajenas_visibles: list[str] = []
    perfiles = [p for p in c.sesiones if p != "SUPERADMIN" and f"clave_{p}" in c.compartido]
    with sync_playwright() as p:
        navegador = _lanzar(c, p)
        try:
            for perfil in perfiles:
                s = c.sesiones[perfil]
                propios = set(s.permisos or [])
                v = Visor(c, navegador)
                try:
                    with c.paso(f"{perfil}: entrar"):
                        v.entrar(s.correo, c.compartido[f"clave_{perfil}"])
                    puede = [r for r, perms in rutas if not perms or propios & set(perms)]
                    no_puede = [r for r, perms in rutas if perms and not propios & set(perms)]
                    with c.paso(f"{perfil}: {len(puede)} pantallas permitidas"):
                        for ruta in puede:
                            if ruta in ("login", "servidor", "cambiar-contrasena"):
                                continue
                            ms, _ = v.abrir(ruta)
                            _revisar(c, v, perfil, ruta, ms, problemas)
                    with c.paso(f"{perfil}: {len(no_puede)} pantallas sin permiso"):
                        for ruta in no_puede[:8]:  # una muestra basta: la guarda es la misma
                            _, url = v.abrir(ruta)
                            if url.rstrip("/").endswith("/" + ruta):
                                ajenas_visibles.append(f"/{ruta} ({perfil})")
                                v.captura(f"/{ruta} visible para {perfil} sin permiso",
                                          f"ajena-{perfil.lower()}-{ruta.replace('/', '_')}.png")
                finally:
                    v.cerrar()
                if c.args.entorno == "real":
                    time.sleep(7)  # límite de inicios de sesión por minuto del servidor real
        finally:
            navegador.close()
    if ajenas_visibles:
        c.hallazgo("La interfaz muestra pantallas a perfiles sin el permiso de su guarda: "
                   + ", ".join(ajenas_visibles), ["RNF-05", "RF-16"], "media")
        c.aviso("pantallas sin permiso visibles: " + ", ".join(ajenas_visibles))
    c.comprobar(not problemas, "pantallas con errores: " + " · ".join(problemas))
