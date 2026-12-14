"""Cuaderno de ejercicios para guiar a la subcontrata hasta el modelo de referencia.
Genera ejercicios.html y portada_ej.html; el PDF con render_ejercicios.js.
Uso: GRUPO=1|2 SALIDA=<carpeta> python3 ejercicios.py (el bloque 2 es propio de cada grupo)."""
import html, os, importlib.util
DIR = os.path.dirname(os.path.abspath(__file__))
_sp = importlib.util.spec_from_file_location("enunciado", os.path.join(DIR, "enunciado.py"))
E = importlib.util.module_from_spec(_sp); _sp.loader.exec_module(E)

VERSION = "1"
FECHA = "14 de diciembre de 2026"
# Cada grupo de la subcontrata tiene su cuaderno: GRUPO=1 o GRUPO=2 (por defecto, 1).
GRUPO_N = os.environ.get("GRUPO", "1")
assert GRUPO_N in ("1", "2"), "GRUPO debe ser 1 o 2"
GRUPO = f"Grupo {GRUPO_N}"
ENTREGA = {"1": "segunda entrega (E-R corregido)", "2": "primera entrega (MER v0.3)"}[GRUPO_N]
CONT2 = {"1": "pendientes de la revisión anterior", "2": "revisión de vuestra entrega"}[GRUPO_N]
BASE_REV = {"1": "Revisión de la entrega 2", "2": "Revisión de la entrega 1 del grupo 2"}[GRUPO_N]
B = []
def h2(t): B.append(("h2", t))
def h3(t): B.append(("h3", t))
def p(t): B.append(("p", t))
def note(t): B.append(("note", t))
def ej(titulo, sup, tarea, pistas=(), comprobar=()):
    B.append(("ej", (titulo, sup, tarea, list(pistas), list(comprobar))))

h2("1. Cómo usar este cuaderno")
p(f"Este cuaderno acompaña a la revisión de vuestra {ENTREGA}. No contiene soluciones: cada ejercicio plantea una situación del negocio, os hace preguntas que conviene resolver antes de tocar el diagrama y termina con comprobaciones que vuestro modelo debe superar. Las referencias S-xx son los supuestos del <b>enunciado v0.5</b>, que sustituye a la v0.3 con la que habéis trabajado.")
p("Seguid el orden de los bloques: primero " + ("lo que queda pendiente de la revisión anterior" if GRUPO_N == "1" else "las correcciones de vuestra entrega") + ", después los cambios de las versiones 0.4 y 0.5 del enunciado y, por último, el modelo relacional y la normalización. En cada ejercicio, anotad en el diagrama de qué supuesto sale cada cambio" + (", como ya hacéis." if GRUPO_N == "1" else ".") + "")
note("<b>Cómo entregar.</b> Una sola entrega con el E-R actualizado, el modelo relacional y la normalización, con número de versión y una lista de cambios que cite el número de cada ejercicio resuelto (EJ-xx). Si un ejercicio os parece ambiguo, señaladlo como pregunta en vez de decidir por vuestra cuenta.")

def seccion2_grupo1():
    h2("2. Pendientes de la revisión anterior")
    ej("La entrega que no llega a producirse", "S-53, S-54",
       "En vuestro diagrama, la negativa del receptor a firmar es un atributo de Verificación_entrega. Releed qué ocurre en el negocio cuando el receptor se niega a firmar y revisad dónde debe quedar registrado ese hecho.",
       ["Si el receptor no firma, ¿se ha producido la entrega?",
        "¿Puede existir una verificación de entrega de algo que no se ha entregado?",
        "¿Qué entidad registra cada vez que el repartidor lo intenta, salga bien o mal, y qué valores puede tomar su resultado?"],
       ["Debe poder contarse cuántas veces un receptor se negó a firmar sin que exista ninguna verificación para esos casos.",
        "Toda verificación debe corresponder a una entrega realmente hecha."])
    ej("Envíos sin ficha de cliente y sin precio todavía", "S-34, S-36",
       "Revisad la participación de Envío en sus relaciones con Cliente y con Tarifa.",
       ["Un particular que envía un paquete una sola vez, ¿tiene que estar dado de alta como cliente?",
        "En el momento de registrar un envío, ¿se conoce ya su tarifa y su precio, o se calculan después?",
        "Con vuestra cardinalidad actual, ¿se podría guardar un envío en cualquiera de esos dos casos?"],
       ["El modelo debe admitir un envío sin cliente y un envío sin tarifa asignada.",
        "Un cliente debe poder tener muchos envíos."])
    ej("La identidad del paquete", "S-37, S-39",
       "Vuestra clave de Paquete es el código QR impreso en la etiqueta. Pensad qué pasa con todo lo que cuelga del paquete si la etiqueta se estropea y hay que reimprimirla con otro código.",
       ["¿Un código impreso en papel puede cambiar a lo largo de la vida del paquete?",
        "¿Qué entidades guardan referencias al paquete (eventos, intentos, paradas, incidencias…)?",
        "Si el QR sigue siendo único, ¿qué tipo de clave es?"],
       ["Cambiar el QR de un paquete no debe obligar a tocar ningún otro registro.",
        "No puede haber dos paquetes con el mismo QR."])

