# Documento de cambios de la base de datos de amaSón (AMS-BD-CAM).
# Compara la base de datos que crean las migraciones del backend en main con el modelo de
# referencia y el enunciado que recibió la subcontrata (v0.6). Genera cambios.html y
# portada_cambios.html; se renderiza con render_cambios.js.
# Uso: python3 cambios.py && node render_cambios.js salida.pdf 0.7
import html, os
from enunciado import CSS, COVER_CSS, refs

OUT = os.path.dirname(os.path.abspath(__file__))
VERSION = "0.7"
FECHA = "16 de diciembre de 2026"
B = []
def h2(t): B.append(f"<h2><span class='num'>{t.split('. ',1)[0]}</span>{html.escape(t.split('. ',1)[1])}</h2>"); TOC.append(t)
def h3(t): B.append(f"<h3>{html.escape(t)}</h3>")
def p(t): B.append(f"<p>{refs(t)}</p>")
def note(t): B.append(f"<div class='note'>{refs(t)}</div>")
def li(*xs): B.append("<ul>" + "".join(f"<li>{refs(x)}</li>" for x in xs) + "</ul>")
def tabla(cab, filas, anchos=None):
    col = "".join(f"<col style='width:{a}'>" for a in anchos) if anchos else ""
    B.append("<table class='ctl'>" + col + "<tr>" + "".join(f"<th>{c}</th>" for c in cab) + "</tr>" +
             "".join("<tr>" + "".join(f"<td>{refs(c)}</td>" for c in f) + "</tr>" for f in filas) + "</table>")
TOC = []

# ---------------------------------------------------------------- contenido
h2("1. Punto de partida y método")
p("Este documento detalla los cambios hechos en la base de datos de amaSón desde la última versión que recibió la subcontrata: el <b>enunciado v0.6</b> y el <b>modelo de referencia v1.0-borrador</b> tal como estaban en el repositorio el 14 de diciembre de 2026 a las 13:44 (commit <code>b87b77b</code>, PR 35). Se toma ese momento porque es el último en el que el diseño entregado y el del equipo coincidían.")
p("Se toma como <b>base de datos actual</b> la que crean las migraciones del backend en la rama principal a 16 de diciembre de 2026 (commit <code>cb4d8a3</code>, PR 98): 40 migraciones de 13 módulos. No se ha consultado la base de datos real del servidor; las mismas migraciones son las que la crean allí.")
p("Para compararlas se cargaron las dos en una MariaDB 10.11 de pruebas (el esquema de referencia en una base y todas las migraciones, en orden, en otra) y se cruzaron tablas, columnas (tipo, nulos y valor por defecto), índices, claves ajenas, restricciones CHECK, vistas, disparadores y datos iniciales. Todo lo que no aparece en este documento es idéntico en las dos.")

h2("2. Resumen")
tabla(["", "Modelo de referencia (14 dic)", "Base de datos actual (16 dic)"], [
    ["Tablas", "81", "51"],
    ["Vistas", "4", "1 (<code>correo_v_colaborador</code>)"],
    ["Disparadores", "6", "0"],
    ["Claves ajenas", "174", "83"],
    ["Permisos sembrados / concesiones", "0 / 0", "85 / 271"],
    ["Parámetros sembrados", "15", "8"],
], ["34%", "33%", "33%"])
li("<b>6 tablas nuevas</b> que no estaban en el modelo: <code>nucleo_modulo</code>, <code>correo_salida</code>, <code>correo_entrega</code>, <code>envios_orden</code>, <code>envios_orden_evento</code> y <code>rrhh_documento</code> (apartado 3).",
   "<b>3 columnas nuevas y 1 cambiada</b> en tablas que ya existían: <code>catalogo_articulo.origen_stock</code>, <code>correo_buzon.siguiente_uid</code>, <code>correo_mensaje.uid_imap</code> y el valor «marketplace» en <code>pedidos_pedido.canal</code> (apartado 4).",
   "<b>Datos iniciales</b>: el catálogo de permisos y sus concesiones, un parámetro del filtro de spam y el logotipo (apartado 5).",
   "<b>Partes del modelo que todavía no se han construido</b>: compras, facturación, el ciclo completo de envíos, flota y reparto, con 36 tablas, 3 vistas y los 6 disparadores (apartado 6). Por eso la base de datos actual tiene menos tablas que el modelo.",
   "Las 45 tablas comunes a las dos (núcleo, identidad, documentos, notificaciones, terceros, RR. HH., correo, catálogo, almacén, pedidos y puntos de recogida) son idénticas salvo lo indicado: mismos índices, claves ajenas y restricciones.")
