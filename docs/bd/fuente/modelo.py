# Modelo de datos de amaSón: definición para la subcontrata.
# Cada columna: "nombre|TIPO|obligatoria(S/N)|clave|descripción"
# clave: PK, UK, FK:tabla, UK+FK:tabla o vacío.
# Las filas cuya descripción cita un PI se marcan como provisionales.

MODULOS = []

def modulo(codigo, nombre, intro, rf):
    m = dict(codigo=codigo, nombre=nombre, intro=intro, rf=rf, tablas=[])
    MODULOS.append(m)
    return m

def tabla(m, nombre, desc, rf, cols, baja=False, notas=None, prov=False):
    filas = []
    for linea in cols:
        p = [x.strip() for x in linea.split("|")]
        while len(p) < 5:
            p.append("")
        filas.append(dict(nombre=p[0], tipo=p[1], req=p[2], clave=p[3], desc=p[4]))
    m["tablas"].append(dict(nombre=nombre, desc=desc, rf=rf, cols=filas,
                            baja=baja, notas=notas or [], prov=prov))

# ---------------------------------------------------------------- 1
m = modulo("SEG", "Organización, usuarios, permisos y auditoría",
    "Identidad de acceso con cuenta corporativa, roles y departamentos, permisos concedidos y retirados a mano, y registro de auditoría inalterable.",
    "RF-11, RF-14, RF-16, RF-94, RF-106, RNF-05, RNF-13, RN-17")

tabla(m, "departamento", "Departamentos de la empresa (compras, ventas, contabilidad, administración, logística, almacén…).", "RF-14",
    ["codigo|TEXTO(20)|S|UK|Código corto (COMP, VENT, CONT, ADM, LOG, ALM).",
     "nombre|TEXTO(100)|S||Nombre visible.",
     "jefe_empleado_id|ENTERO|N|FK:empleado|Jefe del departamento; da acceso transversal a documentos (RF-108, RN-24, alcance en PI-67)."],
    baja=True)

tabla(m, "rol", "Perfiles de usuario. Carga inicial: los 13 roles del §8 de requisitos.", "RF-11",
    ["codigo|TEXTO(40)|S|UK|SUPERADMIN, ADMIN, ADMINISTRATIVO, LOGISTICA, ALMACEN, REPARTIDOR, CLIENTE, COMERCIO, COMPRAS, VENTAS, CONTABILIDAD, JEFE_DEPTO…",
     "nombre|TEXTO(100)|S||Nombre visible.",
     "descripcion|TEXTO|N||Responsabilidades.",
     "es_sistema|BOOLEANO|S||Rol predefinido que no se puede borrar."],
    baja=True)

tabla(m, "permiso", "Catálogo de acciones protegidas sobre cada recurso del sistema.", "RF-14, RF-16",
    ["codigo|TEXTO(80)|S|UK|Ejemplo: documento.eliminar, factura.consultar.",
     "recurso|TEXTO(60)|S||Entidad o módulo al que se aplica.",
     "accion|ENUM|S||consultar, crear, modificar, eliminar, aprobar, exportar.",
     "sensible|BOOLEANO|S||Marca datos sensibles (RR. HH., DNI, pagos)."])

tabla(m, "rol_permiso", "Permisos de cada rol, opcionalmente limitados a un departamento. La matriz concreta está pendiente (PI-67).", "RF-14, RN-17",
    ["rol_id|ENTERO|S|FK:rol|",
     "permiso_id|ENTERO|S|FK:permiso|",
     "departamento_id|ENTERO|N|FK:departamento|Si se informa, el permiso solo vale para datos de ese departamento.",
     "concedido_por|ENTERO|S|FK:usuario|Concesión manual (RN-17)."],
    notas=["Clave única: (rol_id, permiso_id, departamento_id)."])

tabla(m, "usuario", "Cuenta de acceso. Interna (empleado con cuenta corporativa), cliente registrado o comercio colaborador.", "RF-11, RF-94",
    ["login|TEXTO(150)|S|UK|Cuenta corporativa o correo del cliente/comercio.",
     "tipo|ENUM|S||interno, cliente, comercio.",
     "empleado_id|ENTERO|N|UK+FK:empleado|Obligatorio si tipo = interno.",
     "cliente_id|ENTERO|N|FK:cliente|Obligatorio si tipo = cliente.",
     "punto_recogida_id|ENTERO|N|FK:punto_recogida|Obligatorio si tipo = comercio.",
     "credencial_hash|TEXTO(255)|N||Solo si la autenticación no se delega en el proveedor de correo corporativo (PI-68, PI-69).",
     "estado|ENUM|S||activo, bloqueado, baja.",
     "ultimo_acceso|FECHA_HORA|N||"],
    notas=["Restricción: exactamente uno de empleado_id, cliente_id o punto_recogida_id según el tipo."])

tabla(m, "usuario_rol", "Roles asignados a cada usuario, por departamento.", "RF-11, RF-14",
    ["usuario_id|ENTERO|S|FK:usuario|",
     "rol_id|ENTERO|S|FK:rol|",
     "departamento_id|ENTERO|N|FK:departamento|",
     "desde|FECHA|S||",
     "hasta|FECHA|N||Fin de la asignación; nulo si vigente.",
     "concedido_por|ENTERO|S|FK:usuario|"])

tabla(m, "usuario_permiso", "Excepciones individuales: conceder o retirar un permiso concreto a una persona por encima de su rol (PI-67).", "RF-14, RN-17",
    ["usuario_id|ENTERO|S|FK:usuario|",
     "permiso_id|ENTERO|S|FK:permiso|",
     "efecto|ENUM|S||conceder, denegar.",
     "motivo|TEXTO|N||",
     "concedido_por|ENTERO|S|FK:usuario|"], prov=True)

tabla(m, "auditoria_evento", "Registro de quién accede, consulta, modifica o elimina datos y documentos. Solo inserción: no admite modificación ni borrado (RNF-13). Qué se registra y su retención: PI-94, PI-75.", "RF-106, RNF-13",
    ["fecha_hora|FECHA_HORA|S||",
     "usuario_id|ENTERO|N|FK:usuario|Nulo para procesos automáticos.",
     "accion|ENUM|S||acceso, consulta, alta, modificacion, baja, eliminacion, descarga, permiso.",
     "entidad|TEXTO(60)|S||Tabla o tipo de objeto.",
     "entidad_id|TEXTO(40)|S||Identificador del registro afectado.",
     "valores_antes|JSON|N||Estado previo (modificaciones).",
     "valores_despues|JSON|N||Estado posterior.",
     "ip_origen|TEXTO(45)|N||",
     "resultado|ENUM|S||ok, denegado, error."],
    notas=["Sin columnas actualizado_en/actualizado_por. Volumen alto: prever particionado por fecha."])

# ---------------------------------------------------------------- 2
m = modulo("PER", "Empleados y recursos humanos",
    "Ficha del trabajador y datos de RR. HH. Los campos concretos y el alcance de RR. HH. en la primera versión están pendientes; los datos son sensibles.",
    "RF-04, RF-118, PI-03, PI-101")

tabla(m, "empleado", "Ficha del trabajador. Campos definitivos pendientes (PI-03, PI-97).", "RF-04",
    ["codigo_empleado|TEXTO(20)|S|UK|",
     "nombre|TEXTO(80)|S||",
     "apellidos|TEXTO(120)|S||",
     "documento_identidad|TEXTO(20)|S|UK|Dato sensible: acceso restringido (RF-16).",
     "email_corporativo|TEXTO(150)|N|UK|",
     "telefono|TEXTO(20)|N||",
     "direccion_id|ENTERO|N|FK:direccion|",
     "departamento_id|ENTERO|S|FK:departamento|",
     "puesto|TEXTO(80)|N||",
     "fecha_incorporacion|FECHA|S||",
     "permiso_conducir|TEXTO(20)|N||Para repartidores; condiciona la asignación de vehículo (PI-26).",
     "codigo_origen|TEXTO(40)|N||Identificador en el sistema antiguo, para la migración (RF-06)."],
    baja=True)