def seccion2_grupo2():
    h2("2. Revisión de vuestra entrega")
    p("La entrega está bien organizada por módulos y ya distingue pedido, albarán, factura, pago y envío. Las notas de la última página detectan bien varios problemas (referencias polimórficas, solapes de asignaciones), y conviene que las mantengáis. Los ejercicios de este bloque corrigen el método y lo que falta o no encaja con el enunciado; los bloques 3 y 4 añaden los cambios de las versiones 0.4 y 0.5.")
    h3("Método y notación")
    ej("Del modelo lógico al conceptual", "Todo el enunciado",
       "Vuestras entidades llevan claves ajenas (FK) como atributos. Unas veces la misma referencia aparece dos veces (como atributo y como relación) y otras solo como atributo, sin relación dibujada: por ejemplo, el artículo de una línea de pedido, la dirección de un almacén, el envío de un albarán, la parada de un intento o la carpeta padre de una carpeta.",
       ["En un diagrama entidad-relación, ¿cómo se expresa que una entidad hace referencia a otra?",
        "¿En qué paso del trabajo aparecen las claves ajenas?",
        "Recorred cada atributo marcado como FK: ¿qué relación lo sustituye y entre qué entidades?"],
       ["El E-R no debe tener atributos de clave ajena.",
        "Cada referencia entre entidades debe ser una relación dibujada, una sola vez."])
    ej("Cardinalidad completa", "S-06, S-29, S-36",
       "Vuestras relaciones indican solo la razón (1:N, N:M), no la participación mínima. Así no se puede leer si una relación es obligatoria u opcional.",
       ["¿Todo envío tiene un cliente? ¿Todo albarán tiene un envío de amaSón?",
        "¿Todo registro de auditoría tiene un usuario? ¿Y un pedido de compra, un pedido de venta?",
        "¿Qué notación vais a usar para la participación, (mín, máx) en cada extremo u otra? Indicadla en la leyenda."],
       ["Cada extremo de cada relación debe indicar su mínimo y su máximo.",
        "Debe poder leerse en el diagrama qué datos son obligatorios y cuáles opcionales."])
    ej("Un atributo, un dato", "Todo el enunciado",
       "Varios atributos guardan más de un dato o datos de distinto tipo: «fechas», «horas», «dimensiones», «nombre/razón_social», «envío/pedido», «dirección/punto», «factura/envío/devolución», «usuario/destino» o «cliente/proveedor».",
       ["¿Cuáles son atributos compuestos que hay que desglosar y cuáles esconden una relación con otra entidad?",
        "Cuando algo apunta a una cosa u otra (por ejemplo, una dirección o un punto de recogida), ¿cómo lo expresáis en el E-R y cómo indicáis que debe ser exactamente una, o como mucho una?",
        "¿Qué fechas concretas guarda un envío o una devolución, según el enunciado?"],
       ["Ningún atributo debe tener una barra ni un nombre en plural que agrupe varios datos.",
        "Toda alternativa entre entidades debe indicar si es exclusiva y si es obligatoria."])
    ej("Una sola definición de cada entidad, y de dónde sale", "Todo el enunciado",
       "Cliente, Proveedor, Albarán, Paquete y Repartidor aparecen en varias páginas y no siempre con los mismos atributos (por ejemplo, Proveedor tiene NIF único y condiciones en una página y no en otra). Además, el diagrama no indica de qué supuesto sale cada elemento.",
       ["¿En qué página se define cada entidad y cómo marcáis las copias que solo sirven de referencia?",
        "Si un revisor quiere comprobar una cardinalidad, ¿cómo encuentra el supuesto que la justifica?"],
       ["Cada entidad debe definirse completa en un solo sitio.",
        "Cada entidad, relación y atributo debe citar el supuesto S-xx del que procede."])
    h3("Organización, usuarios y terceros")
    ej("Quién tiene cuenta de usuario", "S-02",
       "Vuestra nota dice que Usuario se especializa en Empleado, Cliente o Punto_recogida, pero el diagrama solo une Usuario con Empleado.",
       ["¿Un cliente es un tipo de usuario, o un cliente puede tener (o no) un usuario?",
        "¿Cuántos usuarios puede tener un empleado, un cliente o un punto? ¿Puede un usuario ser de dos a la vez?",
        "¿Qué atributo de Usuario indica su clase y qué debe cuadrar con él?"],
       ["Un empleado, un cliente o un punto de recogida debe tener como mucho un usuario.",
        "Un usuario debe corresponder como mucho a uno de ellos."])
    ej("La asignación de roles", "S-04",
       "En Usuario_rol, el departamento y quién concedió el rol son atributos de texto.",
       ["¿Departamento y «concedido_por» son datos sueltos o referencias a otras entidades?",
        "¿Qué relación resulta entre usuario, rol y departamento? ¿Es binaria o ternaria?",
        "¿Puede un usuario tener el mismo rol dos veces en periodos distintos?"],
       ["Debe poder listarse quién concedió cada rol y en qué departamento.",
        "Borrar o renombrar un departamento no debe dejar asignaciones con un texto que ya no existe."])
    ej("Quién pide el alta", "S-13, S-16",
       "Vuestra Solicitud_alta cuelga de Cliente mediante «solicita».",
       ["Quien escribe a amaSón por primera vez, ¿es ya cliente?",
        "Al aprobar la solicitud se crea una ficha: ¿de qué tipos puede ser y cómo queda ligada a la solicitud?",
        "«revisada_por», ¿es un dato suelto o una relación?"],
       ["Debe poder registrarse una solicitud de alguien que todavía no tiene ninguna ficha.",
        "Desde una ficha creada debe poder saberse de qué solicitud procede."])
    ej("El punto de recogida", "S-15, S-17, S-36, S-51",
       "Punto_recogida está aislado: no tiene dirección, horario ni relación con envíos, paradas o paquetes.",
       ["¿Dónde está el punto y qué datos de capacidad, custodia y comisión pide el enunciado?",
        "¿Un punto abre igual todos los días? ¿Puede abrir dos veces el mismo día?",
        "¿Qué entidades pueden tener un punto de recogida como origen, destino o lugar?"],
       ["Debe poder saberse qué paquetes hay en un punto y desde cuándo.",
        "Debe poder saberse si un punto está abierto un día y hora concretos."])
    ej("Condiciones de los clientes y bajas", "S-10, S-11, S-12",
       "Cliente no tiene sus condiciones de facturación y pago, Proveedor las tiene en un único atributo «condiciones» y la baja es solo una marca.",
       ["¿Qué condiciones de facturación y pago tiene cada cliente y quién autoriza el cobro acumulado?",
        "¿Qué hay que guardar de una baja para poder volver a dar de alta sin perder el historial?",
        "¿Qué datos de cliente y proveedor deben ser únicos?"],
       ["Debe poder agruparse la facturación según la periodicidad de cada cliente.",
        "Debe poder saberse cuándo y por qué se dio de baja una ficha."])
    h3("Catálogo, ventas y facturación")
    ej("Impuestos y alertas de stock", "S-18, S-20, S-24",
       "El impuesto es un atributo del artículo y la alerta de stock solo se relaciona con el artículo.",
       ["Si el porcentaje del IVA reducido cambia, ¿cuántos artículos habría que tocar? ¿Qué entidad lo evita y qué periodo guarda?",
        "El stock se lleva por artículo y almacén: ¿de qué es la alerta?",
        "¿Cómo impedís dos alertas abiertas a la vez para lo mismo?"],
       ["Un cambio de porcentaje no debe obligar a modificar ningún artículo.",
        "No puede haber dos alertas abiertas para el mismo artículo y almacén."])
    ej("Datos que ya se saben por otro camino", "S-29, S-30, S-42",
       "Albarán y Devolución guardan su cliente, y Factura también, aunque sus albaranes ya lo indican.",
       ["El cliente de un albarán, ¿puede ser distinto del de su pedido? ¿Y el de una devolución, del de su envío original?",
        "Si un dato se puede llegar a conocer siguiendo otras relaciones, ¿qué riesgo hay en guardarlo también?",
        "Cuando guardar un dato así sea necesario (por ejemplo, la factura), ¿qué regla debe cumplirse siempre?"],
       ["Ningún cliente guardado debe poder contradecir al del pedido o envío del que procede.",
        "Los albaranes de una factura deben ser del mismo cliente que la factura."])
    h3("Envíos y reparto")
    ej("Lo que el envío referencia", "S-34, S-36",
       "Origen, destino y tarifa son atributos del envío, y no hay entidades para las tarifas ni para los tipos de paquete.",
       ["¿Origen y destino son textos o direcciones y puntos de recogida que ya existen?",
        "¿Qué determina una tarifa y cuánto tiempo está vigente? ¿Un envío guarda la tarifa, el precio o ambos? ¿Por qué?",
        "Si un envío se cancela, ¿hace falta además un atributo «cancelado»?"],
       ["Todo envío debe tener exactamente un destino y como mucho un origen.",
        "Cambiar una tarifa no debe alterar el precio de los envíos ya hechos."])
    ej("Códigos que se imprimen o se cambian", "S-37, S-46",
       "El código QR es la clave de Paquete y la matrícula, la de Vehículo.",
       ["¿Puede reimprimirse la etiqueta de un paquete con otro código? ¿Puede cambiar la matrícula de un vehículo?",
        "¿Cuántas entidades guardan referencias al paquete y al vehículo?",
        "Si el dato sigue siendo único, ¿qué tipo de clave es?"],
       ["Cambiar el QR de un paquete o la matrícula de un vehículo no debe obligar a tocar ningún otro registro.",
        "No puede haber dos paquetes con el mismo QR ni dos vehículos con la misma matrícula."])
    ej("Verificar la entrega", "S-53, S-54",
       "No hay ninguna entidad para la verificación de la entrega (receptor, documento, firma), y no está claro dónde queda la negativa a firmar.",
       ["¿Qué datos verifican una entrega y cuáles son sensibles?",
        "Si el receptor no firma, ¿hay entrega? ¿Dónde queda registrado?",
        "¿Cuántas verificaciones puede tener un intento?"],
       ["Toda verificación debe corresponder a un intento con resultado de entrega.",
        "Debe poder contarse cuántos receptores se negaron a firmar."])
    ej("Devoluciones y cancelaciones", "S-42, S-43, S-45",
       "Devolución y Cancelación apuntan a «envío/pedido», y la devolución no está unida al envío que la lleva de vuelta.",
       ["¿De qué parte una devolución: de un pedido o de un envío?",
        "Una devolución autorizada genera su propio envío: ¿qué relación hay entre los dos y con qué participación?",
        "Una cancelación, ¿puede ser de un pedido o de un envío? ¿Cómo lo expresáis?",
        "¿Quién pide una devolución o cancelación si no tiene cuenta?"],
       ["Un envío debe ser como mucho el de una devolución.",
        "Una cancelación debe ir exactamente a un pedido o a un envío."])
    h3("Documentos, correo y avisos")
    ej("Árbol de carpetas y versiones", "S-58, S-59, S-60",
       "La carpeta padre es un atributo y no se dice con qué algoritmo se calcula la huella de cada versión.",
       ["¿Cómo se representa en el E-R que una carpeta contenga otras carpetas?",
        "¿Qué impide dos subcarpetas con el mismo nombre en la misma carpeta?",
        "¿Qué huella exige el enunciado? ¿Por qué no sirve cualquiera?"],
       ["Debe poder recorrerse el árbol de carpetas de un departamento.",
        "Cada versión debe guardar una huella que permita comprobar su integridad."])
    ej("Buzones, círculo de confianza y notificaciones", "S-62, S-63, S-65",
       "Buzón no está unido a ningún trabajador ni departamento, falta el círculo de confianza y Notificación no se relaciona con el usuario que la recibe.",
       ["¿De quién es cada buzón? ¿Puede un buzón no ser de ningún trabajador?",
        "¿Qué guarda el círculo de confianza y con qué puede asociarse?",
        "Una notificación a alguien sin cuenta, ¿a quién se dirige? ¿Cómo lo distinguís de la que va a un usuario?"],
       ["Dada una dirección de correo, debe poder saberse si es de un colaborador de alta o del círculo de confianza.",
        "Debe poder listarse lo que un usuario tiene pendiente de leer o confirmar."])

