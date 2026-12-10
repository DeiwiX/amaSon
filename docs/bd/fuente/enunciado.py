# Enunciado de la base de datos de amaSón para la subcontrata.
# Formato del contenido: lista de bloques (tipo, texto). Tipos:
#   h2, h3: títulos · p: párrafo · s: supuesto numerado · sp: supuesto provisional
#   li: lista (texto con líneas separadas por \n) · note: recuadro
import html, re, os, sys

OUT = os.path.dirname(os.path.abspath(__file__))
B = []
def h2(t): B.append(("h2", t))
def h3(t): B.append(("h3", t))
def p(t): B.append(("p", t))
def s(t): B.append(("s", t))
def sp(t): B.append(("sp", t))
def li(*items): B.append(("li", list(items)))
def note(t): B.append(("note", t))

h2("1. Contexto")
p("amaSón es una empresa de comercio, paquetería y logística. Su actividad comercial es la distribución mediante dropshipping, sin tienda online propia: vende artículos que en muchos casos sirve directamente el proveedor. Además tiene una división logística con clientes propios que le contratan envíos. Trabaja con un único almacén, que es también su centro logístico, una flota de 10 furgonetas y unos 50 trabajadores internos repartidos en los departamentos de compras, ventas, contabilidad, administración, logística y almacén. Atiende entre 200 y 300 clientes al mes.")
p("Hoy gestiona su información con programas antiguos, hojas de Excel, documentos de Word, Google Drive y correo personal. Eso le hace perder información, documentos, paquetes y clientes, y le impide saber dónde están los envíos y los vehículos. La empresa va a renovar por completo su sistema de información, y la base de datos que se describe aquí es su núcleo.")
p("Este enunciado describe, en lenguaje natural, la realidad que la base de datos debe representar. No contiene la solución: el diseño de entidades, tablas y claves corresponde a quien lo desarrolle.")

h2("2. Qué se pide")
p("A partir de este enunciado se pide diseñar la base de datos relacional, con los siguientes entregables:")
li("<b>Modelo entidad-relación</b>, con entidades, atributos, identificadores, relaciones, cardinalidades, participación y jerarquías si se usan. Debe acompañarse de una lista de los supuestos semánticos que se hayan tenido que interpretar.",
   "<b>Modelo relacional</b> obtenido por transformación del E-R, con claves primarias, ajenas y alternativas, y justificación de las decisiones de transformación (jerarquías, relaciones N:M, relaciones ternarias, atributos multivaluados).",
   "<b>Normalización</b> de todas las relaciones hasta tercera forma normal como mínimo, y forma normal de Boyce-Codd cuando proceda. Se deben indicar las dependencias funcionales consideradas y justificar por escrito cualquier desnormalización (por ejemplo, copiar el precio en una línea de factura para que el documento no cambie).")

h2("3. Supuestos semánticos")
p("Cada supuesto lleva un código S-xx para poder citarlo en el diseño. Los supuestos <span class='provtag'>provisionales</span> dependen de decisiones que el cliente aún no ha tomado: deben incluirse en el diseño, pero de forma que se puedan modificar o retirar sin rehacer el resto. Las referencias entre corchetes (RF, RN, PI) remiten al documento de requisitos del cliente.")

h3("3.1. Organización, usuarios y permisos")
s("La empresa se organiza en departamentos, cada uno con un código y un nombre. Un departamento puede tener un jefe, que es uno de sus empleados. Los jefes de departamento pueden consultar documentos generados por otros departamentos. [RF-108, RN-24]")
s("Cualquier persona que entre en el sistema lo hace con un usuario. Hay tres clases de usuario: los internos (empleados, que acceden con su cuenta corporativa), los clientes registrados y los comercios que actúan como punto de recogida. Cada usuario corresponde exactamente a un empleado, a un cliente o a un punto de recogida, según su clase. De cada usuario se guarda su identificador de acceso (único), su estado (activo, bloqueado o de baja) y la fecha de su último acceso. [RF-11, RF-94]")
s("Existen roles predefinidos (superadministrador, administrador, administrativo, empleado de logística, de almacén, de compras, de ventas, de contabilidad, repartidor, jefe de departamento, cliente registrado, comercio colaborador) y se pueden crear más. Un usuario puede tener varios roles, cada uno opcionalmente limitado a un departamento y con un periodo de vigencia. Debe quedar registrado quién concedió cada rol. [RF-11, RF-14, RN-17]")
s("Las acciones protegidas del sistema (consultar, crear, modificar, eliminar, aprobar o exportar un tipo de dato) forman un catálogo de permisos. Cada rol tiene un conjunto de permisos, que pueden aplicarse a todos los departamentos o solo a uno. Algunos permisos se marcan como sensibles (datos de RR. HH., DNI, pagos). [RF-14, RF-16]")
sp("Además de los permisos de su rol, a un usuario concreto se le puede conceder o retirar un permiso de forma individual, indicando el motivo y quién lo hizo. La matriz concreta de permisos aún no está definida. [PI-67]")
s("Toda acción relevante queda registrada en un registro de auditoría: quién, cuándo, qué acción (acceso, consulta, alta, modificación, baja, eliminación, descarga, cambio de permisos), sobre qué tipo de dato y qué registro, los valores antes y después, desde qué dirección y con qué resultado. Este registro solo admite inserciones: nadie puede modificarlo ni borrarlo. Su tiempo de conservación está pendiente. [RF-106, RNF-13, PI-94, PI-75]")