tabla(m, "contrato", "Contratos del empleado.", "RF-118",
    ["empleado_id|ENTERO|S|FK:empleado|",
     "tipo|TEXTO(40)|S||Indefinido, temporal… (PI-101).",
     "fecha_inicio|FECHA|S||",
     "fecha_fin|FECHA|N||",
     "jornada_horas|DECIMAL(5,2)|N||",
     "documento_id|ENTERO|N|FK:documento|Contrato firmado."], prov=True)

tabla(m, "horario", "Horario semanal vigente del empleado.", "RF-118",
    ["empleado_id|ENTERO|S|FK:empleado|",
     "dia_semana|ENTERO|S||1 = lunes … 7 = domingo.",
     "hora_inicio|HORA|S||",
     "hora_fin|HORA|S||",
     "vigente_desde|FECHA|S||",
     "vigente_hasta|FECHA|N||Detalle por definir (PI-101)."], prov=True)

tabla(m, "ausencia", "Vacaciones, permisos y bajas.", "RF-118",
    ["empleado_id|ENTERO|S|FK:empleado|",
     "tipo|ENUM|S||vacaciones, permiso, baja_medica, otro (PI-101).",
     "fecha_desde|FECHA|S||",
     "fecha_hasta|FECHA|S||",
     "estado|ENUM|S||solicitada, aprobada, rechazada.",
     "aprobada_por|ENTERO|N|FK:usuario|"], prov=True)

tabla(m, "nomina", "Nóminas emitidas. Dato muy sensible.", "RF-118",
    ["empleado_id|ENTERO|S|FK:empleado|",
     "periodo|TEXTO(7)|S||AAAA-MM.",
     "importe_bruto|DECIMAL(12,2)|S||",
     "importe_neto|DECIMAL(12,2)|S||",
     "documento_id|ENTERO|N|FK:documento|PDF de la nómina. Alcance pendiente (PI-101)."],
    notas=["Clave única: (empleado_id, periodo)."], prov=True)

# ---------------------------------------------------------------- 3
m = modulo("TER", "Clientes, proveedores, direcciones y puntos de recogida",
    "Terceros con los que trabaja amaSón. Un cliente puede serlo de la actividad comercial (dropshipping), de la división logística o de ambas.",
    "RF-03, RF-17, RF-58, RF-61, RF-63, RF-86, RF-98, RF-112, RN-12, RN-13, RN-21, RN-23")

tabla(m, "direccion", "Direcciones postales reutilizables por clientes, proveedores, empleados, envíos y puntos de recogida.", "RF-03, RF-20",
    ["linea1|TEXTO(150)|S||Calle y número.",
     "linea2|TEXTO(150)|N||Piso, puerta…",
     "codigo_postal|TEXTO(10)|S||",
     "localidad|TEXTO(80)|S||",
     "provincia|TEXTO(80)|S||",
     "pais|TEXTO(2)|S||Código ISO.",
     "latitud|DECIMAL(9,6)|N||Para rutas y mapa.",
     "longitud|DECIMAL(9,6)|N||"])

tabla(m, "cliente", "Ficha del cliente. Campos y obligatoriedad pendientes (PI-02, PI-97).", "RF-03, RF-86",
    ["codigo|TEXTO(20)|S|UK|",
     "tipo|ENUM|S||empresa, particular.",
     "razon_social|TEXTO(150)|S||Nombre completo o razón social.",
     "nif|TEXTO(15)|N|UK|",
     "email|TEXTO(150)|N||",
     "telefono|TEXTO(20)|N||",
     "es_cliente_comercial|BOOLEANO|S||Compra en la actividad de distribución.",
     "es_cliente_logistico|BOOLEANO|S||Contrata envíos.",
     "estado|ENUM|S||solicitud, activo, baja (RF-98, RN-21).",
     "periodo_facturacion_meses|ENTERO|N||1 a 3; agrupa albaranes en una factura (RN-23, PI-103).",
     "permite_pago_acumulado|BOOLEANO|S||Cliente especial (RF-86, RN-12, PI-63).",
     "dia_cobro|ENTERO|N||Día de cobro acordado si acumula pagos.",
     "pago_acumulado_autorizado_por|ENTERO|N|FK:usuario|Quién lo autorizó (PI-64).",
     "modalidad_pago_id|ENTERO|N|FK:modalidad_pago|Modalidad por defecto.",
     "codigo_origen|TEXTO(40)|N||Migración (RF-06)."],
    baja=True)

tabla(m, "cliente_direccion", "Direcciones de cada cliente.", "RF-03",
    ["cliente_id|ENTERO|S|FK:cliente|",
     "direccion_id|ENTERO|S|FK:direccion|",
     "tipo|ENUM|S||facturacion, envio, recogida.",
     "predeterminada|BOOLEANO|S||"])

tabla(m, "proveedor", "Ficha del proveedor (dropshipping).", "RF-112",
    ["codigo|TEXTO(20)|S|UK|",
     "razon_social|TEXTO(150)|S||",
     "nif|TEXTO(15)|N|UK|",
     "email|TEXTO(150)|N||",
     "telefono|TEXTO(20)|N||",
     "direccion_id|ENTERO|N|FK:direccion|",
     "condiciones|TEXTO|N||Condiciones comerciales y de envío (PI-99).",
     "codigo_origen|TEXTO(40)|N||Migración (RF-06)."],
    baja=True)

tabla(m, "contacto", "Personas de contacto de clientes y proveedores.", "RF-03, RF-112",
    ["cliente_id|ENTERO|N|FK:cliente|",
     "proveedor_id|ENTERO|N|FK:proveedor|",
     "nombre|TEXTO(120)|S||",
     "cargo|TEXTO(80)|N||",
     "email|TEXTO(150)|N||",
     "telefono|TEXTO(20)|N||"],
    notas=["Restricción: exactamente uno de cliente_id o proveedor_id."])

tabla(m, "solicitud_alta", "Solicitudes de alta de clientes o proveedores interesados antes de habilitar la comunicación externa.", "RF-98, RN-21",
    ["tipo|ENUM|S||cliente, proveedor.",
     "nombre|TEXTO(150)|S||",
     "email|TEXTO(150)|S||",
     "datos|JSON|N||Resto de datos aportados (PI-89).",
     "estado|ENUM|S||pendiente, aprobada, rechazada.",
     "revisada_por|ENTERO|N|FK:usuario|",
     "revisada_en|FECHA_HORA|N||",
     "cliente_id|ENTERO|N|FK:cliente|Cliente creado al aprobar.",
     "proveedor_id|ENTERO|N|FK:proveedor|Proveedor creado al aprobar."])

tabla(m, "punto_recogida", "Comercio colaborador que actúa como punto físico de recogida y envío.", "RF-58, RF-63, RF-64",
    ["codigo|TEXTO(20)|S|UK|",
     "nombre_comercio|TEXTO(150)|S||",
     "nif|TEXTO(15)|S|UK|",
     "persona_contacto|TEXTO(120)|N||",
     "email|TEXTO(150)|S||",
     "telefono|TEXTO(20)|N||",
     "direccion_id|ENTERO|S|FK:direccion|",
     "horario|JSON|N||Horario por día (PI-44).",
     "capacidad_maxima|ENTERO|N||Paquetes simultáneos (PI-43).",
     "dias_custodia|ENTERO|N||Tiempo máximo de permanencia (PI-45).",
     "comision|DECIMAL(8,2)|N||Comisión por paquete, si existe (PI-47).",
     "estado|ENUM|S||activo, inactivo (RF-58)."],
    baja=True)

