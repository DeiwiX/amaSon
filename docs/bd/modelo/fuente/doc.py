"""Genera el documento del modelo de datos (HTML + diagramas dot) a partir de modelo.py."""
import html, os, re, sys
import importlib.util
_sp = importlib.util.spec_from_file_location("enunciado", os.environ.get("ENUNCIADO", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "fuente", "enunciado.py")))
E = importlib.util.module_from_spec(_sp); _sp.loader.exec_module(E)  # reutiliza el estilo corporativo
import motor, modelo  # noqa
from motor import MODULOS, TABLAS, orden_modulos, orden_tablas, columnas_completas, fks
import extra

VERSION = "1.0-borrador"
FECHA = "11 de diciembre de 2026"
OUT = "doc"
os.makedirs(f"{OUT}/dot", exist_ok=True)
esc = html.escape
CONTROL = {"creado_en", "creado_por", "actualizado_en", "actualizado_por"}
BAJA = {"estado", "fecha_alta", "fecha_baja", "motivo_baja"}


def pk_de(t):
    return t["pk"] or ["id"]


def uniq_sets(t):
    s = [[c.nombre] for c in columnas_completas(t) if c.uk]
    s += [[x.strip() for x in u.split(",")] for u in t["uniques"]]
    return s


# ------------------------------------------------------------------ diagramas
def nodo(t, ext=False):
    n = t["nombre"]
    if ext:
        return f'"{n}" [shape=box style="rounded,dashed" color="#9CA3AF" fontcolor="#6B7280" fontsize=9 label="{n}"];'
    filas = [f'<TR><TD BGCOLOR="#111A2E" ALIGN="LEFT"><FONT COLOR="#FFFFFF"><B>{n}</B></FONT></TD></TR>']
    pk = pk_de(t)
    for c in columnas_completas(t):
        if c.nombre in CONTROL or (t["baja"] and c.nombre in BAJA and c.nombre != "estado"):
            continue
        marca = ("PK " if c.nombre in pk else "") + ("FK " if c.fk else "") + ("UK " if c.uk else "")
        txt = esc(f"{marca}{c.nombre}{'' if not c.nulo else ' ?'}")
        if c.nombre in pk:
            txt = f"<B>{txt}</B>"
        elif c.fk:
            txt = f'<FONT COLOR="#1E3FBF">{txt}</FONT>'
        filas.append(f'<TR><TD ALIGN="LEFT" PORT="{c.nombre}">{txt}</TD></TR>')
    if t["baja"]:
        filas.append('<TR><TD ALIGN="LEFT"><FONT COLOR="#6B7280"><I>+ baja lógica</I></FONT></TD></TR>')
    lab = '<<TABLE BORDER="0" CELLBORDER="1" CELLSPACING="0" CELLPADDING="3" COLOR="#CBD2DC">' + "".join(filas) + "</TABLE>>"
    return f'"{n}" [shape=plain fontsize=9 label={lab}];'


def arista(t, c):
    # muchos (hijo) -> uno (padre). Opcional si la FK admite nulos. 1:1 si la FK es única.
    uno_a_uno = c.uk or any(u == [c.nombre] for u in uniq_sets(t))
    cola = ("teeodot" if c.nulo else "teetee") if uno_a_uno else ("crowodot" if c.nulo else "crowtee")
    cabeza = "teeodot" if c.nulo else "teetee"
    estilo = "dashed" if c.nulo else "solid"
    return (f'"{t["nombre"]}":"{c.nombre}" -> "{c.fk}" [dir=both arrowtail={cola} arrowhead={cabeza} style={estilo} '
            f'color="#475569" arrowsize=0.7];')