note("<b>RR. HH. ya forma parte de la base de datos actual.</b> El módulo de recursos humanos se fusionó en la rama principal el 16 de diciembre a las 12:08 (PR 93). Sus tablas <code>rrhh_empleado</code>, <code>rrhh_horario</code> y <code>rrhh_ausencia</code> son copia fiel del modelo; solo <code>rrhh_documento</code> es nueva. [RF-118, PI-101, PI-112]")

h2("3. Tablas nuevas")
h3("3.1. nucleo_modulo · módulos del sistema")
p("Estado de cada módulo del ERP (código, nombre, versión, si está activo y cuándo cambió). La actualiza el servidor al arrancar; desactivar un módulo solo cambia <code>activo</code> y nunca borra sus tablas ni sus datos. Existe desde la fase 0 del backend (11 dic) pero nunca se incluyó en el modelo de referencia. [RNF-08]")
tabla(["Columna", "Tipo", "Notas"], [
    ["codigo", "VARCHAR(64)", "Clave primaria."], ["nombre", "VARCHAR(128)", ""], ["version", "VARCHAR(32)", ""],
    ["activo", "BOOLEAN", "Por defecto falso."], ["actualizado", "DATETIME(3)", "Se actualiza solo en cada cambio."]], ["24%", "22%", "54%"])

h3("3.2. correo_salida · cola de envío al exterior")
p("PR 58 (14 dic). Cada correo enviado a direcciones de fuera (colaboradores validados y círculo de confianza) pasa por esta cola y se reintenta hasta que sale, para no perder ninguno. Marcada como [PROPUESTA] en el modelo. [RF-96, RNF-08, RNF-17]")
tabla(["Columna", "Tipo", "Notas"], [
    ["mensaje_id", "FK → correo_mensaje", "Única; borrado en cascada. Copia en «enviados» del remitente."],
    ["destinatarios", "JSON", "Direcciones de fuera. CHECK de JSON válido."],
    ["estado", "ENUM(pendiente, enviado, error)", "Por defecto pendiente."],
    ["intentos", "SMALLINT", "Por defecto 0."], ["proximo_intento", "DATETIME(3)", "Por defecto ahora."],
    ["ultimo_error", "VARCHAR(500)", "Opcional."], ["enviado_en", "DATETIME(3)", "Opcional."]], ["24%", "30%", "46%"])
p("Índice por <code>(estado, proximo_intento)</code>.")

h3("3.3. correo_entrega · cola de entrega interna por SMTP")
p("PR 98 (16 dic), decisión del Product Owner del mismo día: el correo entre trabajadores enviado desde la aplicación viaja por el servidor SMTP propio, que deja la copia en cada buzón. Misma forma que <code>correo_salida</code>, con estados <i>pendiente, entregado, error</i> y la columna <code>entregado_en</code> en lugar de <code>enviado_en</code>; los destinatarios son direcciones internas (trabajadores y buzones de departamento). [RF-95, RF-100, RNF-17, RNF-18, RNF-08]")

h3("3.4. envios_orden · orden de envío del Marketplace")
p("PR 84 (15 dic), flujo Marketplace → Logística de la 2ª reunión con Logística. Es el manifiesto con el que Logística admite, transporta y entrega la mercancía de un pedido comercial; no es el pedido ni lleva precios. Copia la dirección de entrega tal y como estaba al admitirla. [PROPUESTA · RL2] [RF-143, RF-144, PI-09, PI-120, PI-122]")
tabla(["Columna", "Tipo", "Notas"], [
    ["codigo", "VARCHAR(20)", "Único. ENV-2026-000123."],
    ["pedido_id", "FK → pedidos_pedido", "Pedido comercial que la origina (RN-22)."],
    ["pedido_codigo", "VARCHAR(20)", "Copia del número de pedido para el seguimiento público (PI-71)."],
    ["cliente_usuario_id", "FK → ident_usuario", "Opcional. Cuenta a la que avisar."],
    ["origen", "ENUM(almacen_propio, vendedor)", "PI-120."],
    ["almacen_id", "FK → almacen_almacen", "Obligatorio si y solo si el origen es un almacén propio (CHECK)."],
    ["unidades", "INT UNSIGNED", "Mayor que cero (CHECK)."],
    ["destinatario, linea1, linea2, codigo_postal, localidad, provincia, pais", "Texto", "Copia de la dirección; en España, código postal de 5 dígitos (CHECK)."],
    ["direccion_destino_id", "FK → terceros_direccion", "Opcional. Dirección de la libreta de la que se copió."],
    ["plazo_entrega", "DATE", "Fecha comprometida."],
    ["estado", "ENUM(recibida, en_preparacion, en_transito, en_reparto, entregada, incidencia, cancelada)", "Por defecto recibida."],
    ["creado_en/por, actualizado_en/por", "", "Columnas de control habituales."]], ["28%", "32%", "40%"])
