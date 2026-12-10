# Genera el Product Backlog de amaSón en PDF (y CSV para importar en una herramienta).
# Uso: python3 build.py <salida.pdf>   (necesita playwright y pypdf)
import os, re, sys, csv, html
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import datos as D

VERSION = "0.1"
FECHA = "10 de diciembre de 2026"
DIR = os.path.dirname(os.path.abspath(__file__))
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(DIR, "backlog.pdf")

PRI = {"P1": "Prioridad 1 · Jefes de departamento", "P2": "Prioridad 2 · Must have", "P3": "Prioridad 3 · Should have", "P4": "Prioridad 4 · Could have"}
PRI_S = {"P1": "P1", "P2": "P2", "P3": "P3", "P4": "P4"}
EST = {"L": "Lista", "P": "Provisional", "B": "Bloqueada"}
EPI = {e[0]: e for e in D.EPICAS}

# Orden global: prioridad y, dentro de cada prioridad, las bloqueadas al final.
items = sorted(enumerate(D.H), key=lambda t: (t[1][1], t[1][6] == "B", t[0]))
HU = []
for n, (_, h) in enumerate(items, 1):
    ep, pr, ti, hi, refs, pis, st, crit, tar = h
    HU.append(dict(id=f"HU-{n:02d}", n=n, ep=ep, pr=pr, ti=ti, hi=hi, refs=refs, pis=pis, st=st, crit=crit, tar=tar,
                   norm=("PI-112" in pis)))

e = html.escape
def chip(cls, t): return f"<span class='chip {cls}'>{t}</span>"
def pis_html(p): return "—" if p.strip() in ("—", "") else e(p)

cnt = {k: sum(1 for h in HU if h["pr"] == k) for k in PRI}
cst = {k: sum(1 for h in HU if h["st"] == k) for k in EST}
nrf = len(set(r for h in HU for r in re.findall(r"RF-\d+", h["refs"])))

def card(h, full):
    s = f"<div class='card {h['st']}'><div class='ch'><span class='hid'>{h['id']}</span><span class='ti'>{e(h['ti'])}</span>"
    s += f"<span class='chips'>{chip('p'+h['pr'], PRI_S[h['pr']])}{chip('s'+h['st'], EST[h['st']])}{chip('ep', h['ep'])}"
    if h["norm"]: s += chip("norm", "Validación normativa")
    s += "</span></div>"
    s += f"<div class='hi'>{e(h['hi'])}</div>"
    s += f"<div class='rr'><span><b>Requisitos:</b> {e(h['refs'])}</span><span><b>PI:</b> <span class='pi'>{pis_html(h['pis'])}</span></span></div>"
    s += "<div class='lab'>Criterios de aceptación</div><ul>" + "".join(f"<li>{e(c)}</li>" for c in h["crit"]) + "</ul>"
    if full and h["tar"]:
        s += "<div class='lab'>Tareas</div><ul class='tk'>" + "".join(f"<li>{e(t)}</li>" for t in h["tar"]) + "</ul>"
    return s + "</div>"

SECS = []
body = []
def h2(num, t):
    SECS.append((num, t)); body.append(f"<h2 id='s{num}'><span class='num'>{num}</span>{t}</h2>")
def P(t): body.append(f"<p>{t}</p>")

# 1 Resumen
h2(1, "Resumen")
P(f"Este documento es el <b>Product Backlog inicial</b> de la renovación del sistema de información de amaSón, preparado para que el Scrum Master organice el reparto de trabajo con los Developers. Se ha construido a partir del documento de requisitos vigente (<b>v0.3 consolidada</b>) y cubre los {nrf} requisitos funcionales activos en {len(HU)} historias de usuario agrupadas en {len(D.EPICAS)} épicas.")
P("El orden atiende a la petición de los jefes de departamento: <b>primero el correo interno y la mensajería, y el panel donde el cliente ve su pedido</b>, junto con lo mínimo que necesitan para funcionar (base técnica, acceso y permisos). Después viene el resto del <i>Must have</i> de la priorización provisional del documento de requisitos (§11), y a continuación el <i>Should have</i> y el <i>Could have</i>.")
body.append("<div class='kpis'>" + "".join(f"<div class='kpi'><div class='kv'>{v}</div><div class='kl'>{l}</div></div>" for v, l in [
    (cnt["P1"], "Prioridad 1"), (cnt["P2"], "Prioridad 2"), (cnt["P3"], "Prioridad 3"), (cnt["P4"], "Prioridad 4"),
    (cst["L"]+cst["P"], "Se pueden empezar"), (cst["B"], "Bloqueadas por PI")]) + "</div>")