def dot_modulo(m):
    loc = MODULOS[m]["tablas"]
    ext, ed = set(), []
    for n in loc:
        t = TABLAS[n]
        for c in fks(t):
            if c.fk not in loc and c.fk.startswith("ident_usuario"):
                continue  # el usuario se omite en los diagramas por legibilidad (auditoría, responsables)
            if c.fk not in loc:
                ext.add(c.fk)
            ed.append(arista(t, c))
    out = ['digraph G { graph [rankdir=LR fontname="Arial" nodesep=0.25 ranksep=0.6 pad=0.1] node [fontname="Arial"] edge [fontname="Arial"];']
    out += [nodo(TABLAS[n]) for n in loc]
    out += [nodo(TABLAS[n], True) for n in sorted(ext)]
    out += ed
    out.append("}")
    return "\n".join(out)


def dot_modulos():
    out = ['digraph G { graph [rankdir=BT fontname="Arial" nodesep=0.3 ranksep=0.45] node [fontname="Arial" shape=box style="rounded,filled" fillcolor="#F5F7FA" color="#111A2E" fontsize=10] edge [color="#1E3FBF" arrowsize=0.6];']
    for m in orden_modulos():
        out.append(f'"{m}" [label=<<B>{m}</B><BR/><FONT POINT-SIZE="8">{len(MODULOS[m]["tablas"])} tablas</FONT>>];')
    for m in orden_modulos():
        # solo dependencias directas no implicadas por otra (reducción transitiva) para que se lea
        deps = MODULOS[m]["depende"]
        for d in deps:
            if not any(d in motor.cierre(o) for o in deps if o != d):
                out.append(f'"{m}" -> "{d}";')
    out.append("}")
    return "\n".join(out)


# ------------------------------------------------------------------ contenido
B = []
def h2(t): B.append(("h2", t))
def h3(t): B.append(("h3", t))
def p(t): B.append(("raw", f"<p>{t}</p>"))
def li(*xs): B.append(("raw", "<ul>" + "".join(f"<li>{x}</li>" for x in xs) + "</ul>"))
def note(t): B.append(("raw", f"<div class='note'>{t}</div>"))
def raw(t): B.append(("raw", t))
def svg(nombre, alto=None):
    raw(f"<div class='fig'><img src='svg/{nombre}.svg' style='max-width:100%;{('max-height:'+alto) if alto else ''}'></div>")

ntab = len(TABLAS); ncol = sum(len(columnas_completas(t)) for t in TABLAS.values())
nfk = sum(len(list(fks(t))) for t in TABLAS.values())
ntrig = sum(len(re.findall(r"CREATE TRIGGER", v)) for v in extra.EXTRA.values())
nvis = sum(len(re.findall(r"CREATE OR REPLACE VIEW", v)) for v in extra.EXTRA.values())
nchk = sum(len(t["checks"]) + (1 if t["baja"] else 0) for t in TABLAS.values())

h2("1. Objeto y alcance")
p(f"Este documento define la base de datos de referencia del ERP de amaSón, diseñada por el equipo sobre el documento de requisitos <b>v0.4</b>. "
  f"Es la versión con la que se comparan las entregas de la subcontrata: modelo entidad-relación, modelo relacional y normalización. "
  f"El script SQL que la crea se ha probado en <b>MariaDB 10.11</b> y se entrega aparte, un archivo por módulo.")
raw(f"""<table class='ctl'><tr><th>Elemento</th><th>Cantidad</th></tr>
<tr><td>Módulos</td><td>{len(MODULOS)}</td></tr><tr><td>Tablas</td><td>{ntab} (más <code>nucleo_modulo</code>, que ya crea el backend)</td></tr>
<tr><td>Columnas</td><td>{ncol}</td></tr><tr><td>Claves ajenas</td><td>{nfk}</td></tr>
<tr><td>Restricciones CHECK</td><td>{nchk} de tabla, más las de validez JSON</td></tr>
<tr><td>Disparadores</td><td>{ntrig}</td></tr><tr><td>Vistas</td><td>{nvis}</td></tr></table>""")