p("Índices por <code>pedido_id</code>, <code>pedido_codigo</code> y <code>(estado, creado_en)</code>. La propia migración avisa de que esta tabla no está en el modelo de referencia y de que se revisará cuando se diseñe el ciclo completo de envíos (<code>envios_envio</code>, <code>envios_paquete</code>, <code>envios_evento</code>), al que la orden pasará a originar un envío de etiqueta comercial (PI-14).")

h3("3.5. envios_orden_evento · historial de la orden")
p("PR 84 (15 dic). Solo inserción: <code>orden_id</code> (FK), <code>estado</code> al que pasa (mismos valores que la orden), <code>momento</code>, <code>usuario_id</code> (FK opcional) y <code>nota</code> (obligatoria en una incidencia, la controla el servidor). Índice por <code>(orden_id, momento)</code>. [RF-25, RF-144, PI-122]")

h3("3.6. rrhh_documento · contratos y nóminas")
p("PR 93 (16 dic). Contratos y nóminas archivados como documentos de la gestión documental, sin cálculo de nóminas. [PROVISIONAL · PI-112] [RF-118, PI-101]")
tabla(["Columna", "Tipo", "Notas"], [
    ["empleado_id", "FK → rrhh_empleado", ""],
    ["documento_id", "FK → docs_documento", "Único: un documento se archiva una sola vez."],
    ["tipo", "ENUM(contrato, nomina, otro)", ""],
    ["periodo", "CHAR(7)", "Opcional. AAAA-MM de la nómina (CHECK con expresión regular)."],
    ["descripcion", "VARCHAR(255)", "Opcional."]], ["24%", "30%", "46%"])
p("Índice por <code>(empleado_id, tipo)</code>. En la v0.6 los contratos y nóminas no tenían estructura propia: se vinculaban al empleado con <code>docs_vinculo</code>.")

h2("4. Columnas nuevas y cambiadas")
tabla(["Tabla y columna", "Cambio", "Origen"], [
    ["catalogo_articulo.origen_stock", "Nueva: ENUM(almacen_propio, vendedor), por defecto almacen_propio. De dónde sale la mercancía al venderla en el Marketplace.", "PR 84 (15 dic) [PROVISIONAL · PI-120] [HU-21]"],
    ["pedidos_pedido.canal", "Cambia: añade el valor «marketplace» a portal, teléfono, correo y otro.", "PR 84 (15 dic) [PROPUESTA · RL2] [RF-143]"],
    ["correo_buzon.siguiente_uid", "Nueva: INT UNSIGNED, por defecto 1. Próximo UID IMAP del buzón.", "PR 64 (14 dic) [PROPUESTA] [RNF-17]"],
    ["correo_mensaje.uid_imap", "Nueva: INT UNSIGNED opcional. UID para IMAP; cambia al mover el correo de carpeta.", "PR 64 (14 dic) [PROPUESTA] [RNF-17]"]], ["28%", "46%", "26%"])
p("La carpeta «archivo» de <code>correo_mensaje.carpeta</code> ya estaba en el modelo de referencia del 14 dic, pero el enunciado v0.6 no la nombraba; la v0.7 la incluye. Lo mismo ocurre con el canal de las notificaciones, que en la base de datos es solo «aplicación» o «correo» y en el enunciado v0.6 incluía «mensajería».")