h3("3.2. Empleados y recursos humanos")
s("De cada empleado se guarda un código de empleado y su documento de identidad (ambos únicos), nombre, apellidos, correo corporativo, teléfono, dirección, departamento al que pertenece, puesto y fecha de incorporación. De los repartidores interesa además su permiso de conducir. Los empleados no se borran: se dan de baja indicando fecha y motivo. Los campos definitivos de la ficha están pendientes. [RF-04, PI-03, PI-97]")
sp("De cada empleado se registran sus contratos (tipo, fecha de inicio y fin, jornada y documento firmado), su horario semanal (por día, con hora de inicio y fin y periodo de vigencia), sus ausencias (vacaciones, permisos, bajas, con fechas, estado y quién las aprueba) y sus nóminas (una por mes, con importe bruto, neto y documento). Son datos muy sensibles. Falta confirmar qué parte de RR. HH. entra en la primera versión. [RF-118, PI-101]")

h3("3.3. Clientes, proveedores y direcciones")
s("Las direcciones postales (calle y número, piso, código postal, localidad, provincia, país y coordenadas) se reutilizan para clientes, proveedores, empleados, almacenes, puntos de recogida y envíos. [RF-03, RF-20]")
s("De cada cliente se guarda un código único, si es empresa o particular, nombre o razón social, NIF (único si existe), correo y teléfono. Un cliente puede serlo de la actividad comercial, de la división logística o de ambas. Puede tener varias direcciones, cada una de un tipo (facturación, envío o recogida) y una de ellas predeterminada por tipo. Los clientes no se borran: se dan de baja. Los campos definitivos de la ficha están pendientes. [RF-03, PI-02, PI-97]")
s("Cada cliente tiene unas condiciones de facturación y pago: cada cuántos meses se le factura (de 1 a 3, agrupando sus albaranes), su modalidad de pago habitual y si se le permite acumular pagos hasta un día de cobro acordado. En ese último caso hay que saber quién lo autorizó. [RF-86, RN-12, RN-23, PI-63, PI-64, PI-103]")
s("De cada proveedor se guarda un código único, razón social, NIF, correo, teléfono, dirección y sus condiciones comerciales. Clientes y proveedores pueden tener varias personas de contacto (nombre, cargo, correo y teléfono). [RF-112]")
s("Un cliente o proveedor interesado solicita el alta antes de que se le pueda escribir desde el correo externo. La solicitud guarda los datos aportados, su estado (pendiente, aprobada o rechazada), quién la revisó y cuándo, y, si se aprueba, el cliente o proveedor que se crea a partir de ella. [RF-98, RN-21, PI-89]")

h3("3.4. Puntos de recogida")
s("Algunos comercios actúan como puntos físicos de recogida, donde los clientes pueden dejar y recoger paquetes. De cada punto se guarda un código, el nombre del comercio, NIF, persona de contacto, correo, teléfono, dirección y si está activo o inactivo. [RF-58, RF-63, RF-64]")
s("Un comercio que quiere ser punto de recogida presenta una solicitud con sus datos. Un administrador la aprueba o la rechaza, indicando el motivo, y solo al aprobarla se crea el punto. [RF-61, RF-17, RN-13, PI-41, PI-42]")
sp("De cada punto puede interesar su horario por día, su capacidad máxima de paquetes, cuántos días puede custodiar un paquete y la comisión que cobra por paquete. Ninguno de estos datos está confirmado. [PI-43, PI-44, PI-45, PI-47]")

h3("3.5. Catálogo, almacén e inventario")
s("De cada artículo se guarda una referencia interna única, nombre, descripción, precio de venta, tipo de impuesto, peso y dimensiones. Cada vez que cambia el precio debe quedar el precio anterior, la fecha y quién lo cambió. Los artículos no se borran: se dan de baja. Los campos definitivos están pendientes. [RF-05, PI-04, PI-97]")
s("Un artículo puede servirlo uno o varios proveedores y un proveedor sirve muchos artículos. Para cada combinación interesa la referencia del proveedor, el precio de compra, el plazo de entrega y si es el proveedor preferente. [RF-113]")
sp("En dropshipping, algunos artículos no pasan por el almacén porque los envía el proveedor directamente al cliente. Por eso cada artículo indica si se controla su stock. Falta confirmar el flujo exacto. [PI-16, PI-99]")
s("La empresa tiene un almacén (pero el diseño debe admitir varios) con código, nombre y dirección. Para cada artículo con stock y cada almacén se conoce la cantidad disponible y la reservada para pedidos aún no servidos. [RF-30, RF-31]")
s("Las existencias solo cambian mediante movimientos de stock: entradas, salidas, ajustes, devoluciones e inventarios. Cada movimiento tiene artículo, almacén, cantidad (positiva o negativa), fecha y hora, y, cuando procede, la línea de compra, la línea de albarán o la devolución que lo origina. [RF-31, RF-32, PI-19, PI-22]")
s("Cada artículo puede tener un stock mínimo. Cuando sus existencias bajan de ese mínimo se genera una alerta, con la cantidad en ese momento, su estado (abierta o atendida) y quién la atendió. [RF-117, PI-100]")
sp("El almacén puede dividirse en ubicaciones (zonas o estanterías con un código único dentro del almacén) para saber dónde está cada paquete. Falta confirmar que se necesite. [PI-17, PI-18]")

