"""Enunciado de modificación del modelo para un grupo de la subcontrata.

Parte de la última entrega del grupo y describe, página a página de su diagrama,
qué tienen que modificar para ajustarse al enunciado vigente (enunciado.py), sin
dar la solución: cada modificación dice qué ocurre en el negocio, qué no encaja en
su entrega y qué debe permitir el modelo modificado. Lleva en anexo los supuestos,
reglas, restricciones y preguntas del enunciado vigente.

Uso: GRUPO=1|2 SALIDA=<carpeta> python3 enunciado_grupo.py
     y después node render_enunciado.js <salida.pdf> "0.6 · grupo N" en esa carpeta.
"""
import html, os, re, importlib.util
DIR = os.path.dirname(os.path.abspath(__file__))
_sp = importlib.util.spec_from_file_location("enunciado", os.path.join(DIR, "enunciado.py"))
E = importlib.util.module_from_spec(_sp); _sp.loader.exec_module(E)

GRUPO = os.environ.get("GRUPO", "1")
assert GRUPO in ("1", "2"), "GRUPO debe ser 1 o 2"
FECHA = "14 de diciembre de 2026"

ENTREGA = {
 "1": ("amaSon_modelo_ER_corregido.drawio", "vuestra segunda entrega", "12 páginas en notación Chen"),
 "2": ("MER_amaSon_v0.3GRUPO2.drawio", "vuestra primera entrega", "9 páginas, una por módulo"),
}[GRUPO]

# --------------------------------------------------------------- 1 y 2
INTRO = {
"1": [
 f"Este enunciado parte de {ENTREGA[1]} (<i>{ENTREGA[0]}</i>, {ENTREGA[2]}) y describe qué tenéis que modificar en ella para que el modelo se ajuste al enunciado vigente, la v{E.VERSION}. No es un enunciado desde cero ni contiene la solución: para cada página de vuestro diagrama explica qué ocurre en el negocio, dónde vuestro modelo no lo recoge y qué debe permitir una vez modificado. Cómo lo modeléis sigue siendo decisión vuestra.",
 "Vuestra entrega corrige bien seis de los nueve errores de la revisión anterior y explica cada cambio en las notas de su página. Mantened la notación, la leyenda, la organización por páginas y las notas: las modificaciones se aplican sobre ellas.",
 "Las referencias S-xx remiten a los supuestos del enunciado v0.6, que se reproducen completos en el anexo. Su numeración no coincide con la de la v0.3 que citáis en el diagrama: al modificar cada página, actualizad también sus citas.",
],
"2": [
 f"Este enunciado parte de {ENTREGA[1]} (<i>{ENTREGA[0]}</i>, {ENTREGA[2]}) y describe qué tenéis que modificar en ella para que el modelo se ajuste al enunciado vigente, la v{E.VERSION}. No es un enunciado desde cero ni contiene la solución: para cada página de vuestro diagrama explica qué ocurre en el negocio, dónde vuestro modelo no lo recoge y qué debe permitir una vez modificado. Cómo lo modeléis sigue siendo decisión vuestra.",
 "Vuestra entrega está bien organizada, una página por módulo, ya separa pedido, albarán, factura, pago y envío, y las notas de su última página detectan problemas reales. Mantened esa organización y esas notas: las modificaciones se aplican sobre ellas. Lo que más hay que cambiar es el método, por eso el apartado 3 empieza por ahí.",
 "Las referencias S-xx remiten a los supuestos del enunciado v0.6, que se reproducen completos en el anexo. Vuestra entrega se basa en la v0.3 y no cita supuestos: a partir de ahora, cada elemento del diagrama debe citar el suyo.",
]}

PIDE = [
 "<b>Modelo entidad-relación modificado</b>, con número de versión y una lista de cambios que cite, para cada uno, la modificación M-xx de este enunciado que resuelve.",
 "<b>Modelo relacional</b> obtenido por transformación del E-R, con claves primarias, ajenas y alternativas, y justificación de las decisiones de transformación (jerarquías, relaciones N:M, relaciones ternarias, atributos multivaluados).",
 "<b>Normalización</b> de todas las relaciones hasta tercera forma normal como mínimo, y forma normal de Boyce-Codd cuando proceda, con las dependencias funcionales consideradas y la justificación escrita de cualquier dato derivado que se guarde.",
 "Si alguna modificación os parece ambigua, señaladla como pregunta en la entrega en lugar de decidir por vuestra cuenta.",
]