{"1": seccion2_grupo1, "2": seccion2_grupo2}[GRUPO_N]()

h2("3. Cambios del enunciado v0.4")
p("La v0.4 recoge las respuestas del cliente a los puntos de investigación. Varias partes que en la v0.3 eran «ampliaciones» pasan a formar parte del diseño.")
h3("Organización, empleados y terceros")
ej("Sesiones y bloqueo de cuentas", "S-02, S-03",
   "Incorporad lo que el sistema debe recordar de cada usuario y de cada sesión abierta.",
   ["¿Qué datos hacen falta para bloquear una cuenta tras varios fallos seguidos y saber hasta cuándo dura el bloqueo?",
    "Un usuario puede tener varias sesiones a la vez (web y aplicación). ¿Qué relación hay entre usuario y sesión?",
    "¿Por qué no debe guardarse el identificador de la sesión tal cual?"],
   ["Debe poder listarse qué sesiones siguen abiertas para un usuario y cerrarlas todas.",
    "Ningún dato guardado debe permitir a quien lea la base de datos entrar como otro usuario."])
ej("Horarios y ausencias de los empleados", "S-07, S-08",
   "Modelad el horario semanal y las ausencias de cada empleado.",
   ["¿Un empleado puede tener más de un tramo el mismo día? ¿Y cambiar de horario a partir de una fecha?",
    "¿Qué distingue una ausencia solicitada de una aprobada, y quién la aprueba?",
    "Contratos y nóminas: ¿necesitan entidades propias o ya hay en el modelo una forma de guardar documentos ligados a un registro?"],
   ["Debe poder saberse qué empleados de un departamento están ausentes una fecha dada.",
    "Debe conservarse el horario anterior cuando cambia."])