h2("5. Datos iniciales")
li("<b>Catálogo de permisos y concesiones.</b> El modelo de referencia no sembraba permisos; las migraciones cargan los de la matriz aprobada (PI-67, <code>docs/requisitos/permisos/matriz-permisos.md</code>): 85 permisos de 12 módulos (almacén 4, catálogo 6, correo 7, documentos 5, envíos 12, identidad 13, marketplace 1, notificaciones 1, pedidos 6, puntos 6, RR. HH. 11 y terceros 13) y 271 concesiones a roles. Desde el 14 dic se han añadido <code>correo.programa_enviar</code> (PR 64, administración y jefes), los 12 de envíos (PR 84), <code>marketplace.comprar</code> (PR 84, clientes) y los 11 de RR. HH. (PR 93, entre ellos <code>rrhh.mis_ausencias_solicitar</code>, añadido a la matriz el 16 dic). Después se gestionan a mano. [RN-17]",
   "<b>Parámetro nuevo</b> <code>correo.umbral_spam</code> = 4.0 (umbral del filtro de spam, validado por el Product Owner el 16 dic). [RF-99, PI-88]",
   "<b>Logotipo</b> <code>comun.logotipo</code> sembrado en <code>nucleo_contenido_imagen</code> (el modelo dejaba esa tabla vacía). [RF-139]",
   "Roles (12), departamentos (6), tipos de impuesto (4) y textos de ejemplo (6) son iguales en las dos.")

h2("6. Lo que la base de datos actual todavía no tiene")
p("Estas partes del modelo de referencia no se han construido todavía, así que no existen en la base de datos actual. No se han retirado del diseño: volverán cuando se desarrollen sus módulos, revisadas tabla por tabla. En el enunciado v0.7 pasan a «Ampliaciones y cambios previstos».")
tabla(["Módulo", "Tablas, vistas y disparadores del modelo que faltan"], [
    ["compras", "compras_pedido, compras_linea, compras_factura, compras_factura_impuesto, compras_pago; vista compras_v_iva_trimestre."],
    ["envios", "envios_tipo_paquete, envios_tarifa, envios_estado, envios_envio, envios_paquete, envios_evento, envios_codigo_consulta, envios_incidencia, envios_devolucion, envios_cancelacion. Hoy el módulo solo tiene la orden de envío del Marketplace (apartado 3.4)."],
    ["flota", "flota_taller, flota_vehiculo, flota_asignacion, flota_mantenimiento; disparadores flota_asignacion_bi y _bu."],
    ["reparto", "reparto_zona, reparto_ruta, reparto_parada, reparto_parada_paquete, reparto_intento, reparto_prueba_entrega, reparto_posicion, reparto_pausa, reparto_alerta, reparto_mensaje."],
    ["facturacion", "facturacion_albaran, facturacion_albaran_linea, facturacion_factura, facturacion_factura_linea, facturacion_pago, facturacion_pago_aplicacion, facturacion_reclamacion; vistas facturacion_v_iva_trimestre y facturacion_v_saldo; disparadores de albarán, líneas y aplicación de pagos."]], ["18%", "82%"])
p("Tampoco están los parámetros de esos módulos: <code>devolucion.dias</code>, <code>flota.capacidad_kg_defecto</code> y los seis de <code>reparto.*</code>.")

h2("7. Cronología de las migraciones")
p("Migraciones añadidas a la rama principal después del 14 dic a las 13:44. Las anteriores (núcleo, identidad, documentos, terceros, puntos, correo inicial, notificaciones, catálogo, almacén y pedidos) ya eran copia fiel del modelo.")
tabla(["Fecha", "PR", "Migración", "Qué cambia"], [
    ["14 dic", "58", "correo_salida_smtp", "Tabla correo_salida."],
    ["14 dic", "64", "correo_uid_imap", "Columnas siguiente_uid y uid_imap."],
    ["14 dic", "64", "correo_programa_enviar", "Permiso correo.programa_enviar."],
    ["15 dic", "84", "pedidos_canal_marketplace", "Valor «marketplace» en el canal del pedido."],
    ["15 dic", "84", "catalogo_origen_stock", "Columna origen_stock del artículo."],
    ["15 dic", "84", "marketplace_datos_iniciales", "Permiso marketplace.comprar. El módulo no tiene tablas propias."],
    ["15 dic", "84", "envios_ordenes y envios_datos_iniciales", "Tablas envios_orden y envios_orden_evento; 12 permisos de envíos."],
    ["16 dic", "93", "rrhh_tablas_iniciales y rrhh_datos_iniciales", "Módulo RR. HH. (4 tablas, rrhh_documento nueva); 11 permisos."],
    ["16 dic", "98", "correo_entrega_smtp", "Tabla correo_entrega."]], ["10%", "7%", "35%", "48%"])

