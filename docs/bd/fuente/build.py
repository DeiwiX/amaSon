import html, json, os, re, sys
import modelo

OUT = os.path.dirname(os.path.abspath(__file__))
MODS = modelo.MODULOS
COLORS = {"SEG": "#1E3FBF", "PER": "#6B4FBB", "TER": "#0E7C66", "CAT": "#B7791F",
          "COM": "#C2410C", "ENV": "#BE185D", "FLO": "#0369A1", "DOC": "#4B5563",
          "MSG": "#7C3AED", "CFG": "#334155"}
TAB2MOD = {t["nombre"]: m["codigo"] for m in MODS for t in m["tablas"]}
TABLES = {t["nombre"]: t for m in MODS for t in m["tablas"]}

def esc(s):
    return html.escape(str(s))

def fk_target(c):
    return c["clave"].split("FK:")[1] if "FK:" in c["clave"] else None

def rels():
    out = []
    for m in MODS:
        for t in m["tablas"]:
            for c in t["cols"]:
                d = fk_target(c)
                if d:
                    out.append((t["nombre"], c["nombre"], d, c["req"] == "S", "UK" in c["clave"]))
    return out

RELS = rels()
NOISY = {"usuario", "documento", "direccion", "tipo_impuesto", "estado_envio", "notificacion"}

# ---------------------------------------------------------------- diagramas DOT
CORE = ["usuario","rol","departamento","empleado","cliente","proveedor","punto_recogida","direccion",
        "articulo","existencia","almacen","movimiento_stock","pedido_comercial","pedido_linea","albaran","factura","pago","pago_aplicacion",
        "pedido_compra","envio","paquete","paquete_evento","intento_entrega","devolucion","cancelacion","ruta","parada","parada_paquete",
        "vehiculo","asignacion_vehiculo","posicion_vehiculo","documento","documento_vinculo","carpeta","conversacion","mensaje","cuenta_correo","correo_mensaje"]
def dot_overview():
    lines = ['digraph G { graph [rankdir=LR, splines=true, nodesep=0.12, ranksep=0.9, fontname="Helvetica", fontsize=11];',
             'node [shape=box, style="rounded,filled", fontname="Helvetica", fontsize=10, height=0.3, margin="0.08,0.04", fontcolor="#ffffff"];',
             'edge [color="#94a3b8", arrowsize=0.55, penwidth=0.9];']
    for m in MODS:
        col = COLORS[m["codigo"]]
        ts = [t for t in m["tablas"] if t["nombre"] in CORE]
        if not ts: continue
        lines.append(f'subgraph cluster_{m["codigo"]} {{ label="{m["nombre"]}"; style="rounded"; color="{col}"; fontcolor="{col}"; fontsize=10;')
        for t in ts:
            lines.append(f'"{t["nombre"]}" [fillcolor="{col}", color="{col}"];')
        lines.append("}")
    seen = set()
    for a, c, b, req, uk in RELS:
        if a not in CORE or b not in CORE or a == b: continue
        if b == "usuario" and a != "conversacion": continue
        if b in ("documento","direccion") and TAB2MOD[a] not in ("DOC","TER"): continue
        if (a, b) in seen: continue
        seen.add((a, b))
        lines.append(f'"{a}" -> "{b}" [style={"solid" if req else "dashed"}];')
    lines.append("}")
    return "\n".join(lines)

def dot_module(m):
    col = COLORS[m["codigo"]]
    own = [t["nombre"] for t in m["tablas"]]
    lines = ['digraph G { graph [rankdir=LR, splines=true, nodesep=0.25, ranksep=0.6, fontname="Helvetica"];',
             'node [shape=plain, fontname="Helvetica", fontsize=9];',
             'edge [color="#64748b", arrowsize=0.6, penwidth=0.9, fontname="Helvetica", fontsize=7, fontcolor="#64748b"];']
    ext = set()
    for t in m["tablas"]:
        rows = []
        for c in t["cols"]:
            key = ""
            if "UK" in c["clave"]:
                key = "UK "
            if "FK" in c["clave"]:
                key += "FK"
            nm = esc(c["nombre"])
            if c["req"] == "S":
                nm = f"<B>{nm}</B>"
            rows.append(f'<TR><TD ALIGN="LEFT" PORT="{c["nombre"]}">{nm}</TD><TD ALIGN="LEFT">' + (f'<FONT COLOR="#64748b">{key}</FONT>' if key else ' ') + '</TD></TR>')
        hdr_bg = col if not t["prov"] else "#fde68a"
        hdr_fc = "#ffffff" if not t["prov"] else "#7c2d12"
        label = (f'<<TABLE BORDER="1" CELLBORDER="0" CELLSPACING="0" CELLPADDING="2" COLOR="{col}">'
                 f'<TR><TD COLSPAN="2" BGCOLOR="{hdr_bg}"><FONT COLOR="{hdr_fc}"><B>{esc(t["nombre"])}</B></FONT></TD></TR>'
                 f'<TR><TD ALIGN="LEFT"><FONT COLOR="#64748b">id</FONT></TD><TD ALIGN="LEFT"><FONT COLOR="#64748b">PK</FONT></TD></TR>'
                 + "".join(rows) + "</TABLE>>")
        lines.append(f'"{t["nombre"]}" [label={label}];')
    for a, c, b, req, uk in RELS:
        if a not in own:
            continue
        if b in ("usuario",) and b not in own:
            continue
        if b not in own:
            ext.add(b)
        style = "solid" if req else "dashed"
        lines.append(f'"{a}":"{c}":e -> "{b}" [style={style}];')
    for e in ext:
        ec = COLORS[TAB2MOD[e]]
        lines.append(f'"{e}" [shape=box, style="rounded,dashed", color="{ec}", fontcolor="{ec}", fontsize=8, label="{e}"];')
    lines.append("}")
    return "\n".join(lines)