ej("Campos de las fichas y códigos visibles", "S-07, S-10, S-12, S-18",
   "Revisad las fichas de empleado, cliente, proveedor y artículo con los campos definitivos.",
   ["¿Qué datos deben ser únicos además del código (documento, correo…)?",
    "Los códigos CLI-, EMP-, PRV- y ART- los ve el usuario. ¿Deben ser la clave primaria o una clave alternativa?",
    "¿Qué significa que una baja «admita volver a dar de alta»? ¿Qué información hay que guardar de la baja?"],
   ["Una persona dada de baja y vuelta a dar de alta debe conservar su historial.",
    "No puede haber dos clientes con el mismo documento fiscal ni con el mismo correo."])
h3("Catálogo, almacén y compras")
ej("Dónde está cada cosa dentro del almacén", "S-21, S-22, S-23",
   "Incorporad las ubicaciones del almacén y llevadlas a los movimientos de stock.",
   ["¿El código de una ubicación es único en toda la empresa o solo dentro de su almacén?",
    "¿Cada movimiento sabe siempre su ubicación, o solo a veces?",
    "¿Puede quedar negativa una existencia? ¿Cómo lo impediríais?"],
   ["Debe poder listarse qué hay en una ubicación concreta.",
    "Dos almacenes distintos deben poder usar el mismo código de ubicación."])
