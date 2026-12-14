"""Enunciado de la base de datos para un grupo de la subcontrata.

Es el enunciado vigente (enunciado.py) completo, con un apartado 2 propio del grupo
y aclaraciones en recuadro tras los supuestos en los que su última entrega no se
ajusta. Describe el negocio, no la solución: las aclaraciones dicen qué ocurre en la
realidad y qué no encajaba en la entrega, nunca cómo modelarlo.

Uso: GRUPO=1|2 SALIDA=<carpeta> python3 enunciado_grupo.py
     y después node render_enunciado.js <salida.pdf> "0.5 · grupo N" en esa carpeta.
"""
import html, os, importlib.util
DIR = os.path.dirname(os.path.abspath(__file__))
_sp = importlib.util.spec_from_file_location("enunciado", os.path.join(DIR, "enunciado.py"))
E = importlib.util.module_from_spec(_sp); _sp.loader.exec_module(E)

GRUPO = os.environ.get("GRUPO", "1")
assert GRUPO in ("1", "2"), "GRUPO debe ser 1 o 2"
FECHA = "14 de diciembre de 2026"

ENTREGA = {"1": "vuestra segunda entrega (E-R corregido)",
           "2": "vuestra primera entrega (MER v0.3)"}[GRUPO]

NOTA = (f"<b>Qué cambia para vosotros.</b> Este enunciado sustituye al v0.3 con el que trabajasteis: es el enunciado vigente (v{E.VERSION}) completo. "
        "Muchos supuestos han cambiado, se han añadido otros y la numeración S-xx ya no coincide, así que conviene leerlo entero. "
        f"Donde {ENTREGA} no se ajusta a lo que aquí se describe, el supuesto va seguido de una <b>aclaración</b> en recuadro. "
        "Las aclaraciones explican el negocio, no la solución: el diseño sigue siendo vuestro.")

# ---------------------------------------------------------------- apartado 2
QUE_SE_PIDE = {
"1": [
 ("p", "A partir de este enunciado y de vuestra entrega anterior se pide una nueva versión del diseño, con los siguientes entregables:"),
 ("li", ["<b>Modelo entidad-relación</b> actualizado a este enunciado. Mantened la notación, las participaciones y las notas por página que ya usáis, que están bien resueltas.",
         "<b>Modelo relacional</b> obtenido por transformación del E-R, con claves primarias, ajenas y alternativas, y justificación de las decisiones de transformación (jerarquías, relaciones N:M, relaciones ternarias, atributos multivaluados).",
         "<b>Normalización</b> de todas las relaciones hasta tercera forma normal como mínimo, y forma normal de Boyce-Codd cuando proceda, con las dependencias funcionales consideradas y la justificación escrita de cualquier dato derivado que se guarde."]),
 ("p", "En esta entrega, además:"),
 ("li", ["Citad los supuestos con la numeración de este enunciado, que no coincide con la de la v0.3.",
         "Acompañad la entrega de un número de versión y de una lista de cambios respecto a la anterior.",
         "Si algún supuesto os parece ambiguo, señaladlo como pregunta en lugar de decidir por vuestra cuenta."]),
],
"2": [
 ("p", "A partir de este enunciado y de vuestra entrega anterior se pide una nueva versión del diseño, con los siguientes entregables:"),
 ("li", ["<b>Modelo entidad-relación</b> conceptual, con entidades, atributos, identificadores, relaciones, cardinalidades, participación y jerarquías si se usan.",
         "<b>Modelo relacional</b> obtenido por transformación del E-R, con claves primarias, ajenas y alternativas, y justificación de las decisiones de transformación (jerarquías, relaciones N:M, relaciones ternarias, atributos multivaluados).",
         "<b>Normalización</b> de todas las relaciones hasta tercera forma normal como mínimo, y forma normal de Boyce-Codd cuando proceda, con las dependencias funcionales consideradas y la justificación escrita de cualquier dato derivado que se guarde."]),
 ("p", "Vuestra entrega anterior está bien organizada por módulos y sus notas de diseño son acertadas; conviene mantener ambas cosas. Para que el diseño se pueda revisar, esta vez el E-R debe cumplir también estas condiciones:"),
 ("li", ["El E-R es conceptual: no lleva claves ajenas como atributos. Toda referencia entre entidades se expresa como relación, y una sola vez. Las claves ajenas aparecen después, en el modelo relacional.",
         "Cada extremo de cada relación indica su participación mínima y máxima, no solo la razón (1:N, N:M). La leyenda explica la notación usada.",
         "Cada atributo guarda un solo dato. Un nombre con barra («envío/pedido») o en plural («fechas») indica que hay varios datos o una relación escondida.",
         "Cada entidad se define completa en una sola página; si aparece en otras, se marca como copia de referencia.",
         "Cada entidad, relación y atributo cita el supuesto S-xx del que procede.",
         "La entrega lleva número de versión y, si algún supuesto os parece ambiguo, lo señaláis como pregunta en lugar de decidir por vuestra cuenta."]),
]}

