# Genera el Product Backlog de amaSón en PDF (y CSV para importar en una herramienta).
# Uso: python3 build.py <salida.pdf>   (necesita playwright y pypdf)
import os, re, sys, csv, html
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import datos as D

VERSION = "0.3"
FECHA = "14 de diciembre de 2026"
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
P(f"Este documento es el <b>Product Backlog</b> de la renovación del sistema de información de amaSón, preparado para que el Scrum Master organice el reparto de trabajo con los Developers. Se ha construido a partir del documento de requisitos vigente (<b>v0.4</b>, que incorpora las respuestas a los pendientes de investigación) y cubre los {nrf} requisitos funcionales activos en {len(HU)} historias de usuario agrupadas en {len(D.EPICAS)} épicas.")
P("El orden atiende a la petición de los jefes de departamento: <b>primero el correo interno (que es también la mensajería interna) y el panel donde el cliente ve su pedido</b>, junto con lo mínimo que necesitan para funcionar (base técnica, acceso y permisos). Después viene el resto del <i>Must have</i> de la priorización provisional del documento de requisitos (§11), y a continuación el <i>Should have</i> y el <i>Could have</i>.")
body.append("<div class='kpis'>" + "".join(f"<div class='kpi'><div class='kv'>{v}</div><div class='kl'>{l}</div></div>" for v, l in [
    (cnt["P1"], "Prioridad 1"), (cnt["P2"], "Prioridad 2"), (cnt["P3"], "Prioridad 3"), (cnt["P4"], "Prioridad 4"),
    (cst["L"]+cst["P"], "Se pueden empezar"), (cst["B"], "Bloqueadas por PI")]) + "</div>")
P("Las estimaciones se han dejado en blanco a propósito: las ponen los Developers en el refinamiento o la planificación del Sprint.")

# 2 Avisos
h2(2, "Antes de empezar: avisos")
P("Conforme a las reglas del proyecto, se señalan los puntos que dependen de decisiones aún abiertas o que conviene confirmar antes del primer Sprint.")
av = [
 ("Qué cambia respecto a la v0.2.", "El 14 de diciembre el Product Owner pide que todos los textos e imágenes de la aplicación se guarden en la base de datos y se puedan cambiar sin tocar el código (RF-139, RF-140, RN-27), y amplía el manual con capturas (RNF-10). Se añaden dos historias: la base de contenidos en P1, porque condiciona todas las pantallas, y el editor en P2; la Definition of Done exige claves en lugar de textos escritos en el código. El mismo día se resuelven <span class='pi'>PI-115</span> (editan administrador y superadministrador) y <span class='pi'>PI-116</span> (alcance), así que las dos historias están listas. Al insertar historias cambian los números HU posteriores."),
 ("Qué cambia respecto a la v0.1.", "Con las respuestas de la v0.4 se han desbloqueado el correo interno y sus cuentas (<span class='pi'>PI-86</span>, <span class='pi'>PI-87</span>, <span class='pi'>PI-90</span>), el correo externo (<span class='pi'>PI-88</span>, <span class='pi'>PI-89</span>), la consulta sin registro (<span class='pi'>PI-70</span>, <span class='pi'>PI-71</span>), los estados del pedido (<span class='pi'>PI-12</span> a <span class='pi'>PI-14</span>), almacén, rutas y fecha estimada. Las cinco historias de mensajería y buzón se han fundido en cuatro de correo interno, porque no hay un sistema de mensajes aparte (RF-100)."),
 ("El correo se simula.", "Para la entrega el correo interno y externo funciona dentro de la aplicación, sin servidor de correo real (<span class='pi'>PI-86</span>). Los avisos al cliente y al repartidor salen del propio sistema (<span class='pi'>PI-77</span>)."),
 ("Propuestas delegadas.", "Lo que se contestó con «defínelo tú» (<span class='pi'>PI-32</span>, <span class='pi'>PI-97</span>, <span class='pi'>PI-99</span>, <span class='pi'>PI-101</span> a <span class='pi'>PI-104</span>, <span class='pi'>PI-106</span>, <span class='pi'>PI-108</span>) se usa como propuesta provisional del equipo; esas historias van como <i>Provisional</i> y conviene que el cliente las revise en la Sprint Review."),
 ("Validación legal pendiente.", "<span class='pi'>PI-112</span> sigue Parcial. El plazo de devolución de 3 días (RN-09) choca con el desistimiento de 14 días de los consumidores, y el DNI y los datos de RR. HH. necesitan validación. Por eso siguen bloqueadas la entrega con DNI, el control del plazo de devolución, el pago antes de la recogida y RR. HH."),
 ("Respuestas que aún dicen «en debate».", "<span class='pi'>PI-72</span> (web, móvil o escritorio) y <span class='pi'>PI-110</span> (precisión de la simulación) están marcados como resueltos, pero la respuesta dice que siguen en debate. Se tratan como abiertos. Sin respuesta quedan <span class='pi'>PI-11</span>, <span class='pi'>PI-34</span>, <span class='pi'>PI-58</span>, <span class='pi'>PI-67</span>, <span class='pi'>PI-80</span> y <span class='pi'>PI-94</span>."),
 ("Flota y repartidores.", "Hay 15 repartidores (<span class='pi'>PI-27</span>) y 10 furgonetas: no todos pueden tener vehículo a la vez, así que la asignación es por jornada o turno. PI-33 habla de GPS del móvil, pero el alcance sigue siendo solo simulación (RF-40, RF-48)."),
 ("Prioridad pendiente de validar.", "La priorización sigue siendo provisional hasta acordar el MVP (<span class='pi'>PI-80</span>). Gestión había pedido el <b>correo externo con filtros</b>; queda en prioridad 2 y ya está listo para empezar si se decide subirlo."),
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
 "<tr><td><b>Requisitos</b></td><td>Identificadores activos del documento v0.4 (RF, RN, RNF) que cubre la historia.</td></tr>"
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
 f"<tr><td><b>B · Correo interno</b></td><td>{ids(lambda h: h['ep']=='E2' and h['st']!='B')}</td><td class='small'>Puede empezar en paralelo con usuarios de prueba.</td></tr>"
 f"<tr><td><b>C · Panel del cliente</b></td><td>{ids(lambda h: h['ep']=='E3' and h['st']!='B')}</td><td class='small'>Con los estados acordados en PI-12.</td></tr>"
 "</table>")
