"""Modelo de datos de amaSón v1.0 (borrador) sobre requisitos v0.4.

Convenciones del backend (PR #4, ADR-0002/0005/0006/0007): MariaDB 10.11, InnoDB, utf8mb4,
nombres ASCII en español, prefijo de módulo, importes en céntimos (BIGINT) con moneda ISO 4217,
fechas en UTC, FK entre módulos solo siguiendo el grafo de dependencias y con RESTRICT.
"""
from motor import modulo, tabla

# ============================================================================ módulos
modulo("nucleo", "Núcleo", [], "Servicios transversales: parámetros y auditoría. Ya existe nucleo_modulo (PR #4).")
modulo("ident", "Identidad y permisos", ["nucleo"], "Usuarios, departamentos, roles y permisos.")
modulo("docs", "Gestión documental", ["ident"], "Carpetas, documentos y versiones; ficheros en MinIO/S3.")
modulo("notif", "Notificaciones", ["ident"], "Avisos del propio ERP a usuarios y a destinos externos.")
modulo("terceros", "Clientes, proveedores y direcciones", ["ident", "docs"], "Terceros con los que trabaja amaSón y sus solicitudes de alta.")
modulo("rrhh", "Empleados", ["ident", "terceros", "docs"], "Ficha del empleado, horarios y ausencias (PI-101).")
modulo("correo", "Correo corporativo", ["ident", "docs", "terceros", "puntos"], "Correo interno y externo simulado (PI-86); también es la mensajería interna (RF-100).")
modulo("catalogo", "Catálogo", ["terceros"], "Artículos, impuestos y proveedores de cada artículo.")
modulo("almacen", "Almacén e inventario", ["catalogo", "terceros", "ident"], "Almacenes, ubicaciones, existencias y movimientos.")
modulo("pedidos", "Pedidos comerciales", ["terceros", "catalogo", "ident"], "Pedidos de venta y sus líneas.")
modulo("compras", "Compras a proveedor", ["catalogo", "terceros", "almacen", "pedidos", "docs", "ident"], "Pedidos y facturas de proveedor y sus pagos (PI-99, PI-101).")
modulo("puntos", "Puntos de recogida", ["terceros", "ident"], "Comercios colaboradores y sus horarios.")
modulo("envios", "Envíos y trazabilidad", ["pedidos", "terceros", "puntos", "almacen", "ident", "notif"], "Envíos, paquetes, trazabilidad, devoluciones, cancelaciones e incidencias.")
modulo("flota", "Flota", ["rrhh", "terceros", "docs", "ident"], "Vehículos, talleres, mantenimiento y asignación a repartidores.")
modulo("reparto", "Rutas y reparto", ["flota", "envios", "puntos", "terceros", "rrhh", "notif", "docs", "ident"], "Rutas, paradas, intentos y pruebas de entrega, posiciones, pausas, alertas y mensajes cliente-repartidor.")
modulo("marketplace", "Marketplace [PROPUESTA · RL2]", ["terceros", "catalogo", "ident"], "Productos propuestos por clientes y avisos recibidos de Logística (RF-142 a RF-146, ADR-0015).")
modulo("facturacion", "Facturación y cobros", ["pedidos", "envios", "terceros", "catalogo", "docs", "ident"], "Albaranes, facturas, cobros, reembolsos y reclamaciones.")

# ============================================================================ nucleo
tabla("nucleo", "nucleo_parametro", "Parámetros configurables sin tocar código (RN-14, RF-28, RF-41...).", "RN-14",
      ["clave VARCHAR(100) // Clave con prefijo de módulo: reparto.alerta_desvio_km.",
       "valor VARCHAR(1000) // Valor en texto.",
       "tipo ENUM('entero','decimal','texto','booleano','json') // Tipo del valor.",
       "descripcion VARCHAR(500)? // Para qué sirve."],
      pk=["clave"])

tabla("nucleo", "nucleo_auditoria", "Registro de auditoría de cambios y accesos. Solo inserción; se conserva 1 año (decisión D, PI-94 pendiente).", "RF-106, RNF-13",
      ["momento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo (UTC).",
       "usuario_id ID? // Quién; nulo en procesos automáticos. Sin FK: el registro sobrevive a cualquier borrado.",
       "modulo VARCHAR(64) // Módulo que registra.",
       "accion ENUM('acceso','consulta','alta','modificacion','baja','eliminacion','descarga','permiso','inicio_sesion','fallo_sesion') // Qué se hizo.",
       "entidad VARCHAR(64) // Tabla u objeto afectado.",
       "entidad_id VARCHAR(64)? // Identificador del registro afectado.",
       "departamento_id ID? // Departamento del dato afectado, si lo tiene; lo rellena el módulo que registra. Sin FK, como usuario_id (P-11).",
       "valores_antes JSON? // Estado anterior (modificaciones).",
       "valores_despues JSON? // Estado posterior.",
       "ip VARCHAR(45)? // Dirección de origen.",
       "resultado ENUM('ok','denegado','error') def='ok' // Resultado."],
      indices=["momento", "entidad, entidad_id", "usuario_id, momento", "departamento_id, momento"], solo_insercion=True)

tabla("nucleo", "nucleo_contenido_texto", "Textos que muestra la aplicación (títulos, menús, botones, etiquetas, ayudas, avisos), por clave e idioma. Se cambian sin tocar código (RF-139); alcance según PI-116.", "RF-139, RF-140, RN-27, RNF-16",
      ["clave VARCHAR(150) // Clave estable que usa el código: pantalla.elemento, p. ej. acceso.boton_entrar.",
       "idioma VARCHAR(10) def='es' // Código de idioma (BCP 47). En la primera versión solo 'es' (PI-113).",
       "pantalla VARCHAR(100) // Pantalla o funcionalidad donde aparece (acceso, correo.bandeja...); agrupa los contenidos en el gestor y en el manual.",
       "valor TEXT // Texto que se muestra. Puede llevar marcadores {nombre} que el código sustituye.",
       "formato ENUM('plano','markdown') def='plano' // Plano o con formato sencillo (negrita, enlaces, listas).",
       "longitud_max SMALLINT UNSIGNED? // Longitud máxima que admite la pantalla sin descuadrarse; nulo = sin límite.",
       "descripcion VARCHAR(500)? // Dónde aparece y para qué sirve; ayuda a quien lo edita.",
       "version INT UNSIGNED def=1 // Versión vigente; la anterior queda en nucleo_contenido_version (RNF-08)."],
      uniques=["clave, idioma"], indices=["pantalla, idioma"])

tabla("nucleo", "nucleo_contenido_imagen", "Imágenes que muestra la aplicación (logotipos, iconos, ilustraciones, fondos), guardadas en la propia base de datos por petición del Product Owner (RF-139). Distinto de los documentos de negocio, que van en MinIO (docs).", "RF-139, RF-140, RN-27",
      ["clave VARCHAR(150) // Clave estable que usa el código: pantalla.elemento, p. ej. comun.logotipo.",
       "idioma VARCHAR(10) def='es' // Idioma de la imagen si lleva texto; 'es' en la primera versión (PI-113).",
       "pantalla VARCHAR(100) // Pantalla o funcionalidad donde aparece.",
       "datos MEDIUMBLOB // Contenido binario de la imagen.",
       "tipo_mime ENUM('image/png','image/jpeg','image/webp','image/svg+xml') // Formato.",
       "tamano_bytes INT UNSIGNED // Tamaño; máximo según el parámetro contenidos.imagen_max_bytes.",
       "ancho SMALLINT UNSIGNED? // Ancho en píxeles (nulo en SVG).",
       "alto SMALLINT UNSIGNED? // Alto en píxeles (nulo en SVG).",
       "huella CHAR(64) // SHA-256 de datos: la aplicación la usa para guardar la imagen en caché y no descargarla de nuevo (RNF-03).",
       "texto_alternativo VARCHAR(255) // Descripción para lectores de pantalla y si la imagen no carga.",
       "descripcion VARCHAR(500)? // Dónde aparece y medidas recomendadas.",
       "version INT UNSIGNED def=1 // Versión vigente; la anterior queda en nucleo_contenido_version (RNF-08)."],
      uniques=["clave, idioma"], indices=["pantalla, idioma"], checks=["tamano_bytes > 0"])

tabla("nucleo", "nucleo_contenido_version", "Historial de cada texto e imagen: guarda la versión que se sustituye para poder consultarla y recuperarla (RF-140, RNF-08). Solo inserción.", "RF-140, RF-106, RNF-08",
      ["tipo ENUM('texto','imagen') // Qué clase de contenido.",
       "clave VARCHAR(150) // Clave del contenido.",
       "idioma VARCHAR(10) // Idioma.",
       "version INT UNSIGNED // Número de la versión guardada.",
       "valor TEXT? // Texto de esa versión (tipo texto).",
       "datos MEDIUMBLOB? // Imagen de esa versión (tipo imagen).",
       "tipo_mime VARCHAR(40)? // Formato de la imagen.",
       "huella CHAR(64)? // SHA-256 de la imagen.",
       "texto_alternativo VARCHAR(255)? // Texto alternativo de esa versión.",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo dejó de estar vigente (UTC).",
       "usuario_id ID? // Quién la sustituyó. Sin FK, como en nucleo_auditoria.",
       "motivo VARCHAR(255)? // Comentario opcional del cambio."],
      uniques=["tipo, clave, idioma, version"],
      checks=["(tipo = 'texto' AND valor IS NOT NULL) OR (tipo = 'imagen' AND datos IS NOT NULL)"],
      solo_insercion=True)

# ============================================================================ ident
tabla("ident", "ident_usuario", "Cuenta de acceso: empleado (cuenta corporativa), cliente registrado o comercio. Alta solo por administración, jefatura o superadministrador (PI-68).", "RF-11, RF-94, PI-68, PI-69",
      ["login VARCHAR(254) uk // Correo corporativo o correo del cliente/comercio.",
       "tipo ENUM('interno','cliente','comercio') // Clase de usuario.",
       "nombre_visible VARCHAR(150) // Nombre que se muestra.",
       "clave_hash VARCHAR(255)? // Hash de la contraseña (argon2). La restablece administración (PI-69).",
       "debe_cambiar_clave BOOL def=TRUE // Obliga a cambiarla en el próximo acceso.",
       "estado ENUM('activo','bloqueado','baja') def='activo' // Situación de la cuenta.",
       "intentos_fallidos SMALLINT UNSIGNED def=0 // Para bloqueo tras fallos.",
       "bloqueado_hasta FECHAHORA? // Fin del bloqueo temporal tras 5 fallos (ADR-0009).",
       "ultimo_acceso FECHAHORA? // Último inicio de sesión."])

tabla("ident", "ident_departamento", "Departamentos: compras, ventas, contabilidad, administración, logística, almacén...", "RF-14, RN-24",
      ["codigo CODIGO uk // COMP, VENT, CONT, ADM, LOG, ALM.",
       "nombre VARCHAR(100) // Nombre visible.",
       "jefe_usuario_id ID? fk=ident_usuario // Jefe del departamento: acceso transversal a documentos (RN-24)."],
      baja=True)

tabla("ident", "ident_rol", "Roles de §8 de requisitos; se pueden crear más.", "RF-11",
      ["codigo VARCHAR(40) uk // SUPERADMIN, ADMIN, JEFE_DEPTO, REPARTIDOR...",
       "nombre VARCHAR(100) // Nombre visible.",
       "descripcion VARCHAR(500)? // Responsabilidades.",
       "es_sistema BOOL def=FALSE // Predefinido; no se puede borrar."],
      baja=True)