def write_dots():
    os.makedirs(f"{OUT}/dot", exist_ok=True)
    open(f"{OUT}/dot/overview.dot", "w").write(dot_overview())
    for m in MODS:
        open(f"{OUT}/dot/{m['codigo']}.dot", "w").write(dot_module(m))

# ---------------------------------------------------------------- HTML
PI_RE = re.compile(r"(PI-\d+|RF-\d+|RNF-\d+|RN-\d+)")

def deco(text):
    t = esc(text)
    return PI_RE.sub(lambda mm: f'<span class="{ "pi" if mm.group(1).startswith("PI") else "ref"}">{mm.group(1)}</span>', t)

def svg(name):
    p = f"{OUT}/svg/{name}.svg"
    if not os.path.exists(p):
        return "<p>[diagrama pendiente]</p>"
    s = open(p).read()
    s = s[s.find("<svg"):]
    return s

OPEN_ITEMS = [
    # (PI, impacto, tablas, solución provisional)
    ("Estructurales: pueden cambiar tablas o cardinalidades", [
        ("PI-13", "¿Un pedido puede tener varios paquetes?", "envio, paquete", "Un envío tiene 1..N paquetes; un pedido puede generar varios envíos."),
        ("PI-14", "Diferencia entre pedido comercial y envío particular.", "envio, pedido_comercial", "Envío independiente con tipo (comercial, particular, devolución) y vínculo opcional al pedido."),
        ("PI-102", "Cuándo se generan albaranes, entregas parciales, agrupación en facturas.", "albaran, albaran_linea, factura", "Varios albaranes por pedido (parciales) y albarán → 0..1 factura."),
        ("PI-16, PI-99", "Flujo de dropshipping: qué pasa por almacén y qué envía el proveedor.", "articulo, pedido_compra, existencia", "Indicador gestiona_stock en artículo y envio_directo_cliente en pedido a proveedor."),
        ("PI-67", "Matriz de permisos por rol y departamento, acceso de jefes.", "rol_permiso, usuario_permiso, permiso_carpeta", "Modelo genérico rol + departamento + excepciones individuales; la carga de datos llega después."),
        ("PI-86", "Correo propio, proveedor integrado o simulado.", "módulo MSG (correo_*)", "Tablas propias; si se integra un proveedor se reducen a cuentas, contactos de confianza y filtros."),
        ("PI-104, PI-103", "Pagos parciales, plazos, vencimientos y rectificativas.", "pago, pago_aplicacion, plazo_pago, factura", "Pago repartible entre facturas, plazos, envíos y devoluciones; rectificativa enlazada."),
        ("PI-17, PI-18", "Organización del almacén y ubicación exacta de paquetes.", "ubicacion_almacen, paquete", "Tabla de ubicaciones opcional; columna nula en paquete."),
        ("PI-111 (RF-137)", "¿Mantenimiento y averías de furgonetas?", "mantenimiento_vehiculo", "Tabla incluida como propuesta; se elimina si no entra."),
        ("PI-21, PI-58 (RF-136)", "Paquetes perdidos o dañados e incidencias.", "incidencia", "Tabla incluida como propuesta; se elimina si no entra."),
        ("PI-101", "Alcance de RR. HH. y contabilidad en la primera versión.", "contrato, horario, ausencia, nomina, movimiento_contable, presupuesto", "Estructura mínima marcada como provisional."),
    ]),
    ("De atributos: añaden o quitan columnas, sin cambiar relaciones", [
        ("PI-02, PI-03, PI-04, PI-97", "Campos y obligatoriedad de cliente, empleado, artículo y proveedor.", "cliente, empleado, articulo, proveedor", "Campos mínimos razonables; el resto se añadirá."),
        ("PI-11", "Datos de cada paquete.", "paquete", "Peso, dimensiones, tipo y características."),
        ("PI-12", "Estados del pedido y del envío.", "pedido_comercial, estado_envio", "Catálogo configurable con lista inicial."),
        ("PI-15", "Tipos de paquetería y cálculo de tarifas.", "tipo_paquete, tarifa_envio", "Tarifa por tipo, modalidad, tramo de peso y zona."),
        ("PI-25, PI-26", "Capacidad y datos de los vehículos.", "vehiculo", "Carga, volumen y características."),
        ("PI-28, PI-29", "Zonas, horarios y criterio de optimización.", "zona_reparto, ruta", "Zona opcional y criterio guardado en la ruta."),
        ("PI-41 a PI-47", "Datos, horario, capacidad, custodia y comisión de los puntos de recogida.", "punto_recogida, solicitud_punto_recogida", "Columnas opcionales y JSON para datos extra."),
        ("PI-49 a PI-51, PI-54", "Ausencias, intentos, receptor alternativo, motivos de devolución.", "intento_entrega, prueba_entrega, motivo_devolucion", "Intentos ilimitados registrados; motivos en catálogo."),
        ("PI-10", "Registro de pedidos por teléfono y correo.", "pedido_comercial", "Columna canal."),
        ("PI-70, PI-71", "Qué ve un cliente no registrado y cómo se verifica.", "envio, estado_envio", "Código de seguimiento + código de verificación; estados marcados como visibles."),
    ]),
    ("De parámetros: valores configurables sin cambiar el modelo", [
        ("PI-31", "Cálculo de la fecha estimada de entrega.", "parametro, envio", "Parámetros entrega.*"),
        ("PI-35, PI-36, PI-37, PI-38", "Frecuencia de posición, umbral de desviación (50 km estimado), paradas largas, destinatarios.", "parametro, alerta_ruta, posicion_vehiculo", "Parámetros alerta.*"),
        ("PI-55, PI-62", "Cómputo del plazo y precio de la devolución.", "parametro, devolucion", "Parámetro devolucion.dias_plazo = 3, pendiente de validación legal."),
        ("PI-100", "Cálculo de stock bajo y destinatario del aviso.", "articulo, alerta_stock, parametro", "stock_minimo por artículo."),
        ("PI-109", "Cómputo de las siete paradas del mapa.", "parametro, parada", "Parámetro mapa.paradas_visibles."),
    ]),
    ("Legales y de conservación: deciden cómo se guardan los datos sensibles", [
        ("PI-52, PI-53, PI-112", "Registro del DNI y firma del receptor.", "prueba_entrega", "Tabla aislada, con acceso restringido y cifrado; no implementar sin validación."),
        ("PI-40, PI-110, PI-33", "Privacidad del seguimiento de trabajadores, precisión del mapa, GPS real.", "posicion_vehiculo", "Solo posiciones simuladas; retención corta."),
        ("PI-75, PI-94", "Retención de información y de la auditoría.", "auditoria_evento, posicion_vehiculo, correo_*", "Particionado por fecha para poder purgar."),
        ("PI-93, PI-98, RF-138", "Papelera, recuperación, baja frente a borrado definitivo.", "documento, tablas maestras", "Baja lógica en maestras; estado en documentos."),
        ("PI-96", "Formatos, tamaños, almacenamiento y versiones.", "documento, documento_version", "Versionado completo; límites como parámetros."),
        ("PI-74", "Copias de seguridad.", "(infraestructura)", "Fuera del modelo; requisito para la subcontrata."),
        ("PI-59", "Alcance de Redsys.", "pago", "Referencia de la pasarela en el pago."),
    ]),
]