h2("2. Convenciones")
li("Motor <b>MariaDB 10.11 LTS</b>, tablas InnoDB, juego de caracteres <code>utf8mb4</code> con intercalación <code>utf8mb4_unicode_ci</code> (ADR-0002).",
   "Nombres en español, en minúsculas y solo ASCII: sin tildes ni eñes (ADR-0006). Cada tabla lleva el prefijo de su módulo: <code>envios_paquete</code> (ADR-0005).",
   "Clave primaria <code>id BIGINT UNSIGNED AUTO_INCREMENT</code>, salvo catálogos con clave natural (<code>nucleo_parametro</code>, <code>envios_estado</code>) y tablas de clave compuesta (<code>almacen_existencia</code>, <code>reparto_posicion</code>).",
   "Los códigos visibles (CLI-, EMP-, PRV-, ART-...) son claves alternativas únicas, no claves primarias (PI-97).",
   "Importes en céntimos, enteros <code>BIGINT</code> con sufijo <code>_cent</code>, y una columna <code>moneda CHAR(3)</code> ISO 4217 por registro, sin valor por defecto (el parámetro <code>moneda.defecto</code> lo da el servicio); las líneas heredan la moneda de su cabecera (ADR-0007, RNF-16).",
   "Fechas y horas en UTC, <code>DATETIME(3)</code>.",
   "Baja lógica en las entidades maestras: <code>estado</code> alta o baja, <code>fecha_alta</code>, <code>fecha_baja</code>, <code>motivo_baja</code>. Una baja admite volver a dar de alta; el borrado definitivo es aparte (PI-98).",
   "Columnas de control en casi todas las tablas: <code>creado_en</code>, <code>creado_por</code>, <code>actualizado_en</code>, <code>actualizado_por</code>. No llevan clave ajena: la trazabilidad completa está en <code>nucleo_auditoria</code>.",
   "DNI y firma de la prueba de entrega se guardan cifrados por campo (<code>VARBINARY</code>); la clave no está en la base de datos.",
   "Textos e imágenes de la aplicación en la base de datos (RF-139, RN-27): <code>nucleo_contenido_texto</code> y <code>nucleo_contenido_imagen</code>, por clave estable (<code>pantalla.elemento</code>) e idioma, con versión vigente; cada cambio guarda la versión anterior en <code>nucleo_contenido_version</code> (RF-140, RNF-08). Las imágenes de la interfaz se guardan en la propia base de datos (<code>MEDIUMBLOB</code>, máximo según <code>contenidos.imagen_max_bytes</code>), a diferencia de los documentos de negocio, que van en MinIO. Editan el administrador y el superadministrador (PI-115); alcance según PI-116.")
h3("Reglas de claves ajenas entre módulos")
li("Un módulo solo referencia tablas de los módulos de los que depende; el grafo de dependencias no tiene ciclos y es también el orden de creación.",
   "Toda clave ajena apunta a la clave primaria de la tabla referenciada.",
   "Entre módulos, siempre <code>ON DELETE RESTRICT</code> y <code>ON UPDATE RESTRICT</code>. <code>CASCADE</code> solo dentro de un módulo, para tablas de detalle (líneas, versiones, horarios).",
   "Si dos módulos se necesitan mutuamente, la relación la guarda el módulo superior, o se sincroniza por evento (columnas señaladas en el apartado 6).")

h2("3. Módulos y dependencias")
p("Cada flecha indica «depende de». Se muestran solo las dependencias directas que no se deducen de otras.")
svg("modulos", "150mm")
raw("<table class='ctl'><tr><th>Orden</th><th>Módulo</th><th>Depende de</th><th>Tablas</th></tr>" + "".join(
    f"<tr><td>{i}</td><td><b>{m}</b><br><span class='legend'>{esc(MODULOS[m]['nombre'])}</span></td><td>{', '.join(MODULOS[m]['depende']) or '—'}</td><td>{len(MODULOS[m]['tablas'])}</td></tr>"
    for i, m in enumerate(orden_modulos(), 1)) + "</table>")

raw("<div class='pb'></div>")
h2("4. Modelo entidad-relación")
p("Un diagrama por módulo, en notación de pata de gallo. Las tablas de otros módulos aparecen con borde discontinuo. "
  "Línea continua: participación obligatoria del lado hijo; discontinua: la clave ajena admite nulos. "
  "Por legibilidad se omiten las relaciones con <code>ident_usuario</code> que solo registran responsables (quién autorizó, quién atendió); figuran en el diccionario.")