tabla(m, "solicitud_punto_recogida", "Solicitud de un comercio para convertirse en punto de recogida; la aprueba un administrador.", "RF-61, RF-17, RN-13",
    ["nombre_comercio|TEXTO(150)|S||",
     "nif|TEXTO(15)|S||",
     "email|TEXTO(150)|S||",
     "telefono|TEXTO(20)|N||",
     "direccion_id|ENTERO|S|FK:direccion|",
     "datos|JSON|N||Resto de datos exigidos (PI-41).",
     "estado|ENUM|S||pendiente, aprobada, rechazada.",
     "motivo_resolucion|TEXTO|N||Criterios de aprobación (PI-42).",
     "revisada_por|ENTERO|N|FK:usuario|",
     "punto_recogida_id|ENTERO|N|FK:punto_recogida|Punto creado al aprobar."])

# ---------------------------------------------------------------- 4
m = modulo("CAT", "Catálogo, almacén e inventario",
    "Artículos del catálogo de distribución, su relación con proveedores, existencias en el almacén y movimientos. En dropshipping hay artículos que no pasan por el almacén (PI-16, PI-99).",
    "RF-05, RF-30, RF-31, RF-32, RF-113, RF-114, RF-117")

tabla(m, "articulo", "Ficha del artículo. Campos definitivos pendientes (PI-04, PI-97).", "RF-05, RF-114",
    ["sku|TEXTO(40)|S|UK|Referencia interna.",
     "nombre|TEXTO(150)|S||",
     "descripcion|TEXTO|N||",
     "precio_venta|DECIMAL(12,2)|S||Precio actual; los cambios quedan en historial_precio.",
     "tipo_impuesto_id|ENTERO|S|FK:tipo_impuesto|",
     "peso_kg|DECIMAL(8,3)|N||Para elegir tipo de paquete y vehículo (RN-01).",
     "largo_cm|DECIMAL(8,2)|N||",
     "ancho_cm|DECIMAL(8,2)|N||",
     "alto_cm|DECIMAL(8,2)|N||",
     "gestiona_stock|BOOLEANO|S||Falso si el proveedor envía directamente (PI-16, PI-99).",
     "stock_minimo|DECIMAL(12,3)|N||Umbral de alerta de existencias bajas (RF-117, PI-100).",
     "codigo_origen|TEXTO(40)|N||Migración (RF-06)."],
    baja=True)

tabla(m, "historial_precio", "Cambios de precio de venta de cada artículo.", "RF-05",
    ["articulo_id|ENTERO|S|FK:articulo|",
     "precio|DECIMAL(12,2)|S||",
     "vigente_desde|FECHA_HORA|S||",
     "cambiado_por|ENTERO|S|FK:usuario|"])

tabla(m, "articulo_proveedor", "Qué proveedores sirven cada artículo y en qué condiciones.", "RF-113",
    ["articulo_id|ENTERO|S|FK:articulo|",
     "proveedor_id|ENTERO|S|FK:proveedor|",
     "referencia_proveedor|TEXTO(60)|N||",
     "precio_compra|DECIMAL(12,2)|N||",
     "plazo_entrega_dias|ENTERO|N||",
     "preferente|BOOLEANO|S||"],
    notas=["Clave única: (articulo_id, proveedor_id)."])

tabla(m, "almacen", "Almacenes y centro logístico. Hoy hay uno, pero la tabla permite más.", "RF-30",
    ["codigo|TEXTO(20)|S|UK|",
     "nombre|TEXTO(100)|S||",
     "direccion_id|ENTERO|S|FK:direccion|"])

tabla(m, "ubicacion_almacen", "Zonas o estanterías del almacén. Solo si se confirma que hay que registrar ubicación exacta (PI-17, PI-18).", "RF-30",
    ["almacen_id|ENTERO|S|FK:almacen|",
     "codigo|TEXTO(30)|S||Pasillo-estante-hueco o zona.",
     "tipo|ENUM|N||articulos, paquetes, devoluciones, cancelados."],
    notas=["Clave única: (almacen_id, codigo)."], prov=True)

tabla(m, "existencia", "Existencias actuales de cada artículo en cada almacén.", "RF-31, RF-114",
    ["articulo_id|ENTERO|S|FK:articulo|",
     "almacen_id|ENTERO|S|FK:almacen|",
     "cantidad|DECIMAL(12,3)|S||",
     "cantidad_reservada|DECIMAL(12,3)|S||Comprometida en pedidos no servidos (cálculo en PI-100)."],
    notas=["Clave única: (articulo_id, almacen_id). Se actualiza solo a través de movimiento_stock."])

tabla(m, "movimiento_stock", "Entradas, salidas y ajustes de artículos.", "RF-31, RF-32",
    ["articulo_id|ENTERO|S|FK:articulo|",
     "almacen_id|ENTERO|S|FK:almacen|",
     "tipo|ENUM|S||entrada, salida, ajuste, devolucion, inventario (PI-19, PI-22).",
     "cantidad|DECIMAL(12,3)|S||Positiva o negativa.",
     "fecha_hora|FECHA_HORA|S||",
     "pedido_compra_linea_id|ENTERO|N|FK:pedido_compra_linea|Origen si es una entrada de compra.",
     "albaran_linea_id|ENTERO|N|FK:albaran_linea|Origen si es una salida de venta.",
     "devolucion_id|ENTERO|N|FK:devolucion|Origen si es una devolución.",
     "observaciones|TEXTO|N||"])

tabla(m, "alerta_stock", "Avisos de existencias bajas.", "RF-117",
    ["articulo_id|ENTERO|S|FK:articulo|",
     "almacen_id|ENTERO|S|FK:almacen|",
     "fecha_hora|FECHA_HORA|S||",
     "cantidad_en_alerta|DECIMAL(12,3)|S||",
     "estado|ENUM|S||abierta, atendida.",
     "atendida_por|ENTERO|N|FK:usuario|Destinatario del aviso por definir (PI-100)."])

# ---------------------------------------------------------------- 5
m = modulo("COM", "Compras, ventas, facturación y pagos",
    "Flujo comercial Pedido → Albarán → Factura → Pago (RN-22, §7.4), siempre como documentos distintos y enlazados. Las compras a proveedor cubren el dropshipping.",
    "RF-07, RF-18, RF-83, RF-85, RF-86, RF-113, RF-122, RF-123, RF-124, RF-126, RF-127, RN-12, RN-22, RN-23")

tabla(m, "tipo_impuesto", "Tipos impositivos aplicables.", "RF-18, RF-126",
    ["codigo|TEXTO(20)|S|UK|IVA21, IVA10, IVA4, EXENTO…",
     "porcentaje|DECIMAL(5,2)|S||",
     "vigente_desde|FECHA|S||",
     "vigente_hasta|FECHA|N||"])

tabla(m, "modalidad_pago", "Modalidades de pago aceptadas.", "RF-124",
    ["codigo|TEXTO(20)|S|UK|EFECTIVO, TARJETA, PLAZOS, ACUMULADO (PI-60 resuelto).",
     "nombre|TEXTO(60)|S||",
     "requiere_pasarela|BOOLEANO|S||Verdadero para tarjeta (Redsys, PI-59)."])

tabla(m, "pedido_comercial", "Pedido de venta de la actividad de distribución. No es un envío (RF-18, RF-20).", "RF-18",
    ["numero|TEXTO(20)|S|UK|",
     "cliente_id|ENTERO|S|FK:cliente|",
     "fecha|FECHA_HORA|S||",
     "canal|ENUM|S||telefono, correo, portal, otro (PI-10).",
     "estado|ENUM|S||Lista provisional: borrador, confirmado, servido_parcial, servido, facturado, cancelado (PI-12).",
     "direccion_entrega_id|ENTERO|N|FK:direccion|",
     "base_imponible|DECIMAL(12,2)|S||",
     "total_impuestos|DECIMAL(12,2)|S||",
     "total|DECIMAL(12,2)|S||",
     "observaciones|TEXTO|N||"])