ej("Facturas y pagos de proveedor", "S-27, S-28",
   "Ampliad las compras con las facturas que emite cada proveedor y sus pagos.",
   ["El número de factura lo pone el proveedor. ¿Es único en general o solo para ese proveedor?",
    "Una factura de proveedor puede llevar varios tipos de IVA. ¿Cómo guardáis el desglose sin repetir columnas?",
    "¿Una factura de proveedor se paga siempre de una vez?"],
   ["Debe poder obtenerse el IVA soportado de un trimestre por tipo de impuesto.",
    "Lo recibido de un pedido de compra no puede superar lo pedido."])
h3("Pedidos, albaranes, facturas y pagos")
ej("Importes y monedas", "S-25, S-26, S-32",
   "Revisad cómo guardáis los importes y en qué moneda están.",
   ["¿Qué problema tiene guardar dinero en un tipo de coma flotante? ¿Y en decimal frente a enteros?",
    "Si una factura está en una moneda, ¿pueden sus líneas estar en otra?",
    "¿Puede un pago en euros aplicarse a una factura en dólares si no hay cambio de divisa?"],
   ["Cada pedido, factura, pago y tarifa debe saber su moneda.",
    "Las sumas de importes deben ser exactas al céntimo."])
ej("Entregas parciales y una factura por albarán", "S-29, S-30, S-31",
   "Comprobad que vuestro modelo soporta servir un pedido en varias salidas y facturarlas según la periodicidad de cada cliente.",
   ["¿Cuántos albaranes puede tener un pedido? ¿Puede una línea de albarán ser de otro pedido distinto al de su albarán?",
    "¿Cuántas facturas puede tener un albarán? ¿Y cuántos albaranes una factura?",
    "El estado de cobro de una factura (pendiente, parcial, pagada, vencida), ¿es un dato que se guarda o que se deduce? ¿De qué?"],
   ["Debe poder listarse lo que queda por servir de cada línea de pedido.",
    "Debe poder listarse qué albaranes de un cliente están sin facturar.",
    "No debe existir ningún dato que pueda contradecir lo que dicen los pagos aplicados."])