def build_html():
    total_t = sum(len(m["tablas"]) for m in MODS)
    total_c = sum(len(t["cols"]) for m in MODS for t in m["tablas"])
    prov_t = sum(1 for m in MODS for t in m["tablas"] if t["prov"])
    H = []
    a = H.append
    a("""<!DOCTYPE html><html lang="es"><head><meta charset="utf-8"><title>amaSón · Especificación del modelo de datos</title>
<style>
@page { size: A4; margin: 16mm 14mm 16mm 14mm; }
@page landscape { size: A4 landscape; margin: 12mm; }
body { font-family: 'Inter', sans-serif; font-size: 9.2pt; color: #111A2E; line-height: 1.42; }
h1,h2,h3 { font-family: 'Space Grotesk','Inter',sans-serif; color: #111A2E; }
h1 { font-size: 26pt; margin: 0 0 6pt; }
h2 { font-size: 15pt; border-bottom: 2px solid #1E3FBF; padding-bottom: 3pt; margin-top: 18pt; page-break-after: avoid; }
h3 { font-size: 11.5pt; margin: 14pt 0 3pt; page-break-after: avoid; }
p { margin: 4pt 0 6pt; }
table { border-collapse: collapse; width: 100%; margin: 4pt 0 8pt; }
th, td { border: 0.5pt solid #cbd5e1; padding: 2.5pt 4pt; vertical-align: top; text-align: left; }
th { background: #EEF2FF; font-weight: 600; font-size: 8.4pt; }
td { font-size: 8.4pt; }
tr { page-break-inside: avoid; }
code, .mono { font-family: 'DejaVu Sans Mono', monospace; font-size: 8pt; }
.cover { height: 255mm; display: flex; flex-direction: column; justify-content: space-between; page-break-after: always; }
.cover .band { background: #111A2E; color: #fff; padding: 22mm 14mm; margin: -16mm -14mm 0; }
.cover .band h1 { color: #fff; }
.cover .accent { color: #FF8A3D; font-weight: 600; letter-spacing: .5pt; text-transform: uppercase; font-size: 9pt; }
.meta td { border: none; padding: 2pt 6pt 2pt 0; font-size: 9.5pt; }
.callout { border-left: 4px solid #FF8A3D; background: #FFF7ED; padding: 6pt 9pt; margin: 8pt 0; }
.callout.blue { border-color: #1E3FBF; background: #EEF2FF; }
.pi { background: #FEF3C7; color: #7C2D12; border-radius: 2pt; padding: 0 1.5pt; font-weight: 600; }
.ref { color: #1E3FBF; font-weight: 600; }
tr.prov td { background: #FFFBEB; }
.tbl { page-break-inside: avoid; margin-bottom: 10pt; }
.tbl .hdr { display: flex; justify-content: space-between; align-items: baseline; border-bottom: 1pt solid #cbd5e1; margin-bottom: 2pt; }
.tbl .hdr b { font-family: 'DejaVu Sans Mono', monospace; font-size: 10pt; }
.tag { font-size: 7.4pt; border-radius: 6pt; padding: 0.5pt 5pt; color: #fff; }
.tag.prov { background: #F59E0B; }
.small { font-size: 8pt; color: #475569; }
.modhead { border-left: 6px solid; padding-left: 8pt; }
.rot svg { width: 100%; height: auto; }
.diagram svg { width: 100%; height: auto; max-height: 240mm; }
.landscape { page: landscape; page-break-before: always; }
.landscape svg { width: 100%; height: auto; max-height: 180mm; }
.break { page-break-before: always; }
ul { margin: 3pt 0 6pt 14pt; padding: 0; } li { margin: 1.5pt 0; }
.kpi { display: flex; gap: 8pt; margin: 8pt 0; }
.kpi div { flex: 1; border: 1pt solid #cbd5e1; border-radius: 4pt; padding: 6pt; }
.kpi b { display: block; font-size: 16pt; font-family: 'Space Grotesk','Inter'; color: #1E3FBF; }
td.k { white-space: nowrap; font-family: 'DejaVu Sans Mono', monospace; font-size: 7.6pt; }
td.n { font-family: 'DejaVu Sans Mono', monospace; font-size: 7.8pt; white-space: nowrap; }
</style></head><body>""")

    # Portada
    a(f"""<div class="cover"><div class="band"><div class="accent">amaSón · Renovación del sistema de información</div>
<h1>Especificación del modelo de datos</h1>
<div style="font-size:12pt;opacity:.85">Definición de tablas, columnas y relaciones para la subcontrata de desarrollo</div></div>
<div><table class="meta">
<tr><td><b>Versión</b></td><td>0.1 · borrador para revisión</td></tr>
<tr><td><b>Fecha</b></td><td>10 de diciembre de 2026</td></tr>
<tr><td><b>Base</b></td><td>Documento maestro de requisitos v0.3 consolidada (docs/requisitos/requisitos.md, repositorio DeiwiX/amaSon)</td></tr>
<tr><td><b>Destinatario</b></td><td>Empresa subcontratada para construir la base de datos</td></tr>
<tr><td><b>Alcance</b></td><td>Modelo lógico. Sin implementación, sin elección de motor y sin datos reales.</td></tr>
</table>
<div class="kpi"><div><b>{len(MODS)}</b>módulos</div><div><b>{total_t}</b>tablas</div><div><b>{total_c}</b>columnas de negocio</div><div><b>{len(RELS)}</b>relaciones</div><div><b>{prov_t}</b>tablas provisionales</div></div>
<p class="small">Las referencias RF, RNF, RN y PI remiten al documento de requisitos. Lo que depende de un pendiente de investigación aparece <span class="pi">resaltado</span> y debe tratarse como provisional.</p></div></div>""")

    # 1. Respuesta
    a("""<h2>1. ¿Tenemos lo necesario para definir la base de datos?</h2>
<div class="callout blue"><b>Sí para el modelo lógico; todavía no para cerrar el modelo físico.</b> Los requisitos v0.3 identifican con claridad todas las entidades del negocio y casi todas sus relaciones: flujo comercial pedido → albarán → factura → pago, envío separado del pedido, paquetes con QR y trazabilidad, devoluciones como envíos independientes, rutas con paradas, documentos vinculados a registros, permisos por rol y departamento, y auditoría. Con eso se puede encargar ya la estructura.</div>
<p>Lo que falta son, sobre todo, <b>los campos concretos de las fichas</b> (<span class="pi">PI-02</span>, <span class="pi">PI-03</span>, <span class="pi">PI-04</span>, <span class="pi">PI-97</span>), <b>las listas de estados</b> (<span class="pi">PI-12</span>) y <b>las decisiones legales sobre datos sensibles y conservación</b> (<span class="pi">PI-52</span>, <span class="pi">PI-75</span>, <span class="pi">PI-94</span>, <span class="pi">PI-112</span>). Esos huecos añaden o quitan columnas, pero no cambian la forma del modelo.</p>
<p>Hay un grupo pequeño de pendientes que <b>sí puede cambiar tablas o cardinalidades</b> y conviene cerrar antes de que la subcontrata genere el esquema definitivo:</p>
<ul>
<li><span class="pi">PI-13</span> y <span class="pi">PI-14</span>: cuántos paquetes tiene un pedido y en qué se diferencia de un envío particular.</li>
<li><span class="pi">PI-102</span>: entregas parciales y agrupación de albaranes en facturas.</li>
<li><span class="pi">PI-16</span> y <span class="pi">PI-99</span>: qué mercancía pasa por el almacén en el modelo de dropshipping.</li>
<li><span class="pi">PI-86</span>: si el correo se construye, se integra con un proveedor o se simula. Decide si existen las tablas de mensajes de correo.</li>
<li><span class="pi">PI-67</span>: la matriz de permisos (el modelo la soporta; falta el contenido).</li>
<li><span class="pi">PI-111</span> y <span class="pi">PI-21</span>/<span class="pi">PI-58</span>: si entran el mantenimiento de vehículos (<span class="ref">RF-137</span>) y las incidencias (<span class="ref">RF-136</span>), que son propuestas no aprobadas.</li>
</ul>
<p>Para cada uno de estos puntos este documento ya propone una solución provisional, marcada como tal, de modo que la subcontrata puede empezar sin esperar. El apartado 8 los recoge todos con su impacto.</p>
<div class="callout"><b>Aviso según las reglas del proyecto.</b> Este modelo incluye estructuras que dependen de pendientes abiertos y de dos propuestas no aprobadas (<span class="ref">RF-136</span>, <span class="ref">RF-137</span>; <span class="ref">RF-138</span> se cubre con el estado de los documentos). Se entregan como provisionales: la subcontrata no debe tratarlas como requisitos cerrados. La migración real la hace amaSón (<span class="ref">RF-06</span>); el modelo solo deja la estructura preparada y el desarrollo se hace con datos ficticios.</div>
""")

    # 2. Qué se pide
    a("""<h2>2. Qué se encarga a la subcontrata</h2>
<p>Construir la base de datos a partir de esta definición. Propuesta de entregables, para acordar en el contrato:</p>
<ul>
<li>Esquema físico (DDL) en el motor relacional que se acuerde, con claves, índices y restricciones de los apartados 5 y 7.</li>
<li>Diccionario de datos actualizado y diagrama entidad-relación del esquema final.</li>
<li>Datos iniciales de catálogos: roles, departamentos, permisos, estados de envío, modalidades de pago, tipos de impuesto, tipos de paquete y parámetros.</li>
<li>Juego de datos ficticios coherente para desarrollo y pruebas (10 furgonetas, unos 50 usuarios internos, 200–300 clientes, pedidos, envíos y rutas de ejemplo).</li>
<li>Scripts de migración de versiones del esquema (para incorporar los campos que se cierren en los PI sin perder datos).</li>
<li>Plantillas de importación vacías para que amaSón cargue sus datos antiguos (<span class="ref">RF-06</span>, <span class="pi">PI-05</span>).</li>
</ul>
<p>Restricciones de los requisitos que afectan al diseño físico: debe funcionar con portátiles de gama media-baja como clientes (<span class="ref">RNF-03</span>), unos 50 usuarios internos (<span class="ref">RNF-04</span>), protección de datos sensibles y control de acceso (<span class="ref">RNF-05</span>), cumplimiento normativo (<span class="ref">RNF-07</span>), no perder información (<span class="ref">RNF-08</span>), auditoría íntegra (<span class="ref">RNF-13</span>) y tiempo real en seguimiento y avisos críticos (<span class="ref">RNF-12</span>). Los criterios medibles (tiempos de respuesta, concurrencia, disponibilidad, recuperación) aún no están fijados.</p>
""")

    # 3. Convenciones
    a("""<h2 class="break">3. Convenciones del modelo</h2>
<table><tr><th style="width:24%">Tema</th><th>Convención</th></tr>
<tr><td>Nombres</td><td>Tablas y columnas en español, minúsculas, singular y con guion bajo (<code>pedido_comercial</code>). Las claves ajenas se llaman <code>&lt;tabla&gt;_id</code> o con un nombre de rol cuando hay varias a la misma tabla (<code>envio_original_id</code>).</td></tr>
<tr><td>Clave primaria</td><td>Todas las tablas tienen <code>id</code> sustituto (entero autoincremental o UUID, a elegir por la subcontrata, igual en todo el esquema). No se repite en las tablas de columnas.</td></tr>
<tr><td>Columnas comunes</td><td>Todas las tablas llevan <code>creado_en</code>, <code>creado_por</code> (FK usuario), <code>actualizado_en</code> y <code>actualizado_por</code>, salvo las de solo inserción (<code>auditoria_evento</code>, <code>paquete_evento</code>, <code>posicion_vehiculo</code>), que solo llevan la fecha de creación. Tampoco se repiten.</td></tr>
<tr><td>Baja lógica</td><td>Las tablas marcadas «baja lógica» llevan además <code>activo</code> (booleano), <code>fecha_baja</code> y <code>motivo_baja</code>. Las altas, bajas y modificaciones son manuales (<span class="ref">RN-16</span>). La diferencia entre baja y borrado definitivo está pendiente (<span class="pi">PI-98</span>): no se borra físicamente nada de negocio hasta que se decida.</td></tr>
<tr><td>Tipos</td><td>Genéricos, para traducir al motor elegido: ENTERO, ENTERO_LARGO, DECIMAL(p,s), TEXTO(n) (sin n = texto largo), BOOLEANO, FECHA, HORA, FECHA_HORA (con zona horaria), JSON y ENUM. Los ENUM pueden implementarse como restricción de valores o como tabla de catálogo; los que dependen de un PI conviene hacerlos catálogo para poder ampliarlos sin cambiar el esquema.</td></tr>
<tr><td>Importes</td><td>Siempre DECIMAL, nunca coma flotante. Las líneas de pedido y factura copian precio y porcentaje de impuesto del momento para que los documentos no cambien si cambia el catálogo.</td></tr>
<tr><td>Ficheros</td><td>Los archivos (documentos, firmas, cuerpos de correo, PDF de facturas) se guardan en un almacenamiento de ficheros aparte; la base de datos guarda referencia, tamaño y hash. Versionado obligatorio (<span class="ref">RNF-08</span>).</td></tr>
<tr><td>Auditoría</td><td>Toda alta, modificación, baja, eliminación, descarga y cambio de permisos se registra en <code>auditoria_evento</code> (<span class="ref">RF-106</span>). Esa tabla no admite UPDATE ni DELETE (<span class="ref">RNF-13</span>).</td></tr>
<tr><td>Migración</td><td>Las tablas maestras llevan <code>codigo_origen</code> para conservar el identificador del sistema antiguo (<span class="ref">RF-06</span>).</td></tr>
<tr><td>Datos sensibles</td><td>DNI, firma, nóminas, contratos y posiciones de trabajadores van en tablas separadas para poder aplicarles permisos, cifrado y retención propios (<span class="ref">RF-16</span>, <span class="ref">RNF-05</span>).</td></tr>
<tr><td>Leyenda de columnas</td><td><b>Oblig.</b> S = NOT NULL, N = admite nulo. <b>Clave</b> UK = única, FK:tabla = clave ajena. Filas en <span style="background:#FFFBEB;padding:0 3pt">amarillo</span>: dependen de un PI abierto.</td></tr>
</table>""")

    # 4. Diagrama general
    a('<h2 class="break">4. Diagrama general</h2><p class="small">Vista de las entidades principales agrupadas por módulo; los catálogos, tablas auxiliares y provisionales se ven en el diagrama de cada módulo (apartado 5). Flecha continua = relación obligatoria, discontinua = opcional. Se omiten las referencias de auditoría a usuario; todas las relaciones figuran en el apartado 6.</p><div style="position:relative;height:236mm"><div class="rot" style="position:absolute;top:0;left:0;width:234mm;transform:rotate(90deg) translateY(-100%);transform-origin:top left">' + svg("overview") + "</div></div>")

    # Índice de tablas
    a('<h2 class="break">5. Tablas por módulo</h2><table><tr><th>Módulo</th><th>Tabla</th><th>Descripción</th><th>Cols.</th></tr>')
    for m in MODS:
        first = True
        for t in m["tablas"]:
            mod = f'<td rowspan="{len(m["tablas"])}" style="border-left:4px solid {COLORS[m["codigo"]]}"><b>{esc(m["nombre"])}</b></td>' if first else ""
            first = False
            cls = ' class="prov"' if t["prov"] else ""
            a(f'<tr{cls}>{mod}<td class="n">{esc(t["nombre"])}</td><td>{deco(t["desc"].split(". ")[0].rstrip("."))}.</td><td>{len(t["cols"])}</td></tr>')
    a("</table>")

    for i, m in enumerate(MODS, 1):
        col = COLORS[m["codigo"]]
        a(f'<h3 class="break modhead" style="border-color:{col};font-size:14pt">5.{i}. {esc(m["nombre"])}</h3>')
        a(f'<p>{deco(m["intro"])}</p><p class="small">Requisitos: {deco(m["rf"])}</p>')
        a(f'<div class="diagram" style="page-break-inside:avoid">{svg(m["codigo"])}')
        a('<p class="small">Diagrama: en negrita las columnas obligatorias; flecha continua = relación obligatoria, discontinua = opcional; recuadros discontinuos = tablas de otros módulos. Se omiten las referencias a usuario.</p></div>')
        for t in m["tablas"]:
            tags = ""
            if t["prov"]:
                tags += '<span class="tag prov">provisional</span> '
            if t["baja"]:
                tags += '<span class="tag" style="background:#64748b">baja lógica</span>'
            a(f'<div class="tbl"><div class="hdr"><b>{esc(t["nombre"])}</b><span>{tags} <span class="small">{deco(t["rf"])}</span></span></div>')
            a(f'<p>{deco(t["desc"])}</p>')
            a('<table><tr><th style="width:22%">Columna</th><th style="width:14%">Tipo</th><th style="width:6%">Oblig.</th><th style="width:16%">Clave</th><th>Descripción</th></tr>')
            for c in t["cols"]:
                cls = ' class="prov"' if "PI-" in c["desc"] else ""
                a(f'<tr{cls}><td class="n">{esc(c["nombre"])}</td><td class="k">{esc(c["tipo"])}</td><td>{c["req"]}</td><td class="k">{esc(c["clave"])}</td><td>{deco(c["desc"])}</td></tr>')
            a("</table>")
            for n in t["notas"]:
                a(f'<p class="small">• {deco(n)}</p>')
            a("</div>")

    # 6. Relaciones
    a('<h2 class="break">6. Relaciones</h2><p>Todas las claves ajenas del modelo. Cardinalidad leída como «muchos registros de la tabla origen apuntan a uno de la tabla destino», salvo las marcadas 1:1. «Opcional» significa que la clave ajena admite nulo.</p>')
    a('<table><tr><th>Tabla origen</th><th>Columna</th><th>Tabla destino</th><th>Cardinalidad</th><th>Obligatoria</th></tr>')
    for a_, c, b, req, uk in RELS:
        card = "1 : 1" if uk else "N : 1"
        a(f'<tr><td class="n">{a_}</td><td class="n">{c}</td><td class="n">{b}</td><td>{card}</td><td>{"Sí" if req else "Opcional"}</td></tr>')
    a("</table>")
    a("""<h3>Relaciones de muchos a muchos</h3><table><tr><th>Entidades</th><th>Tabla intermedia</th></tr>
<tr><td>rol ↔ permiso (por departamento)</td><td class="n">rol_permiso</td></tr>
<tr><td>usuario ↔ rol (por departamento)</td><td class="n">usuario_rol</td></tr>
<tr><td>usuario ↔ permiso (excepciones)</td><td class="n">usuario_permiso</td></tr>
<tr><td>articulo ↔ proveedor</td><td class="n">articulo_proveedor</td></tr>
<tr><td>cliente ↔ direccion</td><td class="n">cliente_direccion</td></tr>
<tr><td>parada ↔ paquete</td><td class="n">parada_paquete</td></tr>
<tr><td>vehiculo ↔ empleado (en el tiempo)</td><td class="n">asignacion_vehiculo</td></tr>
<tr><td>pago ↔ factura / plazo / envío / devolución</td><td class="n">pago_aplicacion</td></tr>
<tr><td>documento ↔ cualquier registro de negocio</td><td class="n">documento_vinculo</td></tr>
<tr><td>conversacion ↔ usuario</td><td class="n">conversacion_participante</td></tr>
</table>""")

    # 7. Reglas de integridad
    a("""<h2>7. Reglas de integridad y de negocio que debe garantizar la base de datos</h2>
<table><tr><th style="width:14%">Origen</th><th>Regla</th></tr>
<tr><td><span class="ref">RN-22</span>, <span class="ref">RF-18</span></td><td>Pedido, albarán, factura, pago y envío son tablas distintas. Un albarán pertenece a un pedido; la suma servida por albaranes no supera la cantidad pedida.</td></tr>
<tr><td><span class="ref">RF-122</span>, <span class="ref">RN-23</span></td><td>Un albarán va como mucho a una factura; una factura puede agrupar varios albaranes del mismo cliente. Una factura emitida no se modifica; se corrige con una rectificativa.</td></tr>
<tr><td><span class="ref">RF-21</span></td><td><code>paquete.codigo_qr</code> y <code>envio.codigo_seguimiento</code> son únicos en todo el sistema.</td></tr>
<tr><td><span class="ref">RF-25</span></td><td>Todo cambio de estado de un paquete inserta una fila en <code>paquete_evento</code>; el estado actual de <code>paquete</code> coincide con el último evento.</td></tr>
<tr><td><span class="ref">RN-07</span>, <span class="ref">RN-08</span></td><td>Una devolución autorizada tiene su propio envío de tipo devolución, cuyo destino inicial es el centro logístico.</td></tr>
<tr><td><span class="ref">RF-57</span>, <span class="ref">RN-03</span></td><td>No se puede registrar la recogida de una devolución (app o punto) si su estado no es «autorizada»; si el motivo exige pago, debe existir un pago confirmado aplicado a la devolución.</td></tr>
<tr><td><span class="ref">RN-10</span>, <span class="ref">RF-82</span></td><td>No se puede registrar una entrega para un envío cancelado.</td></tr>
<tr><td><span class="ref">RN-01</span>, <span class="ref">RF-38</span></td><td>El peso total de los paquetes de una ruta no supera <code>vehiculo.carga_max_kg</code> (si está informado).</td></tr>
<tr><td><span class="ref">RF-36</span></td><td>Un vehículo y un repartidor no pueden tener asignaciones solapadas en el tiempo.</td></tr>
<tr><td><span class="ref">RN-25</span></td><td>Una parada fuera de ruta se permite, pero queda marcada y con su registro en <code>cambio_ruta</code>.</td></tr>
<tr><td><span class="ref">RN-13</span></td><td>Un punto de recogida solo se crea a partir de una solicitud aprobada por un administrador.</td></tr>
<tr><td><span class="ref">RN-19</span>, <span class="ref">RN-20</span></td><td>Una cuenta interna solo envía a direcciones de amaSón; una externa solo envía a clientes o proveedores activos o a contactos de confianza.</td></tr>
<tr><td><span class="ref">RN-17</span></td><td>Toda concesión o retirada de permisos guarda quién la hizo y se audita.</td></tr>
<tr><td><span class="ref">RF-31</span></td><td>Las existencias solo cambian por movimientos de stock; nunca se editan directamente.</td></tr>
<tr><td><span class="ref">RNF-13</span></td><td><code>auditoria_evento</code> no admite modificación ni borrado por ningún usuario de la aplicación.</td></tr>
<tr><td><span class="ref">RNF-08</span></td><td>Subir una nueva versión de un documento no borra la anterior. Eliminar un documento lo pasa a papelera; el borrado definitivo queda pendiente de <span class="pi">PI-93</span>.</td></tr>
</table>""")

    # 8. Pendientes
    a('<h2 class="break">8. Pendientes de investigación que afectan al modelo</h2><p>Cada PI con su impacto, las tablas afectadas y la solución provisional adoptada en este documento. Ninguna de estas soluciones es una decisión del cliente.</p>')
    for title, items in OPEN_ITEMS:
        a(f"<h3>{esc(title)}</h3><table><tr><th style='width:13%'>PI</th><th style='width:30%'>Cuestión</th><th style='width:24%'>Tablas</th><th>Solución provisional</th></tr>")
        for pi, q, tb, sol in items:
            a(f"<tr><td>{deco(pi)}</td><td>{deco(q)}</td><td class='n' style='white-space:normal'>{esc(tb)}</td><td>{deco(sol)}</td></tr>")
        a("</table>")

    # 9. Trazabilidad
    a('<h2 class="break">9. Trazabilidad requisitos → tablas</h2><p>Qué tablas dan soporte a cada requisito citado.</p>')
    tr = {}
    for m in MODS:
        for t in m["tablas"]:
            for ref in re.findall(r"(RF-\d+|RN-\d+|RNF-\d+)", t["rf"] + " " + t["desc"]):
                tr.setdefault(ref, set()).add(t["nombre"])
    def keyf(r):
        p, n = r.split("-")
        return ({"RF": 0, "RNF": 1, "RN": 2}[p], int(n))
    a("<table><tr><th style='width:12%'>Requisito</th><th>Tablas</th></tr>")
    for r in sorted(tr, key=keyf):
        a(f"<tr><td>{deco(r)}</td><td class='n' style='white-space:normal'>{', '.join(sorted(tr[r]))}</td></tr>")
    a("</table>")
    a("""<p class="small">Requisitos sin tabla propia porque se resuelven en la aplicación o con consultas sobre estas tablas: <span class="ref">RF-01</span> (centralización, todo el modelo), <span class="ref">RF-09</span> e informes, <span class="ref">RF-27</span> y <span class="ref">RF-129</span> (paneles), <span class="ref">RF-37</span> y <span class="ref">RF-44</span> (algoritmos de asignación y rutas, que escriben en ruta y parada), <span class="ref">RF-39</span> (indicadores de efectividad calculados sobre intento_entrega y parada, <span class="pi">PI-32</span>), <span class="ref">RF-70</span>, <span class="ref">RF-71</span> y <span class="ref">RF-26</span> (consultas del portal), <span class="ref">RF-114</span> (listados con filtros).</p>""")

    # 10. Fuera de alcance
    a("""<h2>10. Fuera del alcance de este modelo</h2>
<ul>
<li>Tienda online propia: no existe ni se ha pedido (<span class="pi">PI-09</span>, resuelto).</li>
<li>Seguimiento GPS real: el modelo lo admite (<code>posicion_vehiculo.origen</code>), pero de momento solo hay simulación (<span class="ref">RF-40</span>, <span class="ref">RF-48</span>).</li>
<li>Migración real de los datos antiguos: la hace amaSón (<span class="ref">RF-06</span>).</li>
<li>Integración con maquinaria (cinta transportadora, <span class="pi">PI-23</span>).</li>
<li>Elección del motor de base de datos, del almacenamiento de ficheros, de las copias de seguridad (<span class="pi">PI-74</span>) y del alojamiento.</li>
<li>Automatizaciones no acordadas (<span class="ref">RN-16</span>, <span class="ref">RN-18</span>).</li>
</ul>
<p class="small" style="margin-top:14pt">Documento generado a partir de los requisitos v0.3 consolidada. Cualquier cambio en los requisitos o el cierre de un PI debe reflejarse en una nueva versión de esta especificación antes de llegar a la subcontrata.</p>
</body></html>""")
    return "\n".join(H)

if __name__ == "__main__":
    if sys.argv[1] == "dot":
        write_dots()
    else:
        open(f"{OUT}/spec.html", "w").write(build_html())