# ------------------------------------------------------------ aclaraciones
# (inicio del texto del supuesto, aclaración). Solo hechos del negocio y lo que no encajaba.
ACL = {
"1": [
 ("De cada envío se guarda el cliente",
  "En vuestra entrega, todo envío tenía obligatoriamente un cliente y una tarifa. En la realidad, un particular puede enviar algo sin estar dado de alta como cliente, y al registrar un envío su precio todavía no se ha calculado."),
 ("Un envío se compone de uno o varios paquetes",
  "En vuestra entrega, el paquete se identificaba por su código QR. Ese código va impreso en una etiqueta que puede estropearse y reimprimirse con otro código, y reetiquetar un paquete no debe obligar a cambiar nada de lo que se refiere a él (eventos, intentos, paradas, incidencias). El código sigue siendo único."),
 ("Cada intento de entrega o recogida",
  "En vuestra entrega, la negativa a firmar era un dato de la verificación de entrega. Si el receptor se niega a firmar no hay entrega y, por tanto, tampoco hay nada que verificar: lo que queda registrado es lo ocurrido en ese intento."),
 ("El cliente y el repartidor pueden intercambiar",
  "La mensajería interna entre empleados es el propio correo corporativo, así que no existen conversaciones entre usuarios. Los únicos mensajes fuera del correo son estos, entre cliente y repartidor, y siempre de un envío."),
],
"2": [
 ("~ Cualquier persona que entre en el sistema",
  "En vuestra entrega, una nota decía que el usuario se especializa en empleado, cliente o punto de recogida, pero el diagrama solo lo unía con el empleado. En la realidad hay empleados, clientes y puntos sin usuario,: cada uno puede tener, o no, el suyo."),
 ("Existen roles predefinidos",
  "En vuestra entrega, el departamento y quién concedió el rol eran textos. Son un departamento y un usuario que existen en el sistema: si un departamento cambia de nombre, sus asignaciones deben seguir siendo suyas. Un usuario puede tener el mismo rol en periodos distintos."),
 ("~ Las acciones protegidas del sistema",
  "En vuestra entrega, un rol incluía permisos sin más. Cada concesión puede limitarse además a un departamento y tiene un alcance, y ambos datos son de la concesión, no del rol ni del permiso."),
 ("~ Toda acción relevante queda registrada",
  "Los procesos automáticos también dejan registros, sin usuario. El registro guarda además el departamento del dato afectado, que en vuestra entrega no aparecía."),
 ("Cada cliente tiene sus propias condiciones",
  "En vuestra entrega, la ficha de cliente no tenía estas condiciones y la de proveedor las resumía en un único dato. Una baja tampoco es solo una marca: hay que saber cuándo y por qué se dio, y la ficha puede volver a darse de alta sin perder su historial."),
 ("~ Las empresas que quieren colaborar",
  "En vuestra entrega, la solicitud de alta dependía de un cliente. Quien escribe a amaSón por primera vez todavía no es cliente, proveedor ni punto de recogida: la solicitud existe antes que cualquier ficha, y la ficha solo se crea al aprobarla. Quien la revisa es un usuario del sistema."),
 ("Algunos comercios actúan como puntos físicos",
  "En vuestra entrega, el punto de recogida no tenía dirección, horario, capacidad, custodia ni comisión, y no se relacionaba con nada. Un punto es origen o destino de envíos, lugar de paradas de las rutas y sitio donde puede estar un paquete."),
 ("Cada tipo de impuesto",
  "En vuestra entrega, el impuesto era un dato del artículo. Si cambia el porcentaje del IVA reducido, no debe haber que modificar ningún artículo, y los documentos ya emitidos conservan el porcentaje que tenían."),
 ("Cuando las existencias de un artículo bajan",
  "El stock se lleva por artículo y almacén, y la alerta también: en vuestra entrega solo dependía del artículo."),
 ("Por cada salida de mercancía",
  "El cliente de un albarán es siempre el de su pedido; en vuestra entrega se guardaba aparte, y podría llegar a contradecirlo."),
 ("Una factura se identifica por serie",
  "En vuestra entrega, un albarán podía estar en varias facturas. Un albarán se factura una sola vez."),
 ("Los tipos de paquete son configurables",
  "Las tarifas y los tipos de paquete se configuran en el sistema y tienen su propia vigencia, precio y límites; en vuestra entrega la tarifa era solo un dato del envío y los tipos de paquete no existían."),
 ("De cada envío se guarda el cliente",
  "En vuestra entrega, origen, destino y tarifa eran datos sueltos del envío. El origen y el destino son direcciones registradas o puntos de recogida, y la tarifa es una de las configuradas. Un envío puede no tener cliente (un particular sin ficha) ni, al principio, tarifa. Que un envío esté cancelado se sabe por su cancelación y su estado, sin repetirlo en otro dato."),
 ("Un envío se compone de uno o varios paquetes",
  "En vuestra entrega, el paquete se identificaba por su código QR. Ese código va impreso en una etiqueta que puede estropearse y reimprimirse con otro, y reetiquetar un paquete no debe obligar a cambiar nada de lo que se refiere a él. El código sigue siendo único."),
 ("Quien no está registrado puede consultar",
  "En vuestra entrega, el envío guardaba un código de verificación en claro. El código se envía al correo del interesado, sirve una sola vez y caduca; la base de datos no debe permitir conocerlo."),
 ("Un cliente puede solicitar la devolución",
  "En vuestra entrega, la devolución podía ser de un envío o de un pedido y guardaba su propio cliente. La devolución parte siempre de un envío, y su cliente es el de ese envío."),
 ("Una devolución autorizada genera",
  "En vuestra entrega, la devolución no estaba unida al envío que la lleva de vuelta."),
 ("Un cliente puede cancelar un pedido",
  "Una cancelación es de un pedido o de un envío, nunca de los dos a la vez ni de ninguno; en vuestra entrega era un único dato «envío/pedido»."),
 ("De cada vehículo se guarda matrícula",
  "En vuestra entrega, el vehículo se identificaba por su matrícula. Una matrícula puede cambiar, y eso no debe obligar a cambiar las asignaciones, rutas, posiciones ni mantenimientos del vehículo. La matrícula sigue siendo única."),
 ("Cada intento de entrega o recogida",
  "Si el receptor se niega a firmar no hay entrega: lo que queda registrado es lo ocurrido en ese intento."),
 ("Una entrega se verifica",
  "En vuestra entrega no había nada para la verificación de la entrega, que la v0.3 ya pedía. Solo existe cuando la entrega se ha producido."),
 ("El cliente y el repartidor pueden intercambiar",
  "La mensajería interna entre empleados es el propio correo corporativo, así que no existen conversaciones entre usuarios como las de vuestra entrega. Los únicos mensajes fuera del correo son estos, entre cliente y repartidor, y siempre de un envío."),
 ("La empresa guarda archivos",
  "En vuestra entrega, la carpeta superior era un dato suelto de la carpeta, sin relación con ella."),
 ("Cada vez que se sube un archivo nuevo",
  "Vuestra entrega no indicaba con qué algoritmo se calcula la huella."),
 ("~ Todos los trabajadores tienen un buzón",
  "Cada buzón es de un trabajador o de un departamento; en vuestra entrega no era de nadie. Ya no se distingue entre buzones internos y externos."),
 ("~ El círculo de confianza",
  "Vuestra entrega no recogía el círculo de confianza."),
 ("Las notificaciones las envía el propio sistema",
  "En vuestra entrega, el destinatario era un único dato «usuario/destino». Cuando el destinatario tiene cuenta, la notificación es de su usuario; cuando no, va a un correo o teléfono."),
]}

