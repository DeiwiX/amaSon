"""Sección 11 · Protocolos de red (RNF-17, RF-141, ADR-0013, ADR-0017; PI-117, PI-118).

SMTP de envío, POP3 e IMAP del buzón, SFTP de la gestión documental, canal de eventos (WebSocket) y
consola Telnet de diagnóstico, contra los puertos del servidor (opciones --puerto-*). El servidor usa
su propio certificado en la red local, así que aquí no se valida la cadena del certificado: se
comprueba que el canal cifra y que sin cifrar no se aceptan contraseñas.

SFTP necesita `asyncssh` (`pip install asyncssh`); si no está, el escenario se salta con aviso.
"""

from __future__ import annotations

import base64
import imaplib
import os
import poplib
import smtplib
import socket
import ssl
import time
import urllib.parse
from email.message import EmailMessage

from bateria.datos import CSV_PRUEBA
from bateria.nucleo import Contexto, escenario

SECCION = "11 · Protocolos de red"


def _host(c: Contexto) -> str:
    return urllib.parse.urlparse(c.args.servidor).hostname or "127.0.0.1"


def _tls() -> ssl.SSLContext:
    contexto = ssl.create_default_context()
    contexto.check_hostname = False
    contexto.verify_mode = ssl.CERT_NONE  # certificado propio del servidor en la red local (ADR-0016)
    return contexto


def _abierto(host: str, puerto: int) -> bool:
    try:
        with socket.create_connection((host, puerto), timeout=3):
            return True
    except OSError:
        return False


def _local(c: Contexto) -> bool:
    """Desde el propio equipo el servidor admite la contraseña sin cifrar: no sale del equipo
    (ADR-0013). La comprobación de «sin cifrar no entra» solo tiene sentido desde otro equipo."""
    return _host(c) in ("127.0.0.1", "::1", "localhost")


def _sin_certificado(c: Contexto, ofrece_tls: bool, que: str) -> bool:
    """Devuelve True si hay que seguir sin cifrar. Sin certificado (`AMASON_BUZON_CERTIFICADO`) el
    servidor no ofrece STARTTLS y solo escucha en el propio equipo (ADR-0013): se acepta con aviso si
    se prueba contra 127.0.0.1; contra otra dirección es un fallo (la contraseña viajaría en claro)."""
    if ofrece_tls:
        return False
    if _local(c):
        c.aviso(f"{que} sin STARTTLS: el servidor no tiene certificado y solo atiende en este equipo "
                "sin cifrar (ADR-0013). Para usarlo desde otros equipos hace falta "
                "AMASON_BUZON_CERTIFICADO y AMASON_BUZON_CLAVE_TLS")
        return True
    c.comprobar(False, f"{que} no ofrece STARTTLS en {_host(c)}: la contraseña viajaría sin cifrar (RNF-05)")
    return False


def _necesita(c: Contexto, puerto: int, que: str) -> None:
    if not _abierto(_host(c), puerto):
        c.saltar(f"{que}: el puerto {puerto} de {_host(c)} no responde (¿desactivado o cortafuegos?)")


@escenario("PRO-01", "SMTP de envío: cifrado obligatorio y solo para rangos superiores", seccion=SECCION,
           escritura=True, irreversible=True, modulos=["correo"], requisitos=["RNF-17", "RF-93", "ADR-0017"],
           depende=["IDE-01"])
def smtp(c: Contexto):
    """Sin STARTTLS no se acepta la contraseña. El jefe de departamento entra por STARTTLS y envía un
    correo a Ventas, que lo ve en la aplicación. Un empleado de ventas no puede enviar por SMTP."""
    _necesita(c, c.args.puerto_smtp, "SMTP")
    host, puerto = _host(c), c.args.puerto_smtp
    jefe, ventas = c.sesion("JEFE_DEPTO"), c.sesion("VENTAS")
    with c.paso("Sin cifrar no se puede autenticar (solo se comprueba desde otro equipo)"):
        with smtplib.SMTP(host, puerto, timeout=15) as s:
            s.ehlo("e2e.amason")
            plano = _sin_certificado(c, s.has_extn("starttls"), "SMTP")
            if not plano and not _local(c):
                try:
                    s.login(jefe.correo, c.compartido["clave_JEFE_DEPTO"])
                    c.comprobar(False, "acepta la contraseña sin cifrar")
                except smtplib.SMTPException:
                    pass
    asunto = c.nombre("Enviado por SMTP")
    with c.paso("El jefe envía (por STARTTLS si hay certificado)"):
        with smtplib.SMTP(host, puerto, timeout=15) as s:
            if not plano:
                s.starttls(context=_tls())
            s.login(jefe.correo, c.compartido["clave_JEFE_DEPTO"])
            m = EmailMessage()
            m["From"], m["To"], m["Subject"] = jefe.correo, ventas.correo, asunto
            m.set_content("Correo de prueba enviado desde un programa de correo (ficticio).")
            s.send_message(m)
    with c.paso("Ventas lo recibe en la aplicación"):
        fin = time.monotonic() + 15
        while True:
            r = c.esperar(ventas.get("/correo/mensajes", carpeta="entrada", buscar=asunto), 200)
            if any(x.get("asunto") == asunto for x in r.datos):
                break
            c.comprobar(time.monotonic() < fin, "el correo enviado por SMTP no llega al buzón")
            time.sleep(1)
    with c.paso("Ventas no envía por SMTP"):
        with smtplib.SMTP(host, puerto, timeout=15) as s:
            if not plano:
                s.starttls(context=_tls())
            try:
                s.login(ventas.correo, c.compartido["clave_VENTAS"])
                s.sendmail(ventas.correo, [jefe.correo], f"Subject: {asunto} (no)\r\n\r\nNo.")
                c.comprobar(False, "un empleado de ventas puede enviar por SMTP (correo.programa_enviar)")
            except smtplib.SMTPException:
                pass