# --------------------------------------------------------------- 3: modificaciones
# Cada página de su diagrama: (título, [(texto, observación de la revisión o None)])
MOD = {
"1": [
 ("Página 1 · Organización, usuarios y permisos", [
  ("El usuario guarda hoy su estado y su último acceso. El sistema bloquea una cuenta durante un tiempo cuando acumula varios fallos de acceso seguidos, así que también debe saberse cuántos fallos lleva y hasta cuándo dura el bloqueo. Además, cada inicio de sesión abre una sesión, web o de la aplicación, con sus propias fechas, que puede revocarse y cuyo identificador nunca se guarda en claro. Un usuario puede tener varias sesiones abiertas a la vez, y debe poder cerrarlas todas (S-02, S-03).", None),
  ("Vuestra relación otorga entre rol, permiso y departamento debe recoger también el alcance de cada concesión: si vale solo sobre los datos del departamento del usuario o sobre los de todos. Una misma combinación de rol, permiso y departamento no puede repetirse. No existen permisos concedidos a un usuario concreto ni a una carpeta (S-05).", None),
  ("El registro de auditoría debe indicar además en qué módulo ocurrió la acción y de qué departamento es el dato afectado, si lo tiene, porque cada jefe consulta la auditoría de su departamento. El registro debe sobrevivir aunque después se borre el usuario o el dato al que se refiere (S-06).", None),
  ("La ficha del empleado incluye también su foto y el sector al que pertenece, y su correo corporativo es único, como el código y el documento de identidad (S-07).", None),
  ("Cada empleado tiene un horario semanal, con uno o varios tramos por día, válido desde una fecha y hasta otra si cambia, y unas ausencias (vacaciones, permisos, bajas médicas u otras) que se solicitan, se aprueban o se rechazan, con quién las aprobó. Recursos humanos no es un departamento: forma parte de administración. Los contratos y las nóminas no tienen estructura propia, son documentos vinculados al empleado (S-01, S-08, S-61).", None),
 ]),
 ("Página 2 · Clientes, proveedores y direcciones", [
  ("La ficha de cliente guarda un código visible (CLI-), el nombre y los apellidos por separado y una foto, y su correo es único. La ficha de proveedor tiene también su código visible (PRV-) y su correo único (S-10, S-12).", None),
  ("La periodicidad de facturación de un cliente puede ser por envío, mensual, bimestral o trimestral, y además se guardan los días hasta el vencimiento de sus facturas. Con «meses de facturación» no se puede expresar la facturación por envío ni el vencimiento (S-11).", None),
  ("La solicitud de alta pasa a ser una cola única. Nace cuando alguien no registrado escribe a un trabajador (su correo no se entrega) o cuando un comercio pide ser punto de recogida. Guarda el origen, el nombre, correo y teléfono del remitente, a qué trabajador o buzón escribió, el asunto y el texto, y, al aprobarla, qué se concede y la ficha que se crea. Un remitente no puede tener dos solicitudes pendientes a la vez, aunque sí varias ya resueltas. Dentro de la solicitud, quien la resuelve y el solicitante pueden escribirse: cada mensaje guarda su autor, el texto y la fecha (S-13, S-14, S-16).", None),
 ]),
 ("Página 3 · Puntos de recogida", [
  ("El cliente ha confirmado el horario, la capacidad máxima, los días de custodia y la comisión del punto de recogida: ya no son provisionales y deben dejar de estar marcados como tales (S-15, S-17).", None),
 ]),
 ("Página 4 · Catálogo, almacén e inventario", [
  ("La ficha del artículo incluye un código visible (ART-), un código de barras único si lo tiene y el fabricante, y sus dimensiones son largo, ancho y alto (S-18).", None),
  ("Dentro de cada almacén hay ubicaciones (estanterías, huecos, zonas de muelle) con un código que es único solo dentro de su almacén, un tipo y una capacidad. Cada movimiento de stock indica su ubicación cuando se conoce y quién lo hizo, y puede originarlo también un recuento de inventario (S-21, S-23).", None),
  ("Las existencias se llevan por artículo y almacén, y la alerta de stock también: en vuestro diagrama solo depende del artículo. Para un mismo artículo y almacén no puede haber dos alertas abiertas a la vez (S-24).", None),
 ]),
 ("Página 5 · Compras a proveedor", [
  ("El pedido de compra tiene un código único, un almacén de destino y una moneda, y su relación con el pedido de venta que lo origina ya no es provisional (S-27).", None),
  ("Las facturas que emite cada proveedor también se registran: número de la factura del proveedor (único para ese proveedor), pedido de compra si lo hay, fechas, moneda, total, el PDF recibido y el desglose de base y cuota por cada porcentaje de impuesto. Una factura de proveedor puede pagarse en varios pagos, cada uno con fecha, importe, método y referencia (S-28).", None),
 ]),
 ("Página 6 · Ventas, albaranes, facturas y pagos", [
  ("Cada pedido, factura, pago y tarifa guarda su moneda, y los importes se guardan exactos al céntimo. Los totales del pedido no se guardan: se calculan desde sus líneas (S-25, S-26 y regla general de importes).", None),
  ("Un reembolso apunta al cobro que devuelve y a lo que lo origina, que puede ser una reclamación, una cancelación o una devolución. Un cobro con tarjeta confirmado lleva siempre la referencia de Redsys (S-32).", None),
 ]),
 ("Página 7 · Envíos, paquetes y trazabilidad", [
  ("Un envío puede no tener cliente, porque un particular puede enviar algo sin estar dado de alta, y al registrarlo su precio todavía no se ha calculado. En vuestro diagrama, todo envío necesita un cliente y una tarifa (S-36).", "E8"),
  ("El código QR del paquete se imprime en una etiqueta que puede estropearse y reimprimirse con otro código. Reetiquetar un paquete no debe obligar a cambiar nada de lo que se refiere a él (eventos, intentos, paradas, incidencias), y el código sigue siendo único en todo el sistema (S-37).", "E9"),
  ("El envío se distingue por su etiqueta: comercial (transporta un pedido de venta, obligatorio en ese caso), particular o devolución. Un pedido puede repartirse en varios envíos, y la relación entre pedido y envío ya no es provisional. Del destinatario se guardan además su teléfono y su correo (S-35, S-36).", None),
  ("Quien no está registrado consulta, cancela o devuelve un envío con un código de un solo uso que recibe en su correo. No se guarda el código, solo lo necesario para comprobarlo, junto con el correo, cuándo caduca, cuándo se usó y los intentos fallidos; un mismo envío puede tener varios códigos pedidos a lo largo del tiempo (S-40).", None),
  ("Se registran las incidencias de los paquetes (rotura, pérdida, retraso, error de etiqueta u otra) con su tipo, cuándo y dónde se detectaron, descripción, responsable, estado y resolución. Son provisionales: deben poder retirarse sin rehacer el resto (S-41).", None),
  ("Si el receptor se niega a firmar, no hay entrega y, por tanto, tampoco hay nada que verificar: en vuestro diagrama la negativa a firmar es un dato de la verificación. Cada intento lleva además su número; hay como máximo dos. El número de documento del receptor se guarda cifrado y aparte, y la firma se guarda como documento (S-53, S-54).", "E7"),
 ]),
 ("Página 8 · Devoluciones, cancelaciones y reclamaciones", [
  ("Una devolución parte siempre de un envío, y su cliente es el de ese envío original: no puede ser de un pedido ni tener un cliente distinto. La pide un usuario o, si no está registrado, alguien identificado por su correo. Guarda también el importe que se reembolsa, la moneda y quién la autorizó, y sus estados son solicitada, rechazada, pendiente de pago, autorizada, recogida, en centro y finalizada (S-42, S-43).", None),
  ("Una cancelación también puede pedirla alguien sin cuenta, identificado por su correo, y guarda el motivo y la notificación que se envió al repartidor (S-45).", None),
  ("Una reclamación tiene un código único y puede referirse también a una incidencia (S-33).", None),
 ]),
 ("Página 9 · Flota, rutas y seguimiento", [
  ("El vehículo guarda también su situación (disponible, en ruta, en taller, de baja), el taller asignado y la fecha de la próxima revisión. Los talleres tienen nombre, CIF, teléfono, correo y dirección, y cada mantenimiento de un vehículo guarda el taller, las fechas, los kilómetros, el coste, una descripción y la factura del taller como documento. El mantenimiento es provisional (S-46, S-47).", None),
  ("El reparto se organiza por zonas, cada una con un código, un nombre y los códigos postales que cubre, y una ruta puede ser de una zona (S-49, S-50).", None),
  ("El repartidor puede pausar el cronómetro de la ruta (descanso, comida, incidencia u otra) con inicio y fin. Las alertas de ruta guardan el valor medido, y varias detecciones del mismo episodio no deben producir alertas repetidas. Cuando se añade una parada a mano, el aviso al repartidor es una notificación (S-52, S-56).", None),
 ]),
 ("Página 10 · Gestión documental", [
  ("Un documento puede estar activo, en la papelera o eliminado; se guarda desde cuándo está en la papelera y su número de versión actual. Dentro de una misma carpeta no puede haber dos subcarpetas con el mismo nombre (S-58, S-59).", None),
 ]),
 ("Página 11 · Correo, mensajería, notificaciones y configuración", [
  ("La mensajería interna entre empleados es el propio correo corporativo: las conversaciones entre usuarios desaparecen. Los únicos mensajes fuera del correo son los que se intercambian el cliente y el repartidor, siempre ligados a un envío, con su autor, texto, fecha y cuándo se leyó (S-57).", None),
  ("El correo ya no es provisional. Los buzones ya no se distinguen en internos y externos: desde cualquiera se escribe a trabajadores y a colaboradores dados de alta. Las reglas de filtrado pueden ser globales o de un buzón (S-62, S-64).", None),
  ("Una notificación indica también el registro al que se refiere y si requiere confirmación (S-65).", None),
  ("Los textos e imágenes que muestra la aplicación se guardan en la base de datos, por clave e idioma, con su historial de versiones (S-67).", None),
 ]),
],
"2": [
 ("Método y notación (todas las páginas)", [
  ("Vuestras entidades llevan claves ajenas (FK) como atributos. Unas veces la misma referencia aparece dos veces, como atributo y como relación; otras, solo como atributo, sin relación dibujada: el artículo de una línea de pedido, la dirección de un almacén, el envío de un albarán, el pedido de venta de un pedido de compra, la parada de un intento, la ruta de una posición o la carpeta superior de una carpeta. El E-R es conceptual: toda referencia entre entidades debe expresarse como relación, y una sola vez. Las claves ajenas aparecerán después, en el modelo relacional.", "G1"),
  ("Las relaciones indican solo la razón (1:N, N:M), no la participación mínima, y así no se puede leer qué es obligatorio y qué es opcional. Cada extremo de cada relación debe indicar su mínimo y su máximo, con la notación explicada en una leyenda.", "G2"),
  ("Varios atributos agrupan más de un dato o esconden una relación: «fechas», «horas», «dimensiones», «nombre/razón_social», «envío/pedido», «dirección/punto», «factura/envío/devolución», «usuario/destino» o «cliente/proveedor». Cada atributo debe guardar un solo dato, y cuando algo apunta a una cosa u otra, el diagrama debe indicar si es exactamente una, como mucho una o varias.", "G3"),
  ("Cliente, Proveedor, Albarán, Paquete y Repartidor aparecen en varias páginas y no siempre con los mismos atributos. Cada entidad debe definirse completa en una sola página; en las demás, marcadla como copia de referencia. Cada entidad, relación y atributo debe citar el supuesto del que procede.", "G4"),
 ]),
 ("Página 01 · Organización y acceso", [
  ("Hay empleados, clientes y puntos de recogida sin usuario, y cada usuario corresponde como mucho a uno de ellos. Vuestra nota habla de especializar el usuario en esos tres, pero el diagrama solo lo une con el empleado (S-02).", "G5"),
  ("El usuario guarda también los fallos de acceso seguidos y hasta cuándo está bloqueado. Cada inicio de sesión abre una sesión, web o de la aplicación, con sus fechas, que puede revocarse y cuyo identificador nunca se guarda en claro; un usuario puede tener varias a la vez (S-02, S-03).", None),
  ("El departamento al que se limita un rol y quien lo concedió no son textos: son un departamento y un usuario que existen en el sistema. Si un departamento cambia de nombre, sus asignaciones deben seguir siendo suyas. Un usuario puede tener el mismo rol en periodos distintos (S-04).", "G6"),
  ("Cada concesión de un permiso a un rol puede limitarse a un departamento y tiene un alcance: solo los datos del propio departamento o los de todos. Una misma combinación de rol, permiso y departamento no puede repetirse, y no hay permisos concedidos a un usuario concreto ni a una carpeta (S-05).", "G6"),
  ("El registro de auditoría puede no tener usuario, cuando la acción la hace un proceso automático, e indica en qué módulo ocurrió y de qué departamento es el dato afectado, porque cada jefe consulta la de su departamento. Debe sobrevivir aunque se borre el usuario o el dato (S-06).", None),
  ("La ficha del empleado incluye su dirección, foto, sector y si es repartidor, y su correo corporativo es único. Cada empleado tiene un horario semanal, con uno o varios tramos por día y válido entre fechas, y unas ausencias que se solicitan, aprueban o rechazan, con quién las aprobó. Recursos humanos forma parte de administración. Contratos y nóminas son documentos vinculados al empleado (S-01, S-07, S-08, S-61).", None),
 ]),
 ("Página 02 · Clientes, proveedores y direcciones", [
  ("Cada cliente tiene condiciones de facturación y pago propias: periodicidad (por envío, mensual, bimestral o trimestral), días hasta el vencimiento, modalidad de pago habitual y, si puede acumular pagos, el día de cobro y quién lo autorizó. En vuestra entrega el cliente no las tiene y el proveedor las resume en un solo dato (S-11, S-12).", "G9"),
  ("Las fichas no se borran: se dan de baja con fecha y motivo y pueden volver a darse de alta sin perder su historial. Cliente, proveedor, empleado y artículo tienen además un código visible (CLI-, PRV-, EMP-, ART-) y su correo es único (S-07, S-10, S-12, S-18).", "G9"),
  ("Quien escribe a amaSón por primera vez todavía no es cliente, proveedor ni punto de recogida: la solicitud existe antes que cualquier ficha, y la ficha solo se crea al aprobarla. En vuestra entrega la solicitud depende de un cliente. Las solicitudes forman una cola única: guardan el origen, el nombre, correo y teléfono del remitente, a qué trabajador o buzón escribió, el asunto, el texto, quién la revisó y, al aprobarla, qué se concede y la ficha creada. Un remitente no puede tener dos pendientes a la vez. Dentro de la solicitud, quien la resuelve y el solicitante pueden escribirse mensajes (S-13, S-14, S-16).", "G7"),
  ("Un punto de recogida tiene dirección, horario semanal (uno o varios tramos por día), capacidad máxima, días de custodia y comisión, y es origen o destino de envíos, lugar de paradas y sitio donde puede estar un paquete. En vuestra entrega no se relaciona con nada (S-15, S-17).", "G8"),
 ]),
 ("Página 03 · Catálogo e inventario", [
  ("El porcentaje de impuesto no es un dato del artículo: cada tipo de impuesto tiene un porcentaje y un periodo de vigencia, y si cambia no debe haber que modificar ningún artículo. La ficha del artículo incluye código de barras único si lo tiene, fabricante y dimensiones como largo, ancho y alto (S-18, S-20).", "G10"),
  ("La alerta de stock es de un artículo en un almacén, no solo de un artículo, y para la misma pareja no puede haber dos abiertas a la vez (S-24).", "G10"),
  ("Dentro de cada almacén hay ubicaciones con un código único solo en ese almacén, un tipo y una capacidad. Cada movimiento indica su ubicación cuando se conoce y quién lo hizo (S-21, S-23).", None),
 ]),
 ("Página 04 · Pedidos, albaranes y compras", [
  ("El cliente de un albarán es siempre el de su pedido; si se guarda aparte puede llegar a contradecirlo. Un pedido puede tener varios albaranes, y lo servido de cada línea nunca supera lo pedido (S-29).", "G11"),
  ("Cada pedido guarda su moneda y los importes se guardan exactos al céntimo; los totales del pedido se calculan desde sus líneas (S-25, S-26).", None),
  ("El pedido de compra tiene almacén de destino y moneda. Las facturas que emite el proveedor también se registran, con su número (único para ese proveedor), el PDF recibido y el desglose de base y cuota por porcentaje de impuesto, y pueden pagarse en varios pagos (S-27, S-28).", None),
 ]),
 ("Página 05 · Facturación, pagos y reclamaciones", [
  ("Un albarán se factura una sola vez y en una factura del mismo cliente. En vuestra entrega factura y albarán tienen una relación N:M (S-30).", "G11"),
  ("Una factura rectificativa se refiere a la factura que rectifica; en vuestra entrega es un atributo. Las facturas emitidas no se modifican (S-31).", None),
  ("Un reembolso apunta al cobro que devuelve, a lo que lo origina (reclamación, cancelación o devolución) y a quién lo autorizó. Un cobro con tarjeta confirmado lleva siempre la referencia de Redsys. Vuestra nota sobre la aplicación del pago a facturas, envíos o devoluciones es acertada (S-32).", None),
  ("Una reclamación tiene un código único y puede referirse a un pedido, una factura, un envío o una incidencia (S-33).", None),
 ]),
 ("Página 06 · Envíos y paquetes", [
  ("El origen y el destino de un envío son direcciones registradas o puntos de recogida, no textos, y el destino es siempre exactamente uno. La tarifa es una de las configuradas, que tienen su propia vigencia, precio y límites, igual que los tipos de paquete; en vuestra entrega no existen. Un envío puede no tener cliente, porque un particular puede enviar algo sin ficha, y al registrarlo puede no tener todavía tarifa. Que un envío esté cancelado se sabe por su cancelación y su estado (S-34, S-36, S-45).", "G12"),
  ("El envío se distingue por su etiqueta: comercial (transporta un pedido de venta, obligatorio en ese caso), particular o devolución, y un pedido puede repartirse en varios envíos. Los estados de envíos y paquetes forman un catálogo con orden, si son finales y si los ve el cliente (S-35, S-38).", None),
  ("El código QR del paquete va impreso en una etiqueta que puede estropearse y reimprimirse con otro código. Reetiquetar un paquete no debe obligar a cambiar nada de lo que se refiere a él, y el código sigue siendo único (S-37).", "G13"),
  ("El código de verificación no se guarda en claro. Quien no está registrado recibe en su correo un código de un solo uso que caduca; se guarda lo necesario para comprobarlo, cuándo se usó y los intentos fallidos, y un envío puede tener varios a lo largo del tiempo (S-40).", "G12"),
  ("Se registran las incidencias de los paquetes con su tipo, cuándo y dónde se detectaron, responsable, estado y resolución. Son provisionales y deben poder retirarse sin rehacer el resto (S-41).", None),
  ("Cada intento de entrega lleva su número (como máximo dos), y si el receptor se niega a firmar no hay entrega. Cuando la entrega se produce, se verifica con el nombre del receptor, si es el destinatario o un autorizado, el tipo y número de documento (cifrado y guardado aparte) y la firma con su huella SHA-256. En vuestra entrega no hay nada para la verificación (S-53, S-54).", "G14"),
  ("Una devolución parte siempre de un envío y su cliente es el de ese envío; la pide un usuario o alguien identificado por su correo. Una devolución autorizada genera su propio envío de vuelta, y un envío es como mucho el de una devolución; en vuestra entrega no están unidos. Una cancelación es de un pedido o de un envío, nunca de los dos ni de ninguno (S-42, S-43, S-45).", "G15"),
 ]),
 ("Página 07 · Vehículos, rutas y reparto", [
  ("Una matrícula puede cambiar, y eso no debe obligar a cambiar las asignaciones, rutas, posiciones ni mantenimientos del vehículo. La matrícula sigue siendo única (S-46).", "G13"),
  ("El vehículo guarda su situación, el taller asignado y la próxima revisión. Los talleres tienen sus datos y dirección, y cada mantenimiento guarda taller, fechas, kilómetros, coste, descripción y la factura como documento; es provisional (S-46, S-47).", None),
  ("El reparto se organiza por zonas que cubren varios códigos postales, y una ruta puede ser de una zona. Una parada está en una dirección o en un punto de recogida. El repartidor puede pausar la ruta con inicio y fin, y varias detecciones del mismo desvío no deben producir alertas repetidas. No puede haber dos posiciones del mismo vehículo en el mismo instante (S-49, S-50, S-51, S-55, S-56).", None),
 ]),
 ("Página 08 · Documentos y comunicaciones", [
  ("Una carpeta puede contener otras carpetas, y dentro de una misma carpeta no puede haber dos subcarpetas con el mismo nombre; en vuestra entrega la carpeta superior es un dato suelto. La huella de cada versión de un documento es SHA-256 (S-58, S-60).", "G16"),
  ("Cada buzón es de un trabajador o de un departamento, y ya no se distinguen buzones internos y externos. Existe un círculo de confianza de direcciones externas autorizadas, opcionalmente asociadas a un cliente o proveedor. Las reglas de filtrado son globales o de un buzón (S-62, S-63, S-64).", "G17"),
  ("Una notificación va al usuario que la recibe o, si no tiene cuenta, a un correo o teléfono, e indica el registro al que se refiere y si requiere confirmación (S-65).", "G17"),
  ("La mensajería interna entre empleados es el propio correo: las conversaciones entre usuarios desaparecen. Los únicos mensajes fuera del correo son los del cliente y el repartidor, siempre ligados a un envío (S-57).", "G18"),
  ("Los textos e imágenes que muestra la aplicación se guardan en la base de datos, por clave e idioma, con su historial de versiones (S-67).", None),
 ]),
]}

