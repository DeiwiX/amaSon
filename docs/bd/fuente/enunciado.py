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
p("amaSón es una empresa de comercio, paquetería y logística. Su actividad comercial es la distribución mediante dropshipping, sin tienda online propia: vende artículos que en muchos casos sirve directamente el proveedor, aunque también puede comprar stock propio. Además tiene una división logística con clientes propios que le contratan envíos. Trabaja con un almacén, que es también su centro logístico, una flota de furgonetas con 15 repartidores y unos 50 trabajadores internos repartidos en los departamentos de compras, ventas, contabilidad, administración, logística y almacén. Espera entre 300 y 500 usuarios externos al mes. [PI-16, PI-27, PI-76]")
p("Hoy gestiona su información con programas antiguos, hojas de Excel, documentos de Word, Google Drive y correo personal. Eso le hace perder información, documentos, paquetes y clientes, y le impide saber dónde están los envíos y los vehículos. La empresa va a renovar por completo su sistema de información, y la base de datos que se describe aquí es su núcleo.")
p("Este enunciado describe, en lenguaje natural, la realidad que la base de datos debe representar. No contiene la solución: el diseño de entidades, tablas y claves corresponde a quien lo desarrolle.")
note("<b>Novedades de esta versión.</b> La v0.6 añade los textos e imágenes de la aplicación guardados en la base de datos, con su historial. Los supuestos nuevos llevan la marca <span class='newtag'>NUEVO</span> y los que cambian respecto a la v0.5, <span class='modtag'>CAMBIA</span>.")

h2("2. Qué se pide")
p("A partir de este enunciado se pide diseñar la base de datos relacional, con los siguientes entregables:")
li("<b>Modelo entidad-relación</b>, con entidades, atributos, identificadores, relaciones, cardinalidades, participación y jerarquías si se usan. Debe acompañarse de una lista de los supuestos semánticos que se hayan tenido que interpretar.",
   "<b>Modelo relacional</b> obtenido por transformación del E-R, con claves primarias, ajenas y alternativas, y justificación de las decisiones de transformación (jerarquías, relaciones N:M, relaciones ternarias, atributos multivaluados).",
   "<b>Normalización</b> de todas las relaciones hasta tercera forma normal como mínimo, y forma normal de Boyce-Codd cuando proceda. Se deben indicar las dependencias funcionales consideradas y justificar por escrito cualquier desnormalización (por ejemplo, copiar el precio en una línea de factura para que el documento no cambie).")

h2("3. Supuestos semánticos")
p("Cada supuesto lleva un código S-xx para poder citarlo en el diseño. Los supuestos <span class='provtag'>provisionales</span> dependen de decisiones que el cliente aún no ha tomado: deben incluirse en el diseño, pero de forma que se puedan modificar o retirar sin rehacer el resto. Las referencias entre corchetes (RF, RNF, RN, PI) remiten al documento de requisitos del cliente.")

h3("3.1. Organización, usuarios y permisos")
s("La empresa se organiza en departamentos (compras, ventas, contabilidad, administración, logística y almacén; recursos humanos forma parte de administración), cada uno con un código y un nombre. Un departamento puede tener un jefe. Los jefes de departamento pueden consultar documentos generados por otros departamentos. [RF-108, RN-24]")
s("Cualquier persona que entre en el sistema lo hace con un usuario. Hay tres clases de usuario: internos (empleados, con su cuenta corporativa), clientes registrados y comercios que actúan como punto de recogida. Un empleado, un cliente o un punto de recogida tiene como mucho un usuario, y un usuario corresponde como mucho a uno de ellos. Los clientes que solo quieren consultar sus pedidos en el portal se registran ellos mismos; el resto de usuarios (empleados y comercios) los dan de alta administración, jefatura o superadministración. La contraseña olvidada la restablece administración, obligando a cambiarla en el siguiente acceso. De cada usuario se guarda su identificador de acceso (único), su estado (activo, bloqueado o de baja), los intentos fallidos de acceso seguidos, hasta cuándo está bloqueado tras demasiados fallos y la fecha de su último acceso. [RF-11, RF-94, PI-68, PI-69]")
s("Cada inicio de sesión abre una sesión (web o aplicación) del usuario, con su fecha de creación, último uso, caducidad, revocación, dirección y navegador o aplicación. El identificador de la sesión nunca se guarda en claro: solo su huella, que es única. [RF-11, RNF-05]")
s("Existen roles predefinidos (superadministrador, administrador, administrativo, empleado de logística, de almacén, de compras, de ventas, de contabilidad, repartidor, jefe de departamento, cliente registrado, comercio colaborador) y se pueden crear más. Un usuario puede tener varios roles, cada uno opcionalmente limitado a un departamento y con un periodo de vigencia. Debe quedar registrado quién concedió cada rol. [RF-11, RF-14, RN-17]")
s("Las acciones protegidas del sistema forman un catálogo de permisos, cada uno con un código del tipo «módulo.acción» (por ejemplo, pedidos.consultar). Cada rol tiene un conjunto de permisos. Cada concesión puede limitarse a quienes tengan el rol en un departamento concreto, y además indica su alcance: solo sobre los datos de su propio departamento o sobre los de todos (por ejemplo, un jefe da altas solo en su departamento y un administrador en cualquiera). No se repite la misma combinación de rol, permiso y departamento. Algunos permisos se marcan como sensibles (datos de RR. HH., DNI, pagos). Un usuario con varios roles suma sus permisos. No hay permisos concedidos a un usuario concreto ni a una carpeta concreta: los permisos sobre documentos dependen del departamento propietario de la carpeta. [RF-14, RF-16, PI-67]")
s("Toda acción relevante queda registrada en un registro de auditoría: quién (puede no haber usuario si es un proceso automático), cuándo, qué acción (acceso, consulta, alta, modificación, baja, eliminación, descarga, cambio de permisos, inicio de sesión o intento fallido), en qué módulo, sobre qué tipo de dato y qué registro, de qué departamento es ese dato (si lo tiene), los valores antes y después, desde qué dirección y con qué resultado. Este registro solo admite inserciones y debe sobrevivir aunque se borre el usuario o el dato. Se conserva un año. Administración consulta toda la auditoría y cada jefe la de su departamento. [RF-106, RNF-13, PI-94]")