tabla(m, "pedido_linea", "Líneas del pedido: uno o varios artículos (RN-22).", "RF-18",
    ["pedido_comercial_id|ENTERO|S|FK:pedido_comercial|",
     "linea|ENTERO|S||Número de línea.",
     "articulo_id|ENTERO|S|FK:articulo|",
     "cantidad|DECIMAL(12,3)|S||",
     "precio_unitario|DECIMAL(12,2)|S||Copia del precio en el momento del pedido.",
     "descuento_pct|DECIMAL(5,2)|N||",
     "tipo_impuesto_id|ENTERO|S|FK:tipo_impuesto|",
     "porcentaje_impuesto|DECIMAL(5,2)|S||Copia del porcentaje aplicado.",
     "importe|DECIMAL(12,2)|S||"],
    notas=["Clave única: (pedido_comercial_id, linea)."])

tabla(m, "albaran", "Albarán de entrega vinculado a un pedido. Varios albaranes pueden ir a una misma factura (RF-122).", "RF-07, RF-122",
    ["numero|TEXTO(20)|S|UK|",
     "pedido_comercial_id|ENTERO|S|FK:pedido_comercial|Un pedido puede tener varios albaranes si hay entregas parciales (PI-102).",
     "cliente_id|ENTERO|S|FK:cliente|",
     "fecha|FECHA|S||",
     "estado|ENUM|S||emitido, entregado, facturado, anulado.",
     "envio_id|ENTERO|N|FK:envio|Envío que transporta la mercancía, si lo hace amaSón.",
     "factura_id|ENTERO|N|FK:factura|Factura en que se incluye; nulo mientras no se facture."])

tabla(m, "albaran_linea", "Cantidades servidas de cada línea de pedido.", "RF-07",
    ["albaran_id|ENTERO|S|FK:albaran|",
     "pedido_linea_id|ENTERO|S|FK:pedido_linea|",
     "cantidad|DECIMAL(12,3)|S||No puede superar lo pendiente de servir."])

tabla(m, "factura", "Factura emitida. Agrupa uno o varios albaranes y/o servicios de envío.", "RF-07, RF-122, RF-123, RF-85",
    ["serie|TEXTO(10)|S||",
     "numero|ENTERO|S||Correlativo dentro de la serie.",
     "cliente_id|ENTERO|S|FK:cliente|",
     "fecha_emision|FECHA|S||",
     "periodo_desde|FECHA|N||Periodo agrupado (hasta 3 meses, RN-23, PI-103).",
     "periodo_hasta|FECHA|N||",
     "fecha_vencimiento|FECHA|N||Distinta del periodo de facturación (PI-103).",
     "base_imponible|DECIMAL(12,2)|S||",
     "total_impuestos|DECIMAL(12,2)|S||",
     "total|DECIMAL(12,2)|S||",
     "estado|ENUM|S||borrador, emitida, pagada_parcial, pagada, anulada.",
     "origen|ENUM|S||manual, solicitud_cliente (RF-123, PI-66).",
     "factura_rectificada_id|ENTERO|N|FK:factura|Si es rectificativa (PI-104).",
     "documento_id|ENTERO|N|FK:documento|PDF emitido."],
    notas=["Clave única: (serie, numero). Una factura emitida no se modifica: se rectifica con otra (validación legal en PI-112)."])

tabla(m, "factura_linea", "Copia fija de las líneas facturadas, para que la factura no cambie si cambian albaranes o precios.", "RF-07",
    ["factura_id|ENTERO|S|FK:factura|",
     "linea|ENTERO|S||",
     "albaran_linea_id|ENTERO|N|FK:albaran_linea|Origen si es mercancía.",
     "envio_id|ENTERO|N|FK:envio|Origen si es un servicio de envío (RF-83).",
     "concepto|TEXTO(200)|S||",
     "cantidad|DECIMAL(12,3)|S||",
     "precio_unitario|DECIMAL(12,2)|S||",
     "porcentaje_impuesto|DECIMAL(5,2)|S||",
     "importe|DECIMAL(12,2)|S||"])

tabla(m, "plazo_pago", "Vencimientos de una factura pagada a plazos o con cobro acumulado.", "RF-124, RF-86",
    ["factura_id|ENTERO|S|FK:factura|",
     "numero_plazo|ENTERO|S||",
     "fecha_vencimiento|FECHA|S||",
     "importe|DECIMAL(12,2)|S||",
     "estado|ENUM|S||pendiente, pagado, vencido (impago: PI-65)."], prov=True)

tabla(m, "pago", "Cobro recibido, en cualquier modalidad.", "RF-83, RF-85, RF-124",
    ["cliente_id|ENTERO|S|FK:cliente|",
     "fecha_hora|FECHA_HORA|S||",
     "importe|DECIMAL(12,2)|S||",
     "modalidad_pago_id|ENTERO|S|FK:modalidad_pago|",
     "estado|ENUM|S||pendiente, confirmado, fallido, devuelto.",
     "referencia_pasarela|TEXTO(80)|N||Identificador de la operación en Redsys (PI-59).",
     "registrado_por|ENTERO|N|FK:usuario|Para cobros manuales (efectivo)."])

tabla(m, "pago_aplicacion", "Reparto de un pago entre lo que salda: facturas, plazos, envíos o devoluciones. Permite pagos parciales (PI-104).", "RF-85, RF-83",
    ["pago_id|ENTERO|S|FK:pago|",
     "factura_id|ENTERO|N|FK:factura|",
     "plazo_pago_id|ENTERO|N|FK:plazo_pago|",
     "envio_id|ENTERO|N|FK:envio|Pago de un servicio de envío.",
     "devolucion_id|ENTERO|N|FK:devolucion|Pago del transporte de devolución (RF-57, RN-03).",
     "importe|DECIMAL(12,2)|S||"],
    notas=["Restricción: al menos uno de factura_id, envio_id o devolucion_id."])

tabla(m, "reclamacion", "Reclamaciones, solicitudes de reembolso y cancelaciones con su documentación.", "RF-127",
    ["numero|TEXTO(20)|S|UK|",
     "cliente_id|ENTERO|S|FK:cliente|",
     "tipo|ENUM|S||reclamacion, reembolso, cancelacion, pago_pendiente.",
     "pedido_comercial_id|ENTERO|N|FK:pedido_comercial|",
     "factura_id|ENTERO|N|FK:factura|",
     "envio_id|ENTERO|N|FK:envio|",
     "descripcion|TEXTO|S||",
     "estado|ENUM|S||abierta, en_revision, resuelta, rechazada (procedimiento en PI-58).",
     "resolucion|TEXTO|N||",
     "resuelta_por|ENTERO|N|FK:usuario|Autorizaciones pendientes (RF-127)."])

tabla(m, "reembolso", "Devoluciones de dinero al cliente.", "RF-127",
    ["reclamacion_id|ENTERO|N|FK:reclamacion|",
     "cancelacion_id|ENTERO|N|FK:cancelacion|Dinero de un pedido cancelado (PI-57).",
     "pago_original_id|ENTERO|N|FK:pago|",
     "importe|DECIMAL(12,2)|S||",
     "fecha|FECHA|S||",
     "estado|ENUM|S||pendiente, autorizado, abonado, rechazado.",
     "autorizado_por|ENTERO|N|FK:usuario|"])

tabla(m, "pedido_compra", "Pedido a proveedor. En dropshipping suele nacer de un pedido de cliente (PI-99).", "RF-113",
    ["numero|TEXTO(20)|S|UK|",
     "proveedor_id|ENTERO|S|FK:proveedor|",
     "pedido_comercial_id|ENTERO|N|FK:pedido_comercial|Pedido de cliente que lo origina.",
     "fecha|FECHA|S||",
     "estado|ENUM|S||borrador, enviado, confirmado, recibido, cancelado.",
     "total|DECIMAL(12,2)|S||",
     "envio_directo_cliente|BOOLEANO|S||Verdadero si el proveedor entrega directamente al cliente."])

