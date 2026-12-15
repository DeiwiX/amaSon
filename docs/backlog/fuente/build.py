# Genera el Product Backlog de amaSón en PDF (y CSV para importar en una herramienta).
# Uso: python3 build.py <salida.pdf>   (necesita playwright y pypdf)
import os, re, sys, csv, html
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import datos as D

VERSION = "0.4"
FECHA = "15 de diciembre de 2026"
DIR = os.path.dirname(os.path.abspath(__file__))
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(DIR, "backlog.pdf")

PRI = {"P1": "Prioridad 1 · Jefes de departamento", "P2": "Prioridad 2 · Must have y flujo Marketplace → Logística", "P3": "Prioridad 3 · Should have", "P4": "Prioridad 4 · Could have"}
PRI_S = {"P1": "P1", "P2": "P2", "P3": "P3", "P4": "P4"}
EST = {"L": "Lista", "P": "Provisional", "B": "Bloqueada"}
EPI = {e[0]: e for e in D.EPICAS}
RL2 = D.FUENTES[0]

def avance(titulo):
    for mod, pref in D.AVANCE.items():
        if any(titulo.startswith(p) for p in pref): return mod
    return ""

# Orden global: prioridad y, dentro de cada prioridad, las bloqueadas al final.
items = sorted(enumerate(D.H), key=lambda t: (t[1][1], t[1][6] == "B", t[0]))
HU = []
for n, (_, h) in enumerate(items, 1):
    ep, pr, ti, hi, refs, pis, st, crit, tar = h
    HU.append(dict(id=f"HU-{n:02d}", n=n, ep=ep, pr=pr, ti=ti, hi=hi, refs=refs, pis=pis, st=st, crit=crit, tar=tar,
                   norm=("PI-112" in pis), rl=("RL2" in refs), av=avance(ti)))

e = html.escape
def chip(cls, t): return f"<span class='chip {cls}'>{t}</span>"
def pis_html(p): return "—" if p.strip() in ("—", "") else e(p)

cnt = {k: sum(1 for h in HU if h["pr"] == k) for k in PRI}
cst = {k: sum(1 for h in HU if h["st"] == k) for k in EST}
nrf = len(set(r for h in HU for r in re.findall(r"RF-\d+", h["refs"])))
nrl = sum(1 for h in HU if h["rl"])
nav = sum(1 for h in HU if h["av"])
nnue = sum(1 for h in HU if h["ep"] in ("E16","E17","E18") or h["ti"].startswith("Decidir la topología"))

def card(h, full):
    s = f"<div class='card {h['st']}'><div class='ch'><span class='hid'>{h['id']}</span><span class='ti'>{e(h['ti'])}</span>"
    s += f"<span class='chips'>{chip('p'+h['pr'], PRI_S[h['pr']])}{chip('s'+h['st'], EST[h['st']])}{chip('ep', h['ep'])}"
    if h["norm"]: s += chip("norm", "Validación normativa")
    if h["rl"]: s += chip("rl", "Fuente RL2")
    if h["av"]: s += chip("av", f"En main · {h['av']}")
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
P(f"Este documento es el <b>Product Backlog</b> de la renovación del sistema de información de amaSón, preparado para que el Scrum Master organice el reparto de trabajo con los Developers. Se ha construido a partir del documento de requisitos vigente (<b>v0.4</b>, que incorpora las respuestas a los pendientes de investigación) y de la <b>guía de la 2ª reunión con Logística</b> (<b>RL2</b>, <i>{e(RL2[2])}</i>). Cubre los {nrf} requisitos funcionales activos en {len(HU)} historias de usuario agrupadas en {len(D.EPICAS)} épicas; {nrl} de ellas citan RL2.")
P("El orden atiende a la petición de los jefes de departamento: <b>primero el correo interno (que es también la mensajería interna) y el panel donde el cliente ve su pedido</b>, junto con lo mínimo que necesitan para funcionar (base técnica, acceso y permisos). Después, siguiendo las instrucciones de la reunión con Logística (<b>RL2 §4 y §7.6</b>), <b>el flujo de compra en el Marketplace con derivación automática del despacho a Logística</b> abre la prioridad 2, y a continuación el resto del <i>Must have</i> de la priorización provisional (§11 de los requisitos), el <i>Should have</i> y el <i>Could have</i>.")
body.append("<div class='kpis'>" + "".join(f"<div class='kpi'><div class='kv'>{v}</div><div class='kl'>{l}</div></div>" for v, l in [
    (cnt["P1"], "Prioridad 1"), (cnt["P2"], "Prioridad 2"), (cnt["P3"], "Prioridad 3"), (cnt["P4"], "Prioridad 4"),
    (cst["L"]+cst["P"], "Se pueden empezar"), (cst["B"], "Bloqueadas por PI")]) + "</div>")