h3("3.2. Empleados")
s("De cada empleado se guarda un código de empleado (EMP-) y su documento de identidad (ambos únicos), nombre, apellidos, correo corporativo (único), teléfono, dirección, foto, departamento y sector al que pertenece, puesto y si es repartidor; de los repartidores, su permiso de conducir. Los empleados no se borran: se dan de baja con fecha y motivo, y pueden volver a darse de alta. [RF-04, PI-03, PI-97, PI-98]")
s("Cada empleado tiene un horario semanal: para cada día de la semana, uno o varios tramos con hora de inicio y fin, válidos desde una fecha (y hasta otra, si cambia). También se registran sus ausencias (vacaciones, permisos, bajas médicas u otras), con fechas de inicio y fin, estado (solicitada, aprobada o rechazada) y quién la aprobó. Los contratos y las nóminas no tienen estructura propia: se guardan como documentos del gestor documental vinculados al empleado ({S:Un documento puede vincularse}). [RF-118, PI-101]")

h3("3.3. Clientes, proveedores y direcciones")
s("Las direcciones postales (calle y número, piso, código postal, localidad, provincia, país y coordenadas) se reutilizan para clientes, proveedores, empleados, almacenes, talleres, puntos de recogida y envíos. [RF-03, RF-20]")
s("De cada cliente se guarda un código único (CLI-), si es empresa o particular, nombre, apellidos, NIF o DNI (único), correo (único), teléfono y foto. Un cliente puede serlo de la actividad comercial, de la división logística o de ambas. Puede tener varias direcciones, cada una de un tipo (facturación, envío o recogida) y como mucho una predeterminada por tipo. Los clientes no se borran: se dan de baja y pueden volver. [RF-03, PI-02, PI-97, PI-98]")
s("Cada cliente tiene sus propias condiciones de facturación y pago, que forman parte de su ficha: periodicidad de facturación (por envío, mensual, bimestral o trimestral), días hasta el vencimiento de sus facturas, modalidad de pago habitual y, si se le permite acumular pagos, el día de cobro acordado y quién lo autorizó (administración, superadministración o jefatura). [RF-86, RN-12, RN-23, PI-63, PI-64, PI-103]")
s("De cada proveedor se guarda un código único (PRV-), razón social, NIF (único), correo (único), teléfono, dirección y sus condiciones comerciales. Clientes y proveedores pueden tener varias personas de contacto (nombre, cargo, correo y teléfono); cada contacto es de un cliente o de un proveedor, nunca de los dos. [RF-112, PI-97]")
s("Las empresas que quieren colaborar con amaSón entran por una cola única de solicitudes. Una solicitud nace cuando alguien no registrado escribe a cualquier trabajador (su correo no se entrega: se convierte en solicitud) o cuando un comercio pide ser punto de recogida ({S:Un comercio que quiere}). Cada solicitud guarda su origen, el nombre, correo y teléfono del remitente, a qué trabajador o buzón escribió, el asunto y el texto, los datos aportados, su estado (pendiente, aprobada o rechazada), el motivo de la resolución, quién la revisó y cuándo y, al aprobarla, qué se concede (cliente, proveedor o punto de recogida) y la ficha que se crea a partir de ella. Un mismo remitente no puede tener dos solicitudes pendientes. Las consultan y resuelven administración, superadministración y jefes de departamento. [RF-98, RN-20, RN-21, PI-89]")
s("Quien resuelve una solicitud puede escribir al solicitante dentro de la propia solicitud, y el solicitante puede contestar: cada mensaje guarda su autor (el solicitante o un trabajador concreto), el texto y la fecha. Al resolverla, el solicitante recibe un aviso con el resultado ({S:Las notificaciones las}). [RF-98, PI-89]")

h3("3.4. Puntos de recogida")
s("Algunos comercios actúan como puntos físicos de recogida, donde los clientes pueden dejar y recoger paquetes. De cada punto se guarda un código, el nombre del comercio, CIF (único), persona de contacto, correo, teléfono, dirección, su capacidad máxima de paquetes, cuántos días custodia un paquete (3 por defecto), la comisión que cobra por paquete y si está activo en este momento, además de la baja definitiva. [RF-58, RF-63, RF-64, PI-41, PI-43, PI-45, PI-47]")
s("Un comercio que quiere ser punto de recogida presenta una solicitud de alta ({S:Las empresas que quieren colaborar}) con sus datos y su dirección. Un administrador la aprueba o la rechaza, indicando el motivo, y solo al aprobarla se crea el punto. [RF-61, RF-17, RN-13, PI-41, PI-42]")
s("Cada punto tiene su propio horario: para cada día de la semana, uno o varios tramos de apertura y cierre. Los paquetes que no se recogen en el plazo de custodia vuelven al almacén. [PI-44, PI-46]")