for i, m in enumerate(orden_modulos()):
    md = MODULOS[m]
    if i:
        raw("<div class='pb'></div>")
    h3(f"{m} · {md['nombre']}")
    p(esc(md["desc"]))
    svg(f"er_{m}", "200mm")

h2("5. Modelo relacional")
p("Notación: <u>subrayado</u> clave primaria; <i>cursiva</i> clave ajena, con su destino; <b>UK</b> claves alternativas; ? admite nulos. "
  "Las columnas de control y de baja lógica se indican al final de cada relación.")
for m in orden_modulos():
    h3(m)
    for n in orden_tablas(m):
        t = TABLAS[n]; pk = pk_de(t); partes = []
        for c in columnas_completas(t):
            if c.nombre in CONTROL or (t["baja"] and c.nombre in BAJA):
                continue
            s = esc(c.nombre) + ("?" if c.nulo else "")
            if c.fk:
                s = f"<i>{s}</i>→{c.fk}"
            if c.nombre in pk:
                s = f"<u>{s}</u>"
            partes.append(s)
        sufijo = []
        if t["baja"]: sufijo.append("baja lógica")
        if t["auditoria"] and not t["solo_insercion"]: sufijo.append("control")
        uks = ["(" + ", ".join(u) + ")" for u in uniq_sets(t)]
        raw(f"<div class='rel'><b>{n}</b>({', '.join(partes)})"
            + (f" <span class='legend'>+ {', '.join(sufijo)}</span>" if sufijo else "")
            + (f"<br><span class='legend'>UK: {' '.join(uks)}</span>" if uks else "") + "</div>")

h2("6. Normalización")
p("Todas las tablas están, como mínimo, en <b>tercera forma normal</b> y en forma normal de Boyce-Codd salvo las excepciones deliberadas que se listan. Criterios aplicados:")
li("<b>1FN.</b> Ningún atributo multivaluado: teléfonos y direcciones de un cliente, horarios, participantes de un correo, impuestos de una factura de proveedor o paquetes de un envío van en tablas propias. Los únicos valores compuestos son columnas JSON de características libres (<code>caracteristicas</code>, <code>propiedades</code>, <code>datos</code> de la solicitud), que nunca se consultan por partes ni participan en claves.",
   "<b>2FN.</b> Las tablas con clave compuesta (<code>almacen_existencia</code>, <code>reparto_posicion</code>) solo tienen atributos que dependen de la clave entera. En las líneas de documento la clave es <code>id</code>; el par (documento, número de línea) es clave alternativa.",
   "<b>3FN.</b> Ningún atributo no clave depende de otro no clave: la dirección es una entidad aparte, el cliente de una devolución se obtiene del envío original, los totales del pedido se calculan desde las líneas y el estado de cobro de una factura se calcula con la vista <code>facturacion_v_saldo</code>.",
   "<b>Fotos de un momento.</b> Precio y porcentaje de impuesto en líneas de pedido y de factura se copian al crear la línea. No es redundancia: dependen de la línea, porque el precio del artículo o el tipo de IVA pueden cambiar después.")
h3("Datos derivados que se guardan a propósito")
raw("<table class='ctl'><tr><th>Tabla</th><th>Motivo</th></tr>" + "".join(
    f"<tr><td><b>{n}</b></td><td>{esc(x)}</td></tr>" for n, t in TABLAS.items() for x in t["notas"]) + "</table>")

h2("7. Reglas que garantiza la base de datos")
p("Además de claves primarias, únicas y ajenas, la base de datos impide estados incoherentes con restricciones CHECK, disparadores y vistas. "
  "El resto de reglas de negocio (plazos, avisos, permisos) las aplica el backend.")