P("Las estimaciones se han dejado en blanco a propósito: las ponen los Developers en el refinamiento o la planificación del Sprint.")

# 2 Avisos
h2(2, "Antes de empezar: avisos")
P("Conforme a las reglas del proyecto, se señalan los puntos que dependen de decisiones aún abiertas o que conviene confirmar antes del primer Sprint.")
av = [
 ("Qué cambia respecto a la v0.3.", f"Se incorpora la guía de la 2ª reunión con Logística (RL2). Se añaden {nnue} historias nuevas en tres épicas (E16 Portal y API de Logística, E17 Integración Marketplace ↔ Logística y E18 Colaboradores y vendedores) y se amplían seis historias existentes con criterios de RL2: la solicitud y la aprobación de comercios, el dropshipping, la asignación de paquetes, la generación de rutas y el panel de administración. Al insertar historias <b>cambian los números HU</b> posteriores; los RF, RN y PI no cambian. Los cambios de la v0.2 y la v0.3 (textos e imágenes en la base de datos, correo interno desbloqueado) ya estaban incorporados."),
 ("Origen de lo nuevo: reunión con Logística.", f"Todo lo que procede de esa reunión lleva la etiqueta <span class='chip rl'>Fuente RL2</span> y cita la sección de <b>{e(RL2[1])}</b> ({e(RL2[2])}). Se marca [PROPUESTA] hasta que sus RF y PI se aprueben en <i>requisitos.md</i> por PR (CLAUDE.md §2 y §4). El apartado 11 lista qué historia sale de cada sección de RL2."),
 ("MVP propuesto: flujo Marketplace → Logística.", "Siguiendo las instrucciones de RL2 (§4 flujo de compra y despacho, §7.6 primer flujo de valor), el MVP propuesto es la compra en el Marketplace con derivación automática del despacho a Logística. La contratación directa del particular en el portal (RL2 §3) queda como segundo flujo (P3). <span class='pi'>PI-80</span> sigue abierto: es una propuesta hasta que los dos departamentos la acuerden."),
 ("Choque con el alcance actual.", "RL2 describe un Marketplace con escaparate público y una API pública para empresas externas (Zara y similares). Los requisitos v0.4 dejan fuera la tienda online propia (<span class='pi'>PI-09</span>) y no tienen RF para esa API. Por eso el MVP usa un <b>Marketplace simulado</b> que solo emite órdenes ficticias, y las historias de API, credenciales y vendedores van <i>Bloqueadas</i> hasta aprobar los RF."),
 ("PI nuevos (numeración propuesta).", "Las cinco incongruencias de RL2 §6 y las preguntas de §7 se recogen como <span class='pi'>PI-119</span> a <span class='pi'>PI-124</span>. El último PI actual es PI-118, así que esos números son una propuesta hasta que entren en requisitos.md. Los más urgentes son <span class='pi'>PI-123</span> (credenciales de API) y <span class='pi'>PI-122</span> (eventos de retorno)."),
 (f"Avance en <i>main</i> (por confirmar).", f"{nav} historias llevan la marca <span class='chip av'>En main</span> porque su módulo ya está en <i>main</i> según el README del 15 de diciembre (<i>ident</i>, <i>correo</i>, <i>docs</i>, <i>notif</i>, <i>terceros</i>, <i>puntos</i>, <i>pedidos</i>, <i>catalogo</i> y <i>almacen</i>). Es una indicación, no un cierre: el equipo confirma cada historia contra su Definición de Hecho (manual con capturas y contenidos por clave)."),
 ("Estimaciones.", "El Planning Poker del 14 de diciembre estima por <b>módulo del backend</b>, no por historia (<i>docs/backlog/planning-poker/</i>). Esas cifras no se copian a las historias: la columna Est. sigue en blanco y repartirlas es tarea del equipo en el refinamiento."),
 ("El correo se simula y hay propuestas delegadas.", "Para la entrega el correo interno y externo funciona dentro de la aplicación (<span class='pi'>PI-86</span>) y los avisos salen del propio sistema (<span class='pi'>PI-77</span>). Lo contestado con «defínelo tú» (<span class='pi'>PI-32</span>, <span class='pi'>PI-97</span>, <span class='pi'>PI-99</span>, <span class='pi'>PI-101</span> a <span class='pi'>PI-104</span>, <span class='pi'>PI-106</span>, <span class='pi'>PI-108</span>) va como <i>Provisional</i> y conviene revisarlo con el cliente en la Sprint Review."),
 ("Validación legal y respuestas en debate.", "<span class='pi'>PI-112</span> sigue Parcial: el plazo de devolución de 3 días (RN-09) choca con el desistimiento de 14 días de los consumidores, y el DNI y los datos de RR. HH. necesitan validación; por eso siguen bloqueadas la entrega con DNI, el control del plazo, el pago antes de la recogida y RR. HH. <span class='pi'>PI-72</span> y <span class='pi'>PI-110</span> se tratan como abiertos aunque figuren como resueltos. Sin respuesta quedan <span class='pi'>PI-11</span>, <span class='pi'>PI-34</span>, <span class='pi'>PI-58</span>, <span class='pi'>PI-67</span>, <span class='pi'>PI-80</span> y <span class='pi'>PI-94</span>. Hay 15 repartidores y 10 furgonetas (<span class='pi'>PI-27</span>): la asignación es por jornada o turno, y el seguimiento sigue siendo solo simulación (RF-40, RF-48)."),
]
body.append("<div class='avisos'>" + "".join(f"<div class='av'><div class='avn'>{i}</div><div><b>{a}</b> {b}</div></div>" for i, (a, b) in enumerate(av, 1)) + "</div>")