h3("3.5. Catálogo, almacén e inventario")
s("De cada artículo se guarda una referencia interna única (ART-), código de barras si lo tiene (único), nombre, descripción, fabricante, precio de venta, tipo de impuesto, peso, dimensiones (largo, ancho y alto), si se controla su stock y su stock mínimo propio. Los cambios de precio quedan en la auditoría ({S:Toda acción relevante}). Los artículos no se borran: se dan de baja. [RF-05, PI-04, PI-97, PI-100]")
s("Un artículo puede servirlo uno o varios proveedores y un proveedor sirve muchos artículos. Para cada combinación interesa la referencia del proveedor, el precio de compra, el plazo de entrega y si es el proveedor preferente; un artículo tiene como mucho un proveedor preferente. [RF-113]")
s("Cada tipo de impuesto (IVA general, reducido, superreducido o exento) tiene un código, un porcentaje y un periodo de vigencia. [RF-18, PI-104]")
s("La empresa tiene un almacén, pero el diseño debe admitir varios, con código, nombre y dirección. Dentro de cada almacén hay ubicaciones (estanterías, huecos, zonas de muelle) con un código único en ese almacén, un tipo y una capacidad. [RF-30, PI-17, PI-18]")
s("Para cada artículo y cada almacén se conoce la cantidad disponible y la cantidad reservada para pedidos aún no servidos. La disponible siempre cuadra con los movimientos; la reservada no se puede calcular desde los movimientos, porque depende de los pedidos pendientes. Ninguna de las dos puede ser negativa. [RF-31, PI-97]")
s("Las existencias solo cambian mediante movimientos de stock: entradas, salidas, ajustes, devoluciones e inventarios (el inventario se hace leyendo códigos QR). Cada movimiento tiene artículo, almacén, ubicación si se conoce, cantidad (positiva o negativa), fecha y hora, quién lo hizo, y qué lo origina (una línea de compra, un albarán, una devolución o un recuento). [RF-31, RF-32, PI-19, PI-22]")
s("Cuando las existencias de un artículo bajan de su mínimo (50 por defecto, configurable) se genera una alerta de stock, con la cantidad en ese momento, su estado y quién la atendió. Para un artículo y almacén no puede haber dos alertas abiertas a la vez. [RF-117, PI-100]")

h3("3.6. Pedidos, compras, albaranes, facturas y pagos")
note("Pedido comercial, albarán, factura, pago y envío son cinco conceptos distintos y deben estar en estructuras distintas, relacionadas entre sí. [RF-18, RN-22]")
s("Un pedido comercial (de venta) tiene un código único, un cliente, fecha y hora, canal por el que llegó (portal, teléfono, correo u otro; todos se registran igual), estado (en preparación, preparado, enviado, en reparto, recibido, problema o cancelado), dirección de entrega, moneda y observaciones. Contiene una o varias líneas; cada línea tiene un número dentro del pedido, un artículo, cantidad, precio unitario, descuento, tipo de impuesto y porcentaje. El precio y el porcentaje se guardan tal como eran al hacer el pedido. Los totales del pedido no se guardan: se calculan desde las líneas. [RF-18, PI-10, PI-11, PI-12]")
s("Los importes se expresan en una moneda. El sistema debe admitir varias monedas (euro por defecto): cada pedido, factura, pago, tarifa o precio guarda su moneda con el código ISO 4217 de tres letras. [RNF-16]")
s("Cuando un pedido necesita mercancía que no hay en stock, se genera un pedido de compra al proveedor, con código único, proveedor, almacén de destino (el proveedor envía al centro logístico), el pedido de venta que lo origina si lo hay, fecha, estado, moneda y líneas (artículo, cantidad, precio, porcentaje de impuesto y cantidad recibida). Lo recibido nunca supera lo pedido. [RF-113, PI-16, PI-99]")
s("Las facturas que emiten los proveedores también se registran: proveedor, número de la factura del proveedor (único para ese proveedor), pedido de compra si lo hay, fecha, vencimiento, moneda, total, el PDF recibido y el desglose de base y cuota por cada porcentaje de impuesto. Sus pagos se registran con fecha, importe, método y referencia. [PI-99, PI-101]")
s("Por cada salida de mercancía se emite un albarán con código único, fecha y estado (emitido, entregado o anulado), ligado a un pedido y, si lo transporta amaSón, al envío correspondiente. Un pedido puede tener varios albaranes (entregas parciales). Cada línea de albarán indica cuánto se sirve de una línea concreta de ese mismo pedido, y en total nunca se puede servir más de lo pedido. [RF-07, PI-102]")
s("Una factura se identifica por serie y número, tiene cliente, fecha de emisión, periodo facturado, fecha de vencimiento, moneda, base, impuestos, total, estado (borrador, emitida o anulada) y origen (automática, manual o a petición del cliente). Agrupa los albaranes del cliente según su periodicidad de facturación; un albarán va en una sola factura y del mismo cliente. También se pueden facturar servicios de envío. [RF-07, RF-122, RF-123, RN-23, PI-66, PI-103]")
s("Una factura emitida no se modifica. Sus líneas (número, concepto, cantidad, precio, porcentaje, base y cuota) se guardan como copia fija, aunque procedan de albaranes o envíos. Para corregirla se emite una factura rectificativa, en su propia serie, que apunta a la original. Se conserva el PDF emitido. El estado de cobro de una factura (pendiente, parcial, pagada o vencida) no se guarda: se deduce de los pagos aplicados y del vencimiento. [RF-07, PI-104]")
s("Un pago puede ser un cobro o un reembolso. Tiene cliente (si lo hay), fecha y hora, importe, moneda, modalidad (efectivo, tarjeta, plazos o cobro acumulado), estado (pendiente, confirmado, fallido o devuelto), la referencia de Redsys si es con tarjeta (obligatoria si el cobro con tarjeta está confirmado) y quién lo registró. Un pago se reparte entre varias facturas, envíos o devoluciones; cada parte va exactamente a uno de ellos. Un reembolso apunta al cobro que devuelve, a la reclamación, cancelación o devolución que lo origina y a quién lo autorizó. [RF-83, RF-85, RF-124, RF-127, PI-59, PI-57, PI-62]")
s("Los clientes pueden presentar reclamaciones de varios tipos (reclamación, reembolso, cancelación o pago pendiente), con código único, descripción, estado, resolución, quién la resolvió y cuándo. Pueden referirse a un pedido, una factura, un envío o una incidencia. Si acaba en reembolso, este se registra como un pago de tipo reembolso ({S:Un pago puede ser}). [RF-127, PI-57, PI-58]")