h3("3.6. Compras, ventas y facturación")
note("Pedido comercial, albarán, factura, pago y envío son cinco conceptos distintos y deben estar en estructuras distintas, relacionadas entre sí. [RF-18, RN-22]")
s("Un pedido comercial (de venta) tiene un número único, un cliente, fecha y hora, canal por el que llegó (teléfono, correo, portal u otro), estado, dirección de entrega, base imponible, impuestos y total. Contiene una o varias líneas; cada línea tiene un número dentro del pedido, un artículo, cantidad, precio unitario, descuento, tipo de impuesto e importe. El precio y el porcentaje de impuesto se guardan tal como eran al hacer el pedido. La lista de estados está pendiente. [RF-18, PI-10, PI-12]")
s("Cada impuesto tiene un código, un porcentaje y un periodo de vigencia. Las modalidades de pago son efectivo, tarjeta, pago a plazos y cobro acumulado; la tarjeta pasa por la pasarela Redsys. [RF-124, PI-60, PI-59]")
s("Al servir mercancía se emite un albarán con número único, fecha y estado, ligado a un pedido y a su cliente. Un pedido puede tener varios albaranes si se sirve en varias entregas. Cada línea de albarán indica cuánto se sirve de una línea concreta del pedido, y en total nunca se puede servir más de lo pedido. Si el transporte lo hace amaSón, el albarán se asocia al envío correspondiente. [RF-07, PI-102]")
s("Una factura se identifica por serie y número, tiene cliente, fecha de emisión, periodo facturado, fecha de vencimiento, base, impuestos, total, estado y origen (manual o a petición del cliente). Una factura puede agrupar varios albaranes del mismo cliente (hasta tres meses), y un albarán se factura como mucho una vez. También se pueden facturar servicios de envío. [RF-07, RF-122, RF-123, RN-23, PI-66, PI-103]")
s("Una factura emitida no se modifica. Sus líneas (concepto, cantidad, precio, impuesto e importe) se guardan como copia fija, aunque procedan de albaranes o envíos. Para corregirla se emite una factura rectificativa que apunta a la original. Se conserva el PDF emitido. [RF-07, PI-104]")
s("Un pago lo hace un cliente en una fecha, por un importe y con una modalidad. Tiene estado (pendiente, confirmado, fallido o devuelto), la referencia de la pasarela si es con tarjeta y quién lo registró si es manual. Un mismo pago puede repartirse entre varias facturas, plazos, envíos o devoluciones, y una factura puede pagarse con varios pagos parciales. Así se sabe qué facturas están pagadas y cuáles pendientes. [RF-83, RF-85, RF-124, PI-104]")
sp("Una factura pagada a plazos o con cobro acumulado tiene sus vencimientos: número de plazo, fecha, importe y estado (pendiente, pagado o vencido). Qué hacer si no se paga está pendiente. [RF-124, RF-86, PI-65]")
s("Los clientes pueden presentar reclamaciones de varios tipos (reclamación, reembolso, cancelación o pago pendiente), con número único, descripción, estado, resolución y quién la resolvió. Pueden referirse a un pedido, una factura o un envío. Un reembolso puede venir de una reclamación o de una cancelación, se relaciona con el pago original y tiene importe, fecha, estado y quién lo autorizó. [RF-127, PI-57, PI-58]")
s("Las compras a proveedor son pedidos de compra con número único, proveedor, fecha, estado, total y líneas (artículo, cantidad, precio y cantidad recibida). En dropshipping un pedido de compra suele nacer de un pedido de cliente y puede indicar que el proveedor envía directamente al cliente. [RF-113, PI-99]")
sp("Contabilidad registra ingresos y gastos (fecha, tipo, categoría, concepto, importe, impuesto y, si procede, la factura, el pedido de compra y el justificante) y presupuestos por ejercicio, categoría y departamento. El alcance contable está pendiente. [RF-126, PI-101]")