body.append("<div class='note'><b>Objetivo de Sprint sugerido:</b> «Un trabajador puede enviar un correo interno a un compañero desde la aplicación y un cliente registrado puede ver sus pedidos y su estado, con datos ficticios». Es una propuesta; el objetivo y el alcance los fija el Scrum Team en la planificación según su capacidad.</div>")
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
P("PI que siguen abiertos (Pendiente, Parcial o «en debate») y condicionan el backlog, en orden de urgencia. El área que responde es una propuesta.")
rows = "".join(f"<tr><td class='pi'><b>{a}</b></td><td>{e(b)}</td><td class='small'>{e(c)}</td><td class='small'>{e(d)}</td></tr>" for a, b, c, d in D.PI_CLAVE)
body.append(f"<table class='ctl'><tr><th style='width:15mm'>PI</th><th>Cuestión</th><th style='width:32mm'>Responde</th><th style='width:52mm'>Impacto</th></tr>{rows}</table>")

# 9 DoD
h2(9, "Definición de Hecho propuesta")
P("Propuesta a partir de los requisitos no funcionales; el Scrum Team la acuerda y la completa teniendo en cuenta que el cliente deja a criterio del equipo la validación de los Sprints y los criterios de aceptación (PI-81, PI-83).")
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
<div class="title"><div class="over">Scrum · Product Backlog</div><h1>Product Backlog</h1>
<div class="sub">Épicas, historias de usuario y orden de prioridad para comenzar el reparto de trabajo del equipo.</div><div class="bar"></div></div>
<table class="meta"><tr><td>Referencia</td><td>AMS-PB</td></tr><tr><td>Versión</td><td>{VERSION}</td></tr><tr><td>Fecha</td><td>{FECHA}</td></tr>
<tr><td>Destinatario</td><td>Scrum Master y Developers</td></tr><tr><td>Base</td><td>Documento maestro de requisitos v0.4</td></tr>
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