h3("3.7. Envíos, paquetes y trazabilidad")
sp("Los tipos de paquete son configurables, con peso y dimensiones máximos. El precio de un envío sale de una tarifa fija que se puede personalizar, según el tipo de paquete, la modalidad (a domicilio, a punto de recogida o devolución) y un tramo de peso; cada tarifa tiene precio, moneda y periodo de vigencia. La fórmula exacta todavía está abierta. [RF-23, RF-24, PI-15]")
s("Un envío es la contratación de un servicio de transporte, distinto del pedido comercial. Se distingue por su etiqueta: comercial (transporta un pedido de venta, obligatorio en ese caso), particular (un cliente de la división logística envía algo) o devolución. Un pedido puede repartirse en varios envíos. Tiene un código de seguimiento público y único. [RF-19, RF-20, RN-11, PI-13, PI-14]")
s("De cada envío se guarda el cliente que lo contrata o paga (si lo hay), remitente y origen (una dirección o un punto de recogida, como mucho uno), destinatario con su teléfono y correo, destino (una dirección o un punto de recogida, siempre exactamente uno), tarifa aplicada, precio, moneda, si está pagado, estado actual, fecha estimada de entrega (calculada por distancia) y fecha real de entrega. [RF-20, RF-26, RF-28, PI-31]")
sp("Un envío se compone de uno o varios paquetes. Cada paquete tiene un código QR único en todo el sistema, tipo, peso, dimensiones, características especiales (frágil, refrigerado…) y estado. Se sabe en todo momento en qué almacén y ubicación está, o en qué punto de recogida y desde cuándo. Los datos definitivos del paquete están pendientes. [RF-21, RF-31, PI-11, PI-13, PI-18]")
s("Los estados de envíos y paquetes forman un catálogo con código, nombre, orden, si es final y si lo ve el cliente: registrado, en preparación, preparado, enviado, en reparto, en punto de recogida, recibido, problema, devuelto al almacén, devuelto al remitente y cancelado. [RF-25, PI-12, PI-70]")
s("Cada cambio de estado o lectura de QR de un paquete genera un evento de trazabilidad: estado, fecha y hora, desde dónde se registró (app del repartidor, panel, punto de recogida, almacén o sistema), quién, y dónde estaba (almacén, punto o coordenadas). Este historial solo admite inserciones, y el estado actual del paquete coincide siempre con su último evento. [RF-25, RF-32, RF-51]")
s("Quien no está registrado puede consultar, cancelar o devolver un envío con un código de un solo uso que se le envía a su correo. Se guarda el envío, el correo, la huella del código (nunca el código en claro), cuándo caduca, cuándo se usó y los intentos fallidos. [PI-70, PI-71]")
sp("Se registran las incidencias de los paquetes (rotura, pérdida, retraso, error de etiqueta u otra): paquete, tipo, cuándo se detectó, dónde (almacén o coordenadas), descripción, responsable, estado y resolución. El requisito de incidencias sigue redactado como propuesta. [PI-21, RF-136]")

h3("3.8. Devoluciones y cancelaciones")
sp("Un cliente puede solicitar la devolución de un envío. Cada devolución tiene código único, el envío original, quién la pide (un usuario o, si no está registrado, su correo), motivo (mal funcionamiento, artículo equivocado, roto, más barato en otro sitio u otro), fecha de solicitud, fecha límite (contada desde la recepción; hoy 3 días sin excepciones), si el cliente debe pagar el transporte, importe del transporte, importe que se le reembolsa (el producto menos el envío), moneda, estado (solicitada, rechazada, pendiente de pago, autorizada, recogida, en centro, finalizada), destino final (almacén o proveedor) y quién la autorizó. El cliente es el del envío original. El plazo legal para consumidores está pendiente de validación. [RF-73, RF-78, PI-54, PI-55, PI-56, PI-57, PI-62, PI-112]")
s("Una devolución autorizada genera su propio envío, de etiqueta devolución, que siempre pasa primero por el centro logístico. Un envío es como mucho el envío de vuelta de una devolución. [RF-75, RN-07, RN-08]")
s("Si la devolución requiere que el cliente pague el transporte, la recogida no puede registrarse, ni por un repartidor ni en un punto de recogida, hasta que conste un pago confirmado aplicado a esa devolución. [RF-57, RN-03, RN-09, PI-56]")
s("Un cliente puede cancelar un pedido o un envío, incluso durante el reparto. La cancelación guarda cuándo, quién la pidió (un usuario o un correo), el estado en ese momento, si estaba en reparto, la notificación enviada al repartidor, cuándo volvió el paquete al almacén y el motivo. Un envío cancelado no puede entregarse. Se avisa al cliente de la cancelación. [RF-74, RF-55, RF-82, RN-10, PI-57, PI-65]")