P("Las estimaciones se han dejado en blanco a propósito: las ponen los Developers en el refinamiento o la planificación del Sprint.")

# 2 Avisos
h2(2, "Antes de empezar: avisos")
P("Conforme a las reglas del proyecto, se señalan los puntos que dependen de decisiones aún abiertas o que conviene confirmar antes del primer Sprint.")
av = [
 ("Correo interno sin decidir la tecnología.", "El buzón de correo corporativo (RF-93, RF-95) depende de <span class='pi'>PI-86</span>: si el correo se construye, se integra con un proveedor o se simula. Mientras no haya respuesta, la prioridad 1 arranca por la <b>mensajería interna dentro de la aplicación</b> (RF-100), que no depende de esa decisión. Las historias de buzón y cuentas de correo quedan bloqueadas."),
 ("Estados del pedido sin definir.", "El panel del cliente muestra estados que aún no están acordados (<span class='pi'>PI-12</span>), ni si un pedido puede tener varios paquetes (<span class='pi'>PI-13</span>) ni cómo se distingue de un envío particular (<span class='pi'>PI-14</span>). Se avanza con una lista de estados <b>provisional</b>, marcada como tal, para sustituirla cuando se responda."),
 ("Consulta sin registro bloqueada.", "RF-26 incluye a clientes no registrados, pero qué pueden ver y cómo se les verifica está pendiente (<span class='pi'>PI-70</span>, <span class='pi'>PI-71</span>). La prioridad 1 cubre al cliente registrado."),
 ("Prioridad pendiente de validar.", "El documento de requisitos indica que la priorización es provisional y debe acordarse con gestión (Enrique), logística (Fran) y los Developers (<span class='pi'>PI-80</span>). La petición de los jefes encaja con el <i>Must have</i>, pero gestión había declarado como prioridad el <b>correo externo con filtros y antispam</b>; aquí queda en prioridad 2. Conviene confirmar si debe subir."),
 ("Base de datos.", "La subcontrata entrega el diseño hasta la normalización, sin script SQL. El equipo implementa el esquema a partir de ese diseño; la historia HU-02 recoge solo la parte que necesita la prioridad 1."),
 ("Propuestas no aprobadas.", "RF-136, RF-137 y RF-138 no entran en el backlog comprometido (véase apartado 10)."),
]
body.append("<div class='avisos'>" + "".join(f"<div class='av'><div class='avn'>{i}</div><div><b>{a}</b> {b}</div></div>" for i, (a, b) in enumerate(av, 1)) + "</div>")

# 3 Cómo leer
h2(3, "Cómo leer este backlog")
body.append("<table class='ctl'><tr><th style='width:34mm'>Campo</th><th>Significado</th></tr>"
 "<tr><td><b>Prioridad</b></td><td><b>P1</b> petición de los jefes de departamento · <b>P2</b> resto del <i>Must have</i> · <b>P3</b> <i>Should have</i> · <b>P4</b> <i>Could have</i>.</td></tr>"
 f"<tr><td>{chip('sL','Lista')}</td><td>Sin cuestiones abiertas que impidan empezar.</td></tr>"
 f"<tr><td>{chip('sP','Provisional')}</td><td>Hay un PI parcial o pendiente; se puede avanzar con una solución provisional marcada como tal y ajustarla cuando se responda.</td></tr>"
 f"<tr><td>{chip('sB','Bloqueada')}</td><td>No conviene planificarla hasta que se responda el PI indicado.</td></tr>"
 f"<tr><td>{chip('norm','Validación normativa')}</td><td>Toca DNI, auditoría o seguimiento de trabajadores, RR. HH., devoluciones o facturación: validar con el responsable competente antes de desarrollar (PI-112).</td></tr>"
 "<tr><td><b>Requisitos</b></td><td>Identificadores activos del documento v0.3 (RF, RN, RNF) que cubre la historia.</td></tr>"
 "<tr><td><b>Est.</b></td><td>Estimación en puntos; la completan los Developers.</td></tr></table>")

# 4 Épicas
h2(4, "Épicas")
rows = ""
for eid, nom, desc in D.EPICAS:
    hs = [h for h in HU if h["ep"] == eid]
    prs = sorted(set(h["pr"] for h in hs))
    rows += f"<tr><td class='hid'>{eid}</td><td><b>{e(nom)}</b><div class='small'>{e(desc)}</div></td><td>{' '.join(chip('p'+p, p) for p in prs)}</td><td class='c'>{len(hs)}</td><td class='c'>{sum(1 for h in hs if h['st']=='B')}</td></tr>"