# ------------------------------------------------------------ construcción
def construir():
    B = list(E.B)
    i = next(k for k, (t, _) in enumerate(B) if t == "note" and "Novedades" in _)
    B[i] = ("note", NOTA)
    a = B.index(("h2", "2. Qué se pide"))
    b = next(k for k, (t, x) in enumerate(B) if t == "h2" and x.startswith("3."))
    B[a + 1:b] = QUE_SE_PIDE[GRUPO]
    # Sin marcas NUEVO/CAMBIA: son relativas a la v0.4 y el grupo viene de la v0.3.
    limpio = lambda x: x[2:] if x[:2] in ("+ ", "~ ") else x
    out = []
    pend = [(limpio(k), v) for k, v in ACL[GRUPO]]
    usados = set()
    for t, x in B:
        if t in ("s", "sp"):
            out.append((t, x))
            for k, v in pend:
                if limpio(x).startswith(k):
                    out.append(("acl", v)); usados.add(k)
        else:
            out.append((t, [limpio(y) for y in x] if t == "li" else x))
    falta = {k for k, _ in pend} - usados
    assert not falta, f"aclaraciones sin supuesto: {falta}"
    return out

def render():
    B = construir()
    idx = []; k = 0
    for t, x in B:
        if t in ("s", "sp"):
            k += 1; idx.append((x, k))
    B = [(t, [E.resolve(y, idx) for y in x] if isinstance(x, list) else E.resolve(x, idx)) for t, x in B]
    n = 0; nacl = 0; body = []; toc = []
    for t, x in B:
        if t == "h2":
            num, title = x.split(". ", 1); toc.append(("l1", num, title))
            body.append(f"<h2><span class='num'>{num}</span>{html.escape(title)}</h2>")
        elif t == "h3":
            toc.append(("l2", "", x)); body.append(f"<h3>{html.escape(x)}</h3>")
        elif t == "p":
            body.append(f"<p>{E.refs(x)}</p>")
        elif t in ("s", "sp"):
            n += 1
            cls = "sup prov" if t == "sp" else "sup"
            tag = "<span class='provtag'>PROVISIONAL</span>" if t == "sp" else ""
            x = x[2:] if x[:2] in ("+ ", "~ ") else x
            body.append(f"<div class='{cls}'><span class='sid'>S-{n:02d}</span><div class='tx'>{tag}{E.refs(x)}</div></div>")
        elif t == "acl":
            nacl += 1
            body.append(f"<div class='acl'><span class='at'>Aclaración</span>{x}</div>")
        elif t == "li":
            body.append("<ul>" + "".join(f"<li>{E.refs(y)}</li>" for y in x) + "</ul>")
        elif t == "note":
            body.append(f"<div class='note'>{E.refs(x)}</div>")
    nprov = sum(1 for t, _ in B if t == "sp")
    css = E.CSS + """
.acl { margin: 0 0 6pt 34pt; padding: 5pt 9pt; background: #EEF2FC; border-left: 2pt solid #1E3FBF; font-size: 9pt; text-align: justify; page-break-inside: avoid; }
.acl .at { display: inline-block; font-size: 6.8pt; font-weight: 700; letter-spacing: .8pt; text-transform: uppercase; color: #1E3FBF; margin-right: 6pt; }
"""
    toc_html = "".join(f"<div class='l1'><span>{num}. {html.escape(tt)}</span></div>" if lv == "l1" else f"<div class='l2'>{html.escape(tt)}</div>" for lv, num, tt in toc)
    doc = (f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><title>amaSón · Enunciado de la base de datos · Grupo {GRUPO}</title><style>{css}</style></head><body>"
           f"<h2 style='margin-top:0'>Índice</h2><div class='toc'>{toc_html}</div><div class='pb'></div>{''.join(body)}</body></html>")
    cov = E.cover_html(n, nprov)
    cov = cov.replace(f"<td>{E.VERSION} · Borrador para revisión</td>", f"<td>{E.VERSION} · Grupo {GRUPO}</td>")
    cov = cov.replace(f"<td>{E.FECHA}</td>", f"<td>{FECHA}</td>")
    cov = cov.replace("<tr><td>Destinatario</td><td>Empresa subcontratada para el diseño de la base de datos</td></tr>",
                      f"<tr><td>Destinatario</td><td>Empresa subcontratada para el diseño de la base de datos · Grupo {GRUPO}</td></tr>")
    cov = cov.replace("restricciones, preguntas de comprobación y ampliaciones previstas",
                      f"restricciones, preguntas de comprobación y ampliaciones previstas; {nacl} aclaraciones sobre {ENTREGA}")
    assert f"Grupo {GRUPO}</td>" in cov and "aclaraciones sobre" in cov
    return doc, cov, n, nprov, nacl

if __name__ == "__main__":
    out = os.environ.get("SALIDA", DIR)
    doc, cov, n, nprov, nacl = render()
    open(os.path.join(out, "enunciado.html"), "w").write(doc)
    open(os.path.join(out, "portada.html"), "w").write(cov)
    print(n, "supuestos,", nprov, "provisionales,", nacl, "aclaraciones")