ej("Cobros y reembolsos", "S-32, S-33",
   "Revisad el pago para que cubra cobros y reembolsos y su reparto entre documentos.",
   ["Un mismo pago, ¿a qué puede aplicarse? ¿Puede una parte del pago aplicarse a dos cosas a la vez?",
    "Un reembolso, ¿de qué cobro sale y qué lo origina?",
    "¿Qué dato extra exige un cobro con tarjeta confirmado?"],
   ["Debe poder saberse lo cobrado y lo pendiente de cada factura.",
    "Cada parte de un pago debe ir exactamente a un destino."])
h3("Envíos, devoluciones y reparto")
ej("Pedido, envío y paquete", "S-35, S-36, S-37",
   "Revisad la relación entre pedido comercial, envío y paquete con la etiqueta de cada envío.",
   ["¿Puede un pedido repartirse en varios envíos? ¿Y un envío llevar varios paquetes?",
    "¿Qué etiqueta obliga a que el envío tenga pedido?",
    "Origen y destino: ¿pueden ser a la vez una dirección y un punto de recogida?"],
   ["Todo envío debe tener exactamente un destino.",
    "Un envío particular no debe necesitar pedido."])
ej("Consulta sin cuenta con código de un solo uso", "S-40",
   "Modelad cómo alguien sin cuenta consulta, cancela o devuelve un envío.",
   ["¿Qué hay que guardar para comprobar un código sin guardar el código en sí?",
    "¿Cómo se evita que un código sirva dos veces o que se pruebe sin límite?"],
   ["Un código caducado o ya usado no debe servir.",
    "Debe poder saberse qué códigos se pidieron para un envío."])
ej("Incidencias, talleres y mantenimiento", "S-41, S-46, S-47",
   "Incorporad las incidencias de paquetes y el mantenimiento de la flota. Son provisionales: diseñadlas de forma que se puedan retirar sin rehacer el resto.",
   ["¿Una incidencia es de un paquete o de un envío?",
    "¿Dónde guardáis la factura del taller: en una entidad propia o como documento vinculado?",
    "¿Qué entidades tendríais que borrar si el cliente descarta estas dos partes? ¿Afectaría a otras?"],
   ["Debe poder listarse el historial de mantenimiento de un vehículo.",
    "Retirar incidencias o mantenimiento no debe obligar a cambiar otras entidades."])
ej("Zonas, paradas fuera de ruta, pausas y alertas", "S-49 a S-52, S-55, S-56",
   "Completad el reparto con zonas, paradas añadidas a mano, pausas del repartidor y alertas.",
   ["Una zona cubre varios códigos postales: ¿es un atributo multivaluado? ¿Cómo lo resolvéis?",
    "¿Qué hay que guardar de una parada añadida a mano y fuera de ruta?",
    "¿Cómo evitáis que varias detecciones del mismo desvío generen alertas repetidas?",
    "La posición del vehículo, ¿qué la identifica de forma natural?"],
   ["No puede haber dos paradas con el mismo orden en una ruta.",
    "No puede haber dos posiciones del mismo vehículo en el mismo instante."])
ej("Mensajería: correo en lugar de conversaciones", "S-57, S-62, S-64",
   "La mensajería interna entre empleados pasa a ser el propio correo corporativo. Revisad vuestras entidades Conversación y Mensaje a la luz de esa decisión.",
   ["Si dos empleados se escriben por correo, ¿qué aporta además una conversación entre usuarios?",
    "¿Qué mensajes siguen existiendo fuera del correo, entre quién y ligados a qué?"],
   ["No debe haber dos estructuras distintas para lo mismo.",
    "Un mensaje entre cliente y repartidor debe estar siempre ligado a su envío."])

h2("4. Cambios del enunciado v0.5")
p("La v0.5 recoge las reglas de permisos acordadas por el cliente y cómo funciona el correo con las empresas colaboradoras.")
ej("Departamentos y alcance de los permisos", "S-01, S-04, S-05",
   "Revisad departamentos, roles y permisos con las reglas nuevas.",
   ["Recursos humanos, ¿es un departamento?",
    "Una concesión de permiso a un rol puede limitarse a un departamento y, además, valer solo para los datos de ese departamento o para los de todos. ¿Son dos datos distintos o el mismo?",
    "¿Hay permisos concedidos a un usuario concreto o a una carpeta concreta?",
    "Si un usuario tiene varios roles, ¿cómo se combinan sus permisos?"],
   ["Debe poder distinguirse a un jefe que da altas solo en su departamento de un administrador que las da en todos.",
    "No debe repetirse la misma combinación de rol, permiso y departamento."])