h3("3.7. Envíos, paquetes y trazabilidad")
s("Los tipos de paquetería (carta, paquete…) son configurables, con peso y dimensiones máximos. El precio de un envío depende del tipo de paquete, de la modalidad (a domicilio, a punto de recogida o devolución) y, posiblemente, de tramos de peso y de zona; las tarifas tienen periodo de vigencia. La fórmula exacta está pendiente. [RF-23, RF-24, PI-15]")
s("Un envío es la contratación de un servicio de transporte, distinto del pedido comercial. Puede ser de tipo comercial (transporta un pedido de venta), particular (un cliente de la división logística envía algo) o devolución. Tiene un código de seguimiento público y único que permite consultar su estado sin estar registrado, además de un segundo código de verificación. [RF-19, RF-20, RN-11, PI-14, PI-70, PI-71]")
s("De cada envío se guarda el cliente que lo contrata o paga, remitente y origen (una dirección o un punto de recogida), destinatario con su teléfono y correo, destino (una dirección o un punto de recogida, siempre uno de los dos), tarifa aplicada, precio, si está pagado, estado actual, fecha de solicitud, fecha estimada de entrega, fecha real de entrega y si se ha cancelado. La fecha estimada se calcula con parámetros configurables. [RF-20, RF-26, RF-28, PI-31]")
s("Un envío se compone de uno o varios paquetes. Cada paquete tiene un código QR único en todo el sistema, tipo, peso, dimensiones, características especiales (frágil, refrigerado…) y estado. Se sabe en todo momento si está en un almacén, en un punto de recogida (y desde cuándo) o en ruta. [RF-21, RF-31, PI-11, PI-13]")
s("Los estados posibles de envíos y paquetes forman un catálogo configurable (solicitado, registrado, en almacén, clasificado, asignado, en reparto, entregado, intento fallido, en punto de recogida, recogido, cancelado, retorno a almacén, devuelto…), con orden, si es final y si es visible para el cliente no registrado. La lista definitiva está pendiente. [RF-25, PI-12, PI-70]")
s("Cada cambio de estado o lectura de QR de un paquete genera un evento de trazabilidad: estado, fecha y hora, desde dónde se registró (app del repartidor, panel, punto de recogida, almacén o sistema), quién, y dónde estaba (almacén, punto, ruta o coordenadas). Este historial solo admite inserciones, y el estado actual del paquete coincide siempre con su último evento. [RF-25, RF-32, RF-51]")
s("Cada intento de entrega o recogida de un paquete se registra con fecha, parada de la ruta y resultado (entregado, ausente, rechazado, dirección errónea u otro). [RF-52, RF-39, PI-49, PI-50]")
sp("Una entrega se verifica con el DNI y la firma del receptor: nombre, si es el propio destinatario, tipo y número de documento, imagen de la firma y si se negó a firmar. Son datos sensibles y la forma de guardarlos está pendiente de validación legal; el diseño debe aislarlos para poder cifrarlos o restringirlos. [RF-52, RN-02, PI-51, PI-52, PI-53, PI-112]")

h3("3.8. Devoluciones y cancelaciones")
s("Un cliente puede solicitar la devolución de un envío o pedido. Cada devolución tiene número único, motivo (de un catálogo), fecha de solicitud, fecha límite, si está dentro de plazo, importe del transporte, estado (solicitada, rechazada, pendiente de pago, autorizada, recogida, en centro, finalizada), destino final y quién la autorizó. [RF-73, RF-78, PI-54, PI-55, PI-62]")
s("Una devolución autorizada genera su propio envío, de tipo devolución, que siempre pasa primero por el centro logístico. [RF-75, RN-07, RN-08]")
s("Si el motivo de devolución exige que el cliente pague el transporte, la recogida no puede registrarse, ni por un repartidor ni en un punto de recogida, hasta que conste un pago confirmado aplicado a esa devolución. Las excepciones y el plazo de tres días están pendientes de validación legal. [RF-57, RN-03, RN-09, PI-56, PI-112]")
s("Un cliente puede cancelar un pedido o un envío, incluso durante el reparto. La cancelación guarda la fecha, quién la pidió, el estado en ese momento, si estaba en reparto, el aviso enviado al repartidor, cuándo lo confirmó y cuándo volvió el paquete al almacén. Un envío cancelado no puede entregarse. [RF-74, RF-55, RF-82, RN-10, PI-57]")
sp("Las incidencias logísticas (pérdida, daño, entrega fallida) se registran con paquete, descripción, responsable, estado y resolución, y pueden derivar en una reclamación. Es una propuesta aún no aprobada. [RF-136, PI-21, PI-58]")

h3("3.9. Flota, rutas y seguimiento")
s("De cada vehículo se guarda matrícula (única), marca, modelo, carga máxima, volumen máximo, características especiales, estado (disponible, en ruta, en taller, de baja) y kilómetros. Los datos definitivos están pendientes. [RF-35, PI-25, PI-26]")
s("Los vehículos se asignan a repartidores (empleados) durante un periodo. Un vehículo no puede estar asignado a dos repartidores a la vez, ni un repartidor tener dos vehículos a la vez. Debe constar quién hizo la asignación. [RF-36]")
s("Una ruta es el recorrido de un día de un vehículo con un repartidor. Tiene estado (planificada, en curso, finalizada, cancelada), si se generó automáticamente, el criterio de optimización usado, distancia y duración estimadas, horas reales de inicio y fin, y un número de versión que aumenta con cada cambio. [RF-44, RF-49, PI-29]")
s("Una ruta tiene paradas ordenadas. Cada parada es de un tipo (entrega, recogida, recogida de devolución, punto de recogida o almacén), tiene una dirección o un punto de recogida, hora estimada y real, y estado. En una parada se entregan o recogen uno o varios paquetes, y en una misma ruta puede haber entregas y recogidas de devoluciones. [RF-44, RF-47, RN-15]")
s("La administración puede añadir o modificar paradas a mano. Si una parada queda fuera de ruta, el sistema avisa pero lo permite, y la parada queda marcada. Cada cambio se registra con su tipo, quién lo hizo, cuándo, si hubo advertencia, el aviso enviado al repartidor y cuándo lo confirmó. [RF-132, RN-25, PI-107, PI-108]")
s("La posición de los vehículos se guarda periódicamente (vehículo, ruta, fecha y hora, coordenadas, velocidad y si la posición es simulada o real). De momento todas son simuladas, pero el diseño debe admitir posiciones GPS reales más adelante. El cliente ve el mapa cuando quedan menos de siete paradas para su entrega. [RF-40, RF-48, RF-135, RN-26, PI-33, PI-35, PI-109]")
s("Se generan alertas de ruta (desviación, parada prolongada, cambio no confirmado) con fecha, distancia de desvío, estado, destinatario y quién la atendió. Varias detecciones del mismo episodio no deben producir alertas repetidas. Los umbrales son configurables; se mencionó 50 km como estimación. [RF-41, RN-14, PI-36, PI-37, PI-38]")
sp("Se pueden registrar las revisiones y averías de cada vehículo en el taller externo (tipo, fechas, taller, coste, descripción y factura). Es una propuesta aún no aprobada. [RF-137, PI-111]")
sp("El reparto puede organizarse por zonas (código, nombre y códigos postales que abarca). Falta confirmar que existan. [PI-28]")