h3("3.9. Flota, rutas y seguimiento")
s("De cada vehículo se guarda matrícula (única), marca, modelo, carga máxima (500 kg por defecto), volumen máximo, características especiales, situación (disponible, en ruta, en taller, de baja), kilómetros, taller asignado y fecha de la próxima revisión. La localización sale de sus posiciones ({S:La posición de los vehículos}). [RF-35, PI-25, PI-26]")
sp("Los talleres tienen nombre, CIF, teléfono, correo y dirección. Cada mantenimiento de un vehículo (revisión, avería, ITV u otro) guarda el taller, fechas de entrada y salida, kilómetros, coste, descripción y la factura del taller como documento. El requisito de mantenimiento sigue redactado como propuesta. [PI-26, PI-111, RF-137]")
s("Los vehículos se asignan a repartidores (empleados) durante un periodo. Un vehículo no puede estar asignado a dos repartidores a la vez, ni un repartidor tener dos vehículos a la vez. Debe constar quién hizo la asignación. [RF-36]")
s("El reparto se organiza por zonas simuladas, cada una con un código, un nombre y los códigos postales que cubre. [PI-28]")
s("Una ruta es el recorrido de un día de un vehículo con un repartidor, opcionalmente en una zona. Tiene estado (planificada, en curso, finalizada, cancelada), si se generó automáticamente, el criterio usado (distancia y tiempo), distancia y duración estimadas, horas reales de inicio y fin, y un número de versión que aumenta con cada cambio. [RF-44, RF-49, PI-29]")
s("Una ruta tiene paradas ordenadas (sin dos paradas con el mismo orden). Cada parada es de un tipo (entrega, recogida, recogida de devolución, punto de recogida o almacén), tiene una dirección o un punto de recogida, hora estimada y real, y estado. En una parada se entregan o recogen uno o varios paquetes, y en una misma ruta puede haber entregas y recogidas. Las salidas del almacén siguen el orden de la ruta. [RF-44, RF-47, RN-15, PI-19]")
s("La administración puede añadir paradas a mano. Una parada queda fuera de ruta si cae fuera de la zona o alarga el recorrido más de un 15 % o 5 km; el sistema avisa pero lo permite, y la parada queda marcada con quién la añadió. El aviso al repartidor es una notificación ({S:Las notificaciones las}); si no la confirma, se le vuelve a avisar y se le llama. [RF-132, RN-25, PI-107, PI-108]")
s("Cada intento de entrega o recogida de un paquete se registra con su número de intento, fecha, parada y resultado (entregado, ausente, rechazado, negativa a firmar, dirección errónea u otro). Hay como máximo 2 intentos; después el paquete vuelve al almacén. Si el receptor se niega a firmar, no hay entrega. [RF-52, RF-39, PI-49, PI-50, PI-53]")
sp("Una entrega se verifica con el nombre del receptor, si es el propio destinatario o una persona autorizada (y la autorización), el tipo de documento y su número (introducido a mano o escaneado) y la firma, que se guarda como documento. El número de documento se guarda cifrado y aparte, y la integridad de la firma se comprueba con una huella SHA-256 (no MD5). La forma de guardarlos está pendiente de validación legal. [RF-52, RN-02, PI-48, PI-51, PI-52, PI-112]")
s("La posición de los vehículos se guarda cada minuto (vehículo, fecha y hora, ruta, coordenadas, velocidad y si la posición es simulada o procede del GPS del móvil). No puede haber dos posiciones del mismo vehículo en el mismo instante. Solo se registra en horario laboral. El cliente ve el mapa hasta la entrega cuando quedan menos de siete paradas. [RF-40, RF-48, RF-135, RN-26, PI-33, PI-35, PI-40, PI-109]")
s("El repartidor puede pausar el cronómetro de la ruta (descanso, comida, incidencia u otra), con inicio y fin. Se generan alertas de ruta (desvío, parada prolongada, cambio no confirmado o cambio de la estimación de entrega) con fecha, valor medido, estado y quién la atendió; varias detecciones del mismo episodio no deben producir alertas repetidas. Las alertas avisan a administración, jefatura y superadministración. Los umbrales son configurables; el de desvío se ha estimado en 50 km. [RF-41, RN-14, PI-36, PI-37, PI-38]")
s("El cliente y el repartidor pueden intercambiar mensajes desde la aplicación, siempre ligados a un envío: autor (cliente o repartidor), texto, fecha y cuándo se leyó. [RF-130, PI-106]")

h3("3.10. Gestión documental")
s("La empresa guarda archivos, principalmente Excel y Word, organizados en un árbol de carpetas. Cada carpeta puede tener subcarpetas y pertenece a un departamento. Dentro de una misma carpeta no puede haber dos subcarpetas con el mismo nombre. [RF-02, RF-102, PI-91]")
s("De cada documento se guarda nombre, carpeta, departamento que lo genera, tipo de archivo, si es sensible, unas propiedades libres para buscarlo, su número de versión actual y su estado (activo, en papelera o eliminado), con quién lo mandó a la papelera y desde cuándo. Lo que lleva 7 días en la papelera se borra. Los archivos se guardan fuera de la base de datos; la base guarda su referencia. No hay límite de almacenamiento. [RF-02, RN-18, PI-92, PI-93, PI-96]")
s("Cada vez que se sube un archivo nuevo sobre un documento se crea una versión numerada, con su referencia de almacenamiento (única), huella SHA-256, tamaño, quién la subió y un comentario. Las versiones anteriores nunca se pierden. [RF-106, RNF-08]")
s("Un documento puede vincularse a cualquier registro de negocio: cliente, proveedor, empleado, pedido, albarán, factura, envío, devolución, reclamación o vehículo. Un registro puede tener muchos documentos y un documento puede estar vinculado a varios registros. [RF-102, RF-103, RF-127]")