# 3 Cómo leer
h2(3, "Cómo leer este backlog")
body.append("<table class='ctl'><tr><th style='width:34mm'>Campo</th><th>Significado</th></tr>"
 "<tr><td><b>Prioridad</b></td><td><b>P1</b> petición de los jefes de departamento · <b>P2</b> flujo Marketplace → Logística (RL2) y resto del <i>Must have</i> · <b>P3</b> <i>Should have</i> · <b>P4</b> <i>Could have</i>.</td></tr>"
 f"<tr><td>{chip('sL','Lista')}</td><td>Sin cuestiones abiertas que impidan empezar.</td></tr>"
 f"<tr><td>{chip('sP','Provisional')}</td><td>Hay un PI parcial o pendiente; se puede avanzar con una solución provisional marcada como tal y ajustarla cuando se responda.</td></tr>"
 f"<tr><td>{chip('sB','Bloqueada')}</td><td>No conviene planificarla hasta que se responda el PI indicado.</td></tr>"
 f"<tr><td>{chip('norm','Validación normativa')}</td><td>Toca DNI, auditoría o seguimiento de trabajadores, RR. HH., devoluciones o facturación: validar con el responsable competente antes de desarrollar (PI-112).</td></tr>"
 f"<tr><td>{chip('rl','Fuente RL2')}</td><td>Nace, total o parcialmente, de la guía de la 2ª reunión con Logística: <i>{e(RL2[1])}</i>, en <i>{e(RL2[2])}</i>. Es [PROPUESTA] hasta aprobar su RF o PI.</td></tr>"
 f"<tr><td>{chip('av','En main · módulo')}</td><td>Su módulo del backend ya está en <i>main</i> (por confirmar con el equipo).</td></tr>"
 "<tr><td><b>Requisitos</b></td><td>Identificadores activos del documento v0.4 (RF, RN, RNF) y secciones de RL2 (por ejemplo, RL2 §4) que cubre la historia.</td></tr>"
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
    extra = (" " + chip("rl", "RL2") if h["rl"] else "") + (" " + chip("av", "main") if h["av"] else "")
    rows += (f"<tr><td class='c'>{h['n']}</td><td class='hid'>{h['id']}</td><td>{e(h['ti'])}{extra}</td><td>{h['ep']}</td>"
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
mv = [h["id"] for h in HU if h["pr"] == "P2" and h["rl"] and h["ep"] in ("E0", "E17", "E18")]
body.append(f"<div class='note'><b>Siguiente objetivo sugerido, a partir de RL2 §4 y §7.6:</b> «Una orden de compra ficticia del Marketplace llega por API a Logística, se enruta según el origen del stock y el comprador recibe los eventos de seguimiento». Lo forman {', '.join(mv)}. Es una propuesta [PROPUESTA · RL2]: depende de PI-119, PI-120 y PI-122, y de que PI-80 acuerde el MVP.</div>")
for eid, nom, _ in D.EPICAS:
    hs = [h for h in HU if h["ep"] == eid and h["pr"] != "P1"]
    if not hs: continue
    body.append(f"<h3>{eid} · {e(nom)}</h3>")
    for h in hs: body.append(card(h, False))

# 8 PI
h2(8, "Cuestiones a cerrar con el cliente")
P("PI que siguen abiertos (Pendiente, Parcial o «en debate») y condicionan el backlog, en orden de urgencia. Los marcados «propuesto» nacen de RL2 §6 y §7 y todavía no están en los requisitos. El área que responde es una propuesta.")
rows = "".join(f"<tr><td class='pi'><b>{a}</b></td><td>{e(b)}</td><td class='small'>{e(c)}</td><td class='small'>{e(d)}</td></tr>" for a, b, c, d in D.PI_CLAVE)
body.append(f"<table class='ctl'><tr><th style='width:20mm'>PI</th><th>Cuestión</th><th style='width:30mm'>Responde</th><th style='width:48mm'>Impacto</th></tr>{rows}</table>")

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
rl = {}
for h in HU:
    for s in re.findall(r"RL2 (§[\d.]+)", h["refs"]): rl.setdefault(s, []).append(h["id"])
key = lambda s: tuple(int(x) for x in s[1:].split("."))
rows = "".join(f"<tr><td class='hid'>RL2 {s}</td><td>{e(D.RL2_SEC.get(s, ''))}</td><td>{', '.join(rl[s])}</td></tr>" for s in sorted(rl, key=key))
body.append(f"<div class='lab2'>Fuente adicional · {e(RL2[1])}</div><p class='small'>{e(RL2[2])}</p>")
body.append(f"<table class='ctl'><tr><th style='width:22mm'>Sección</th><th>Contenido</th><th style='width:50mm'>Historias</th></tr>{rows}</table>")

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
<tr><td>Fuente adicional</td><td>RL2 · {e(RL2[1])} ({e(RL2[2])})</td></tr>
<tr><td>Prioridad 1</td><td>Correo interno y panel del cliente para ver su pedido, a petición de los jefes de departamento</td></tr>
<tr><td>MVP propuesto</td><td>Flujo Marketplace → Logística, según las instrucciones de la reunión con Logística (RL2 §4, §7.6)</td></tr></table>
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
    w.writerow(["Orden", "ID", "Épica", "Prioridad", "Estado", "Título", "Historia", "Requisitos", "PI", "Validación normativa",
                "Fuente adicional", "En main (por confirmar)", "Criterios de aceptación", "Tareas", "Estimación"])
    for h in HU:
        w.writerow([h["n"], h["id"], f"{h['ep']} {EPI[h['ep']][1]}", h["pr"], EST[h["st"]], h["ti"], h["hi"], h["refs"], h["pis"],
                    "Sí" if h["norm"] else "", "RL2 · " + RL2[2] if h["rl"] else "", h["av"],
                    " | ".join(h["crit"]), " | ".join(h["tar"] or []), ""])