tabla("ident", "ident_permiso", "Permisos con formato modulo.accion que declara cada módulo (ADR-0005).", "RF-14, RF-16",
      ["codigo VARCHAR(100) uk // pedidos.consultar, docs.eliminar...",
       "modulo VARCHAR(64) // Módulo que lo declara.",
       "descripcion VARCHAR(255)? // Qué permite.",
       "sensible BOOL def=FALSE // Afecta a datos sensibles (RR. HH., DNI, pagos)."])

tabla("ident", "ident_rol_permiso", "Permisos de cada rol, opcionalmente limitados a un departamento (matriz provisional §8; PI-67 parcial).", "RF-14, RN-17",
      ["rol_id ID fk=ident_rol:cascade // Rol.",
       "permiso_id ID fk=ident_permiso:cascade // Permiso.",
       "departamento_id ID? fk=ident_departamento:cascade // A quién se concede: titulares del rol en ese departamento; nulo = cualquiera.",
       "ambito ENUM('propio','todos') def='propio' // Sobre qué datos vale: los del departamento del rol o los de todos (RN-24, PI-68).",
       "departamento_clave ID gen=(COALESCE(departamento_id,0)) // Auxiliar para la unicidad con nulos.",
       "concedido_por ID? fk=ident_usuario // Concesión manual (RN-17)."],
      uniques=["rol_id, permiso_id, departamento_clave"], prov="PI-67")

tabla("ident", "ident_sesion", "Sesiones abiertas (ADR-0009). El token es opaco y solo se guarda su huella.", "RF-11, RNF-05",
      ["usuario_id ID fk=ident_usuario:cascade // Titular.",
       "tipo ENUM('web','aplicacion') // Origen de la sesión.",
       "token_hash CHAR(64) uk // SHA-256 del token; nunca en claro.",
       "token_anterior_hash CHAR(64)? // Detecta la reutilización al rotar el token de la app.",
       "creado_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Inicio (UTC).",
       "ultimo_uso_en FECHAHORA? // Último uso.",
       "expira_en FECHAHORA // Caducidad.",
       "revocada_en FECHAHORA? // Cierre o revocación.",
       "ip VARCHAR(45)? // Dirección de origen.",
       "agente VARCHAR(255)? // Navegador o aplicación.",
       "equipo_hash CHAR(64)? // SHA-256 del identificador al azar del equipo; nunca en claro (RF-151, RF-152)."],
      indices=["usuario_id, revocada_en", "expira_en"], auditoria=False)

tabla("ident", "ident_usuario_rol", "Roles de cada usuario, por departamento y con vigencia.", "RF-11, RF-14, RN-17",
      ["usuario_id ID fk=ident_usuario:cascade // Titular.",
       "rol_id ID fk=ident_rol // Rol.",
       "departamento_id ID? fk=ident_departamento // Ámbito.",
       "desde DATE def=(CURRENT_DATE) // Inicio de vigencia.",
       "hasta DATE? // Fin de vigencia; nulo si vigente.",
       "concedido_por ID? fk=ident_usuario // Quién lo concedió."],
      checks=["hasta IS NULL OR hasta >= desde"], indices=["usuario_id, rol_id"])

# ============================================================================ docs
tabla("docs", "docs_carpeta", "Árbol de carpetas por departamento (PI-91).", "RF-102",
      ["nombre VARCHAR(150) // Nombre.",
       "carpeta_padre_id ID? fk=docs_carpeta // Nulo en la raíz.",
       "padre_clave ID gen=(COALESCE(carpeta_padre_id,0)) // Auxiliar para la unicidad.",
       "departamento_id ID? fk=ident_departamento // Departamento propietario (permisos).",
       "zona ENUM('clientes','cliente','privada','publica','facturas')? // Carpeta de las zonas de clientes (RF-150): la raíz, la del cliente, sus partes privada y pública y la de sus facturas.",
       "cliente_id ID? // Ficha de cliente (terceros) de la zona; sin FK porque terceros depende de docs.",
       "estado ENUM('activa','papelera') def='activa' // Papelera 1 semana (PI-93).",
       "en_papelera_desde FECHAHORA? // Para purgar al cumplir el plazo."],
      uniques=["padre_clave, nombre", "cliente_id, zona"])

tabla("docs", "docs_documento", "Ficha del documento; el contenido está en MinIO/S3 (decisión D-08).", "RF-02, RF-102, RF-103",
      ["nombre VARCHAR(255) // Nombre visible.",
       "carpeta_id ID? fk=docs_carpeta // Carpeta.",
       "departamento_id ID? fk=ident_departamento // Departamento que lo genera (RN-24).",
       "tipo_mime VARCHAR(127) // Todos los formatos (PI-96).",
       "sensible BOOL def=FALSE // Permisos reforzados (RF-16).",
       "propiedades JSON? // Propiedades libres para buscar (PI-91).",
       "version_actual INT UNSIGNED def=1 // Última versión.",
       "estado ENUM('activo','papelera') def='activo' // Eliminar = papelera 7 días; luego se borra (PI-93).",
       "en_papelera_desde FECHAHORA? // Inicio del plazo de recuperación.",
       "eliminado_por ID? fk=ident_usuario // Quién lo envió a la papelera (RN-18)."],
      indices=["carpeta_id, nombre"],
      checks=["estado = 'activo' OR en_papelera_desde IS NOT NULL"])

tabla("docs", "docs_version", "Versiones de cada documento; nunca se pierden mientras exista el documento (RNF-08).", "RF-106, RNF-08",
      ["documento_id ID fk=docs_documento:cascade // Documento.",
       "numero INT UNSIGNED // 1, 2, 3...",
       "clave_objeto VARCHAR(500) uk // Clave del objeto en MinIO/S3.",
       "hash_sha256 CHAR(64) // Integridad del fichero.",
       "tamano_bytes BIGINT UNSIGNED // Tamaño.",
       "subido_por ID? fk=ident_usuario // Autor.",
       "comentario VARCHAR(500)? // Nota de la versión."],
      uniques=["documento_id, numero"])

tabla("docs", "docs_vinculo", "Vincula un documento con cualquier registro de negocio (cliente, pedido, factura, empleado...).", "RF-102, RF-103",
      ["documento_id ID fk=docs_documento:cascade // Documento.",
       "entidad VARCHAR(64) // Tabla vinculada (terceros_cliente...).",
       "entidad_id ID // Registro vinculado. Polimórfica: sin FK (docs no depende de los módulos de negocio)."],
      uniques=["documento_id, entidad, entidad_id"], indices=["entidad, entidad_id"],
      notas=["Relación polimórfica deliberada: si docs referenciara cada tabla de negocio dependería de todos los módulos y crearía ciclos. La integridad la garantiza el servicio del módulo que crea el vínculo."])

# ============================================================================ notif
tabla("notif", "notif_notificacion", "Avisos del propio ERP (PI-77): cambios de estado, cancelaciones en reparto, cambios de ruta, alertas, impagos...", "RF-55, RF-88, RF-130, RNF-12",
      ["usuario_id ID? fk=ident_usuario // Destinatario con cuenta.",
       "destino_externo EMAIL? // Correo de quien no tiene cuenta (cliente no registrado).",
       "canal ENUM('app','correo') def='app' // Por dónde se entrega.",
       "evento VARCHAR(64) // envios.estado_cambiado, reparto.cambio_ruta...",
       "prioridad ENUM('normal','critica') def='normal' // Las críticas van en tiempo real (RNF-12).",
       "titulo VARCHAR(200) // Resumen.",
       "cuerpo TEXT? // Detalle.",
       "entidad VARCHAR(64)? // Registro relacionado.",
       "entidad_id ID? // Su identificador.",
       "requiere_confirmacion BOOL def=FALSE // Cancelaciones y cambios de ruta (PI-107).",
       "enviada_en FECHAHORA? // Entrega.",
       "leida_en FECHAHORA? // Lectura.",
       "confirmada_en FECHAHORA? // Confirmación explícita."],
      checks=["usuario_id IS NOT NULL OR destino_externo IS NOT NULL"],
      indices=["usuario_id, leida_en", "entidad, entidad_id"])

tabla("notif", "notif_correo", "Cola de envío por correo real de los avisos a clientes dados de alta: confirmación de compra con su factura y cambios de estado del envío. Sale por la cuenta de Gmail del correo con el exterior y se reintenta hasta que sale (RNF-08). Ampliación de PI-86 y RN-20 decidida por el Product Owner el 17 dic 2026.", "PI-86, PI-65, RN-20, RF-135, RNF-08",
      ["notificacion_id ID uk fk=notif_notificacion:cascade // Aviso que se envía también por correo.",
       "destino EMAIL // Dirección del cliente (su nombre de acceso) al encolarlo.",
       "adjunto_nombre VARCHAR(200)? // Nombre del fichero adjunto (la factura en PDF).",
       "adjunto_tipo VARCHAR(100)? // Tipo MIME del adjunto.",
       "adjunto MEDIUMBLOB? // Contenido del adjunto, tal como se envió.",
       "estado ENUM('pendiente','enviado','error') def='pendiente' // Situación.",
       "intentos SMALLINT def=0 // Intentos hechos.",
       "proximo_intento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo se vuelve a intentar.",
       "ultimo_error VARCHAR(500)? // Respuesta del servidor SMTP en el último fallo.",
       "enviado_en FECHAHORA? // Cuándo lo aceptó el servidor SMTP."],
      checks=["(adjunto IS NULL) = (adjunto_nombre IS NULL)"],
      indices=["estado, proximo_intento"])

# ============================================================================ terceros
tabla("terceros", "terceros_direccion", "Direcciones postales reutilizables.", "RF-03, RF-20",
      ["linea1 VARCHAR(150) // Calle y número.",
       "linea2 VARCHAR(150)? // Piso, puerta...",
       "codigo_postal VARCHAR(10) // 5 dígitos en España (PI-97).",
       "localidad VARCHAR(100) // Localidad.",
       "provincia VARCHAR(100) // Provincia.",
       "pais CHAR(2) def='ES' // ISO 3166-1.",
       "latitud COORD? // Para rutas y mapa.",
       "longitud COORD?"],
      checks=["pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$'"])

tabla("terceros", "terceros_solicitud", "Cola única de solicitudes de colaboración: el correo de un remitente no registrado (formulario público «Escribir a amaSón», PI-86) y las solicitudes de alta de clientes, proveedores y comercios. Las resuelve administración, jefatura o superadministrador.", "RF-98, RF-61, RF-17, RN-13, RN-20, RN-21, PI-41, PI-42, PI-89",
      ["origen ENUM('correo','alta') def='correo' // Correo de un no registrado o solicitud de alta directa.",
       "tipo ENUM('cliente','proveedor','punto_recogida')? // Qué se concede; se fija al clasificar o resolver.",
       "nombre VARCHAR(150) // Nombre o razón social del remitente.",
       "documento_fiscal VARCHAR(15)? // DNI, NIE o CIF.",
       "cuenta_clave_hash VARCHAR(255)? // Hash Argon2id de la contraseña elegida al pedir el alta como cliente; se borra al resolver (PI-68).",
       "email EMAIL // Correo del remitente.",
       "telefono TEL? // Contacto.",
       "destinatario_usuario_id ID? fk=ident_usuario // Trabajador al que escribió.",
       "destinatario_email EMAIL? // Buzón al que escribió.",
       "asunto VARCHAR(255)? // Asunto del correo recibido.",
       "texto TEXT? // Texto del correo recibido.",
       "direccion_id ID? fk=terceros_direccion // Obligatoria para puntos de recogida.",
       "datos JSON? // Resto de datos aportados, p. ej. reseñas del comercio (PI-41).",
       "estado ENUM('pendiente','aprobada','rechazada') def='pendiente' // Situación.",
       "pendiente_clave VARCHAR(254)? gen=(IF(estado = 'pendiente', email, NULL)) // Auxiliar: una sola solicitud pendiente por remitente (RF-98).",
       "motivo_resolucion VARCHAR(500)? // Criterio aplicado (PI-42).",
       "revisada_por ID? fk=ident_usuario // Revisor.",
       "revisada_en FECHAHORA? // Fecha de revisión."],
      uniques=["pendiente_clave"],
      checks=["tipo <> 'punto_recogida' OR direccion_id IS NOT NULL",
              "estado <> 'aprobada' OR tipo IS NOT NULL",
              "estado = 'pendiente' OR revisada_en IS NOT NULL"],
      indices=["estado, tipo"])