h3("3.11. Correo y notificaciones")
note("El correo se simula dentro del sistema [PI-86]: el correo que llega de fuera se simula con un formulario público «Escribir a amaSón». Es también la mensajería interna entre empleados [RF-100, PI-90]: no hay un chat aparte.")
s("Todos los trabajadores tienen un buzón de correo corporativo, y también puede haber buzones de departamento; cada buzón tiene una dirección única. Desde cualquier buzón se escribe a otros trabajadores y a las empresas colaboradoras dadas de alta: las que usan los servicios de amaSón (clientes empresa), las que son punto de recogida o entrega y las que venden sus productos a través de amaSón (proveedores), además de sus personas de contacto y del círculo de confianza. El correo de estos colaboradores llega al trabajador al que va dirigido; el de cualquier otro remitente no se entrega y se convierte en solicitud ({S:Las empresas que quieren colaborar}). Los clientes particulares del portal no tienen correo en el sistema: solo reciben avisos. [RF-93, RF-95, RF-96, RN-19, RN-20, RN-21, PI-87, PI-114]")
s("El círculo de confianza lo forman direcciones externas autorizadas (únicas), opcionalmente asociadas a un cliente o proveedor, y si están activas. [RF-96]")
s("De cada correo se guarda el buzón, si es entrante o saliente, su identificador estándar (único en el buzón), hilo, asunto, contenido, fecha, carpeta (entrada, enviados, borradores, spam, papelera), puntuación de spam, si está leído y si está destacado; sus participantes (de, para, cc, cco) y sus adjuntos, que se guardan como documentos del gestor documental. Las reglas de filtrado y antispam, al estilo de Gmail, tienen condición, acción, prioridad y si están activas, y son globales o de un buzón. [RF-93, RF-99, RF-100, PI-86, PI-88, PI-90]")
s("Las notificaciones las envía el propio sistema y avisan de un evento (cambio de estado de un envío, cancelación en reparto, cambio de ruta, alerta, stock bajo…) a un usuario o a un destino externo (correo o teléfono de alguien sin cuenta), por un canal (aplicación, correo o mensajería), con prioridad normal o crítica, el registro al que se refieren, si requieren confirmación y fechas de envío, lectura y confirmación. [RF-88, RF-55, RF-130, RNF-12, PI-77, PI-107]")

h3("3.12. Configuración")
s("Los valores que el cliente quiere poder cambiar sin tocar el programa se guardan como parámetros (clave única, valor, tipo y descripción): días de devolución (3), días de custodia en punto (3), intentos de entrega (2), intervalo de posición (60 s), umbral de desvío (50 km), fuera de ruta (15 % o 5 km), stock mínimo por defecto (50), días de papelera (7), retención de auditoría (365 días), capacidad por defecto de una furgoneta (500 kg) y moneda por defecto (EUR). [RF-28, RF-41, RN-14, PI-31, PI-36, PI-55, PI-109]")
s("+ Ningún texto ni imagen que vea el usuario va escrito en el programa: títulos, menús, botones, etiquetas, ayudas, avisos y mensajes de error de todas las aplicaciones (gestión, portal, punto de recogida y repartidor), las plantillas de las notificaciones, y los logotipos, iconos e ilustraciones se guardan en la base de datos. Cada texto se identifica por una clave estable, única para cada idioma (en la primera versión solo español), y se guarda la pantalla donde aparece, el texto, si lleva formato sencillo, su longitud máxima si la pantalla la limita y una descripción para quien lo edita. Cada imagen se identifica igual y guarda el archivo dentro de la propia base de datos, su formato, tamaño, medidas, huella SHA-256, un texto alternativo y una descripción. Los modifican el administrador y el superadministrador; cada cambio se aplica al guardarlo y conserva la versión anterior (con quién la sustituyó, cuándo y un comentario), que se puede recuperar. Las facturas, los albaranes y el manual de usuario quedan fuera. [RF-139, RF-140, RN-27, RNF-16, PI-115, PI-116]")