tabla(m, "pedido_compra_linea", "Líneas del pedido a proveedor.", "RF-113",
    ["pedido_compra_id|ENTERO|S|FK:pedido_compra|",
     "articulo_id|ENTERO|S|FK:articulo|",
     "cantidad|DECIMAL(12,3)|S||",
     "precio_unitario|DECIMAL(12,2)|S||",
     "cantidad_recibida|DECIMAL(12,3)|S||"])

tabla(m, "movimiento_contable", "Ingresos y gastos. Alcance contable pendiente (RF-126, PI-101).", "RF-126",
    ["fecha|FECHA|S||",
     "tipo|ENUM|S||ingreso, gasto.",
     "categoria|TEXTO(60)|S||",
     "concepto|TEXTO(200)|S||",
     "importe|DECIMAL(12,2)|S||",
     "tipo_impuesto_id|ENTERO|N|FK:tipo_impuesto|",
     "factura_id|ENTERO|N|FK:factura|",
     "pedido_compra_id|ENTERO|N|FK:pedido_compra|",
     "documento_id|ENTERO|N|FK:documento|Justificante."], prov=True)

tabla(m, "presupuesto", "Presupuesto por ejercicio y categoría (RF-126, PI-101).", "RF-126",
    ["ejercicio|ENTERO|S||",
     "categoria|TEXTO(60)|S||",
     "departamento_id|ENTERO|N|FK:departamento|",
     "importe|DECIMAL(12,2)|S||"], prov=True)

# ---------------------------------------------------------------- 6
m = modulo("ENV", "Envíos, paquetes, trazabilidad y devoluciones",
    "Servicio de paquetería, separado del pedido comercial. Un envío agrupa uno o varios paquetes con QR propio; cada cambio de estado queda en el historial de trazabilidad. Las devoluciones son envíos independientes que pasan por el centro logístico.",
    "RF-19 a RF-28, RF-51, RF-52, RF-55, RF-56, RF-57, RF-64, RF-73 a RF-82, RF-88, RN-02, RN-03, RN-07 a RN-11")

tabla(m, "tipo_paquete", "Tipos de paquetería configurables: carta, paquete…", "RF-23",
    ["codigo|TEXTO(20)|S|UK|",
     "nombre|TEXTO(60)|S||",
     "peso_max_kg|DECIMAL(8,3)|N||",
     "dimensiones_max|TEXTO(40)|N||Lista definitiva pendiente (PI-15)."],
    baja=True)

tabla(m, "tarifa_envio", "Precio de cada tipo de envío. Fórmula de cálculo pendiente (PI-15).", "RF-24",
    ["tipo_paquete_id|ENTERO|S|FK:tipo_paquete|",
     "modalidad|ENUM|S||domicilio, punto_recogida, devolucion.",
     "peso_desde_kg|DECIMAL(8,3)|N||",
     "peso_hasta_kg|DECIMAL(8,3)|N||",
     "zona|TEXTO(40)|N||Si el precio depende de la zona (PI-28).",
     "precio|DECIMAL(10,2)|S||",
     "vigente_desde|FECHA|S||",
     "vigente_hasta|FECHA|N||"], prov=True)

tabla(m, "estado_envio", "Catálogo de estados de envío y paquete, configurable. Lista provisional (PI-12).", "RF-20, RF-25, RF-26",
    ["codigo|TEXTO(30)|S|UK|solicitado, registrado, en_almacen, clasificado, asignado, en_reparto, entregado, intento_fallido, en_punto_recogida, recogido, cancelado, retorno_almacen, devuelto.",
     "nombre|TEXTO(60)|S||",
     "visible_cliente|BOOLEANO|S||Qué ve el cliente no registrado (PI-70).",
     "es_final|BOOLEANO|S||",
     "orden|ENTERO|S||"])

tabla(m, "envio", "Solicitud de servicio de envío. Puede nacer de un pedido comercial, de un cliente logístico particular o de una devolución (PI-14).", "RF-19, RF-20, RF-26, RF-28",
    ["codigo_seguimiento|TEXTO(20)|S|UK|Código público para consultar sin registrarse (RN-11).",
     "codigo_verificacion|TEXTO(20)|N||Segundo dato para la consulta sin registro (PI-71).",
     "tipo|ENUM|S||comercial, particular, devolucion (PI-14).",
     "cliente_id|ENTERO|N|FK:cliente|Cliente que contrata o paga. Nulo solo si lo solicita un no registrado (PI-70).",
     "pedido_comercial_id|ENTERO|N|FK:pedido_comercial|Si transporta un pedido de venta.",
     "remitente_nombre|TEXTO(150)|S||",
     "direccion_origen_id|ENTERO|N|FK:direccion|",
     "punto_origen_id|ENTERO|N|FK:punto_recogida|Si se entrega en un punto físico (RF-64).",
     "destinatario_nombre|TEXTO(150)|S||",
     "destinatario_telefono|TEXTO(20)|N||",
     "destinatario_email|TEXTO(150)|N||Para notificaciones (RF-88).",
     "direccion_destino_id|ENTERO|N|FK:direccion|",
     "punto_destino_id|ENTERO|N|FK:punto_recogida|Si se recoge en un punto físico.",
     "tarifa_envio_id|ENTERO|N|FK:tarifa_envio|",
     "precio|DECIMAL(10,2)|N||Precio cobrado.",
     "pagado|BOOLEANO|S||",
     "estado_codigo|TEXTO(30)|S|FK:estado_envio|Estado actual (resumen de los paquetes).",
     "fecha_solicitud|FECHA_HORA|S||",
     "fecha_estimada_entrega|FECHA|N||Calculada con parámetros configurables (RF-28, PI-31).",
     "fecha_entrega|FECHA_HORA|N||",
     "cancelado|BOOLEANO|S||"],
    notas=["Restricción: debe haber destino, sea direccion_destino_id o punto_destino_id."])

tabla(m, "paquete", "Bulto físico con su QR. Un envío puede tener varios paquetes (PI-13).", "RF-21, RF-31",
    ["envio_id|ENTERO|S|FK:envio|",
     "codigo_qr|TEXTO(40)|S|UK|Identificador único impreso en QR.",
     "tipo_paquete_id|ENTERO|S|FK:tipo_paquete|",
     "peso_kg|DECIMAL(8,3)|N||",
     "largo_cm|DECIMAL(8,2)|N||",
     "ancho_cm|DECIMAL(8,2)|N||",
     "alto_cm|DECIMAL(8,2)|N||",
     "caracteristicas|TEXTO(200)|N||Frágil, refrigerado… para la asignación (RF-38, RN-01). Datos de paquete en PI-11.",
     "estado_codigo|TEXTO(30)|S|FK:estado_envio|",
     "almacen_id|ENTERO|N|FK:almacen|Dónde está, si está en almacén.",
     "ubicacion_almacen_id|ENTERO|N|FK:ubicacion_almacen|Solo si se confirma PI-18.",
     "punto_recogida_id|ENTERO|N|FK:punto_recogida|Si está en un punto físico.",
     "fecha_llegada_punto|FECHA_HORA|N||Para controlar el plazo de custodia (PI-45, PI-46)."])