h2("8. Cambios en el enunciado (v0.6 → v0.7)")
p("El enunciado v0.7 describe exactamente la base de datos actual, como pidió el Product Owner el 16 dic: 42 supuestos (3 provisionales) frente a los 67 de la v0.6. Los códigos S-xx se han renumerado.")
li("<b>Nuevos</b>: contratos y nóminas del empleado (S-09); orden de envío del Marketplace (S-28) y su historial (S-29); cola de salida (S-37) y cola de entrega (S-38) del correo; módulos del sistema (S-42).",
   "<b>Cambian</b>: horario y ausencias, que el empleado puede pedir (S-08); artículo con origen de la mercancía (S-19); movimientos de stock con su tipo de origen (S-24); pedido con canal Marketplace y grado de servicio (S-26); moneda (S-27); papelera que se vacía a mano (S-31); vínculos de documentos (S-33); correo con carpeta «archivo» y números IMAP (S-36); notificaciones solo por aplicación o correo (S-39); parámetros actuales (S-40). También la nota del correo, que ya no se simula (PI-86, RNF-17, RNF-18), y los apartados 4 a 8.",
   "<b>Pasan a ampliaciones</b> (apartado 7 del enunciado): S-27 a S-57 de la v0.6, es decir, compras y facturas de proveedor, albaranes, facturas, pagos y reclamaciones, envíos y paquetes, devoluciones y cancelaciones, flota y reparto.")

h2("9. Pendientes")
li("<b>Modelo de referencia desalineado.</b> <code>docs/bd/modelo/fuente/modelo.py</code> ya recoge rrhh_documento, correo_salida, correo_entrega y las columnas del apartado 4, pero no <code>envios_orden</code>, <code>envios_orden_evento</code> ni <code>nucleo_modulo</code>. Conviene añadirlas y regenerar el SQL y el PDF del modelo, que está desfasado desde la PR 34.",
   "<b>Puntos sin cerrar que afectan a lo nuevo</b>: PI-09 y PI-120 (Marketplace y origen de la mercancía), PI-122 (avisos al comprador), PI-112 (validación legal de RR. HH.) y PI-113 (idiomas y monedas).",
   "<b>Revisión de las entregas.</b> La próxima entrega de cada grupo se revisará contra el enunciado v0.7; lo que ya tengan de compras, facturación, envíos, flota y reparto se guarda para cuando vuelva al enunciado.")

# ---------------------------------------------------------------- render
toc = "".join(f"<div class='l1'><span>{html.escape(t)}</span></div>" for t in TOC)
extra = "code { font-family: 'JetBrains Mono', monospace; font-size: 8.2pt; color: #111A2E; } table.ctl td { font-size: 8.4pt; }"
doc = (f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><title>amaSón · Cambios en la base de datos</title>"
       f"<style>{CSS}{extra}</style></head><body><h2 style='margin-top:0'>Índice</h2><div class='toc'>{toc}</div>"
       f"<div class='pb'></div>{''.join(B)}</body></html>")
cover = f"""<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><style>{COVER_CSS}</style></head><body><div class="page">
<div class="top"><div class="logo"><i></i>amaSón</div></div>
<div class="rule"></div>
<div class="title"><div class="over">Especificación técnica · Base de datos</div>
<h1>Cambios en la<br>base de datos</h1>
<div class="sub">Qué ha cambiado en la base de datos desde el enunciado v0.6 y el modelo de referencia del 14 de diciembre de 2026.</div>
<div class="bar"></div></div>
<table class="meta">
<tr><td>Referencia</td><td>AMS-BD-CAM</td></tr>
<tr><td>Versión</td><td>{VERSION}</td></tr>
<tr><td>Fecha</td><td>{FECHA}</td></tr>
<tr><td>Desde</td><td>Enunciado v0.6 y modelo de referencia v1.0-borrador (14/12/2026, commit b87b77b)</td></tr>
<tr><td>Hasta</td><td>Migraciones del backend en la rama principal (16/12/2026, commit cb4d8a3)</td></tr>
<tr><td>Acompaña a</td><td>Enunciado de la base de datos v0.7</td></tr>
</table>
<div class="band"><span><span class="acc"></span><b>amaSón</b> · Renovación del sistema de información</span><span>Documento vivo · sujeto a nuevas versiones</span></div>
</div></body></html>"""
if __name__ == "__main__":
    open(f"{OUT}/cambios.html", "w").write(doc)
    open(f"{OUT}/portada_cambios.html", "w").write(cover)