@escenario("PRO-02", "POP3: el trabajador descarga su buzón por un canal cifrado", seccion=SECCION,
           modulos=["correo"], requisitos=["RNF-17", "RF-93"], depende=["IDE-01"])
def pop3(c: Contexto):
    """Sin STLS no se acepta la contraseña; tras STLS, Contabilidad entra y lista su buzón."""
    _necesita(c, c.args.puerto_pop3, "POP3")
    cont = c.sesion("CONTABILIDAD")
    plano = False
    with c.paso("Sin cifrar → rechazo (solo se comprueba desde otro equipo)"):
        p = poplib.POP3(_host(c), c.args.puerto_pop3, timeout=15)
        try:
            plano = _sin_certificado(c, "STLS" in p.capa(), "POP3")
            if not plano and not _local(c):
                p.user(cont.correo)
                p.pass_(c.compartido["clave_CONTABILIDAD"])
                c.comprobar(False, "acepta la contraseña sin cifrar")
        except poplib.error_proto:
            pass
        finally:
            p.close()
    with c.paso("Cifrar (si hay certificado), entrar y listar"):
        p = poplib.POP3(_host(c), c.args.puerto_pop3, timeout=15)
        try:
            if not plano:
                p.stls(context=_tls())
            p.user(cont.correo)
            p.pass_(c.compartido["clave_CONTABILIDAD"])
            numero, _ = p.stat()
            c.comprobar(numero >= 0, "STAT no responde")
        finally:
            p.quit()


@escenario("PRO-03", "IMAP: carpetas del buzón por un canal cifrado", seccion=SECCION, modulos=["correo"],
           requisitos=["RNF-17", "RF-93"], depende=["IDE-01"])
def imap(c: Contexto):
    """Tras STARTTLS, Almacén entra, ve sus carpetas (entrada, enviados...) y busca en la entrada."""
    _necesita(c, c.args.puerto_imap, "IMAP")
    alm = c.sesion("ALMACEN")
    with c.paso("Cifrar (si hay certificado), entrar, carpetas y búsqueda"):
        m = imaplib.IMAP4(_host(c), c.args.puerto_imap, timeout=15)
        try:
            if not _sin_certificado(c, "STARTTLS" in m.capabilities, "IMAP"):
                m.starttls(ssl_context=_tls())
            m.login(alm.correo, c.compartido["clave_ALMACEN"])
            _, carpetas = m.list()
            c.comprobar(carpetas and any(b"INBOX" in x.upper() for x in carpetas if x), f"carpetas: {carpetas}")
            m.select("INBOX", readonly=True)
            estado, _ = m.search(None, "ALL")
            c.igual(estado, "OK", "SEARCH")
        finally:
            try:
                m.logout()
            except Exception:  # noqa: BLE001
                pass


@escenario("PRO-04", "SFTP: subir y bajar documentos con los mismos permisos", seccion=SECCION, escritura=True,
           modulos=["docs"], requisitos=["RF-141", "RNF-17", "RF-16", "RN-24", "RF-106"], depende=["DOC-01"])