tabla("terceros", "terceros_solicitud_mensaje", "Conversación dentro de una solicitud: quien la resuelve puede responder al solicitante (RF-98, PI-89). El aviso del resultado sale por notif_notificacion con destino externo.", "RF-98, PI-89",
      ["solicitud_id ID fk=terceros_solicitud:cascade // Solicitud.",
       "autor ENUM('solicitante','amason') // Quién escribe.",
       "autor_usuario_id ID? fk=ident_usuario // Trabajador que responde.",
       "texto TEXT // Mensaje.",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo (UTC)."],
      checks=["autor = 'solicitante' OR autor_usuario_id IS NOT NULL"],
      indices=["solicitud_id, momento"], solo_insercion=True)

tabla("terceros", "terceros_cliente", "Ficha del cliente (PI-02, PI-97).", "RF-03, RF-86, PI-02, PI-97, PI-103",
      ["codigo CODIGO uk // CLI-000123 (PI-97).",
       "tipo ENUM('particular','empresa') // Clase de cliente.",
       "nombre VARCHAR(150) // Nombre o razón social.",
       "apellidos VARCHAR(150)? // Solo particulares.",
       "documento_fiscal VARCHAR(15) uk // DNI, NIE o CIF, sin duplicados (PI-97).",
       "email EMAIL uk // Sin duplicados (PI-97).",
       "telefono TEL // 9 dígitos o con prefijo internacional.",
       "foto_documento_id ID? fk=docs_documento // Foto de perfil (PI-02).",
       "usuario_id ID? uk fk=ident_usuario // Cuenta, si está registrado.",
       "solicitud_id ID? fk=terceros_solicitud // Solicitud de la que procede (RF-98).",
       "es_comercial BOOL def=TRUE // Compra en la distribución.",
       "es_logistico BOOL def=FALSE // Contrata envíos.",
       "periodo_facturacion ENUM('por_envio','mensual','bimestral','trimestral') def='por_envio' // Máximo 3 meses (RN-23, PI-103).",
       "vencimiento_dias SMALLINT UNSIGNED def=30 // Días desde la factura (PI-103).",
       "modalidad_pago ENUM('efectivo','tarjeta','plazos','acumulado') def='tarjeta' // Modalidad habitual (RF-124).",
       "dia_cobro TINYINT UNSIGNED? // Para cobro acumulado (RN-12).",
       "acumulado_autorizado_por ID? fk=ident_usuario // Quién autorizó el cobro acumulado (PI-63, PI-64).",
       "codigo_origen VARCHAR(40)? // Identificador en el sistema antiguo (RF-06)."],
      baja=True,
      checks=["modalidad_pago <> 'acumulado' OR (dia_cobro BETWEEN 1 AND 31 AND acumulado_autorizado_por IS NOT NULL)",
              "tipo = 'particular' OR apellidos IS NULL"])

tabla("terceros", "terceros_cliente_direccion", "Direcciones de cada cliente.", "RF-03",
      ["cliente_id ID fk=terceros_cliente:cascade // Cliente.",
       "direccion_id ID fk=terceros_direccion // Dirección.",
       "tipo ENUM('facturacion','envio','recogida') // Uso.",
       "predeterminada BOOL def=FALSE // Predeterminada para ese uso.",
       "predeterminada_clave ID? gen=(IF(predeterminada, cliente_id, NULL)) // Auxiliar: una predeterminada por tipo."],
      uniques=["cliente_id, direccion_id, tipo", "predeterminada_clave, tipo"], auditoria=False)

tabla("terceros", "terceros_proveedor", "Ficha del proveedor (dropshipping).", "RF-112, PI-97, PI-99",
      ["codigo CODIGO uk // PRV-000045 (PI-97).",
       "razon_social VARCHAR(150) // Nombre.",
       "documento_fiscal VARCHAR(15) uk // CIF.",
       "email EMAIL uk // Contacto.",
       "telefono TEL // Contacto.",
       "direccion_id ID fk=terceros_direccion // Domicilio.",
       "condiciones TEXT? // Condiciones comerciales.",
       "solicitud_id ID? fk=terceros_solicitud // Solicitud de la que procede.",
       "codigo_origen VARCHAR(40)? // Migración (RF-06)."],
      baja=True)

tabla("terceros", "terceros_contacto", "Personas de contacto de clientes y proveedores.", "RF-03, RF-112",
      ["cliente_id ID? fk=terceros_cliente:cascade // De un cliente...",
       "proveedor_id ID? fk=terceros_proveedor:cascade // ...o de un proveedor.",
       "nombre VARCHAR(150) // Nombre.",
       "cargo VARCHAR(80)?",
       "email EMAIL?",
       "telefono TEL?"],
      checks=["(cliente_id IS NULL) <> (proveedor_id IS NULL)"])

# ============================================================================ rrhh
tabla("rrhh", "rrhh_empleado", "Ficha del trabajador (PI-03: como la de cliente más sector y estado). Datos sensibles.", "RF-04, RF-118, PI-03, PI-97, PI-101",
      ["codigo CODIGO uk // EMP-000012 (PI-97).",
       "nombre VARCHAR(100) // Nombre.",
       "apellidos VARCHAR(150) // Apellidos.",
       "documento_identidad VARCHAR(15) uk // DNI o NIE. Acceso restringido (RF-16).",
       "email_corporativo EMAIL uk // Cuenta corporativa.",
       "telefono TEL // Contacto.",
       "direccion_id ID fk=terceros_direccion // Domicilio.",
       "foto_documento_id ID? fk=docs_documento // Foto.",
       "departamento_id ID fk=ident_departamento // Departamento.",
       "sector VARCHAR(80)? // Sector dentro del departamento (PI-03).",
       "puesto VARCHAR(80)? // Puesto.",
       "es_repartidor BOOL def=FALSE // Puede conducir rutas.",
       "permiso_conducir VARCHAR(20)? // Para repartidores (RN-01).",
       "usuario_id ID? uk fk=ident_usuario // Su cuenta.",
       "codigo_origen VARCHAR(40)? // Migración (RF-06)."],
      baja=True, checks=["es_repartidor = FALSE OR permiso_conducir IS NOT NULL"],
      notas=["Contratos y nóminas se guardan como documentos vinculados (PI-101), sin tablas propias."])

tabla("rrhh", "rrhh_horario", "Horario semanal del empleado (calendario sencillo, PI-101).", "RF-118",
      ["empleado_id ID fk=rrhh_empleado:cascade // Empleado.",
       "dia_semana TINYINT UNSIGNED // 1 = lunes ... 7 = domingo.",
       "hora_inicio TIME // Entrada.",
       "hora_fin TIME // Salida.",
       "vigente_desde DATE // Desde cuándo.",
       "vigente_hasta DATE? // Hasta cuándo."],
      checks=["dia_semana BETWEEN 1 AND 7", "hora_fin > hora_inicio"],
      uniques=["empleado_id, dia_semana, hora_inicio, vigente_desde"])

tabla("rrhh", "rrhh_ausencia", "Vacaciones, permisos y bajas (PI-101).", "RF-118",
      ["empleado_id ID fk=rrhh_empleado:cascade // Empleado.",
       "tipo ENUM('vacaciones','permiso','baja_medica','otro') // Clase.",
       "desde DATE // Inicio.",
       "hasta DATE // Fin.",
       "estado ENUM('solicitada','aprobada','rechazada') def='solicitada' // Situación.",
       "aprobada_por ID? fk=ident_usuario // Responsable."],
      checks=["hasta >= desde"], indices=["empleado_id, desde"])

tabla("rrhh", "rrhh_documento", "Contratos y nóminas del empleado archivados como documentos, sin cálculo de nóminas (PI-101). Añadida el 16 dic 2026.", "RF-118, PI-101",
      ["empleado_id ID fk=rrhh_empleado // Empleado.",
       "documento_id ID uk fk=docs_documento // Fichero en la gestión documental (RNF-08).",
       "tipo ENUM('contrato','nomina','otro') // Clase de documento.",
       "periodo CHAR(7)? // AAAA-MM de la nómina.",
       "descripcion VARCHAR(255)? // Nota breve."],
      checks=["periodo IS NULL OR periodo REGEXP '^[0-9]{4}-(0[1-9]|1[0-2])$'"], indices=["empleado_id, tipo"])

# ============================================================================ correo
tabla("correo", "correo_buzon", "Buzones corporativos de cada trabajador o departamento. Todos escriben a trabajadores y a colaboradores validados (correo_v_colaborador); el correo de no registrados no se entrega: entra como solicitud (terceros_solicitud) (RF-95, RF-96, RN-19, RN-20).", "RF-93, RF-95, RF-96, PI-07, PI-87",
      ["direccion EMAIL uk // Dirección del buzón.",
       "usuario_id ID? fk=ident_usuario // Titular...",
       "departamento_id ID? fk=ident_departamento // ...o departamento.",
       "estado ENUM('activo','suspendido','baja') def='activo' // Situación.",
       "siguiente_uid INT UNSIGNED def=1 // [PROPUESTA] Próximo UID IMAP del buzón (RNF-17)."],
      checks=["(usuario_id IS NULL) <> (departamento_id IS NULL)"])

tabla("correo", "correo_contacto_confianza", "Círculo de confianza: direcciones externas a las que se puede escribir, además de los colaboradores de alta (RF-96, RN-20).", "RF-96",
      ["email EMAIL uk // Dirección autorizada.",
       "nombre VARCHAR(150)?",
       "cliente_id ID? fk=terceros_cliente // Si corresponde a un cliente.",
       "proveedor_id ID? fk=terceros_proveedor // Si corresponde a un proveedor.",
       "activo BOOL def=TRUE"])

tabla("correo", "correo_mensaje", "Copia de un correo en un buzón (simulado, PI-86). Un mismo correo genera una fila por buzón.", "RF-93, RF-99, RF-100",
      ["buzon_id ID fk=correo_buzon // Buzón.",
       "sentido ENUM('entrante','saliente') // Dirección.",
       "message_id VARCHAR(255) // Identificador estándar del correo.",
       "hilo_id VARCHAR(255)? // Conversación.",
       "asunto VARCHAR(998) def='' // Asunto.",
       "cuerpo MEDIUMTEXT // Contenido.",
       "momento FECHAHORA // Envío o recepción.",
       "carpeta ENUM('entrada','enviados','borradores','spam','papelera','archivo') // Carpeta (PI-88).",
       "puntuacion_spam PCT? // Filtro (RF-99).",
       "leido BOOL def=FALSE",
       "destacado BOOL def=FALSE",
       "uid_imap INT UNSIGNED? // [PROPUESTA] UID para IMAP; cambia al moverlo de carpeta (RNF-17).",
       "carpeta_anterior ENUM('entrada','enviados','borradores','spam','archivo')? // [PROPUESTA] Carpeta que ocupaba antes de ir a la papelera, para restaurarlo (QA-51)."],
      uniques=["buzon_id, message_id"], indices=["buzon_id, carpeta, momento", "hilo_id"])

tabla("correo", "correo_participante", "Remitente y destinatarios de cada correo.", "RF-93",
      ["mensaje_id ID fk=correo_mensaje:cascade // Correo.",
       "tipo ENUM('de','para','cc','cco') // Papel.",
       "email EMAIL // Dirección.",
       "nombre VARCHAR(150)?"],
      indices=["email"], auditoria=False)

tabla("correo", "correo_adjunto", "Adjuntos, guardados en la gestión documental.", "RF-93",
      ["mensaje_id ID fk=correo_mensaje:cascade // Correo.",
       "documento_id ID fk=docs_documento // Fichero."],
      uniques=["mensaje_id, documento_id"], auditoria=False)

tabla("correo", "correo_salida", "Cola de envío por SMTP de los correos a direcciones de fuera (colaboradores validados y contactos de confianza): se reintenta hasta que sale, para no perder ninguno (RNF-08). [PROPUESTA] No estaba en el modelo: el envío real lo pidió el usuario el 14 dic 2026.", "RF-96, RNF-08",
      ["mensaje_id ID uk fk=correo_mensaje:cascade // Copia en «enviados» del remitente.",
       "destinatarios JSON // Direcciones de fuera a las que se envía.",
       "estado ENUM('pendiente','enviado','error') def='pendiente' // Situación.",
       "intentos SMALLINT def=0 // Intentos hechos.",
       "proximo_intento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo se vuelve a intentar.",
       "ultimo_error VARCHAR(500)? // Respuesta del servidor SMTP en el último fallo.",
       "enviado_en FECHAHORA? // Cuándo lo aceptó el servidor SMTP."],
      indices=["estado, proximo_intento"])

tabla("correo", "correo_entrega", "Cola de entrega por SMTP del correo entre trabajadores enviado desde la aplicación: el servidor SMTP propio deja la copia en cada buzón; se reintenta hasta entregarlo (RNF-17, RNF-08). Decisión del Product Owner del 16 dic 2026.", "RF-95, RF-100, RNF-17, RNF-08",
      ["mensaje_id ID uk fk=correo_mensaje:cascade // Copia en «enviados» del remitente.",
       "destinatarios JSON // Direcciones de dentro (trabajadores y buzones de departamento) a las que se entrega.",
       "estado ENUM('pendiente','entregado','error') def='pendiente' // Situación.",
       "intentos SMALLINT def=0 // Intentos hechos.",
       "proximo_intento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo se vuelve a intentar.",
       "ultimo_error VARCHAR(500)? // Respuesta del servidor SMTP en el último fallo.",
       "entregado_en FECHAHORA? // Cuándo lo entregó el servidor SMTP propio."],
      indices=["estado, proximo_intento"])

tabla("correo", "correo_regla", "Reglas de filtrado y antispam al estilo Gmail (PI-88): globales o de un buzón.", "RF-99",
      ["buzon_id ID? fk=correo_buzon:cascade // Nulo = regla global.",
       "nombre VARCHAR(100)",
       "condicion JSON // Remitente, dominio, asunto, palabras...",
       "accion ENUM('a_spam','permitir','a_carpeta','marcar_leido','bloquear') // Qué hace.",
       "prioridad SMALLINT def=100 // Orden de aplicación.",
       "activa BOOL def=TRUE"])

# ============================================================================ catalogo
tabla("catalogo", "catalogo_tipo_impuesto", "Tipos de IVA: 21, 10, 4 % o exento (PI-104).", "RF-18, RF-126",
      ["codigo CODIGO uk // IVA21, IVA10, IVA4, EXENTO.",
       "nombre VARCHAR(60)",
       "porcentaje PCT // 21.00",
       "vigente_desde DATE",
       "vigente_hasta DATE?"],
      checks=["porcentaje >= 0"])

tabla("catalogo", "catalogo_articulo", "Ficha del artículo (PI-04, PI-97).", "RF-05, RF-113, RF-114, RF-117",
      ["codigo CODIGO uk // ART-000123 o SKU (PI-97).",
       "ean VARCHAR(14)? uk // Código de barras.",
       "nombre VARCHAR(150)",
       "descripcion TEXT?",
       "fabricante VARCHAR(100)? // PI-04.",
       "precio_venta_cent CENT // Precio actual sin IVA. Sus cambios quedan en nucleo_auditoria.",
       "moneda MONEDA // ADR-0007.",
       "tipo_impuesto_id ID fk=catalogo_tipo_impuesto",
       "peso_g INT UNSIGNED? // Tamaño y peso (PI-04), para tarifa y vehículo (RN-01).",
       "largo_mm INT UNSIGNED?",
       "ancho_mm INT UNSIGNED?",
       "alto_mm INT UNSIGNED?",
       "gestiona_stock BOOL def=TRUE // amaSón puede comprar stock propio (PI-16).",
       "stock_minimo INT UNSIGNED? // Umbral de aviso; si es nulo se usa el parámetro (50 por defecto, PI-100).",
       "origen_stock ENUM('almacen_propio','vendedor') def='almacen_propio' // De dónde sale la mercancía al venderla en el Marketplace (HU-21) [PROVISIONAL · PI-120].",
       "codigo_origen VARCHAR(40)? // Migración (RF-06)."],
      baja=True, checks=["precio_venta_cent >= 0"])

tabla("catalogo", "catalogo_articulo_proveedor", "Qué proveedores sirven cada artículo; uno es el preferente (PI-99).", "RF-113, PI-99",
      ["articulo_id ID fk=catalogo_articulo:cascade",
       "proveedor_id ID fk=terceros_proveedor",
       "referencia_proveedor VARCHAR(60)?",
       "precio_compra_cent CENT // Precio de compra sin IVA.",
       "moneda MONEDA",
       "plazo_entrega_dias SMALLINT UNSIGNED?",
       "preferente BOOL def=FALSE // Proveedor al que se compra automáticamente.",
       "preferente_clave ID? gen=(IF(preferente, articulo_id, NULL)) // Auxiliar: un preferente por artículo."],
      uniques=["articulo_id, proveedor_id", "preferente_clave"], checks=["precio_compra_cent >= 0"])

# ============================================================================ almacen
tabla("almacen", "almacen_almacen", "Almacenes; hoy uno, que es el centro logístico.", "RF-30",
      ["codigo CODIGO uk",
       "nombre VARCHAR(100)",
       "direccion_id ID fk=terceros_direccion"],
      baja=True)

tabla("almacen", "almacen_ubicacion", "Zonas y huecos del almacén (PI-17, PI-18: dentro de lo posible).", "RF-30",
      ["almacen_id ID fk=almacen_almacen:cascade",
       "codigo VARCHAR(30) // Pasillo-estante-hueco.",
       "tipo ENUM('articulos','paquetes','devoluciones','cancelados','muelle') // Uso.",
       "capacidad INT UNSIGNED? // Unidades o bultos."],
      uniques=["almacen_id, codigo"])

tabla("almacen", "almacen_existencia", "Existencias por artículo y almacén. Caché de los movimientos: solo la actualiza el servicio al registrar un movimiento.", "RF-31, RF-114, PI-100",
      ["articulo_id ID fk=catalogo_articulo",
       "almacen_id ID fk=almacen_almacen",
       "cantidad INT UNSIGNED def=0 // Entera y >= 0 (PI-97).",
       "cantidad_reservada INT UNSIGNED def=0 // Comprometida en pedidos no servidos."],
      pk=["articulo_id", "almacen_id"], auditoria=False,
      notas=["cantidad es derivable de almacen_movimiento; se materializa por rendimiento y se mantiene en la misma transacción. cantidad_reservada no es derivable de movimientos: sale de los pedidos pendientes."])

tabla("almacen", "almacen_movimiento", "Entradas, salidas y ajustes (PI-19, PI-22). Solo inserción.", "RF-31, RF-32",
      ["articulo_id ID fk=catalogo_articulo",
       "almacen_id ID fk=almacen_almacen",
       "ubicacion_id ID? fk=almacen_ubicacion",
       "tipo ENUM('entrada','salida','ajuste','devolucion','inventario','merma')",
       "cantidad INT // Con signo; nunca 0.",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "origen_tipo ENUM('compra','albaran','devolucion','inventario','manual','pedido') // Documento que lo origina; 'pedido' al servir un pedido con reserva.",
       "origen_id ID? // Línea de compra, línea de albarán o devolución. Sin FK: almacen no depende de compras, facturación ni envíos.",
       "usuario_id ID? fk=ident_usuario // Quién lo registró.",
       "observaciones VARCHAR(255)?"],
      checks=["cantidad <> 0", "origen_tipo IN ('inventario','manual') OR origen_id IS NOT NULL"],
      indices=["articulo_id, momento", "origen_tipo, origen_id"], solo_insercion=True)

tabla("almacen", "almacen_alerta_stock", "Avisos de existencias bajas a los departamentos correspondientes (RF-117, PI-100).", "RF-117",
      ["articulo_id ID fk=catalogo_articulo",
       "almacen_id ID fk=almacen_almacen",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "cantidad INT // Existencias al saltar.",
       "estado ENUM('abierta','atendida') def='abierta'",
       "abierta_clave ID? gen=(IF(estado = 'abierta', articulo_id, NULL)) // Auxiliar: una alerta abierta por artículo y almacén.",
       "atendida_por ID? fk=ident_usuario",
       "atendida_en FECHAHORA?"],
      uniques=["abierta_clave, almacen_id"])

# ============================================================================ pedidos
tabla("pedidos", "pedidos_pedido", "Pedido comercial (de venta). No es un envío ni una factura (RF-18, RN-22). Teléfono y correo se registran igual que los del portal (PI-10).", "RF-18, RF-74, PI-10, PI-12, PI-102",
      ["codigo CODIGO uk // PED-2026-000123.",
       "cliente_id ID fk=terceros_cliente",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3) // Fecha del pedido.",
       "canal ENUM('portal','telefono','correo','otro','marketplace') // PI-10; marketplace: compra en el escaparate (RF-143) [PROPUESTA · RL2].",
       "estado ENUM('en_preparacion','preparado','enviado','en_reparto','recibido','problema','cancelado') def='en_preparacion' // PI-12 más cancelado (RF-74).",
       "servicio ENUM('pendiente','parcial','completo') def='pendiente' // Entregas parciales (PI-102).",
       "direccion_entrega_id ID? fk=terceros_direccion",
       "moneda MONEDA // Moneda de todas sus líneas.",
       "observaciones VARCHAR(1000)?"],
      indices=["cliente_id, momento", "estado"],
      notas=["Sin totales: se calculan desde las líneas (evita dependencias transitivas). La factura sí guarda totales porque es un documento fiscal fijo."])