# --------------------------------------------------------------- construcción
def bloques():
    B = []
    B.append(("h2", "1. Punto de partida"))
    B += [("p", t) for t in INTRO[GRUPO]]
    B.append(("h2", "2. Qué se pide"))
    B.append(("p", "A partir de vuestra entrega y de este enunciado se pide una nueva versión del diseño, con los siguientes entregables:"))
    B.append(("li", PIDE))
    B.append(("h2", "3. Modificaciones sobre vuestra entrega"))
    B.append(("p", "Las modificaciones siguen el orden de las páginas de vuestro diagrama. Cada una lleva un código M-xx para citarla en la lista de cambios y, entre paréntesis, los supuestos del anexo en los que se basa. Las que corresponden a una observación de la revisión de vuestra entrega la indican bajo su código."))
    for titulo, mods in MOD[GRUPO]:
        B.append(("h3", titulo))
        B += [("mod", m) for m in mods]
    # Anexo: apartados 3 a 6 del enunciado vigente.
    a = next(k for k, (t, x) in enumerate(E.B) if t == "h2" and x.startswith("3."))
    b = next(k for k, (t, x) in enumerate(E.B) if t == "h2" and x.startswith("7."))
    letras = iter("ABCD")
    limpio = lambda y: y[2:] if y[:2] in ("+ ", "~ ") else y
    for t, x in E.B[a:b]:
        if t == "h2":
            x = f"{next(letras)}. Anexo · {x.split('. ', 1)[1]}"
        if t == "h3":
            x = re.sub(r"^3\.", "A.", x)
        B.append((t, [limpio(y) for y in x] if t == "li" else (limpio(x) if t in ("s", "sp") else x)))
    return B