body.append(f"<table class='ctl'><tr><th style='width:11mm'>ID</th><th>Épica</th><th style='width:24mm'>Prioridad</th><th style='width:15mm' class='c'>Hist.</th><th style='width:17mm' class='c'>Bloq.</th></tr>{rows}</table>")

# 5 Backlog ordenado
h2(5, "Backlog ordenado")
P("Orden de arriba abajo. Dentro de cada prioridad, las historias bloqueadas van al final.")
rows = ""; last = None
for h in HU:
    if h["pr"] != last:
        rows += f"<tr class='grp'><td colspan='7'>{PRI[h['pr']]}</td></tr>"; last = h["pr"]
    rows += (f"<tr><td class='c'>{h['n']}</td><td class='hid'>{h['id']}</td><td>{e(h['ti'])}</td><td>{h['ep']}</td>"
             f"<td>{chip('s'+h['st'], EST[h['st']])}</td><td class='small pi'>{pis_html(h['pis'])}</td><td class='est'></td></tr>")
body.append(f"<table class='ctl bl'><thead><tr><th style='width:8mm' class='c'>Nº</th><th style='width:13mm'>ID</th><th>Historia</th><th style='width:10mm'>Épica</th><th style='width:20mm'>Estado</th><th style='width:34mm'>PI</th><th style='width:11mm'>Est.</th></tr></thead>{rows}</table>")

# 6 Prioridad 1
h2(6, "Prioridad 1 en detalle")
P("Historias pedidas por los jefes de departamento y las que necesitan para funcionar, con criterios de aceptación y una primera división en tareas que el equipo puede ajustar.")
p1 = [h for h in HU if h["pr"] == "P1"]
def ids(cond): return ", ".join(h["id"] for h in p1 if cond(h))
body.append("<div class='lab2'>Frentes de trabajo propuestos para el reparto</div>")
body.append("<table class='ctl'><tr><th style='width:42mm'>Frente</th><th>Historias</th><th style='width:58mm'>Comentario</th></tr>"
 f"<tr><td><b>A · Base y acceso</b></td><td>{ids(lambda h: h['ep'] in ('E0','E1'))}</td><td class='small'>Arranca primero: los otros dos frentes dependen de él.</td></tr>"
 f"<tr><td><b>B · Mensajería interna</b></td><td>{ids(lambda h: h['ep']=='E2' and h['st']!='B')}</td><td class='small'>Puede empezar en paralelo con usuarios de prueba.</td></tr>"
 f"<tr><td><b>C · Panel del cliente</b></td><td>{ids(lambda h: h['ep']=='E3' and h['st']!='B')}</td><td class='small'>Con estados provisionales hasta PI-12.</td></tr>"
 f"<tr><td><b>En espera de PI</b></td><td>{ids(lambda h: h['st']=='B')}</td><td class='small'>Se planifican cuando se respondan PI-86, PI-87, PI-70 y PI-71.</td></tr></table>")
body.append("<div class='note'><b>Objetivo de Sprint sugerido:</b> «Un trabajador puede escribir a un compañero desde la aplicación y un cliente registrado puede ver sus pedidos y su estado, con datos ficticios». Es una propuesta; el objetivo y el alcance los fija el Scrum Team en la planificación según su capacidad.</div>")
for h in p1: body.append(card(h, True))

# 7 Resto
h2(7, "Resto del backlog por épica")
for eid, nom, _ in D.EPICAS:
    hs = [h for h in HU if h["ep"] == eid and h["pr"] != "P1"]
    if not hs: continue
    body.append(f"<h3>{eid} · {e(nom)}</h3>")
    for h in hs: body.append(card(h, False))

# 8 PI
h2(8, "Cuestiones a cerrar con el cliente")
P("PI que bloquean o condicionan las primeras prioridades, en orden de urgencia. El área que responde es una propuesta.")
rows = "".join(f"<tr><td class='pi'><b>{a}</b></td><td>{e(b)}</td><td class='small'>{e(c)}</td><td class='small'>{e(d)}</td></tr>" for a, b, c, d in D.PI_CLAVE)
body.append(f"<table class='ctl'><tr><th style='width:15mm'>PI</th><th>Cuestión</th><th style='width:32mm'>Responde</th><th style='width:52mm'>Impacto</th></tr>{rows}</table>")

# 9 DoD
h2(9, "Definición de Hecho propuesta")
P("Propuesta a partir de los requisitos no funcionales; el Scrum Team la acuerda y la completa cuando se respondan los criterios de aceptación del cliente (PI-83).")
body.append("<ul>" + "".join(f"<li>{e(x)}</li>" for x in D.DOD) + "</ul>")