h3("Disparadores")
li("<code>flota_asignacion</code>: un vehículo no puede tener dos asignaciones que se solapen en el tiempo.",
   "<code>facturacion_albaran_linea</code>: lo servido en albaranes no anulados no supera lo pedido (entregas parciales, PI-102) y la línea pertenece al pedido del albarán.",
   "<code>facturacion_albaran</code>: un albarán solo se factura al cliente de su pedido (RN-22).",
   "<code>facturacion_factura_linea</code>: solo se factura una línea de albarán si su albarán ya está ligado a esa factura; un albarán va a una sola factura (RF-122). El servicio liga el albarán en la misma transacción.",
   "<code>facturacion_pago_aplicacion</code>: un pago solo se aplica a facturas, envíos o devoluciones de su misma moneda (no hay cambio de divisa, PI-113).")
note("Los disparadores solo validan: no modifican otras tablas. Los que suman cantidades o buscan solapes leen sin bloqueo, así que dos transacciones simultáneas podrían pasar las dos. La garantía real la da el servicio bloqueando la fila padre (<code>SELECT ... FOR UPDATE</code>); el disparador es una red de seguridad.")
h3("Vistas")
li("<code>facturacion_v_saldo</code>: cobrado, pendiente y estado de cobro de cada factura: pendiente, parcial, pagada o vencida (PI-104).",
   "<code>correo_v_colaborador</code>: direcciones externas a las que se puede escribir y cuyo correo se entrega: empresas cliente, proveedores, puntos de recogida y sus contactos de alta, y contactos de confianza (RF-95, RF-96, PI-114): colaborador es la empresa que usa los servicios de amaSón, es punto de recogida o entrega, o vende sus productos a través de amaSón.",
   "<code>facturacion_v_iva_trimestre</code> y <code>compras_v_iva_trimestre</code>: base y cuota de IVA repercutido y soportado por trimestre y tipo (PI-101).")
h3("Restricciones CHECK por tabla")
raw("<table class='ctl'><tr><th>Tabla</th><th>Condición</th></tr>" + "".join(
    f"<tr><td>{n}</td><td><code>{esc(ck)}</code></td></tr>" for n, t in TABLAS.items() for ck in t["checks"]) + "</table>")
h3("Datos iniciales")
p("El script carga los roles de la sección 8 de requisitos, los departamentos, los estados de envío (PI-12), los tipos de IVA y los parámetros con los valores de los PI respondidos, cada uno en el script de su módulo para que un módulo inactivo no deje parámetros (días de devolución, intentos de entrega, umbral de stock, papelera, retención de auditoría...).")

h2("8. Puntos provisionales")
p("Estas tablas dependen de puntos todavía abiertos o de propuestas no aprobadas. Su estructura puede cambiar cuando se cierren.")
raw("<table class='ctl'><tr><th>Tabla</th><th>Depende de</th></tr>" + "".join(
    f"<tr><td><b>{n}</b></td><td>{t['prov']}</td></tr>" for n, t in TABLAS.items() if t["prov"]) + "</table>")
li("Permisos por usuario y por carpeta: aplazados hasta cerrar la matriz de permisos (PI-67).",
   "Pagos a plazos con calendario de cuotas: aplazados; hoy la modalidad «plazos» se registra en el pago.")

h2("9. Diccionario de datos")
p("Tipos tal como se crean en MariaDB. Las columnas de control (<code>creado_en</code>, <code>creado_por</code>, <code>actualizado_en</code>, <code>actualizado_por</code>) y las de baja lógica se describen en el apartado 2 y no se repiten.")
for m in orden_modulos():
    for n in orden_tablas(m):
        t = TABLAS[n]; pk = pk_de(t)
        filas = []
        for c in columnas_completas(t):
            if c.nombre in CONTROL or (t["baja"] and c.nombre in BAJA):
                continue
            k = " ".join(x for x in ["PK" if c.nombre in pk else "", "FK" if c.fk else "", "UK" if c.uk else ""] if x)
            tipo = c.tipo + (" (generada)" if c.gen else "")
            desc = c.desc + (f" → {c.fk}" if c.fk else "") + (f" Por defecto: {c.default}." if c.default else "")
            filas.append(f"<tr><td><b>{c.nombre}</b></td><td>{esc(tipo)}</td><td>{'sí' if c.nulo else ''}</td><td>{k}</td><td>{esc(desc)}</td></tr>")
        raw(f"<div class='dic'><div class='dt'><b>{n}</b> <span class='legend'>{esc(t['desc'])} <i>{esc(t['refs'])}</i></span></div>"
            "<table class='ctl dict'><tr><th>Columna</th><th>Tipo</th><th>Nulo</th><th>Clave</th><th>Descripción</th></tr>" + "".join(filas) + "</table></div>")