tabla(m, "paquete_evento", "Historial de trazabilidad: cada lectura de QR o cambio de estado. Solo inserción.", "RF-25, RF-32, RF-51",
    ["paquete_id|ENTERO|S|FK:paquete|",
     "estado_codigo|TEXTO(30)|S|FK:estado_envio|",
     "fecha_hora|FECHA_HORA|S||",
     "origen|ENUM|S||app_repartidor, panel, punto_recogida, almacen, sistema.",
     "usuario_id|ENTERO|N|FK:usuario|",
     "almacen_id|ENTERO|N|FK:almacen|",
     "punto_recogida_id|ENTERO|N|FK:punto_recogida|",
     "ruta_id|ENTERO|N|FK:ruta|",
     "latitud|DECIMAL(9,6)|N||",
     "longitud|DECIMAL(9,6)|N||",
     "observaciones|TEXTO|N||"])

tabla(m, "intento_entrega", "Cada intento de entrega o recogida con su resultado.", "RF-52, RF-39",
    ["paquete_id|ENTERO|S|FK:paquete|",
     "parada_id|ENTERO|N|FK:parada|",
     "fecha_hora|FECHA_HORA|S||",
     "resultado|ENUM|S||entregado, ausente, rechazado, direccion_erronea, otro (PI-49, PI-50).",
     "observaciones|TEXTO|N||"])

tabla(m, "prueba_entrega", "Verificación de la entrega con DNI y firma. Datos sensibles: formato y conservación pendientes de validación legal (PI-52, PI-53, PI-112).", "RF-52, RN-02",
    ["intento_entrega_id|ENTERO|S|UK+FK:intento_entrega|",
     "receptor_nombre|TEXTO(150)|S||",
     "receptor_es_destinatario|BOOLEANO|S||Otra persona puede recoger (PI-51).",
     "documento_tipo|ENUM|N||dni, nie, pasaporte.",
     "documento_numero|TEXTO(20)|N||Guardar cifrado o parcial según PI-52.",
     "firma_documento_id|ENTERO|N|FK:documento|Imagen de la firma.",
     "negativa_firma|BOOLEANO|S||Qué hacer si se niega (PI-53)."], prov=True)

tabla(m, "motivo_devolucion", "Catálogo de motivos de devolución (PI-54).", "RF-73",
    ["codigo|TEXTO(20)|S|UK|",
     "nombre|TEXTO(100)|S||",
     "exige_pago_envio|BOOLEANO|S||Excepciones al pago (PI-56, RN-03)."], prov=True)

tabla(m, "devolucion", "Solicitud de devolución. Al aprobarse genera un envío independiente de tipo devolución (RN-07) que pasa por el centro logístico (RN-08).", "RF-73, RF-75, RF-57, RF-78, RF-56",
    ["numero|TEXTO(20)|S|UK|",
     "cliente_id|ENTERO|S|FK:cliente|",
     "envio_original_id|ENTERO|N|FK:envio|Envío que se devuelve.",
     "pedido_comercial_id|ENTERO|N|FK:pedido_comercial|",
     "motivo_devolucion_id|ENTERO|S|FK:motivo_devolucion|",
     "fecha_solicitud|FECHA_HORA|S||",
     "fecha_limite|FECHA|N||Plazo de devolución calculado (RF-78, RN-09, PI-55).",
     "dentro_plazo|BOOLEANO|S||",
     "importe_envio|DECIMAL(10,2)|N||Precio del transporte de devolución (PI-62).",
     "estado|ENUM|S||solicitada, rechazada, pendiente_pago, autorizada, recogida, en_centro, finalizada.",
     "envio_devolucion_id|ENTERO|N|UK+FK:envio|Envío de devolución creado al autorizar.",
     "destino|ENUM|N||almacen, proveedor, otro.",
     "autorizada_por|ENTERO|N|FK:usuario|"],
    notas=["Regla RF-57 / RN-03: la recogida (app o punto) solo se habilita si estado = autorizada, lo que exige el pago cuando el motivo lo requiere."])

tabla(m, "cancelacion", "Cancelación de un pedido o envío, incluso en reparto: se impide la entrega y vuelve al almacén.", "RF-74, RF-55, RF-82, RN-10",
    ["envio_id|ENTERO|N|FK:envio|",
     "pedido_comercial_id|ENTERO|N|FK:pedido_comercial|",
     "solicitada_por|ENTERO|N|FK:usuario|",
     "fecha_hora|FECHA_HORA|S||",
     "estado_al_cancelar|TEXTO(30)|S|FK:estado_envio|",
     "durante_reparto|BOOLEANO|S||",
     "notificacion_id|ENTERO|N|FK:notificacion|Aviso al repartidor en tiempo real.",
     "confirmada_repartidor_en|FECHA_HORA|N||",
     "retorno_almacen_en|FECHA_HORA|N||",
     "motivo|TEXTO|N||"],
    notas=["Restricción: al menos uno de envio_id o pedido_comercial_id."])

tabla(m, "incidencia", "Propuesta no aprobada: pérdidas, daños y entregas fallidas con responsable y resolución (RF-136, PI-21, PI-58).", "RF-136",
    ["paquete_id|ENTERO|S|FK:paquete|",
     "tipo|ENUM|S||perdida, dano, entrega_fallida, otra.",
     "descripcion|TEXTO|S||",
     "responsable_id|ENTERO|N|FK:usuario|",
     "estado|ENUM|S||abierta, en_curso, resuelta.",
     "resolucion|TEXTO|N||",
     "reclamacion_id|ENTERO|N|FK:reclamacion|"], prov=True)

# ---------------------------------------------------------------- 7
m = modulo("FLO", "Flota, rutas, seguimiento y alertas",
    "Diez furgonetas, asignación de vehículo a repartidor, rutas generadas automáticamente con paradas de entrega y recogida, cambios manuales con aviso, posiciones simuladas y alertas de desviación.",
    "RF-35 a RF-49, RF-132, RF-135, RN-01, RN-14, RN-15, RN-25, RN-26")

tabla(m, "vehiculo", "Furgonetas de la flota. Datos a registrar pendientes (PI-25, PI-26).", "RF-35, RF-38",
    ["matricula|TEXTO(10)|S|UK|",
     "marca|TEXTO(40)|N||",
     "modelo|TEXTO(40)|N||",
     "carga_max_kg|DECIMAL(8,2)|N||Capacidad (PI-25, RN-01).",
     "volumen_max_m3|DECIMAL(6,2)|N||",
     "caracteristicas|TEXTO(200)|N||Refrigeración, rampa…",
     "estado|ENUM|S||disponible, en_ruta, en_taller, baja.",
     "kilometros|ENTERO|N||",
     "proxima_revision|FECHA|N||Solo si entra mantenimiento (PI-111)."],
    baja=True)

tabla(m, "mantenimiento_vehiculo", "Propuesta no aprobada: revisiones y averías en taller externo (RF-137, PI-111).", "RF-137",
    ["vehiculo_id|ENTERO|S|FK:vehiculo|",
     "tipo|ENUM|S||revision, averia, itv, otro.",
     "fecha_entrada|FECHA|S||",
     "fecha_salida|FECHA|N||",
     "taller|TEXTO(100)|N||",
     "coste|DECIMAL(10,2)|N||",
     "descripcion|TEXTO|N||",
     "documento_id|ENTERO|N|FK:documento|Factura del taller."], prov=True)

tabla(m, "asignacion_vehiculo", "Qué repartidor lleva qué vehículo y cuándo.", "RF-36",
    ["vehiculo_id|ENTERO|S|FK:vehiculo|",
     "empleado_id|ENTERO|S|FK:empleado|Repartidor.",
     "desde|FECHA_HORA|S||",
     "hasta|FECHA_HORA|N||",
     "asignado_por|ENTERO|S|FK:usuario|"],
    notas=["Restricción: un vehículo no puede tener dos asignaciones solapadas; un repartidor tampoco."])

tabla(m, "zona_reparto", "Zonas de reparto, si se confirma que existen (PI-28).", "RF-44",
    ["codigo|TEXTO(20)|S|UK|",
     "nombre|TEXTO(80)|S||",
     "codigos_postales|TEXTO|N||Lista o rango de códigos postales."], prov=True)