tabla("pedidos", "pedidos_linea", "Líneas del pedido: uno o varios artículos (RN-22).", "RF-18",
      ["pedido_id ID fk=pedidos_pedido:cascade",
       "linea SMALLINT UNSIGNED // Número de línea.",
       "articulo_id ID fk=catalogo_articulo",
       "cantidad INT UNSIGNED",
       "precio_unitario_cent CENT // Copia del precio al pedir.",
       "descuento_pct PCT def=0",
       "tipo_impuesto_id ID fk=catalogo_tipo_impuesto",
       "porcentaje_impuesto PCT // Copia del porcentaje al pedir."],
      uniques=["pedido_id, linea"], checks=["cantidad > 0", "precio_unitario_cent >= 0", "descuento_pct BETWEEN 0 AND 100"])

# ============================================================================ compras
tabla("compras", "compras_pedido", "Pedido a proveedor. Se genera solo al confirmar un pedido sin stock propio (PI-99) o a mano para comprar stock (PI-16).", "RF-113, PI-16, PI-99",
      ["codigo CODIGO uk",
       "proveedor_id ID fk=terceros_proveedor",
       "pedido_venta_id ID? fk=pedidos_pedido // Pedido de cliente que lo origina.",
       "almacen_destino_id ID fk=almacen_almacen // El proveedor envía al centro logístico (PI-99).",
       "fecha DATE",
       "estado ENUM('borrador','enviado','confirmado','recibido_parcial','recibido','cancelado') def='borrador'",
       "moneda MONEDA"])