h2("4. Reglas generales de diseño")
li("Los registros maestros (departamentos, roles, empleados, clientes, proveedores, puntos de recogida, artículos, almacenes, tipos de paquete, vehículos, talleres, zonas) no se borran: se dan de baja con fecha y motivo y pueden volver a darse de alta. El borrado definitivo es otra operación. [RN-16, PI-98]",
   "Toda tabla debe registrar quién creó y modificó cada fila y cuándo, salvo los históricos de solo inserción (auditoría, trazabilidad de paquetes y posiciones), que solo registran la creación.",
   "Los importes se guardan como números enteros en céntimos, nunca en coma flotante, y siempre con su moneda. [RNF-16]",
   "Las fechas y horas se guardan en tiempo universal (UTC).",
   "Los registros maestros deben tener un campo para conservar su identificador en el sistema antiguo, porque amaSón migrará sus datos. [RF-06, PI-05]",
   "Los datos sensibles (DNI y firma, nóminas, contratos, posiciones de los trabajadores) deben quedar en estructuras separadas para poder aplicarles permisos, cifrado y plazos de conservación propios. [RF-16, RNF-05, PI-40, PI-112]",
   "Las listas de valores cerradas y estables (modalidades, motivos, tipos) pueden ser dominios del atributo; las que el cliente quiere configurar (estados de envío, tipos de impuesto, tipos de paquete) deben ser tablas de catálogo.",
   "Los nombres de tablas y columnas van en español, en minúsculas y sin tildes ni eñes, y cada tabla lleva delante el nombre corto de su área (por ejemplo, envios_paquete).",
   "Los históricos de gran volumen (auditoría, trazabilidad, posiciones) deben poder purgarse por fecha. [PI-75, PI-94]",
   "El sistema lo usarán unos 50 usuarios internos con portátiles de gama media-baja; las consultas frecuentes (seguimiento por código, paquetes de una ruta, facturas pendientes de un cliente, existencias de un artículo) deben poder resolverse de forma directa, sin recorrer históricos completos. [RNF-03, RNF-04]")

h2("5. Restricciones que debe garantizar la base de datos")
p("Además de las claves y la obligatoriedad que se deriven de los supuestos, el diseño debe recoger al menos las siguientes restricciones. Las que no se puedan expresar en el modelo relacional deben documentarse como restricciones adicionales.")
li("Un empleado, cliente o punto de recogida tiene como mucho un usuario. ({S:Cualquier persona que entre})",
   "La suma de cantidades servidas en albaranes no anulados no supera la cantidad pedida en cada línea, y cada línea de albarán es del mismo pedido que su albarán. ({S:Por cada salida de mercancía})",
   "Un albarán está en como mucho una factura, y la factura es del mismo cliente que el pedido del albarán. ({S:Una factura se identifica})",
   "Una factura emitida no se puede modificar. ({S:Una factura emitida no})",
   "Cada parte de un pago se aplica exactamente a una factura, un envío o una devolución; un cobro confirmado con tarjeta lleva referencia de Redsys. ({S:Un pago puede ser})",
   "El código QR de un paquete y el código de seguimiento de un envío son únicos. ({S:Un envío es la contratación}, {S:Un envío se compone})",
   "Un envío tiene exactamente un destino (dirección o punto de recogida) y como mucho un origen; un envío de etiqueta comercial lleva pedido. ({S:De cada envío se guarda})",
   "El estado actual de un paquete coincide con su último evento de trazabilidad. ({S:Cada cambio de estado o lectura})",
   "No se registra la recogida de una devolución no autorizada ni, si requiere pago, sin pago confirmado. ({S:Si la devolución requiere})",
   "No se registra una entrega de un envío cancelado, ni más de 2 intentos por paquete. ({S:Un cliente puede cancelar}, {S:Cada intento de entrega})",
   "Las asignaciones de vehículo no se solapan, ni por vehículo ni por repartidor. ({S:Los vehículos se asignan})",
   "El peso total de los paquetes de una ruta no supera la carga máxima del vehículo. [RN-01]",
   "Las existencias solo cambian a través de movimientos de stock y nunca son negativas. ({S:Las existencias solo cambian})",
   "Los registros de auditoría, trazabilidad y posiciones no se pueden modificar ni borrar desde la aplicación. ({S:Toda acción relevante}, {S:Cada cambio de estado o lectura}, {S:La posición de los vehículos})",
   "Fuera de amaSón solo se envía correo a colaboradores dados de alta y al círculo de confianza; el correo de cualquier otro remitente no llega a ningún buzón. ({S:Todos los trabajadores tienen}) [RN-19, RN-20]",
   "Un remitente tiene como mucho una solicitud pendiente. ({S:Las empresas que quieren colaborar})",
   "+ No hay dos textos ni dos imágenes con la misma clave en el mismo idioma, y ninguna versión anterior de un texto o imagen se pierde. ({S:Ningún texto ni imagen})")

h2("6. Preguntas que la base de datos debe poder responder")
p("Sirven para comprobar el diseño: el modelo debe contener la información necesaria para responder a todas ellas.")
li("Estado actual e historial completo de un envío a partir de su código de seguimiento, mostrando solo los estados visibles para el cliente.",
   "Paquetes que lleva hoy cada furgoneta, en orden de parada, con su repartidor.",
   "Facturas de un cliente con lo cobrado, lo pendiente y su estado de cobro (pendiente, parcial, pagada o vencida).",
   "Albaranes de un cliente aún sin facturar en un periodo dado.",
   "Resumen de IVA repercutido y soportado de un trimestre, por tipo de impuesto.",
   "Artículos con existencias por debajo del mínimo, con su proveedor preferente y los pedidos de compra en curso.",
   "Pedidos de un cliente con sus albaranes, facturas, pagos y envíos asociados.",
   "Devoluciones autorizadas pendientes de recogida y si tienen el pago confirmado.",
   "Envíos cancelados durante el reparto que aún no han vuelto al almacén.",
   "Paquetes que llevan en un punto de recogida más días de los permitidos.",
   "Efectividad del reparto por repartidor y mes: entregas a la primera, intentos fallidos y devoluciones.",
   "Vehículos con revisión próxima y su historial de mantenimiento.",
   "Empleados de un departamento que están de vacaciones una fecha dada.",
   "Documentos vinculados a un cliente, con su última versión.",
   "Quién ha consultado o modificado un registro concreto y cuándo.",
   "Permisos efectivos de un usuario, combinando sus roles y el departamento al que se limita cada uno.",
   "Alertas de ruta abiertas de hoy y a quién se han notificado.",
   "+ Textos de una pantalla en un idioma, y quién cambió uno de ellos, cuándo y qué decía antes.")