def render():
    B = bloques()
    idx = []; k = 0
    for t, x in B:
        if t in ("s", "sp"):
            k += 1; idx.append((x, k))
    res = lambda x: E.resolve(x, idx)
    n = 0; m = 0; body = []; toc = []
    for t, x in B:
        if t == "h2":
            num, title = x.split(". ", 1); toc.append(("l1", num, title))
            body.append(f"<h2><span class='num'>{num}</span>{html.escape(title)}</h2>")
        elif t == "h3":
            toc.append(("l2", "", x)); body.append(f"<h3>{html.escape(x)}</h3>")
        elif t == "p":
            body.append(f"<p>{E.refs(res(x))}</p>")
        elif t == "note":
            body.append(f"<div class='note'>{E.refs(res(x))}</div>")
        elif t == "li":
            body.append("<ul>" + "".join(f"<li>{E.refs(res(y))}</li>" for y in x) + "</ul>")
        elif t == "mod":
            m += 1
            texto, obs = x
            tag = f"<span class='obs'>{obs}</span>" if obs else ""
            body.append(f"<div class='sup mod'><span class='sid'>M-{m:02d}{tag}</span><div class='tx'>{texto}</div></div>")
        elif t in ("s", "sp"):
            n += 1
            cls = "sup prov" if t == "sp" else "sup"
            ptag = "<span class='provtag'>PROVISIONAL</span>" if t == "sp" else ""
            body.append(f"<div class='{cls}'><span class='sid'>S-{n:02d}</span><div class='tx'>{ptag}{E.refs(res(x))}</div></div>")
    css = E.CSS + """
.sup.mod { grid-template-columns: 40pt 1fr; }
.obs { display: block; font-size: 6.8pt; font-weight: 600; color: #6B7280; margin-top: 2pt; }
"""
    toc_html = "".join(f"<div class='l1'><span>{num}. {html.escape(tt)}</span></div>" if lv == "l1" else f"<div class='l2'>{html.escape(tt)}</div>" for lv, num, tt in toc)
    doc = (f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><title>amaSón · Enunciado de modificación · Grupo {GRUPO}</title><style>{css}</style></head><body>"
           f"<h2 style='margin-top:0'>Índice</h2><div class='toc'>{toc_html}</div><div class='pb'></div>{''.join(body)}</body></html>")
    cov = E.cover_html(n, 0)
    rep = [("<h1>Enunciado de la<br>base de datos</h1>", "<h1>Enunciado de<br>modificación<br>del modelo</h1>"),
           ("Supuestos semánticos para el diseño del modelo entidad-relación, su transformación al modelo relacional y la normalización.",
            f"Qué debe modificar el grupo {GRUPO} en su última entrega para ajustarse al enunciado v{E.VERSION}, sin dar la solución."),
           (f"<td>{E.VERSION} · Borrador para revisión</td>", f"<td>{E.VERSION} · Grupo {GRUPO}</td>"),
           (f"<td>{E.FECHA}</td>", f"<td>{FECHA}</td>"),
           ("<td>Documento maestro de requisitos v0.4</td>", f"<td>Entrega {ENTREGA[0]} · Enunciado de la base de datos v{E.VERSION}</td>"),
           ("<td>Empresa subcontratada para el diseño de la base de datos</td>", f"<td>Empresa subcontratada para el diseño de la base de datos · Grupo {GRUPO}</td>")]
    for a, b in rep:
        assert a in cov, a
        cov = cov.replace(a, b)
    cov = re.sub(r"<tr><td>Contenido</td><td>.*?</td></tr>",
                 f"<tr><td>Contenido</td><td>{m} modificaciones sobre la entrega, por páginas de su diagrama, y en anexo los {n} supuestos, reglas, restricciones y preguntas del enunciado v{E.VERSION}</td></tr>", cov)
    return doc, cov, m, n

if __name__ == "__main__":
    out = os.environ.get("SALIDA", DIR)
    doc, cov, m, n = render()
    open(os.path.join(out, "enunciado.html"), "w").write(doc)
    open(os.path.join(out, "portada.html"), "w").write(cov)
    print(m, "modificaciones,", n, "supuestos en anexo")