tabla(m, "ruta", "Ruta de reparto de un día para un vehículo y repartidor.", "RF-44, RF-49",
    ["fecha|FECHA|S||",
     "vehiculo_id|ENTERO|S|FK:vehiculo|",
     "repartidor_id|ENTERO|S|FK:empleado|",
     "zona_reparto_id|ENTERO|N|FK:zona_reparto|",
     "estado|ENUM|S||planificada, en_curso, finalizada, cancelada.",
     "generada_automaticamente|BOOLEANO|S||",
     "criterio_optimizacion|ENUM|N||distancia, tiempo, coste (PI-29).",
     "distancia_estimada_km|DECIMAL(8,2)|N||",
     "duracion_estimada_min|ENTERO|N||",
     "inicio_real|FECHA_HORA|N||",
     "fin_real|FECHA_HORA|N||",
     "version|ENTERO|S||Se incrementa con cada cambio (RF-132)."])

tabla(m, "parada", "Paradas ordenadas de la ruta: entregas, recogidas de devolución, puntos de recogida y vuelta al almacén (RN-15).", "RF-44, RF-47, RF-132",
    ["ruta_id|ENTERO|S|FK:ruta|",
     "orden|ENTERO|S||",
     "tipo|ENUM|S||entrega, recogida, recogida_devolucion, punto_recogida, almacen.",
     "direccion_id|ENTERO|N|FK:direccion|",
     "punto_recogida_id|ENTERO|N|FK:punto_recogida|",
     "hora_estimada|FECHA_HORA|N||",
     "hora_real|FECHA_HORA|N||",
     "estado|ENUM|S||pendiente, completada, fallida, anulada.",
     "anadida_manualmente|BOOLEANO|S||",
     "fuera_de_ruta|BOOLEANO|S||Advertida pero permitida (RN-25, criterio en PI-108)."],
    notas=["Clave única: (ruta_id, orden). Las paradas restantes hasta un cliente alimentan el mapa (RF-135, RN-26, PI-109)."])

tabla(m, "parada_paquete", "Paquetes que se entregan o recogen en cada parada.", "RF-37, RF-44",
    ["parada_id|ENTERO|S|FK:parada|",
     "paquete_id|ENTERO|S|FK:paquete|",
     "accion|ENUM|S||entregar, recoger."],
    notas=["Clave única: (parada_id, paquete_id)."])

tabla(m, "cambio_ruta", "Cambios manuales de paradas por administración, con aviso y confirmación del repartidor.", "RF-132, RN-25",
    ["ruta_id|ENTERO|S|FK:ruta|",
     "parada_id|ENTERO|N|FK:parada|",
     "tipo|ENUM|S||alta, modificacion, anulacion, reordenacion.",
     "realizado_por|ENTERO|S|FK:usuario|",
     "fecha_hora|FECHA_HORA|S||",
     "advertencia_fuera_ruta|BOOLEANO|S||",
     "notificacion_id|ENTERO|N|FK:notificacion|Aviso al repartidor.",
     "confirmado_en|FECHA_HORA|N||Si no confirma: PI-107."])

tabla(m, "posicion_vehiculo", "Posiciones del vehículo. De momento simuladas (RF-48); preparada para GPS real (RF-40, PI-33).", "RF-40, RF-48, RF-135",
    ["vehiculo_id|ENTERO|S|FK:vehiculo|",
     "ruta_id|ENTERO|N|FK:ruta|",
     "fecha_hora|FECHA_HORA|S||Frecuencia por definir (PI-35).",
     "latitud|DECIMAL(9,6)|S||",
     "longitud|DECIMAL(9,6)|S||",
     "velocidad_kmh|DECIMAL(5,1)|N||",
     "origen|ENUM|S||simulacion, gps."],
    notas=["Sin columnas de modificación; solo inserción. Volumen alto: particionar por fecha y fijar retención (PI-40, PI-75)."])

tabla(m, "alerta_ruta", "Alertas de desviación o parada prolongada, sin avisos repetidos.", "RF-41, RN-14",
    ["ruta_id|ENTERO|S|FK:ruta|",
     "tipo|ENUM|S||desviacion, parada_prolongada, cambio_no_confirmado (PI-37).",
     "fecha_hora|FECHA_HORA|S||",
     "distancia_desvio_km|DECIMAL(8,2)|N||Umbral configurable (PI-36).",
     "estado|ENUM|S||abierta, vista, cerrada.",
     "destinatario_id|ENTERO|N|FK:usuario|Quién la recibe (PI-38).",
     "atendida_por|ENTERO|N|FK:usuario|",
     "clave_agrupacion|TEXTO(60)|N||Evita alertas repetidas del mismo episodio."])

# ---------------------------------------------------------------- 8
m = modulo("DOC", "Gestión documental",
    "Archivos (sobre todo Excel y Word) guardados por la aplicación, organizados en carpetas y propiedades, vinculados a clientes, pedidos, empleados y demás registros, con versiones y auditoría. Los ficheros se guardan fuera de la base de datos; aquí solo su referencia.",
    "RF-02, RF-102, RF-103, RF-106, RF-108, RF-138, RN-18, RN-24")

tabla(m, "carpeta", "Árbol de carpetas. Estructura y nombres pendientes (PI-91).", "RF-102",
    ["nombre|TEXTO(150)|S||",
     "carpeta_padre_id|ENTERO|N|FK:carpeta|Nulo en la raíz.",
     "departamento_id|ENTERO|N|FK:departamento|Departamento propietario, para permisos.",
     "estado|ENUM|S||activa, en_papelera (PI-93)."],
    notas=["Clave única: (carpeta_padre_id, nombre)."])

tabla(m, "documento", "Archivo gestionado. El contenido está en el almacenamiento de ficheros; aquí la ficha.", "RF-02, RF-102",
    ["nombre|TEXTO(255)|S||",
     "carpeta_id|ENTERO|N|FK:carpeta|",
     "departamento_id|ENTERO|N|FK:departamento|Departamento que lo genera (RN-24).",
     "tipo_mime|TEXTO(100)|S||Formatos admitidos (PI-96).",
     "tamano_bytes|ENTERO_LARGO|S||Tamaño máximo (PI-96).",
     "version_actual|ENTERO|S||",
     "sensible|BOOLEANO|S||Aplica permisos reforzados (RF-16).",
     "estado|ENUM|S||activo, en_papelera, eliminado (PI-93, RF-138).",
     "eliminado_por|ENTERO|N|FK:usuario|Borrado manual (RN-18).",
     "eliminado_en|FECHA_HORA|N||"])

tabla(m, "documento_version", "Cada versión subida del archivo.", "RF-106, RNF-08",
    ["documento_id|ENTERO|S|FK:documento|",
     "numero|ENTERO|S||",
     "ruta_almacenamiento|TEXTO(500)|S||Clave en el almacenamiento de ficheros.",
     "hash_sha256|TEXTO(64)|S||Integridad.",
     "tamano_bytes|ENTERO_LARGO|S||",
     "subido_por|ENTERO|S|FK:usuario|",
     "subido_en|FECHA_HORA|S||",
     "comentario|TEXTO|N||"],
    notas=["Clave única: (documento_id, numero)."])

tabla(m, "documento_propiedad", "Propiedades libres para clasificar y buscar (PI-91).", "RF-102, RF-103",
    ["documento_id|ENTERO|S|FK:documento|",
     "clave|TEXTO(60)|S||",
     "valor|TEXTO(255)|S||"])

tabla(m, "documento_vinculo", "Relación de un documento con cualquier registro de negocio: cliente, proveedor, empleado, pedido, albarán, factura, envío, devolución, reclamación, vehículo…", "RF-102, RF-103, RF-127",
    ["documento_id|ENTERO|S|FK:documento|",
     "entidad|TEXTO(40)|S||Nombre de la tabla vinculada.",
     "entidad_id|ENTERO|S||Identificador del registro vinculado."],
    notas=["Relación polimórfica: la base de datos no puede garantizar la clave ajena. Alternativa aceptable: una columna FK opcional por entidad. La subcontrata elige y lo justifica."])