h3("3.10. Gestión documental")
s("La empresa guarda archivos, principalmente Excel y Word, organizados en un árbol de carpetas. Cada carpeta puede tener subcarpetas y pertenece a un departamento. Dentro de una misma carpeta no puede haber dos subcarpetas con el mismo nombre. [RF-02, RF-102, PI-91]")
s("De cada documento se guarda nombre, carpeta, departamento que lo genera, tipo de archivo, tamaño, si es sensible y su estado (activo, en papelera o eliminado), con quién y cuándo lo eliminó. Los archivos se guardan fuera de la base de datos; la base guarda su referencia. [RF-02, RN-18, PI-93, PI-96]")
s("Cada vez que se sube un archivo nuevo sobre un documento se crea una versión numerada, con su referencia de almacenamiento, huella (hash) de integridad, tamaño, quién la subió, cuándo y un comentario. Las versiones anteriores nunca se pierden. [RF-106, RNF-08]")
s("Un documento puede tener propiedades libres (clave y valor) para buscarlo, y puede vincularse a cualquier registro de negocio: cliente, proveedor, empleado, pedido, albarán, factura, envío, devolución, reclamación o vehículo. Un registro puede tener muchos documentos y un documento puede estar vinculado a varios registros. [RF-102, RF-103, RF-127]")
sp("Además de los permisos por rol, se pueden dar permisos explícitos sobre una carpeta o un documento a un rol, un departamento o un usuario. [RF-16, PI-67]")

h3("3.11. Correo, mensajería y notificaciones")
note("Falta decidir si el correo se construye, se integra con un proveedor existente o se simula [PI-86]. El supuesto S-63, sobre los mensajes de correo, debe diseñarse como un bloque que se pueda retirar si se integra un proveedor.")
s("Hay buzones de correo corporativo, de una persona o de un departamento. Cada buzón tiene una dirección única y es interno (solo puede escribir dentro de amaSón) o externo (recibe de cualquiera, pero solo puede escribir a clientes y proveedores dados de alta o a contactos de confianza). Debe constar quién creó cada buzón. [RF-93, RF-95, RF-96, RN-19, RN-20, PI-87]")
s("Los contactos de confianza son direcciones externas autorizadas, opcionalmente asociadas a un cliente o proveedor, con quién las añadió y si están activas. [RF-96]")
sp("De cada correo se guarda el buzón, si es entrante o saliente, su identificador estándar, hilo, asunto, contenido (fuera de la base), fecha, bandeja (entrada, enviados, borradores, spam, papelera), puntuación de spam y si está leído; sus participantes (de, para, cc, cco) y sus adjuntos, que pueden guardarse como documentos. Los filtros antispam son reglas con condición, acción, prioridad y si están activas, globales o de un buzón. [RF-93, RF-99, PI-86, PI-88]")
s("La mensajería interna se organiza en conversaciones (directas, de grupo, entre administración y repartidor, o entre cliente y repartidor sobre un envío concreto). Cada conversación tiene participantes, con su última lectura, y mensajes con autor, texto, fecha y, opcionalmente, un adjunto. [RF-100, RF-130, RF-131, PI-90, PI-106]")
s("Las notificaciones avisan de un evento (cambio de estado de un envío, cancelación en reparto, cambio de ruta, alerta, stock bajo…) a un usuario o a un destino externo (correo o teléfono de alguien sin cuenta), por un canal (aplicación, correo o mensajería), con prioridad normal o crítica, fechas de envío, lectura y confirmación explícita. [RF-88, RF-55, RF-130, RNF-12, PI-77]")

h3("3.12. Configuración")
s("Los valores que el cliente quiere poder cambiar sin tocar el programa se guardan como parámetros (clave única, valor, tipo, módulo y descripción): días base para la fecha estimada de entrega, umbral de desviación, minutos de parada prolongada, número de paradas para mostrar el mapa (7), plazo de devolución (3 días), destinatario de los avisos de stock, etc. [RF-28, RF-41, RN-14, PI-31, PI-36, PI-55, PI-109]")