ej("Auditoría por departamento", "S-06",
   "Cada jefe consulta la auditoría de su departamento. Revisad qué necesita el registro de auditoría para eso.",
   ["¿El registro sabe hoy de qué departamento es el dato afectado?",
    "¿Por qué el registro debe sobrevivir aunque se borre el usuario o el dato? ¿Qué implica eso para sus referencias?"],
   ["Debe poder listarse lo ocurrido con datos de un departamento entre dos fechas.",
    "Ningún borrado debe arrastrar ni bloquear registros de auditoría."])
ej("Clientes del portal que se registran solos", "S-02, S-10",
   "Los clientes que solo consultan sus pedidos se registran ellos mismos; el resto de usuarios los da de alta administración.",
   ["¿Cambia esto la estructura o solo quién crea el registro?",
    "¿Un cliente del portal tiene buzón de correo?"],
   ["Un cliente debe tener como mucho una cuenta de acceso."])
ej("Cola única de solicitudes", "S-13, S-14, S-16",
   "El correo de alguien no registrado no se entrega: se convierte en una solicitud. Rediseñad la solicitud como cola única.",
   ["¿Qué datos del correo original hay que conservar en la solicitud?",
    "¿Se sabe qué se concede (cliente, proveedor o punto) al crear la solicitud, o al resolverla?",
    "¿Cómo garantizáis una sola solicitud pendiente por remitente sin impedir que tenga varias ya resueltas?",
    "La conversación entre quien resuelve y el solicitante, ¿es un atributo de la solicitud o una entidad aparte?"],
   ["Un mismo remitente no puede tener dos solicitudes pendientes a la vez.",
    "Debe poder leerse la conversación completa de una solicitud en orden."])
ej("Buzones y empresas colaboradoras", "S-62, S-63",
   "Todos los buzones escriben a trabajadores y a colaboradores de alta. Revisad la distinción entre buzón interno y externo.",
   ["¿Sigue siendo necesario distinguir buzones internos y externos?",
    "¿Qué terceros cuentan como colaborador y en qué estado tienen que estar?",
    "¿Hace falta una entidad «colaborador» o basta con lo que ya existe?"],
   ["Dada una dirección de correo, debe poder saberse si pertenece a un colaborador de alta o al círculo de confianza."])

h2("5. Modelo relacional y normalización")
ej("Transformación al modelo relacional", "Todo el enunciado",
   "Transformad el E-R completo en tablas, con claves primarias, ajenas y alternativas.",
   ["¿Cómo resolvéis cada relación N:M, cada ternaria y cada jerarquía? Justificad cada decisión.",
    "Las relaciones con atributos (por ejemplo, existencias de un artículo en un almacén), ¿en qué tabla quedan?",
    "Cuando una clave ajena admite nulos, ¿qué regla del negocio lo justifica?",
    "Al borrar un registro maestro, ¿qué debe pasar con lo que lo referencia? Recordad que los maestros no se borran: se dan de baja."],
   ["Cada tabla debe tener clave primaria y cada referencia, su clave ajena.",
    "Las restricciones que no se puedan expresar en el modelo deben quedar documentadas."])
ej("Normalización", "Todo el enunciado",
   "Normalizad todas las tablas hasta 3FN como mínimo y FNBC cuando proceda.",
   ["Para cada tabla, escribid sus dependencias funcionales.",
    "Buscad atributos que dependan de otro atributo no clave (por ejemplo, el cliente de una devolución, ¿depende de la devolución o del envío original?).",
    "¿Qué totales y estados se pueden calcular? Para cada uno que decidáis guardar, justificad por qué.",
    "Precio e impuesto copiados en las líneas: ¿es redundancia o una foto de un momento?"],
   ["Cada dato derivado que se guarde debe tener su justificación escrita.",
    "Ningún dato guardado debe poder contradecir a otro."])

h2("6. Lista de comprobación final")
p("Antes de entregar, comprobad que vuestro modelo permite responder a todas las preguntas del §6 del enunciado v0.5 y que se cumple lo siguiente:")
B.append(("check", [
 "Todos los ejercicios EJ-01 a EJ-{n} están resueltos o señalados como pregunta.",
 "Cada entidad, relación y atributo indica el supuesto del que procede.",
 "Los supuestos provisionales se pueden retirar sin rehacer el resto.",
 "Pedido, albarán, factura, pago y envío están en estructuras distintas.",
 "No hay importes en coma flotante y todos llevan moneda.",
 "Los históricos de solo inserción (auditoría, trazabilidad, posiciones) no se pueden modificar.",
 "El modelo relacional y la normalización acompañan al E-R."]))