tabla("compras", "compras_linea", "Líneas del pedido a proveedor.", "RF-113",
      ["pedido_id ID fk=compras_pedido:cascade",
       "linea SMALLINT UNSIGNED",
       "articulo_id ID fk=catalogo_articulo",
       "cantidad INT UNSIGNED",
       "precio_unitario_cent CENT",
       "porcentaje_impuesto PCT",
       "cantidad_recibida INT UNSIGNED def=0"],
      uniques=["pedido_id, linea"], checks=["cantidad > 0", "cantidad_recibida <= cantidad"])

tabla("compras", "compras_factura", "Factura recibida del proveedor (PI-99, PI-101).", "RF-126, PI-101",
      ["proveedor_id ID fk=terceros_proveedor",
       "numero_proveedor VARCHAR(40) // Número que pone el proveedor.",
       "pedido_id ID? fk=compras_pedido // Pedido que factura.",
       "fecha DATE",
       "vencimiento DATE?",
       "moneda MONEDA",
       "total_cent CENT // Total con IVA, tal como figura en la factura.",
       "documento_id ID? fk=docs_documento // PDF recibido."],
      uniques=["proveedor_id, numero_proveedor"])

tabla("compras", "compras_factura_impuesto", "Desglose de IVA soportado por tipo, para el resumen trimestral (PI-101).", "RF-126",
      ["factura_id ID fk=compras_factura:cascade",
       "porcentaje PCT",
       "base_cent CENT",
       "cuota_cent CENT"],
      uniques=["factura_id, porcentaje"], auditoria=False)

tabla("compras", "compras_pago", "Pagos a proveedores (PI-101).", "RF-126",
      ["factura_id ID fk=compras_factura",
       "fecha DATE",
       "importe_cent CENT",
       "moneda MONEDA",
       "metodo ENUM('transferencia','tarjeta','efectivo','domiciliacion')",
       "referencia VARCHAR(80)?"],
      checks=["importe_cent > 0"])

# ============================================================================ puntos
tabla("puntos", "puntos_punto", "Comercio colaborador que actúa como punto de recogida (RN-13).", "RF-58, RF-63, RF-64, PI-41, PI-43, PI-45, PI-47",
      ["codigo CODIGO uk",
       "nombre_comercio VARCHAR(150)",
       "documento_fiscal VARCHAR(15) uk // CIF (PI-41).",
       "persona_contacto VARCHAR(150)?",
       "email EMAIL",
       "telefono TEL?",
       "direccion_id ID fk=terceros_direccion",
       "solicitud_id ID uk fk=terceros_solicitud // Solo se crea desde una solicitud aprobada (RN-13).",
       "usuario_id ID? uk fk=ident_usuario // Cuenta del comercio.",
       "capacidad_maxima INT UNSIGNED // Paquetes a la vez (PI-43).",
       "dias_custodia TINYINT UNSIGNED def=3 // Luego vuelve al almacén (PI-45, PI-46).",
       "comision_cent CENT def=0 // Por paquete (PI-47).",
       "moneda MONEDA",
       "activo BOOL def=TRUE // Activar y desactivar (RF-58)."],
      baja=True)

tabla("puntos", "puntos_horario", "Horario de apertura de cada punto (PI-44); admite turnos partidos.", "RF-63",
      ["punto_id ID fk=puntos_punto:cascade",
       "dia_semana TINYINT UNSIGNED",
       "apertura TIME",
       "cierre TIME"],
      uniques=["punto_id, dia_semana, apertura"], checks=["dia_semana BETWEEN 1 AND 7", "cierre > apertura"], auditoria=False)

# ============================================================================ envios
tabla("envios", "envios_tipo_paquete", "Tipos de paquetería por tamaño y peso (RF-23, PI-15).", "RF-23",
      ["codigo CODIGO uk",
       "nombre VARCHAR(60)",
       "peso_max_g INT UNSIGNED?",
       "largo_max_mm INT UNSIGNED?",
       "ancho_max_mm INT UNSIGNED?",
       "alto_max_mm INT UNSIGNED?"],
      baja=True)

tabla("envios", "envios_tarifa", "Tarifa fija personalizable por tipo, modalidad y tramo de peso (PI-15 parcial).", "RF-24",
      ["tipo_paquete_id ID fk=envios_tipo_paquete",
       "modalidad ENUM('domicilio','punto_recogida','devolucion')",
       "peso_desde_g INT UNSIGNED def=0",
       "peso_hasta_g INT UNSIGNED?",
       "precio_cent CENT",
       "moneda MONEDA",
       "vigente_desde DATE",
       "vigente_hasta DATE?"],
      checks=["precio_cent >= 0", "peso_hasta_g IS NULL OR peso_hasta_g > peso_desde_g"], prov="PI-15")

tabla("envios", "envios_estado", "Estados de envíos y paquetes, con su visibilidad para el cliente no registrado (PI-70).", "RF-25, RF-26",
      ["codigo VARCHAR(30) // Los de envios_orden (PI-12, ADR-0023): recibida, en_preparacion, en_transito, en_reparto, entregada...",
       "nombre VARCHAR(60)",
       "orden SMALLINT UNSIGNED",
       "es_final BOOL def=FALSE",
       "visible_cliente BOOL def=TRUE"],
      pk=["codigo"], auditoria=False)

tabla("envios", "envios_envio", "Envío: servicio de transporte, distinto del pedido (RF-20). Se distingue por etiqueta (PI-14). Un pedido puede tener varios envíos y paquetes (PI-13).", "RF-19, RF-20, RF-26, RF-28, PI-13, PI-14, PI-31",
      ["codigo_seguimiento CODIGO uk // Código público (RN-11).",
       "orden_id ID? uk fk=envios_orden // Orden de envío que lo origina (ADR-0015); una orden tiene un envío.",
       "etiqueta ENUM('comercial','particular','devolucion') // PI-14.",
       "cliente_id ID? fk=terceros_cliente // Quien contrata o paga.",
       "pedido_id ID? fk=pedidos_pedido // Si transporta un pedido comercial.",
       "remitente_nombre VARCHAR(150)",
       "direccion_origen_id ID? fk=terceros_direccion",
       "punto_origen_id ID? fk=puntos_punto // Entregado en un punto (RF-64).",
       "destinatario_nombre VARCHAR(150)",
       "destinatario_telefono TEL?",
       "destinatario_email EMAIL? // Avisos y códigos de consulta (PI-71).",
       "direccion_destino_id ID? fk=terceros_direccion",
       "punto_destino_id ID? fk=puntos_punto",
       "tarifa_id ID? fk=envios_tarifa",
       "precio_cent CENT? // Precio cobrado.",
       "moneda MONEDA",
       "pagado BOOL def=FALSE // Copia mantenida por evento desde facturacion (pago confirmado).",
       "estado_codigo VARCHAR(30) fk=envios_estado // Estado actual (resumen de sus paquetes).",
       "fecha_estimada DATE? // Por distancia (RF-28, PI-31).",
       "entregado_en FECHAHORA?"],
      checks=["(direccion_destino_id IS NULL) <> (punto_destino_id IS NULL) OR (orden_id IS NOT NULL AND direccion_destino_id IS NULL AND punto_destino_id IS NULL)",
              "direccion_origen_id IS NULL OR punto_origen_id IS NULL",
              "etiqueta <> 'comercial' OR pedido_id IS NOT NULL"],
      indices=["pedido_id", "cliente_id", "estado_codigo"])

tabla("envios", "envios_paquete", "Bulto físico con QR propio.", "RF-21, RF-31, PI-11, PI-18",
      ["envio_id ID fk=envios_envio",
       "codigo_qr VARCHAR(40) uk // Único en todo el sistema.",
       "tipo_paquete_id ID fk=envios_tipo_paquete",
       "peso_g INT UNSIGNED?",
       "largo_mm INT UNSIGNED?",
       "ancho_mm INT UNSIGNED?",
       "alto_mm INT UNSIGNED?",
       "caracteristicas SET('fragil','refrigerado','voluminoso','peligroso')? // Para asignar vehículo (RN-01).",
       "estado_codigo VARCHAR(30) fk=envios_estado // Igual al de su último evento.",
       "almacen_id ID? fk=almacen_almacen // Dónde está, si en almacén.",
       "ubicacion_id ID? fk=almacen_ubicacion // Ubicación exacta (PI-18).",
       "punto_id ID? fk=puntos_punto // Si está en un punto de recogida.",
       "llegada_punto_en FECHAHORA? // Para el plazo de custodia (PI-45).",
       "preparado_en FECHAHORA? // Preparado y listo para salir (ADR-0023)."],
      checks=["punto_id IS NULL OR almacen_id IS NULL", "punto_id IS NULL OR llegada_punto_en IS NOT NULL"],
      indices=["envio_id", "estado_codigo"], prov="PI-11")

tabla("envios", "envios_evento", "Trazabilidad: cada lectura de QR o cambio de estado (RF-25). Solo inserción.", "RF-25, RF-32, RF-51, PI-22, PI-23",
      ["paquete_id ID fk=envios_paquete",
       "estado_codigo VARCHAR(30) fk=envios_estado",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "origen ENUM('app_repartidor','panel','punto_recogida','almacen','cinta','sistema','cliente') // Cinta transportadora (PI-23).",
       "usuario_id ID? fk=ident_usuario",
       "almacen_id ID? fk=almacen_almacen",
       "punto_id ID? fk=puntos_punto",
       "latitud COORD?",
       "longitud COORD?",
       "observaciones VARCHAR(255)?"],
      indices=["paquete_id, momento"], solo_insercion=True)

tabla("envios", "envios_cancelacion", "Cancelación de pedido o envío, también en reparto: no se entrega y vuelve al almacén (RN-10).", "RF-74, RF-55, RF-82, PI-57",
      ["envio_id ID? fk=envios_envio",
       "pedido_id ID? fk=pedidos_pedido",
       "solicitada_por ID? fk=ident_usuario // Usuario registrado...",
       "email_solicitante EMAIL? // ...o no registrado (PI-70).",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "estado_al_cancelar VARCHAR(30) fk=envios_estado",
       "durante_reparto BOOL def=FALSE",
       "notificacion_id ID? // Aviso al repartidor en tiempo real (RF-55), sin FK, como en el programa.",
       "retorno_almacen_en FECHAHORA?",
       "motivo VARCHAR(255)?"],
      checks=["envio_id IS NOT NULL OR pedido_id IS NOT NULL",
              "solicitada_por IS NOT NULL OR email_solicitante IS NOT NULL"])

# ============================================================================ flota
tabla("flota", "flota_taller", "Talleres externos (PI-26: taller asignado).", "RF-35, PI-26",
      ["nombre VARCHAR(150)",
       "documento_fiscal VARCHAR(15)? uk",
       "telefono TEL?",
       "email EMAIL?",
       "direccion_id ID? fk=terceros_direccion"],
      baja=True)