def sftp(c: Contexto):
    """Ventas entra por SFTP con su cuenta, ve la carpeta de su departamento, sube un fichero y lo ve
    en la aplicación; Compras no ve la carpeta de Ventas.

    Usa `asyncssh` (`pip install asyncssh`): el servidor (russh) solo ofrece el cifrado
    chacha20-poly1305, que `paramiko` no tiene."""
    _necesita(c, c.args.puerto_sftp, "SFTP")
    try:
        import asyncio

        import asyncssh  # type: ignore[import-not-found]
    except ImportError:
        c.saltar("falta asyncssh para SFTP (pip install asyncssh)")
    ventas, car = c.sesion("VENTAS"), c.compartido["carpeta"]
    host, puerto = _host(c), c.args.puerto_sftp

    async def sesion_sftp(correo: str, clave: str, accion):
        # known_hosts=None: huella del servidor propio de la red local, no se fija aquí (ADR-0016)
        async with asyncssh.connect(host, puerto, username=correo, password=clave, known_hosts=None,
                                    client_keys=None, agent_path=None) as con:
            async with con.start_sftp_client() as s:
                return await accion(s)

    async def buscar_y_subir(s):
        raiz = await s.listdir(".")
        if car["nombre"] in raiz:
            ruta = car["nombre"]
        else:
            ruta = None
            for d in raiz:
                if d in (".", ".."):
                    continue
                try:
                    if car["nombre"] in await s.listdir(d):
                        ruta = f"{d}/{car['nombre']}"
                        break
                except asyncssh.SFTPError:
                    continue
        if ruta:
            async with s.open(f"{ruta}/subido-por-sftp.csv", "wb") as f:
                await f.write(CSV_PRUEBA)
            async with s.open(f"{ruta}/subido-por-sftp.csv", "rb") as f:
                return ruta, raiz, await f.read()
        return None, raiz, b""

    async def listar_todo(s):
        vistos = list(await s.listdir("."))
        for d in list(vistos):
            if d not in (".", ".."):
                try:
                    vistos += await s.listdir(d)
                except asyncssh.SFTPError:
                    pass
        return vistos

    with c.paso("Ventas entra, encuentra su carpeta, sube y vuelve a bajar un fichero"):
        ruta, raiz, bajado = asyncio.run(sesion_sftp(ventas.correo, c.compartido["clave_VENTAS"], buscar_y_subir))
        c.comprobar(ruta, f"no se ve la carpeta {car['nombre']} en {raiz}")
        c.igual(bajado, CSV_PRUEBA, "contenido bajado por SFTP")
    with c.paso("Se ve en la aplicación"):
        r = c.esperar(ventas.get("/docs/documentos", carpeta_id=car["id"]), 200)
        c.comprobar(any(x.get("nombre") == "subido-por-sftp.csv" for x in r.datos), "el fichero no aparece")
    with c.paso("Compras no ve la carpeta de Ventas"):
        vistos = asyncio.run(sesion_sftp(c.sesion("COMPRAS").correo, c.compartido["clave_COMPRAS"], listar_todo))
        c.comprobar(car["nombre"] not in vistos, "Compras ve la carpeta de Ventas por SFTP")
    with c.paso("Con una contraseña mala no entra"):
        try:
            asyncio.run(sesion_sftp(ventas.correo, "no-es-la-clave", listar_todo))
            c.comprobar(False, "SFTP acepta una contraseña equivocada")
        except asyncssh.PermissionDenied:
            pass


@escenario("PRO-05", "Canal de eventos en tiempo real (WebSocket)", seccion=SECCION, requisitos=["RNF-17", "RF-55"],
           depende=["IDE-01"])
def websocket(c: Contexto):
    """Sin sesión el canal no se abre; con el token del repartidor (subprotocolo `amason.token.<token>`)
    responde 101 Switching Protocols."""
    p = urllib.parse.urlparse(c.args.servidor)
    host, puerto = p.hostname or "127.0.0.1", p.port or (443 if p.scheme == "https" else 80)

    def abrir(token: str | None) -> str:
        clave = base64.b64encode(os.urandom(16)).decode()
        lineas = ["GET /api/v1/eventos HTTP/1.1", f"Host: {host}:{puerto}", "Upgrade: websocket",
                  "Connection: Upgrade", f"Sec-WebSocket-Key: {clave}", "Sec-WebSocket-Version: 13"]
        if token:
            lineas.append(f"Sec-WebSocket-Protocol: amason, amason.token.{token}")
        with socket.create_connection((host, puerto), timeout=10) as s:
            if p.scheme == "https":
                s = _tls().wrap_socket(s, server_hostname=host)
            s.sendall(("\r\n".join(lineas) + "\r\n\r\n").encode())
            return s.recv(4096).decode("latin-1").split("\r\n")[0]
    with c.paso("Sin sesión → 401"):
        c.comprobar(" 401" in abrir(None), "el canal se abre sin sesión")
    with c.paso("Con el token del repartidor → 101"):
        primera = abrir(c.sesion("REPARTIDOR").token)
        c.comprobar(" 101" in primera, f"no se abre el canal: {primera}")


@escenario("PRO-06", "Consola Telnet de diagnóstico, solo lectura y solo en el propio equipo", seccion=SECCION,
           requisitos=["RNF-17", "PI-118"])
def telnet(c: Contexto):
    """En el equipo del servidor, la consola responde a «ayuda» sin pedir contraseña y sin enseñar datos
    de negocio. Desde otro equipo no debe responder."""
    host = _host(c)
    local = host in ("127.0.0.1", "localhost", "::1")
    if not local:
        with c.paso("Desde otro equipo no responde"):
            c.comprobar(not _abierto(host, c.args.puerto_telnet), "la consola Telnet responde desde la red")
        return
    _necesita(c, c.args.puerto_telnet, "Telnet (AMASON_CONSOLA_TELNET)")
    with c.paso("ayuda"):
        with socket.create_connection((host, c.args.puerto_telnet), timeout=5) as s:
            s.settimeout(3)
            time.sleep(0.5)
            try:
                s.recv(4096)
            except socket.timeout:
                pass
            s.sendall(b"ayuda\r\n")
            time.sleep(0.5)
            texto = s.recv(8192).decode("utf-8", "replace").lower()
            c.comprobar(texto.strip(), "la consola no responde a «ayuda»")
            c.comprobar("@" not in texto, "la consola enseña direcciones de correo")