h2("4. Reglas generales de diseño")
li("Los registros maestros (departamentos, roles, empleados, clientes, proveedores, puntos de recogida, artículos, tipos de paquete, vehículos) no se borran: se dan de baja con fecha y motivo. Qué diferencia hay entre baja y borrado definitivo está pendiente. [RN-16, PI-98]",
   "Toda tabla debe registrar quién creó y modificó cada fila y cuándo, salvo los históricos de solo inserción (auditoría, trazabilidad de paquetes y posiciones), que solo registran la creación.",
   "Los importes se guardan siempre como decimales exactos, nunca en coma flotante.",
   "Los registros maestros deben tener un campo para conservar su identificador en el sistema antiguo, porque amaSón migrará sus datos más adelante. [RF-06, PI-05]",
   "Los datos sensibles (DNI y firma, nóminas, contratos, posiciones de los trabajadores) deben quedar en estructuras separadas para poder aplicarles permisos, cifrado y plazos de conservación propios. [RF-16, RNF-05, PI-40, PI-112]",
   "Las listas de valores que dependen de un pendiente (estados, motivos, tipos) deben poder ampliarse sin cambiar la estructura, preferiblemente como tablas de catálogo.",
   "Los históricos de gran volumen (auditoría, trazabilidad, posiciones) deben poder purgarse por fecha cuando se fije su plazo de conservación. [PI-75, PI-94]",
   "El sistema lo usarán unos 50 usuarios internos con portátiles de gama media-baja; las consultas frecuentes (seguimiento por código, paquetes de una ruta, facturas pendientes de un cliente, existencias de un artículo) deben poder resolverse de forma directa, sin recorrer históricos completos. [RNF-03, RNF-04]")

h2("5. Restricciones que debe garantizar la base de datos")
p("Además de las claves y la obligatoriedad que se deriven de los supuestos, el diseño debe recoger al menos las siguientes restricciones. Las que no se puedan expresar en el modelo relacional deben documentarse como restricciones adicionales.")
li("Un usuario está ligado exactamente a un empleado, a un cliente o a un punto de recogida, según su clase. (S-02)",
   "La suma de cantidades servidas en albaranes no supera la cantidad pedida en cada línea. (S-26)",
   "Un albarán está en como mucho una factura, y la factura es del mismo cliente que el albarán. (S-27)",
   "Una factura emitida no se puede modificar. (S-28)",
   "El código QR de un paquete y el código de seguimiento de un envío son únicos. (S-35, S-37)",
   "Un envío tiene siempre un destino, que es una dirección o un punto de recogida. (S-36)",
   "El estado actual de un paquete coincide con su último evento de trazabilidad. (S-39)",
   "No se registra la recogida de una devolución no autorizada ni, si requiere pago, sin pago confirmado. (S-44)",
   "No se registra una entrega de un envío cancelado. (S-45)",
   "Las asignaciones de vehículo no se solapan, ni por vehículo ni por repartidor. (S-48)",
   "El peso total de los paquetes de una ruta no supera la carga máxima del vehículo, si está informada. [RN-01]",
   "Las existencias solo cambian a través de movimientos de stock. (S-21)",
   "Los registros de auditoría, trazabilidad y posiciones no se pueden modificar ni borrar desde la aplicación. (S-06, S-39, S-52)",
   "Un buzón interno no envía fuera de amaSón y uno externo solo envía a contactos autorizados. (S-61) [RN-19, RN-20]")

h2("6. Preguntas que la base de datos debe poder responder")
p("Sirven para comprobar el diseño: el modelo debe contener la información necesaria para responder a todas ellas.")
li("Estado actual e historial completo de un envío a partir de su código de seguimiento, mostrando solo los estados visibles para el cliente.",
   "Paquetes que lleva hoy cada furgoneta, en orden de parada, con su repartidor.",
   "Facturas pendientes de pago de un cliente, con lo pagado y lo pendiente de cada una.",
   "Albaranes de un cliente aún sin facturar en un periodo dado.",
   "Artículos con existencias por debajo del mínimo, con su proveedor preferente.",
   "Pedidos de un cliente con sus albaranes, facturas, pagos y envíos asociados.",
   "Devoluciones autorizadas pendientes de recogida y si tienen el pago confirmado.",
   "Envíos cancelados durante el reparto que aún no han vuelto al almacén.",
   "Paquetes que llevan en un punto de recogida más días de los permitidos.",
   "Efectividad del reparto por repartidor y mes: entregas a la primera, intentos fallidos y devoluciones.",
   "Documentos vinculados a un cliente, con su última versión.",
   "Quién ha consultado o modificado un registro concreto y cuándo.",
   "Permisos efectivos de un usuario, combinando sus roles y sus excepciones individuales.",
   "Alertas de ruta abiertas de hoy y a quién se han enviado.")

h2("7. Ampliaciones y cambios previstos")
p("El enunciado está vivo. La base de datos debe diseñarse para crecer sin rehacerse:")
li("<b>Tercer responsable de departamento.</b> Falta reunirse con él. Lo que aporte llegará como una versión nueva de este enunciado, con supuestos añadidos o modificados y marcados como tales.",
   "<b>Pendientes de investigación.</b> Los supuestos provisionales se confirmarán, cambiarán o retirarán a medida que el cliente responda. Los que más pueden cambiar la estructura son: cuántos paquetes puede tener un pedido y su relación con los envíos (PI-13, PI-14), entregas parciales y facturación de albaranes (PI-102), flujo de dropshipping (PI-16, PI-99), solución de correo (PI-86) y matriz de permisos (PI-67).",
   "<b>Propuestas sin aprobar.</b> Incidencias logísticas (RF-136) y mantenimiento de vehículos (RF-137). Deben poder añadirse o quitarse sin afectar al resto.",
   "<b>Campos de las fichas</b> de cliente, empleado, artículo, proveedor, paquete, vehículo y punto de recogida (PI-02, PI-03, PI-04, PI-11, PI-26, PI-41, PI-97).")