tabla("flota", "flota_vehiculo", "Furgonetas (PI-24 a PI-26). Localización y conductor actuales se obtienen de reparto_posicion y flota_asignacion.", "RF-35, RF-38, PI-25, PI-26",
      ["matricula VARCHAR(10) uk",
       "marca VARCHAR(40)?",
       "modelo VARCHAR(40)?",
       "carga_max_kg DECIMAL(7,2) def=500 // PI-25.",
       "volumen_max_m3 DECIMAL(5,2)?",
       "caracteristicas SET('refrigerado','rampa','isotermo')?",
       "situacion ENUM('disponible','en_ruta','en_taller') def='disponible' // Estado (PI-26).",
       "kilometros INT UNSIGNED def=0 // Km realizados (PI-26).",
       "taller_id ID? fk=flota_taller // Taller asignado (PI-26).",
       "proxima_revision DATE? // Próxima revisión (RF-137).",
       "proxima_itv DATE? // Próxima ITV (RF-137).",
       "aviso_revision_para DATE? // Fecha de revisión ya avisada a Logística, para no repetir el aviso (RF-137).",
       "aviso_itv_para DATE? // Fecha de ITV ya avisada a Logística (RF-137).",
       "codigo_origen VARCHAR(40)?"],
      baja=True, checks=["carga_max_kg > 0"])

tabla("flota", "flota_mantenimiento", "Revisiones, ITV, averías y otras entradas en taller (RF-137, aprobado el 16 dic 2026; PI-111: sí).", "RF-137, PI-111",
      ["vehiculo_id ID fk=flota_vehiculo",
       "taller_id ID? fk=flota_taller",
       "tipo ENUM('revision','averia','itv','otro')",
       "entrada DATE",
       "salida DATE?",
       "kilometros INT UNSIGNED?",
       "coste_cent CENT?",
       "moneda MONEDA",
       "descripcion TEXT?",
       "documento_id ID? fk=docs_documento // Factura del taller."],
      checks=["salida IS NULL OR salida >= entrada"], indices=["vehiculo_id, entrada"])

tabla("flota", "flota_asignacion", "Qué repartidor lleva qué vehículo y cuándo (RF-36). Sin solapes: lo garantiza un disparador.", "RF-36",
      ["vehiculo_id ID fk=flota_vehiculo",
       "empleado_id ID fk=rrhh_empleado // Repartidor.",
       "desde FECHAHORA",
       "hasta FECHAHORA?",
       "asignado_por ID? fk=ident_usuario"],
      checks=["hasta IS NULL OR hasta > desde"], indices=["vehiculo_id, desde", "empleado_id, desde"])

# ============================================================================ reparto
tabla("reparto", "reparto_zona", "Zonas de reparto (simuladas, PI-28); sirven para decidir si una parada está fuera de ruta (PI-108).", "RF-44, PI-28, PI-108",
      ["codigo CODIGO uk",
       "nombre VARCHAR(80)",
       "codigos_postales JSON // Lista de códigos postales."],
      baja=True)

tabla("reparto", "reparto_ruta", "Ruta de un día de un vehículo y un repartidor.", "RF-44, RF-49, PI-29",
      ["fecha DATE",
       "vehiculo_id ID fk=flota_vehiculo",
       "repartidor_id ID fk=rrhh_empleado",
       "zona_id ID? fk=reparto_zona",
       "estado ENUM('planificada','en_curso','finalizada','cancelada') def='planificada'",
       "generada_automaticamente BOOL def=TRUE",
       "criterio ENUM('distancia','tiempo','distancia_tiempo') def='distancia_tiempo' // PI-29.",
       "distancia_estimada_m INT UNSIGNED?",
       "duracion_estimada_s INT UNSIGNED?",
       "inicio_real FECHAHORA?",
       "iniciada_desde ENUM('panel','app_repartidor','sistema')? // Quién la inició: si fue el repartidor desde la app, el simulador no registra sus resultados (ADR-0023).",
       "fin_real FECHAHORA?",
       "version INT UNSIGNED def=1 // Sube con cada cambio (RF-132)."],
      indices=["fecha, vehiculo_id", "repartidor_id, fecha"])

tabla("reparto", "reparto_parada", "Paradas ordenadas: entregas, recogidas de devolución, puntos y almacén (RN-15).", "RF-44, RF-47, RF-132, RN-25",
      ["ruta_id ID fk=reparto_ruta:cascade",
       "orden SMALLINT UNSIGNED",
       "tipo ENUM('entrega','recogida','recogida_devolucion','punto_recogida','almacen')",
       "direccion_id ID? fk=terceros_direccion",
       "punto_id ID? fk=puntos_punto",
       "hora_estimada FECHAHORA?",
       "hora_real FECHAHORA?",
       "estado ENUM('pendiente','completada','fallida','anulada') def='pendiente'",
       "anadida_manualmente BOOL def=FALSE",
       "fuera_de_ruta BOOL def=FALSE // Se avisa pero se permite (RN-25, PI-108).",
       "anadida_por ID? fk=ident_usuario",
       "notificacion_id ID? fk=notif_notificacion // Aviso del cambio al repartidor; si no confirma se le llama (PI-107).",
       "orden_id ID? // Orden de envío que mueve la parada (envios_orden, ADR-0015), sin pasar por los paquetes.",
       "latitud COORD? // Copiada al planificar: la ruta no cambia si luego cambia la dirección (RNF-08).",
       "longitud COORD? // Copiada al planificar (RNF-08)."],
      uniques=["ruta_id, orden"], checks=["tipo = 'almacen' OR orden_id IS NOT NULL OR (direccion_id IS NULL) <> (punto_id IS NULL)"])

tabla("reparto", "reparto_parada_paquete", "Paquetes que se entregan o recogen en cada parada.", "RF-37, RF-44",
      ["parada_id ID fk=reparto_parada:cascade",
       "paquete_id ID fk=envios_paquete",
       "accion ENUM('entregar','recoger')"],
      pk=["parada_id", "paquete_id"], indices=["paquete_id"], auditoria=False)

tabla("reparto", "reparto_intento", "Intentos de entrega o recogida; máximo 2 (PI-49, PI-50).", "RF-52, RF-39",
      ["paquete_id ID fk=envios_paquete",
       "parada_id ID? fk=reparto_parada",
       "numero TINYINT UNSIGNED // 1 o 2.",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "resultado ENUM('entregado','ausente','rechazado','sin_firma','direccion_erronea','dejado_en_lugar_acordado','otro') // Sin firma no se entrega (PI-53).",
       "latitud COORD?",
       "longitud COORD?",
       "observaciones VARCHAR(255)?"],
      uniques=["paquete_id, numero"], checks=["numero BETWEEN 1 AND 2"], solo_insercion=True)

tabla("reparto", "reparto_prueba_entrega", "DNI y firma del receptor (RN-02, PI-48, PI-51, PI-52). Cifrado por campo; pendiente de validación legal (PI-112).", "RF-52, RN-02",
      ["intento_id ID uk fk=reparto_intento:cascade",
       "receptor_nombre VARCHAR(150)",
       "receptor_es_destinatario BOOL // Otra persona solo con autorización (PI-51).",
       "autorizacion VARCHAR(255)? // Cómo consta la autorización.",
       "documento_tipo ENUM('dni','nie','pasaporte')",
       "documento_cifrado VARBINARY(255) // Número cifrado (AES-GCM en la aplicación).",
       "documento_metodo ENUM('manual','escaneado') // PI-52.",
       "firma_documento_id ID fk=docs_documento // Imagen de la firma, cifrada en disco (ADR-0020)."],
      checks=["receptor_es_destinatario OR autorizacion IS NOT NULL"], solo_insercion=True, prov="PI-112")

tabla("reparto", "reparto_lectura", "Lecturas del QR de los bultos por el repartidor (RF-21, RF-25).", "RF-21, RF-25, RF-49",
      ["paquete_id ID fk=envios_paquete",
       "ruta_id ID fk=reparto_ruta:cascade",
       "parada_id ID? fk=reparto_parada",
       "usuario_id ID fk=ident_usuario // Quién leyó el QR.",
       "accion ENUM('cargar','entregar','no_entregado','recoger','devolver_almacen')",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "observaciones VARCHAR(255)?"],
      indices=["paquete_id, ruta_id", "ruta_id"], solo_insercion=True,
      notas=["«Cargar» y «vuelta al almacén» no cambian la orden; las entregas e intentos van además a reparto_intento."])

tabla("reparto", "reparto_posicion", "Posición de cada vehículo cada minuto (PI-35); simulada hoy, GPS del móvil después (PI-33). Serie temporal: solo inserción.", "RF-40, RF-48, RF-135",
      ["vehiculo_id ID fk=flota_vehiculo",
       "momento FECHAHORA",
       "ruta_id ID? fk=reparto_ruta",
       "latitud COORD",
       "longitud COORD",
       "velocidad_kmh DECIMAL(5,1)?",
       "origen ENUM('simulacion','gps_movil') def='simulacion'"],
      pk=["vehiculo_id", "momento"], solo_insercion=True,
      notas=["Clave natural (vehículo, instante). Retención por parámetro (PI-40, PI-75, PI-112): solo en horario laboral."])

tabla("reparto", "reparto_pausa", "Descansos y paradas cronometrados que activa el conductor (PI-37).", "RF-41, PI-37",
      ["ruta_id ID fk=reparto_ruta:cascade",
       "tipo ENUM('descanso','parada','incidencia')",
       "inicio FECHAHORA",
       "fin FECHAHORA?"],
      checks=["fin IS NULL OR fin > inicio"], auditoria=False)

tabla("reparto", "reparto_alerta", "Alertas de ruta sin repeticiones (RF-41, RN-14); destinatarios: administración, jefes y superadministrador (PI-38).", "RF-41, RN-14, PI-36, PI-38",
      ["ruta_id ID fk=reparto_ruta",
       "tipo ENUM('desviacion','parada_prolongada','cambio_no_confirmado','fuera_de_ruta') // fuera_de_ruta: parada que alarga la ruta más de lo permitido (PI-108).",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "valor DECIMAL(10,2)? // Km de desvío o minutos.",
       "clave_agrupacion VARCHAR(64) // Mismo episodio = misma clave.",
       "estado ENUM('abierta','vista','cerrada') def='abierta'",
       "atendida_por ID? fk=ident_usuario",
       "atendida_en FECHAHORA?"],
      uniques=["ruta_id, clave_agrupacion"])

tabla("reparto", "reparto_decision", "Decisión pendiente para Administración cuando una orden lista no cabe en ninguna ruta en curso sin quedar fuera de ruta: aceptarla en una ruta o pasarla al día siguiente (RN-25, PI-108, ADR-0023).", "RN-25, PI-108",
      ["orden_id ID // Orden de envío (envios_orden, ADR-0015).",
       "ruta_propuesta_id ID? fk=reparto_ruta // La que menos se alarga.",
       "coste_m INT UNSIGNED? // Metros que añade a la ruta propuesta.",
       "coste_pct PCT? // Porcentaje que añade a la ruta propuesta.",
       "motivo VARCHAR(255)",
       "estado ENUM('pendiente','aceptada','pospuesta') def='pendiente'",
       "resuelta_por ID? fk=ident_usuario",
       "resuelta_en FECHAHORA?"],
      checks=["estado = 'pendiente' OR resuelta_en IS NOT NULL"], indices=["estado, creado_en", "orden_id"])

tabla("reparto", "reparto_codigo_postal", "Centro de cada código postal, para dar coordenadas a una dirección sin latitud ni longitud sin geocodificación externa (RNF-18, ADR-0023). Datos de prueba de Málaga (RF-06).", "RF-06, RNF-18, PI-28",
      ["codigo_postal VARCHAR(10) // 5 dígitos en España.",
       "latitud COORD",
       "longitud COORD",
       "zona_id ID? fk=reparto_zona"],
      pk=["codigo_postal"], indices=["zona_id"])