# ------------------------------------------------------------------ render
CSS = E.CSS + """
.ej { border: 0.6pt solid #CBD2DC; border-left: 3pt solid #1E3FBF; padding: 7pt 10pt 4pt; margin: 9pt 0; page-break-inside: avoid; }
.ej .cab { display: flex; justify-content: space-between; align-items: baseline; gap: 10pt; margin-bottom: 3pt; }
.ej .id { font-size: 8pt; font-weight: 700; color: #1E3FBF; letter-spacing: .4pt; }
.ej .tit { font-weight: 700; color: #111A2E; flex: 1; }
.ej .rs { font-size: 7.8pt; color: #6B7280; white-space: nowrap; flex-shrink: 0; }
.ej .lbl { font-size: 7.3pt; font-weight: 700; letter-spacing: .8pt; text-transform: uppercase; color: #6B7280; margin: 6pt 0 1pt; }
.ej ul { margin: 2pt 0 4pt; }
.ej ul.ok li:before { background: #111A2E; }
.check li:before { width: 6pt; height: 6pt; background: none; border: 0.8pt solid #111A2E; top: 4pt; }
"""
n = 0; toc = []; body = []
nej = sum(1 for k, _ in B if k == "ej")
for k, t in B:
    if k == "h2":
        num, title = t.split(". ", 1); toc.append(("l1", num, title))
        body.append(f"<h2><span class='num'>{num}</span>{html.escape(title)}</h2>")
    elif k == "h3":
        toc.append(("l2", "", t)); body.append(f"<h3>{html.escape(t)}</h3>")
    elif k == "p":
        body.append(f"<p>{t}</p>")
    elif k == "note":
        body.append(f"<div class='note'>{t}</div>")
    elif k == "ej":
        n += 1
        tit, sup, tarea, pistas, comp = t
        x = (f"<div class='ej'><div class='cab'><span class='id'>EJ-{n:02d}</span><span class='tit'>{html.escape(tit)}</span><span class='rs'>{html.escape(sup)}</span></div><p>{tarea}</p>")
        if pistas:
            x += "<div class='lbl'>Preguntas para guiaros</div><ul>" + "".join(f"<li>{html.escape(q)}</li>" for q in pistas) + "</ul>"
        if comp:
            x += "<div class='lbl'>Vuestro modelo debe cumplir</div><ul class='ok'>" + "".join(f"<li>{html.escape(q)}</li>" for q in comp) + "</ul>"
        body.append(x + "</div>")
    elif k == "check":
        body.append("<ul class='check'>" + "".join(f"<li>{html.escape(q.replace('{n}', f'{nej:02d}'))}</li>" for q in t) + "</ul>")
toc_html = "".join(f"<div class='l1'><span>{num}. {html.escape(tt)}</span></div>" if lv == "l1" else f"<div class='l2'>{html.escape(tt)}</div>" for lv, num, tt in toc)
doc = (f"<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><title>amaSón · Cuaderno de ejercicios</title><style>{CSS}</style></head><body>"
       f"<h2 style='margin-top:0'>Índice</h2><div class='toc'>{toc_html}</div><div class='pb'></div>{''.join(body)}</body></html>")
portada = f"""<!DOCTYPE html><html lang='es'><head><meta charset='utf-8'><style>{E.COVER_CSS}</style></head><body><div class="page">
<div class="top"><div class="logo"><i></i>amaSón</div></div><div class="rule"></div>
<div class="title"><div class="over">Especificación técnica · Base de datos</div>
<h1>Cuaderno de<br>ejercicios</h1>
<div class="sub">Ejercicios guiados para completar el modelo entidad-relación, el modelo relacional y la normalización a partir del enunciado v0.5.</div>
<div class="bar"></div></div>
<table class="meta">
<tr><td>Referencia</td><td>AMS-BD-EJE</td></tr>
<tr><td>Versión</td><td>{VERSION} · {GRUPO}</td></tr>
<tr><td>Fecha</td><td>{FECHA}</td></tr>
<tr><td>Base</td><td>Enunciado de la base de datos v0.5 · {BASE_REV}</td></tr>
<tr><td>Destinatario</td><td>Empresa subcontratada para el diseño de la base de datos</td></tr>
<tr><td>Contenido</td><td>{nej} ejercicios: {CONT2}, cambios de las versiones 0.4 y 0.5, modelo relacional y normalización</td></tr>
</table>
<div class="band"><span><span class="acc"></span><b>amaSón</b> · Renovación del sistema de información</span><span>Documento vivo · sujeto a nuevas versiones</span></div>
</div></body></html>"""
if __name__ == "__main__":
    out = os.environ.get("SALIDA", DIR)
    open(os.path.join(out, "ejercicios.html"), "w").write(doc)
    open(os.path.join(out, "portada_ej.html"), "w").write(portada)
    print(nej, "ejercicios")