p("Por eso se pide a la subcontrata:")
li("Que cada versión del modelo tenga número y una lista de cambios respecto a la anterior.",
   "Que el modelo indique de qué supuesto procede cada entidad, relación y atributo, para localizar rápido lo afectado por un cambio.",
   "Que señale como pregunta, sin inventar la respuesta, cualquier ambigüedad del enunciado que encuentre.")

h2("8. Fuera de alcance")
li("Tienda online propia: no existe ni se ha pedido.",
   "Migración de los datos reales: la hace amaSón; aquí solo se deja preparada la estructura y se trabaja con datos ficticios.",
   "Seguimiento GPS real: de momento solo simulación, aunque el diseño debe admitirlo.",
   "Integración con maquinaria del almacén (cinta transportadora).",
   "Programación de la aplicación, de los algoritmos de rutas y asignación, y de la infraestructura (alojamiento, copias de seguridad, almacenamiento de ficheros).")

# ------------------------------------------------------------------ render
REF = re.compile(r"\[([^\]]+)\]")
def refs(t):
    def r(m):
        inner = m.group(1)
        inner = re.sub(r"(PI-\d+)", r"<span class='pi'>\1</span>", inner)
        return f"<span class='refs'>[{inner}]</span>"
    return REF.sub(r, t)

VERSION = "0.2"
FECHA = "10 de diciembre de 2026"
HIST = [("0.1", "10/12/2026", "Versión inicial a partir de los requisitos v0.3 consolidada."),
        ("0.2", "10/12/2026", "Formato corporativo. El alcance del encargo se limita a modelo E-R, modelo relacional y normalización.")]

CSS = """
@page { size: A4; margin: 24mm 20mm 20mm 20mm; }
* { box-sizing: border-box; }
body { font-family: 'Inter', sans-serif; font-size: 9.8pt; color: #1F2937; line-height: 1.55; margin: 0; }
b { color: #111A2E; }
h2 { display: flex; align-items: center; gap: 9pt; font-size: 14pt; font-weight: 700; color: #111A2E; margin: 22pt 0 8pt; padding-bottom: 5pt; border-bottom: 0.75pt solid #CBD2DC; page-break-after: avoid; letter-spacing: -0.2pt; }
h2 .num { display: inline-flex; align-items: center; justify-content: center; min-width: 20pt; height: 20pt; background: #111A2E; color: #fff; font-size: 10pt; border-radius: 2pt; }
h3 { font-size: 9pt; font-weight: 700; color: #1E3FBF; text-transform: uppercase; letter-spacing: 0.8pt; margin: 16pt 0 4pt; page-break-after: avoid; }
p { margin: 4pt 0 8pt; text-align: justify; }
ul { margin: 4pt 0 10pt 0; padding: 0; list-style: none; }
li { position: relative; padding-left: 13pt; margin: 4pt 0; text-align: justify; }
li:before { content: ""; position: absolute; left: 2pt; top: 6pt; width: 4pt; height: 4pt; background: #1E3FBF; }
.sup { display: grid; grid-template-columns: 34pt 1fr; border-top: 0.5pt solid #E2E6EC; padding: 5pt 0 5pt; page-break-inside: avoid; }
.sid { font-size: 8pt; font-weight: 700; color: #1E3FBF; padding-top: 1.5pt; letter-spacing: .3pt; }
.sup .tx { text-align: justify; }
.sup.prov { background: #FBF7EE; border-left: 2pt solid #C98A1B; padding-left: 4pt; }
.provtag { display: inline-block; font-size: 6.8pt; font-weight: 700; letter-spacing: .8pt; color: #9A6510; border: 0.6pt solid #C98A1B; border-radius: 1.5pt; padding: 0 3pt; margin-right: 4pt; vertical-align: 1pt; }
.refs { color: #6B7280; font-size: 7.8pt; }
.pi { color: #9A6510; font-weight: 600; }
.note { border: 0.6pt solid #CBD2DC; border-left: 3pt solid #111A2E; background: #F5F7FA; padding: 7pt 10pt; margin: 8pt 0; page-break-inside: avoid; }
table.ctl { width: 100%; border-collapse: collapse; margin: 6pt 0 14pt; font-size: 8.8pt; }
table.ctl th { text-align: left; font-weight: 700; color: #fff; background: #111A2E; padding: 4pt 6pt; font-size: 8pt; letter-spacing: .4pt; text-transform: uppercase; }
table.ctl td { padding: 4pt 6pt; border-bottom: 0.5pt solid #E2E6EC; vertical-align: top; }
.toc { margin: 4pt 0; }
.toc .l1 { display: flex; justify-content: space-between; border-bottom: 0.5pt dotted #CBD2DC; padding: 4pt 0; font-weight: 600; color: #111A2E; }
.toc .l2 { padding: 2pt 0 2pt 18pt; color: #4B5563; font-size: 9pt; }
.pb { page-break-before: always; }
.legend { font-size: 8.5pt; color: #4B5563; }
"""