tabla("reparto", "reparto_mensaje", "Mensajes entre cliente, repartidor y administración sobre un envío, sin mostrar datos personales; el canal se cierra al entregar (PI-106).", "RF-131, RF-130, PI-106",
      ["envio_id ID fk=envios_envio",
       "autor_tipo ENUM('repartidor','cliente','administracion')",
       "autor_usuario_id ID? fk=ident_usuario // Nulo si escribe un cliente no registrado.",
       "texto VARCHAR(2000)",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "leido_en FECHAHORA?"],
      indices=["envio_id, momento"], solo_insercion=True)

# ============================================================================ facturacion
tabla("facturacion", "facturacion_factura", "Factura emitida; agrupa albaranes no facturados del mismo cliente y/o servicios de envío. Emitida = inmutable (PI-104).", "RF-07, RF-71, RF-85, RF-122, RF-123, PI-66, PI-103, PI-104",
      ["serie VARCHAR(10) // A ordinaria, R rectificativa (PI-104).",
       "numero INT UNSIGNED // Correlativo por serie.",
       "cliente_id ID fk=terceros_cliente",
       "pedido_id ID? fk=pedidos_pedido // Pedido cobrado: la factura sale al pagar (PI-66). Nula en las de periodo y en las rectificativas.",
       "fecha_emision DATE",
       "periodo_desde DATE?",
       "periodo_hasta DATE?",
       "fecha_vencimiento DATE // Emisión + vencimiento_dias del cliente.",
       "moneda MONEDA",
       "base_cent CENT // Copia fija (documento fiscal).",
       "impuestos_cent CENT",
       "total_cent CENT",
       "estado ENUM('borrador','emitida','anulada') def='borrador'",
       "origen ENUM('manual','automatica','solicitud_cliente') def='automatica' // PI-66.",
       "rectifica_id ID? fk=facturacion_factura // Factura original, si es rectificativa.",
       "documento_id ID? fk=docs_documento // PDF emitido.",
       "emitida_por ID? fk=ident_usuario"],
      uniques=["serie, numero"], indices=["cliente_id, fecha_emision", "pedido_id"],
      checks=["total_cent = base_cent + impuestos_cent", "periodo_hasta IS NULL OR periodo_hasta >= periodo_desde"],
      notas=["El estado de cobro (pendiente, parcial, pagada, vencida) se calcula con la vista facturacion_v_saldo (PI-104); no se guarda para no duplicar datos."])

tabla("facturacion", "facturacion_albaran", "Albarán: se genera al salir la mercancía, uno por salida (PI-102). El cliente se obtiene por el pedido.", "RF-07, RF-122, PI-102",
      ["codigo CODIGO uk",
       "pedido_id ID fk=pedidos_pedido",
       "envio_id ID? // Envío que lo transporta. Sin FK, como en el programa.",
       "fecha DATE",
       "estado ENUM('emitido','entregado','anulado') def='emitido'",
       "factura_id ID? fk=facturacion_factura // Una sola factura por albarán (RF-122)."],
      indices=["pedido_id", "factura_id"])

tabla("facturacion", "facturacion_albaran_linea", "Cantidad servida de cada línea de pedido.", "RF-07",
      ["albaran_id ID fk=facturacion_albaran:cascade",
       "pedido_linea_id ID fk=pedidos_linea",
       "cantidad INT UNSIGNED"],
      uniques=["albaran_id, pedido_linea_id"], checks=["cantidad > 0"], auditoria=False)

tabla("facturacion", "facturacion_factura_linea", "Líneas de factura: copia fija de lo facturado (IVA por línea, PI-104).", "RF-07, PI-104",
      ["factura_id ID fk=facturacion_factura:cascade",
       "linea SMALLINT UNSIGNED",
       "albaran_linea_id ID? uk fk=facturacion_albaran_linea // Mercancía; cada línea de albarán se factura una vez.",
       "envio_id ID? // Servicio de envío (RF-83). Sin FK, como en el programa.",
       "concepto VARCHAR(255)",
       "cantidad INT UNSIGNED",
       "precio_unitario_cent CENT",
       "porcentaje_impuesto PCT",
       "base_cent CENT",
       "cuota_cent CENT"],
      uniques=["factura_id, linea"], checks=["albaran_linea_id IS NULL OR envio_id IS NULL"], auditoria=False)

tabla("facturacion", "facturacion_reclamacion", "Reclamaciones, solicitudes de reembolso y cancelaciones con su documentación (RF-127).", "RF-127, PI-58",
      ["codigo CODIGO uk",
       "cliente_id ID fk=terceros_cliente",
       "tipo ENUM('reclamacion','reembolso','cancelacion','pago_pendiente')",
       "pedido_id ID? fk=pedidos_pedido",
       "factura_id ID? fk=facturacion_factura",
       "envio_id ID? // Sin FK, como en el programa.",
       "incidencia_id ID? // Incidencia del envío. Sin FK: el programa no tiene tabla de incidencias (RF-136, propuesta).",
       "descripcion TEXT",
       "estado ENUM('abierta','en_revision','resuelta','rechazada') def='abierta'",
       "resolucion TEXT?",
       "resuelta_por ID? fk=ident_usuario",
       "resuelta_en FECHAHORA?"],
      indices=["cliente_id", "estado"])

tabla("facturacion", "facturacion_pago", "Cobros y reembolsos (PI-104). Tarjeta por Redsys en todas las operaciones (PI-59).", "RF-83, RF-85, RF-124, RF-127, PI-57, PI-59, PI-62",
      ["cliente_id ID? fk=terceros_cliente // Nulo si paga un no registrado.",
       "tipo ENUM('cobro','reembolso') def='cobro'",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "importe_cent CENT // Siempre positivo; el tipo da el signo.",
       "moneda MONEDA",
       "modalidad ENUM('efectivo','tarjeta','plazos','acumulado')",
       "estado ENUM('pendiente','confirmado','fallido','devuelto') def='pendiente'",
       "referencia_redsys VARCHAR(64)? uk",
       "pago_original_id ID? fk=facturacion_pago // Cobro que se reembolsa.",
       "reclamacion_id ID? fk=facturacion_reclamacion",
       "cancelacion_id ID? // Dinero de un pedido cancelado, menos el envío (PI-57). Sin FK, como en el programa.",
       "devolucion_id ID? // Reembolso de una devolución (PI-62): la orden de devolución de envios_orden. Sin FK.",
       "pedido_id ID? uk // Pedido cobrado a cuenta para facturar sus albaranes al cierre (PI-66, RN-12). Sin FK, como en el programa.",
       "autorizado_por ID? fk=ident_usuario",
       "registrado_por ID? fk=ident_usuario // Cobros manuales."],
      checks=["importe_cent > 0", "tipo = 'cobro' OR autorizado_por IS NOT NULL",
              "modalidad <> 'tarjeta' OR estado <> 'confirmado' OR referencia_redsys IS NOT NULL"],
      indices=["cliente_id, momento"])

tabla("facturacion", "facturacion_pago_aplicacion", "Reparto de un cobro entre facturas, envíos y devoluciones (pagos parciales, PI-104).", "RF-83, RF-85, RN-03",
      ["pago_id ID fk=facturacion_pago:cascade",
       "factura_id ID? fk=facturacion_factura",
       "envio_id ID? // Sin FK, como en el programa.",
       "devolucion_id ID? // Transporte de devolución (RF-57, RN-03). Sin FK.",
       "importe_cent CENT"],
      checks=["importe_cent > 0",
              "(factura_id IS NOT NULL) + (envio_id IS NOT NULL) + (devolucion_id IS NOT NULL) = 1"],  # [PROPUESTA] el programa solo comprueba importe_cent > 0
      indices=["factura_id", "envio_id", "devolucion_id"], auditoria=False)


# ============================================================================ alineación con las migraciones (21 dic 2026)
# Tablas que ya crean las migraciones del backend y faltaban en este modelo. Se copian tal cual del esquema final.

tabla('nucleo', 'nucleo_modulo', "Módulos del monolito y su versión; la aplicación activa o no cada uno (ADR-0005, PR #4). La columna actualizado se pone sola al cambiar la fila (ON UPDATE).", 'ADR-0005',
      ["codigo VARCHAR(64)",
       "nombre VARCHAR(128)",
       "version VARCHAR(32)",
       "activo BOOL def=FALSE",
       "actualizado FECHAHORA def=CURRENT_TIMESTAMP(3)"],
      pk=['codigo'], auditoria=False)

tabla('catalogo', 'catalogo_articulo_imagen', "Foto de cada artículo [PROPUESTA · RF-142].", 'RF-142',
      ["articulo_id ID fk=catalogo_articulo:cascade // Artículo al que pertenece la foto.",
       "datos MEDIUMBLOB // Contenido binario de la imagen.",
       "tipo_mime ENUM('image/png','image/jpeg','image/webp','image/svg+xml') // Formato, reconocido por el contenido.",
       "tamano_bytes INT UNSIGNED // Tamaño; máximo según el parámetro contenidos.imagen_max_bytes.",
       "ancho SMALLINT UNSIGNED? // Ancho en píxeles, si se conoce.",
       "alto SMALLINT UNSIGNED? // Alto en píxeles, si se conoce.",
       "huella CHAR(64) // SHA-256 de datos: la aplicación la usa para la caché (RNF-03).",
       "texto_alternativo VARCHAR(255) // Descripción para lectores de pantalla y si la imagen no carga.",
       "actualizado_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Último cambio (UTC).",
       "actualizado_por ID? // Usuario que la subió. Sin FK, como en la auditoría."],
      pk=['articulo_id'], auditoria=False)

tabla('almacen', 'almacen_reserva', "Unidades comprometidas en pedidos no servidos (PROVISIONAL, PI-120). Nunca se borran filas.", 'PI-120',
      ["articulo_id ID fk=catalogo_articulo",
       "almacen_id ID fk=almacen_almacen",
       "pedido_id ID // Pedido comercial. Sin FK: almacen no depende de pedidos.",
       "cantidad INT UNSIGNED // Unidades reservadas; mayor que cero.",
       "estado ENUM('reservada','consumida','liberada','devuelta') def='reservada'",
       "creado_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Alta de la reserva (UTC).",
       "creado_por ID? // Usuario que la originó.",
       "cerrado_en FECHAHORA? // Cuándo se consumió o se liberó (UTC)."],
      checks=['cantidad > 0'], indices=['pedido_id, estado', 'articulo_id, almacen_id'], auditoria=False, prov='PI-120')

tabla('docs', 'docs_privilegio', "Privilegios por carpeta a usuarios y roles (RF-149, §8.1; sustituye P-16).", 'RF-149',
      ["carpeta_id ID fk=docs_carpeta:cascade // Rama a la que se da el privilegio; se hereda hacia abajo (RF-149).",
       "usuario_id ID? fk=ident_usuario // Usuario al que se da (o rol_id).",
       "rol_id ID? fk=ident_rol // Rol al que se da (o usuario_id).",
       "departamento_id ID? fk=ident_departamento // Con rol: solo quien tiene el rol en ese departamento; nulo, en cualquiera.",
       "nivel ENUM('oculto','leer','escribir','gestionar') // Oculto no ve la rama; gestionar concede privilegios (RF-149).",
       "destinatario_clave VARCHAR(80) gen=(IF(usuario_id IS NOT NULL, CONCAT('u:', usuario_id), CONCAT('r:', rol_id, ':', COALESCE(departamento_id, 0)))) // Una asignación por destinatario y carpeta."],
      uniques=['carpeta_id, destinatario_clave'], checks=['(usuario_id IS NULL) <> (rol_id IS NULL)', 'usuario_id IS NULL OR departamento_id IS NULL'], indices=['usuario_id'])