tabla(m, "permiso_carpeta", "Permisos explícitos sobre carpetas o documentos además de los del rol (PI-67).", "RF-16, RF-108",
    ["carpeta_id|ENTERO|N|FK:carpeta|",
     "documento_id|ENTERO|N|FK:documento|",
     "rol_id|ENTERO|N|FK:rol|",
     "departamento_id|ENTERO|N|FK:departamento|",
     "usuario_id|ENTERO|N|FK:usuario|",
     "accion|ENUM|S||consultar, modificar, eliminar."], prov=True)

# ---------------------------------------------------------------- 9
m = modulo("MSG", "Correo corporativo, mensajería y notificaciones",
    "Cuentas de correo internas y externas con lista de contactos permitidos, filtros y antispam; mensajería interna; conversación cliente-repartidor; y notificaciones por evento. Si el correo se integra con un proveedor externo (PI-86), varias de estas tablas pasan a ser una copia o desaparecen.",
    "RF-55, RF-88, RF-93, RF-95, RF-96, RF-99, RF-100, RF-130, RF-131, RN-19, RN-20")

tabla(m, "cuenta_correo", "Buzones corporativos.", "RF-93, RF-95, RF-96",
    ["direccion|TEXTO(150)|S|UK|",
     "usuario_id|ENTERO|N|FK:usuario|Titular; nulo si es buzón de departamento.",
     "departamento_id|ENTERO|N|FK:departamento|",
     "ambito|ENUM|S||interna (solo dentro de amaSón, RN-19), externa (RN-20).",
     "estado|ENUM|S||activa, suspendida, baja.",
     "creada_por|ENTERO|S|FK:usuario|Quién crea cuentas (PI-87)."])

tabla(m, "contacto_confianza", "Direcciones externas a las que se permite escribir, además de clientes y proveedores dados de alta (RN-20).", "RF-96",
    ["email|TEXTO(150)|S|UK|",
     "nombre|TEXTO(150)|N||",
     "cliente_id|ENTERO|N|FK:cliente|",
     "proveedor_id|ENTERO|N|FK:proveedor|",
     "anadido_por|ENTERO|S|FK:usuario|Quién administra el círculo (PI-87).",
     "activo|BOOLEANO|S||"])

tabla(m, "correo_mensaje", "Correos enviados y recibidos.", "RF-93, RF-99",
    ["cuenta_correo_id|ENTERO|S|FK:cuenta_correo|",
     "sentido|ENUM|S||entrante, saliente.",
     "message_id|TEXTO(255)|N|UK|Identificador estándar del correo.",
     "hilo_id|TEXTO(255)|N||",
     "asunto|TEXTO(500)|N||",
     "cuerpo_ref|TEXTO(500)|S||Contenido en almacenamiento de ficheros.",
     "fecha_hora|FECHA_HORA|S||",
     "bandeja|ENUM|S||entrada, enviados, borradores, spam, papelera.",
     "puntuacion_spam|DECIMAL(5,2)|N||",
     "leido|BOOLEANO|S||"])

tabla(m, "correo_participante", "Remitente y destinatarios de cada correo.", "RF-93",
    ["correo_mensaje_id|ENTERO|S|FK:correo_mensaje|",
     "tipo|ENUM|S||de, para, cc, cco.",
     "email|TEXTO(150)|S||",
     "nombre|TEXTO(150)|N||"])

tabla(m, "correo_adjunto", "Adjuntos. Pueden guardarse como documento del gestor documental.", "RF-93",
    ["correo_mensaje_id|ENTERO|S|FK:correo_mensaje|",
     "nombre|TEXTO(255)|S||",
     "tamano_bytes|ENTERO_LARGO|S||Límites (PI-88).",
     "documento_id|ENTERO|N|FK:documento|"])

tabla(m, "regla_filtro", "Reglas de filtrado y antispam (PI-88).", "RF-99",
    ["cuenta_correo_id|ENTERO|N|FK:cuenta_correo|Nulo = regla global.",
     "nombre|TEXTO(100)|S||",
     "condicion|JSON|S||Remitente, asunto, dominio, tamaño…",
     "accion|ENUM|S||mover_spam, mover_bandeja, rechazar, marcar.",
     "prioridad|ENTERO|S||",
     "activa|BOOLEANO|S||"], prov=True)

tabla(m, "conversacion", "Hilo de mensajería interna, de administración con repartidor o de cliente con repartidor.", "RF-100, RF-130, RF-131",
    ["tipo|ENUM|S||directa, grupo, admin_repartidor, cliente_repartidor (PI-90, PI-106).",
     "titulo|TEXTO(150)|N||",
     "envio_id|ENTERO|N|FK:envio|Para cliente_repartidor.",
     "cerrada|BOOLEANO|S||"])

tabla(m, "conversacion_participante", "Quién participa en cada conversación.", "RF-100",
    ["conversacion_id|ENTERO|S|FK:conversacion|",
     "usuario_id|ENTERO|S|FK:usuario|",
     "desde|FECHA_HORA|S||",
     "ultima_lectura|FECHA_HORA|N||"],
    notas=["Clave única: (conversacion_id, usuario_id)."])

tabla(m, "mensaje", "Mensajes dentro de una conversación.", "RF-100, RF-131",
    ["conversacion_id|ENTERO|S|FK:conversacion|",
     "autor_id|ENTERO|S|FK:usuario|",
     "texto|TEXTO|S||",
     "fecha_hora|FECHA_HORA|S||",
     "documento_id|ENTERO|N|FK:documento|Adjunto, si se admiten (PI-90)."])

tabla(m, "notificacion", "Avisos al cliente, al repartidor o al personal por un evento: cambio de estado, cancelación en reparto, cambio de ruta, alerta…", "RF-88, RF-55, RF-130, RNF-12",
    ["evento|TEXTO(60)|S||estado_envio, cancelacion, cambio_ruta, alerta_ruta, stock_bajo…",
     "usuario_id|ENTERO|N|FK:usuario|Destinatario con cuenta.",
     "destino_externo|TEXTO(150)|N||Email o teléfono si no tiene cuenta.",
     "canal|ENUM|S||app, correo, mensajeria (canales por evento en PI-77).",
     "titulo|TEXTO(150)|S||",
     "cuerpo|TEXTO|N||",
     "entidad|TEXTO(40)|N||Registro relacionado.",
     "entidad_id|ENTERO|N||",
     "prioridad|ENUM|S||normal, critica.",
     "enviada_en|FECHA_HORA|N||",
     "leida_en|FECHA_HORA|N||",
     "confirmada_en|FECHA_HORA|N||Confirmación explícita (cancelaciones, cambios de ruta)."])

# ---------------------------------------------------------------- 10
m = modulo("CFG", "Configuración",
    "Parámetros que los requisitos piden configurables, sin tocar código.",
    "RF-24, RF-28, RF-41, RF-78, RF-117, RF-135, RN-14")

tabla(m, "parametro", "Parámetros del sistema en formato clave-valor.", "RF-28, RF-41, RN-14",
    ["clave|TEXTO(80)|S|UK|Ejemplos: entrega.dias_base, alerta.desvio_km (estimación 50 km, PI-36), alerta.min_parada, mapa.paradas_visibles (7, PI-109), devolucion.dias_plazo (3, PI-55), stock.aviso_destinatario.",
     "valor|TEXTO(500)|S||",
     "tipo|ENUM|S||entero, decimal, texto, booleano, json.",
     "modulo|TEXTO(40)|S||",
     "descripcion|TEXTO|N||"])