COVER_CSS = """
@page { size: A4; margin: 0; }
body { font-family: 'Inter', sans-serif; margin: 0; color: #111A2E; }
.page { width: 210mm; height: 297mm; position: relative; overflow: hidden; }
.top { position: absolute; top: 22mm; left: 22mm; right: 22mm; display: flex; justify-content: space-between; align-items: center; }
.logo { font-size: 20pt; font-weight: 800; letter-spacing: -0.6pt; color: #111A2E; display: flex; align-items: center; gap: 7pt; }
.logo i { display: inline-block; width: 11pt; height: 11pt; background: #FF8A3D; }
.class { font-size: 7.5pt; font-weight: 700; letter-spacing: 1.4pt; color: #6B7280; text-transform: uppercase; border: 0.6pt solid #9CA3AF; padding: 3pt 7pt; }
.rule { position: absolute; top: 36mm; left: 22mm; right: 22mm; height: 0.8pt; background: #111A2E; }
.title { position: absolute; top: 92mm; left: 22mm; right: 30mm; }
.over { font-size: 8.5pt; font-weight: 700; letter-spacing: 1.6pt; color: #1E3FBF; text-transform: uppercase; margin-bottom: 10pt; }
h1 { font-size: 34pt; line-height: 1.08; font-weight: 800; letter-spacing: -1pt; margin: 0 0 14pt; }
.sub { font-size: 12.5pt; color: #4B5563; line-height: 1.45; max-width: 140mm; }
.bar { width: 28mm; height: 3pt; background: #1E3FBF; margin-top: 18pt; }
.meta { position: absolute; left: 22mm; right: 22mm; bottom: 46mm; border-collapse: collapse; width: calc(100% - 44mm); font-size: 8.8pt; }
.meta td { padding: 4.5pt 0; border-top: 0.5pt solid #CBD2DC; vertical-align: top; }
.meta td:first-child { width: 38mm; font-weight: 700; color: #6B7280; text-transform: uppercase; font-size: 7.3pt; letter-spacing: 1pt; padding-top: 6pt; }
.band { position: absolute; left: 0; right: 0; bottom: 0; height: 26mm; background: #111A2E; color: #C7CEDB; font-size: 7.8pt; display: flex; align-items: center; justify-content: space-between; padding: 0 22mm; }
.band b { color: #fff; }
.band .acc { width: 10mm; height: 2pt; background: #FF8A3D; display: inline-block; margin-right: 8pt; vertical-align: middle; }
"""

def cover_html(nsup, nprov):
    return f"""<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><style>{COVER_CSS}</style></head><body><div class="page">
<div class="top"><div class="logo"><i></i>amaSón</div></div>
<div class="rule"></div>
<div class="title"><div class="over">Especificación técnica · Base de datos</div>
<h1>Enunciado de la<br>base de datos</h1>
<div class="sub">Supuestos semánticos para el diseño del modelo entidad-relación, su transformación al modelo relacional y la normalización.</div>
<div class="bar"></div></div>
<table class="meta">
<tr><td>Referencia</td><td>AMS-BD-ENU</td></tr>
<tr><td>Versión</td><td>{VERSION} · Borrador para revisión</td></tr>
<tr><td>Fecha</td><td>{FECHA}</td></tr>
<tr><td>Base</td><td>Documento maestro de requisitos v0.3 consolidada</td></tr>
<tr><td>Destinatario</td><td>Empresa subcontratada para el diseño de la base de datos</td></tr>
<tr><td>Contenido</td><td>{nsup} supuestos semánticos ({nprov} provisionales), reglas de diseño, restricciones, preguntas de comprobación y ampliaciones previstas</td></tr>
</table>
<div class="band"><span><span class="acc"></span><b>amaSón</b> · Renovación del sistema de información</span><span>Documento vivo · sujeto a nuevas versiones</span></div>
</div></body></html>"""

def render():
    n = 0
    body = []
    toc = []
    for kind, t in B:
        if kind == "h2":
            num, title = t.split(". ", 1)
            toc.append(("l1", num, title))
            body.append(f"<h2><span class='num'>{num}</span>{html.escape(title)}</h2>")
        elif kind == "h3":
            toc.append(("l2", "", t))
            body.append(f"<h3>{html.escape(t)}</h3>")
        elif kind == "p":
            body.append(f"<p>{refs(t)}</p>")
        elif kind in ("s", "sp"):
            n += 1
            cls = "sup prov" if kind == "sp" else "sup"
            tag = "<span class='provtag'>PROVISIONAL</span>" if kind == "sp" else ""
            body.append(f"<div class='{cls}'><span class='sid'>S-{n:02d}</span><div class='tx'>{tag}{refs(t)}</div></div>")
        elif kind == "li":
            body.append("<ul>" + "".join(f"<li>{refs(x)}</li>" for x in t) + "</ul>")
        elif kind == "note":
            body.append(f"<div class='note'>{refs(t)}</div>")
    nprov = sum(1 for k, _ in B if k == "sp")
    hist = "".join(f"<tr><td>{v}</td><td>{f}</td><td>{html.escape(d)}</td></tr>" for v, f, d in HIST)
    toc_html = "".join(
        f"<div class='l1'><span>{num}. {html.escape(tt)}</span></div>" if lv == "l1" else f"<div class='l2'>{html.escape(tt)}</div>"
        for lv, num, tt in toc)
    control = f"""<h2 style="margin-top:0">Índice</h2><div class="toc">{toc_html}</div><div class="pb"></div>"""
    doc = f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><title>amaSón · Enunciado de la base de datos</title><style>{CSS}</style></head><body>{control}{''.join(body)}</body></html>"
    return doc, cover_html(n, nprov), n, nprov

if __name__ == "__main__":
    doc, cov, n, np_ = render()
    open(f"{OUT}/enunciado.html", "w").write(doc)
    open(f"{OUT}/portada.html", "w").write(cov)
    print(n, np_)