tabla('envios', 'envios_orden', "Orden de envío del Marketplace a Logística (HU-17, RL2 §4). [PROPUESTA · RL2]", 'HU-17',
      ["codigo VARCHAR(20) uk // ENV-2026-000123.",
       "pedido_id ID? fk=pedidos_pedido // Pedido comercial que la origina (RN-22); vacío en un envío directo.",
       "pedido_codigo VARCHAR(20) // Número del pedido, para el seguimiento público (RF-26, PI-71).",
       "cliente_usuario_id ID? fk=ident_usuario // Cuenta del cliente a la que avisar (HU-20, PI-122).",
       "origen ENUM('almacen_propio','vendedor','cliente') // Dónde está la mercancía (RL2 §5, PI-120); cliente en una devolución.",
       "almacen_id ID? fk=almacen_almacen // Almacén propio de salida, si sale de uno.",
       "unidades INT UNSIGNED // Unidades a transportar.",
       "destinatario VARCHAR(150) // Quién recibe.",
       "linea1 VARCHAR(150) // Calle y número.",
       "linea2 VARCHAR(150)? // Piso, puerta...",
       "codigo_postal VARCHAR(10)",
       "localidad VARCHAR(100)",
       "provincia VARCHAR(100)",
       "pais CHAR(2) def='ES' // ISO 3166-1.",
       "direccion_destino_id ID? fk=terceros_direccion // Dirección de la libreta del cliente de la que se copió.",
       "plazo_entrega DATE // Fecha comprometida de entrega.",
       "estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') def='recibida'",
       "tipo ENUM('entrega','devolucion','directo') def='entrega' // Entrega de una compra, devolución (RN-07) o envío directo de un cliente (RF-145).",
       "orden_origen_id ID? fk=envios_orden // En una devolución, la orden de entrega que deshace.",
       "motivo VARCHAR(255)? // Motivo de la devolución que da el comprador.",
       "pago_vuelta ENUM('no_aplica','pendiente','simulado') def='no_aplica' // Pago del envío de vuelta (RF-57) o del envío directo (RF-145); simulado mientras no haya pasarela (PI-112).",
       "punto_destino_id ID? fk=puntos_punto // Punto de recogida al que va la entrega (RF-64)."],
      checks=['unidades > 0', "pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$'", "(tipo = 'entrega' AND origen <> 'cliente' AND orden_origen_id IS NULL AND pedido_id IS NOT NULL AND (origen = 'almacen_propio') = (almacen_id IS NOT NULL)) OR (tipo = 'devolucion' AND origen = 'cliente' AND orden_origen_id IS NOT NULL AND almacen_id IS NOT NULL AND pedido_id IS NOT NULL) OR (tipo = 'directo' AND origen = 'cliente' AND orden_origen_id IS NULL AND almacen_id IS NULL AND pedido_id IS NULL)", 'unidades > 0', "pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$'"], indices=['pedido_id', 'pedido_codigo', 'estado, creado_en', 'orden_origen_id', 'punto_destino_id, estado'])

tabla('envios', 'envios_orden_evento', "Historial de estados de una orden de envío (RF-25). Solo inserción.", 'RF-25',
      ["orden_id ID fk=envios_orden",
       "estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') // Estado al que pasa.",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3)",
       "usuario_id ID? fk=ident_usuario // Quién hizo el cambio.",
       "nota VARCHAR(255)? // Explicación (obligatoria en una incidencia).",
       "origen ENUM('panel','app_repartidor','sistema','punto_recogida','cliente') def='panel' // Quién provoca el cambio."],
      indices=['orden_id, momento'], auditoria=False)

tabla('envios', 'envios_orden_recogida', "Dónde recoge Logística la mercancía que custodia el vendedor (RL2 §6.2). [PROPUESTA · RL2]", 'ADR-0015',
      ["orden_id ID fk=envios_orden // Orden de envío.",
       "proveedor_id ID? fk=terceros_proveedor // Vendedor al que se recoge (provisional: el proveedor preferente del artículo, PI-119).",
       "nombre VARCHAR(150) // Quién entrega la mercancía.",
       "telefono VARCHAR(20)? // Teléfono de contacto para la recogida.",
       "linea1 VARCHAR(150) // Calle y número.",
       "linea2 VARCHAR(150)? // Piso, puerta...",
       "codigo_postal VARCHAR(10)",
       "localidad VARCHAR(100)",
       "provincia VARCHAR(100)",
       "pais CHAR(2) def='ES' // ISO 3166-1.",
       "unidades INT UNSIGNED // Unidades que se recogen allí."],
      checks=['unidades > 0', "pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$'"], indices=['orden_id'], auditoria=False)

tabla('envios', 'envios_aviso', "Avisos de Logística al Marketplace pendientes y entregados (PI-122). [PROPUESTA · RL2]", 'PI-122',
      ["tipo VARCHAR(40) // orden.admitida, orden.estado_cambiado...",
       "orden_id ID fk=envios_orden // Orden de envío a la que se refiere.",
       "contenido JSON // Datos del aviso (JSON).",
       "creado_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo pasó (UTC).",
       "entregado_en FECHAHORA? // Cuándo lo aceptó el Marketplace; vacío si está pendiente.",
       "intentos INT UNSIGNED def=0 // Envíos fallidos.",
       "siguiente_intento FECHAHORA def=CURRENT_TIMESTAMP(3) // No se reintenta antes de esta hora (UTC).",
       "ultimo_error VARCHAR(255)? // Por qué falló el último envío."],
      indices=['entregado_en, id', 'orden_id'], auditoria=False, prov='PI-122')

tabla('envios', 'envios_entrega_punto', "Quién recogió un paquete en un punto de recogida (PI-48). Solo inserción. [PROVISIONAL · PI-112]", 'PI-48, PI-112',
      ["orden_id ID uk fk=envios_orden // Orden entregada.",
       "punto_id ID fk=puntos_punto // Punto donde se recogió.",
       "nombre VARCHAR(150) // Quién recoge (PI-48).",
       "documento VARCHAR(20) // DNI o NIE de quien recoge (PI-48). [PROVISIONAL · PI-112]",
       "firma MEDIUMTEXT // Firma como imagen PNG en data URL (PI-48). [PROVISIONAL · PI-112]",
       "momento FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo se entregó (UTC).",
       "usuario_id ID? fk=ident_usuario // Cuenta del comercio que la registró."],
      indices=['punto_id, momento'], auditoria=False, prov='PI-48')

tabla('envios', 'envios_credencial_api', "Credenciales de la API para empresas (RF-147). [PROPUESTA · RL2]", 'RF-147',
      ["cliente_id ID fk=terceros_cliente // Empresa cliente (terceros_cliente).",
       "nombre VARCHAR(100) // Para qué la usa: «ERP de la tienda», «pruebas»...",
       "prefijo CHAR(8) // Primeros caracteres de la clave, para reconocerla.",
       "clave_hash CHAR(64) uk // SHA-256 de la clave, en hexadecimal.",
       "estado ENUM('activa','revocada') def='activa'",
       "ultimo_uso_en FECHAHORA? // Último uso (UTC).",
       "creado_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Emisión (UTC).",
       "creado_por ID? // Quien la emitió (sin FK: lo audita nucleo_auditoria).",
       "revocada_en FECHAHORA?",
       "revocada_por ID?"],
      indices=['cliente_id, estado'], auditoria=False)

tabla('envios', 'envios_extra', "Extras de la tarifa de envío que define Logística: seguro, urgente… (RF-24, PI-15).", 'RF-24, PI-15',
      ["codigo VARCHAR(20) uk",
       "nombre VARCHAR(60)",
       "precio_cent CENT // Precio sin impuestos, en céntimos.",
       "moneda MONEDA def='EUR' // ISO 4217 (ADR-0007)."],
      checks=['precio_cent >= 0'], baja=True)

tabla('envios', 'envios_envio_extra', "Extras contratados en cada envío, con el precio de ese momento (RF-24, RNF-08).", 'RF-24, RNF-08',
      ["envio_id ID fk=envios_envio",
       "extra_id ID fk=envios_extra",
       "precio_cent CENT // Precio del extra cuando se contrató.",
       "moneda MONEDA def='EUR' // ISO 4217 (ADR-0007)."],
      indices=['extra_id'], pk=['envio_id', 'extra_id'], auditoria=False)

tabla('marketplace', 'marketplace_producto', "Producto propuesto por un cliente para el Marketplace (RF-146). [PROPUESTA]", 'RF-146',
      ["codigo VARCHAR(20) uk // PRP-000123.",
       "cliente_id ID fk=terceros_cliente // Cliente que lo vende.",
       "nombre VARCHAR(150)",
       "descripcion TEXT // Para el comprador.",
       "fabricante VARCHAR(100)? // Marca o fabricante.",
       "ean VARCHAR(14)? // Código de barras, si lo tiene.",
       "precio_venta_cent CENT // Precio que propone el cliente, sin impuestos.",
       "moneda MONEDA // ADR-0007.",
       "peso_g INT UNSIGNED? // Para la tarifa y el vehículo (RN-01).",
       "largo_mm INT UNSIGNED?",
       "ancho_mm INT UNSIGNED?",
       "alto_mm INT UNSIGNED?",
       "estado ENUM('pendiente','publicado','rechazado','retirado') def='pendiente'",
       "motivo VARCHAR(500)? // Motivo del rechazo o de la retirada.",
       "articulo_id ID? uk fk=catalogo_articulo // Artículo del catálogo creado al publicarlo.",
       "revisado_por ID? // Quién lo publicó o lo rechazó por última vez.",
       "revisado_en FECHAHORA?"],
      checks=['precio_venta_cent >= 0', "estado <> 'publicado' OR articulo_id IS NOT NULL"], indices=['cliente_id, estado', 'estado, creado_en'])

tabla('marketplace', 'marketplace_aviso_logistica', "Avisos de Logística ya atendidos por el Marketplace (PI-122). [PROPUESTA · RL2]", 'PI-122',
      ["aviso_id ID // Número del aviso en Logística.",
       "tipo VARCHAR(40) // orden.admitida, orden.estado_cambiado...",
       "orden_codigo VARCHAR(20) // ENV-2026-000123.",
       "pedido_codigo VARCHAR(20) // PED-2026-000123.",
       "estado VARCHAR(30) // Estado de la orden que comunica.",
       "recibido_en FECHAHORA def=CURRENT_TIMESTAMP(3) // Cuándo llegó (UTC)."],
      indices=['pedido_codigo'], pk=['aviso_id'], auditoria=False, prov='PI-122')


# ============================================================================ datos derivados que se guardan a propósito
from motor import TABLAS as _T
_T["envios_envio"]["notas"].append("estado_codigo resume el de sus paquetes y pagado copia lo que registra facturacion (módulo superior) mediante un evento: se guardan para consultas rápidas y para que envios no dependa de facturacion.")
_T["envios_paquete"]["notas"].append("estado_codigo es el del último evento de envios_evento; se actualiza en la misma transacción que inserta el evento.")
_T["pedidos_pedido"]["notas"].append("servicio (pendiente, parcial, completo) se deriva de los albaranes (facturacion, módulo superior) y se actualiza por evento.")
_T["pedidos_linea"]["notas"].append("precio_unitario_cent y porcentaje_impuesto son una foto del momento del pedido: no dependen del artículo ni del tipo de impuesto actuales.")
_T["compras_linea"]["notas"].append("cantidad_recibida se deriva de las entradas de almacen_movimiento con origen en esta línea; se guarda por comodidad y se actualiza en la misma transacción.")
_T["facturacion_factura_linea"]["notas"].append("base_cent y cuota_cent son derivables, pero una factura emitida es un documento fiscal que no puede cambiar.")