# 10 Fuera
h2(10, "Fuera del backlog comprometido")
rows = "".join(f"<tr><td class='hid'>{a}</td><td>{e(b)}</td><td class='small'>{e(c)}</td></tr>" for a, b, c in D.FUERA)
body.append(f"<table class='ctl'><tr><th style='width:16mm'>ID</th><th>Elemento</th><th style='width:80mm'>Motivo</th></tr>{rows}</table>")

# 11 Trazabilidad
h2(11, "Trazabilidad requisito → historia")
mp = {}
for h in HU:
    for r in re.findall(r"RF-\d+", h["refs"]): mp.setdefault(r, []).append(h["id"])
rfs = sorted(mp, key=lambda r: int(r[3:]))
half = (len(rfs) + 1) // 2
def tt(lst): return "<table class='ctl tr'><tr><th style='width:16mm'>RF</th><th>Historias</th></tr>" + "".join(f"<tr><td class='hid'>{r}</td><td>{', '.join(mp[r])}</td></tr>" for r in lst) + "</table>"
body.append(f"<div class='two'>{tt(rfs[:half])}{tt(rfs[half:])}</div>")
P("RF-136, RF-137 y RF-138 no tienen historia por ser propuestas sin aprobar.")

CSS = open(os.path.join(DIR, "estilo.css")).read()

def toc(pages):
    t = "<h2 class='tt'>Índice</h2><div class='toc'>"
    for num, ti in SECS:
        t += f"<div class='l1'><span>{num}. {ti}</span><span>{pages.get(num, '')}</span></div>"
    return t + "</div>"

def doc(pages):
    return f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><style>{CSS}</style></head><body>{toc(pages)}<div class='pb'></div>{''.join(body)}</body></html>"

COVER = f"""<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><style>{open(os.path.join(DIR,'portada.css')).read()}</style></head><body><div class="page">
<div class="top"><div class="logo"><i></i>amaSón</div></div><div class="rule"></div>
<div class="title"><div class="over">Scrum · Product Backlog</div><h1>Product Backlog<br>inicial</h1>
<div class="sub">Épicas, historias de usuario y orden de prioridad para comenzar el reparto de trabajo del equipo.</div><div class="bar"></div></div>
<table class="meta"><tr><td>Referencia</td><td>AMS-PB</td></tr><tr><td>Versión</td><td>{VERSION}</td></tr><tr><td>Fecha</td><td>{FECHA}</td></tr>
<tr><td>Destinatario</td><td>Scrum Master y Developers</td></tr><tr><td>Base</td><td>Documento maestro de requisitos v0.3 consolidada</td></tr>
<tr><td>Prioridad 1</td><td>Correo interno y panel del cliente para ver su pedido, a petición de los jefes de departamento</td></tr></table>
<div class="band"><span><span class="acc"></span><b>amaSón</b> · Renovación del sistema de información</span><span>AMS-PB · v{VERSION}</span></div></div></body></html>"""

def render(pages):
    open(os.path.join(DIR, "backlog.html"), "w").write(doc(pages))
    open(os.path.join(DIR, "portada.html"), "w").write(COVER)
    import subprocess
    subprocess.run(['node', os.path.join(DIR, 'render_backlog.js'), DIR, VERSION], check=True)
    import pypdf
    w = pypdf.PdfWriter()
    for f in ("_portada.pdf", "_cuerpo.pdf"): w.append(os.path.join(DIR, f))
    w.write(OUT)

# Dos pasadas para numerar el índice (la numeración del pie empieza tras la portada).
render({})
import pypdf
r = pypdf.PdfReader(os.path.join(DIR, "_cuerpo.pdf"))
pages = {}
for i, pgo in enumerate(r.pages):
    tx = re.sub(r"\s+", " ", pgo.extract_text() or "")
    for num, ti in SECS:
        if num not in pages and i > 0 and re.search(rf"(^|\s){num}\s*{re.escape(ti[:18])}", tx):
            pages[num] = i + 1
render(pages)
print("páginas índice:", pages)

with open(os.path.join(os.path.dirname(OUT), "amaSon_backlog_v" + VERSION + ".csv"), "w", newline="", encoding="utf-8-sig") as f:
    w = csv.writer(f, delimiter=";")
    w.writerow(["Orden", "ID", "Épica", "Prioridad", "Estado", "Título", "Historia", "Requisitos", "PI", "Validación normativa", "Criterios de aceptación", "Tareas", "Estimación"])
    for h in HU:
        w.writerow([h["n"], h["id"], f"{h['ep']} {EPI[h['ep']][1]}", h["pr"], EST[h["st"]], h["ti"], h["hi"], h["refs"], h["pis"],
                    "Sí" if h["norm"] else "", " | ".join(h["crit"]), " | ".join(h["tar"] or []), ""])