# ------------------------------------------------------------------ salida
CSS = E.CSS + """
.fig { text-align: center; margin: 6pt 0 10pt; }
.rel { font-family: 'Inter'; font-size: 8.4pt; margin: 3pt 0 5pt; padding-left: 8pt; border-left: 1.5pt solid #CBD2DC; page-break-inside: avoid; }
table.ctl code, .rel code { font-size: 7.6pt; }
table.dict { font-size: 7.6pt; margin-top: 2pt; table-layout: fixed; }
table.dict th:nth-child(1){width:24%} table.dict th:nth-child(2){width:22%} table.dict th:nth-child(3){width:6%} table.dict th:nth-child(4){width:8%}
table.dict td { word-break: break-word; }
table.dict td:first-child { white-space: nowrap; }
table.dict td:nth-child(2) { color: #4B5563; }
.dic { page-break-inside: auto; margin-top: 10pt; }
.dt { page-break-after: avoid; }
code { font-family: 'JetBrains Mono', monospace; font-size: 8.4pt; color: #111A2E; }
"""
toc, body = [], []
for kind, t in B:
    if kind == "h2":
        num, title = t.split(". ", 1); toc.append(("l1", num, title))
        body.append(f"<h2><span class='num'>{num}</span>{esc(title)}</h2>")
    elif kind == "h3":
        body.append(f"<h3>{esc(t)}</h3>")
    else:
        body.append(t)
toc_html = "".join(f"<div class='l1'><span>{n}. {esc(tt)}</span></div>" for _, n, tt in toc)
doc = (f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><title>amaSón · Modelo de datos</title><style>{CSS}</style></head><body>"
       f"<h2 style='margin-top:0'>Índice</h2><div class='toc'>{toc_html}</div><div class='pb'></div>{''.join(body)}</body></html>")
open(f"{OUT}/modelo.html", "w").write(doc)
portada = f"""<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><style>{E.COVER_CSS}</style></head><body><div class="page">
<div class="top"><div class="logo"><i></i>amaSón</div></div><div class="rule"></div>
<div class="title"><div class="over">Especificación técnica · Base de datos</div>
<h1>Modelo de datos<br>de referencia</h1>
<div class="sub">Modelo entidad-relación, modelo relacional, normalización y diccionario de datos de la base de datos del ERP.</div>
<div class="bar"></div></div>
<table class="meta">
<tr><td>Referencia</td><td>AMS-BD-MOD</td></tr>
<tr><td>Versión</td><td>{VERSION} · Para revisión del equipo</td></tr>
<tr><td>Fecha</td><td>{FECHA}</td></tr>
<tr><td>Base</td><td>Documento maestro de requisitos v0.4 · ADR-0002, 0005, 0006 y 0007</td></tr>
<tr><td>Contenido</td><td>{len(MODULOS)} módulos, {ntab} tablas, {nfk} claves ajenas, {ntrig} disparadores y {nvis} vistas, probado en MariaDB 10.11</td></tr>
</table>
<div class="band"><span><span class="acc"></span><b>amaSón</b> · Renovación del sistema de información</span><span>Documento vivo · sujeto a nuevas versiones</span></div>
</div></body></html>"""
open(f"{OUT}/portada.html", "w").write(portada)
open(f"{OUT}/dot/modulos.dot", "w").write(dot_modulos())
for m in orden_modulos():
    open(f"{OUT}/dot/er_{m}.dot", "w").write(dot_modulo(m))
print("ok", ntab, nfk, ntrig, nvis)