h2("7. Ampliaciones y cambios previstos")
p("El enunciado está vivo. La base de datos debe diseñarse para crecer sin rehacerse:")
li("<b>Tercer responsable de departamento.</b> Falta reunirse con él. Lo que aporte llegará como una versión nueva de este enunciado, con supuestos añadidos o modificados y marcados como tales.",
   "<b>Pendientes de investigación.</b> Los supuestos provisionales se confirmarán, cambiarán o retirarán a medida que el cliente responda: tarifas (PI-15), datos del paquete (PI-11), cuestiones legales de DNI, firma y plazos de devolución (PI-112), e incidencias y mantenimiento, todavía redactados como propuesta (RF-136, RF-137).",
   "<b>Ampliaciones ya identificadas</b>, que no forman parte de esta versión pero el diseño no debe impedir: permisos por usuario y por carpeta (PI-67); calendario de cuotas de los pagos a plazos (RF-124, PI-65); contabilidad más allá de facturas, pagos e IVA (RF-126, PI-101).")
p("Por eso se pide a la subcontrata:")
li("Que cada versión del modelo tenga número y una lista de cambios respecto a la anterior.",
   "Que el modelo indique de qué supuesto procede cada entidad, relación y atributo, para localizar rápido lo afectado por un cambio.",
   "Que señale como pregunta, sin inventar la respuesta, cualquier ambigüedad del enunciado que encuentre.")

h2("8. Fuera de alcance")
li("Tienda online propia: no existe ni se ha pedido.",
   "Migración de los datos reales: la hace amaSón; aquí solo se deja preparada la estructura y se trabaja con datos ficticios.",
   "Seguimiento GPS real de la flota: de momento solo simulación, aunque el diseño debe admitir las posiciones del móvil del repartidor.",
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

VERSION = "0.6"
FECHA = "14 de diciembre de 2026"
HIST = [("0.1", "10/12/2026", "Versión inicial a partir de los requisitos v0.3 consolidada."),
        ("0.2", "10/12/2026", "Formato corporativo. El alcance del encargo se limita a modelo E-R, modelo relacional y normalización."),
        ("0.3", "11/12/2026", "Reducción del alcance: varias partes pasan a ampliaciones."),
        ("0.4", "11/12/2026", "Respuestas del cliente a los puntos de investigación (requisitos v0.4); vuelven al diseño empleados, ubicaciones, zonas, talleres, incidencias y facturas de proveedor."),
        ("0.5", "13/12/2026", "Reglas de permisos (§8.1), recursos humanos dentro de administración, auditoría por departamento, autorregistro de clientes del portal y correo con empresas colaboradoras (cola única de solicitudes)."),
        ("0.6", "14/12/2026", "Textos e imágenes de la aplicación en la base de datos, por clave e idioma y con historial (RF-139, RF-140, RN-27).")]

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
.newtag, .modtag { display: inline-block; font-size: 6.8pt; font-weight: 700; letter-spacing: .8pt; border-radius: 1.5pt; padding: 0 3pt; margin-right: 4pt; vertical-align: 1pt; }
.newtag { color: #1E3FBF; border: 0.6pt solid #1E3FBF; }
.modtag { color: #475569; border: 0.6pt solid #94A3B8; }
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
<tr><td>Base</td><td>Documento maestro de requisitos v0.4</td></tr>
<tr><td>Destinatario</td><td>Empresa subcontratada para el diseño de la base de datos</td></tr>
<tr><td>Contenido</td><td>{nsup} supuestos semánticos ({nprov} provisionales), reglas de diseño, restricciones, preguntas de comprobación y ampliaciones previstas</td></tr>
</table>
<div class="band"><span><span class="acc"></span><b>amaSón</b> · Renovación del sistema de información</span><span>Documento vivo · sujeto a nuevas versiones</span></div>
</div></body></html>"""

def resolve(text, idx):
    def f(m):
        k = m.group(1)
        k = k[2:] if k[:2] in ("+ ", "~ ") else k
        hits = [n for t, n in idx if (t[2:] if t[:2] in ("+ ", "~ ") else t).startswith(k)]
        assert len(hits) == 1, k
        return f'S-{hits[0]:02d}'
    return re.sub(r'\{S:([^}]+)\}', f, text)

def marca(t, tag):
    """'+ ' = supuesto nuevo en esta versión, '~ ' = modificado."""
    if t.startswith("+ "):
        return tag + "<span class='newtag'>NUEVO</span>", t[2:]
    if t.startswith("~ "):
        return tag + "<span class='modtag'>CAMBIA</span>", t[2:]
    return tag, t

def render():
    global B
    idx = []
    k = 0
    for kind, t in B:
        if kind in ('s', 'sp'):
            k += 1
            idx.append((t, k))
    B = [(kind, [resolve(x, idx) for x in t] if isinstance(t, list) else resolve(t, idx)) for kind, t in B]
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
            tag, t = marca(t, tag)
            body.append(f"<div class='{cls}'><span class='sid'>S-{n:02d}</span><div class='tx'>{tag}{refs(t)}</div></div>")
        elif kind == "li":
            body.append("<ul>" + "".join("<li>{}{}</li>".format(*[(a, refs(b)) for a, b in [marca(x, "")]][0]) for x in t) + "</ul>")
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
