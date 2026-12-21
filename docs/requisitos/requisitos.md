# amaSón · Documento maestro de requisitos

> **Versión 0.4** · Borrador de trabajo · Proyecto Scrum · Product Owner.

> Este Markdown es la fuente viva: las nuevas versiones se editan aquí y el historial queda en git.

Documento único de trabajo que sustituye a las versiones 0.1 y 0.2. Se han contrastado ambas, fusionado requisitos equivalentes y conservado los identificadores canónicos; el anexo recoge las equivalencias. Las propuestas y decisiones pendientes no constituyen una especificación aprobada.

RF: requisito funcional · RNF: requisito no funcional · RN: regla de negocio · PI: pendiente de investigación.

## 1. Información general del proyecto

| **Campo**                    | **Información**                                                                                                 |
|------------------------------|-----------------------------------------------------------------------------------------------------------------|
| **Empresa**                  | amaSón                                                                                                          |
| **Sector**                   | Comercio, paquetería y logística                                                                                |
| **Modelo de negocio**        | Distribuidor e intermediario mediante dropshipping; sin tienda propia. División logística con clientes propios. [PROPUESTA · RL2] Marketplace con escaparate público que delega el despacho en Logística (RF-142 a RF-144, PI-09). |
| **Objetivo**                 | Renovación completa del sistema de información                                                                  |
| **Sistema actual**           | Programas antiguos, Excel, Word, Google Drive y correo personal.                                                |
| **Usuarios internos**        | Aproximadamente 50                                                                                              |
| **Almacenes**                | 1                                                                                                               |
| **Infraestructura**          | Portátiles de gama media-baja                                                                                   |
| **Responsable de gestión**   | Enrique                                                                                                         |
| **Responsable de logística** | Fran                                                                                                            |
| **Plazo de entrega**         | Relativamente pronto; primera versión funcional                                                                 |
| **Diseño**                   | Libertad de diseño y renovación completa de imagen                                                              |
| **Pasarela de pago actual**  | Redsys                                                                                                          |
| **Clientes mensuales**       | Entre 200 y 300.                                                                                                |
| **Flota**                    | 10 furgonetas; estacionan en el almacén; reparaciones en taller externo.                                        |
| **Departamentos de gestión** | Compras, ventas, contabilidad y administración.                                                                 |
| **Migración**                | El equipo diseña la estructura; amaSón migra sus datos. Desarrollo con datos ficticios.                         |
| **Prioridad de gestión**     | Correo externo con filtros y antispam, mensajería interna y gestión documental.                                 |

La actividad comercial es la distribución mediante dropshipping, sin tienda propia; la división logística atiende también a clientes propios. El alcance del portal no incluye una tienda online salvo nueva petición. **[PROPUESTA · RL2]** La 2ª reunión con Logística (15 dic 2026) es esa nueva petición: describe un Marketplace con escaparate público y compra que deriva el despacho a Logística por interfaz (RL2 §2–§4). Se reabre PI-09 y el flujo se recoge en §4.13.

## 2. Problemas detectados

| **ID**   | **Problema**                                                                   |
|----------|--------------------------------------------------------------------------------|
| **P-01** | Pérdida de información y documentación.                                        |
| **P-02** | Pérdida de paquetes y pedidos.                                                 |
| **P-03** | Pérdida de clientes.                                                           |
| **P-04** | Falta de comunicación entre departamentos.                                     |
| **P-05** | Ausencia de trazabilidad de los envíos.                                        |
| **P-06** | Desconocimiento de la ubicación de los vehículos.                              |
| **P-07** | Gestión de información mediante hojas de cálculo.                              |
| **P-08** | Sistemas antiguos no integrados.                                               |
| **P-09** | Planificación ineficiente de rutas.                                            |
| **P-10** | Gestión deficiente de devoluciones.                                            |
| **P-11** | Dificultad para estimar las fechas de entrega.                                 |
| **P-12** | Falta de control sobre las operaciones logísticas.                             |
| **P-13** | Imagen corporativa y software anticuados.                                      |
| **P-14** | Comunicación interna dispersa en correos personales.                           |
| **P-15** | Documentación sin estructura ni estándar común.                                |
| **P-16** | Localización lenta de clientes, artículos y registros; altas y bajas costosas. |
| **P-17** | Facturación manual y dificultad para controlar los pagos.                      |

## 3. Módulos del software

Mapa de áreas del sistema; los bloques funcionales concretos se organizan en el apartado 4. No implica aplicaciones independientes.

| **Área**          | **Módulos**                                                                                                               |
|-------------------|---------------------------------------------------------------------------------------------------------------------------|
| **Gestión**       | Administración y documentación, usuarios y permisos, clientes y proveedores, compras y ventas, recursos humanos, informes |
| **Operaciones**   | Logística, almacén, rutas y flota, devoluciones                                                                           |
| **Canales**       | Portal de clientes, puntos de recogida, aplicación de repartidores; [PROPUESTA · RL2] Marketplace (escaparate y compra, §4.13) |
| **Transversales** | Pagos, facturación y contabilidad, correo corporativo y mensajería, notificaciones y auditoría                            |

## 4. Requisitos funcionales (RF)

Inventario funcional único, organizado por módulos. Se conserva el identificador original del requisito que absorbe a los equivalentes (véase anexo). Las filas RF-136 y RF-138 son propuestas explícitamente pendientes de aprobación (RF-137 se aprobó el 16 dic 2026), y RF-142 a RF-144 (§4.13) son propuestas de la 2ª reunión con Logística [PROPUESTA · RL2].

### 4.1. Información, documentación y auditoría

| **ID**     | **Requisito funcional**                                                                                                                                                                |
|------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-01**  | Gestionar de forma centralizada la información de la empresa.                                                                                                                          |
| **RF-06**  | Proporcionar una estructura para que amaSón migre la información de sus sistemas antiguos; el equipo utilizará datos ficticios durante el desarrollo.                                  |
| **RF-02**  | Gestionar archivos, principalmente Excel y Word: subir, guardar, descargar y eliminar manualmente desde la aplicación.                                                                 |
| **RF-102** | Organizar documentos por propiedades y carpetas, agrupando información relevante del cliente y vinculando archivos a clientes, pedidos, empleados y demás operaciones administrativas. |
| **RF-103** | Buscar y localizar documentos por propiedades y relaciones con registros de negocio.                                                                                                   |
| **RF-106** | Conservar historial de modificaciones de documentos y operaciones y auditar quién accede, consulta, modifica o elimina archivos y carpetas.                                            |
| **RF-108** | Permitir a jefes de departamento acceder a documentos generados por otros departamentos: consultan los de todos y modifican solo los del suyo, salvo que el superadministrador les dé acceso a otro departamento concreto (decisión del 13 dic 2026, §8.1). |
| **RF-139** | Guardar en la base de datos todos los textos e imágenes que muestra la aplicación en sus pantallas y funcionalidades (títulos, menús, botones, etiquetas, ayudas, avisos y mensajes, logotipos, iconos e ilustraciones), identificados por pantalla y clave, de modo que puedan modificarse, actualizarse o sustituirse sin cambiar el código. Alcance según PI-116 (petición del Product Owner, 14 dic 2026). |
| **RF-140** | Gestionar desde la aplicación los textos e imágenes de RF-139: localizarlos por pantalla, modificarlos, sustituir imágenes, ver su historial y recuperar una versión anterior; los cambios se aplican sin reinstalar la aplicación y quedan auditados (RF-106). Los gestionan el administrador y el superadministrador, y cada cambio se publica al guardarlo (PI-115, 14 dic 2026). |
| **RF-141** | Permitir subir y descargar los documentos de la gestión documental (RF-02, RF-102) por FTP/SFTP, con la cuenta corporativa (RF-94), los mismos privilegios por carpeta (RF-149) y la misma auditoría (RF-106) que desde la aplicación. Las operaciones siguen siendo manuales (RN-18). Petición del Product Owner, 14 dic 2026; modalidad y cifrado en PI-117. |
| **RF-149** | Gestionar privilegios por carpeta en la gestión documental. Cada rama del árbol de carpetas da a un usuario o a un rol uno de estos niveles: **oculto** (no ve que la rama existe), **leer** (ve y descarga), **escribir** (además sube, modifica y da de baja documentos y crea subcarpetas) y **gestionar** (además renombra, mueve y elimina carpetas y concede privilegios en esa rama). El privilegio se hereda hacia abajo y la asignación más cercana a la carpeta manda; quien no tiene ningún privilegio asignado en una rama no la ve. El administrador y el superadministrador lo ven todo y conceden privilegios en cualquier rama; quien tiene «gestionar» los concede en la suya. Cada concesión y cada retirada quedan en la auditoría (RF-106) y surten efecto al instante (§8.1). Valen igual desde la aplicación y por SFTP (RF-141). Decisión del Product Owner del 17 dic 2026, a petición del cliente. |
| **RF-150** | Mantener una zona de documentos por cada cliente o empresa (cliente autorizado para vender, colaborador o stock interno), asociada a Logística y, sobre todo, al Marketplace, con dos partes: la **privada**, solo para amaSón, que el cliente no ve; y la **pública**, donde el cliente sube sus archivos (por ejemplo, una factura escaneada) y ve solo los que ha subido él. Lo que amaSón guarde en la parte pública no lo ve el cliente. El cliente no crea carpetas: sube a las que prepara amaSón. Plazo para cambiar o borrar en RN-28. Decisión del Product Owner del 17 dic 2026. **Ampliación (21 dic 2026; Product Owner):** la primera vez que el cliente compra, la aplicación crea en su zona, si no existe, la carpeta **Facturas** y guarda en ella el PDF de la factura de cada pedido que vaya haciendo (también las de periodo vencido y las rectificativas, PI-66, PI-104). El cliente la ve en «Mis documentos» y descarga sus facturas, pero no las cambia ni las borra: no son archivos suyos y RN-28 no se les aplica. Es la excepción a «ve solo los que ha subido él». Conservación de las facturas sujeta a PI-112. |

### 4.2. Identidad, usuarios y permisos

| **ID**    | **Requisito funcional**                                                                                         |
|-----------|-----------------------------------------------------------------------------------------------------------------|
| **RF-11** | Gestionar tipos de usuarios, incluidos administrador y superadministrador, y los perfiles del apartado 8.       |
| **RF-94** | Utilizar las cuentas corporativas como identidad de acceso a la aplicación y distinguir rangos de usuario.      |
| **RF-14** | Configurar permisos por rol y departamento y concederlos o retirarlos manualmente.                              |
| **RF-16** | Aplicar permisos a datos sensibles y documentos: consulta, modificación y eliminación según rol y departamento. |
| **RF-151** | Permitir que cada cuenta la use una sola persona a la vez: si la cuenta ya tiene una sesión en uso en otro equipo, el nuevo inicio de sesión se rechaza con un mensaje claro que lo explica. Una sesión que lleva unos minutos sin usarse (equipo apagado o ventana cerrada sin salir) se da por abandonada, se cierra y deja entrar. No cuentan los programas de correo ni de archivos de la misma persona (POP3, IMAP, SMTP y SFTP; RNF-17). **[PROPUESTA]** del equipo: 5 minutos sin uso, configurables por el superadministrador (parámetros `ident.sesion_unica` e `ident.sesion_minutos_inactividad`). |
| **RF-152** | Ofrecer en el inicio de sesión la opción «Mantener la sesión iniciada». Sin marcarla, al cerrar la aplicación o el navegador la sesión no se conserva y hay que volver a entrar; marcada, se conserva hasta que caduque o se cierre a mano. Quien vuelve a entrar desde el mismo equipo sustituye su sesión anterior sin que la regla de RF-151 le deje fuera. **[PROPUESTA]** del equipo: sale sin marcar, y la sesión mantenida dura 30 días, como la de la aplicación (ADR-0009). |

### 4.3. Correo corporativo y mensajería

| **ID**     | **Requisito funcional**                                                                                                                                                                     |
|------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-93**  | Gestionar cuentas de correo corporativo integradas para facilitar la comunicación entre departamentos y con el exterior, según los permisos; mensajería interna en RF-100. Cada buzón tiene las carpetas entrada, enviados, borradores, archivo (guarda correos fuera de la entrada sin borrarlos), spam y papelera. Desde un programa de correo (POP3/IMAP/SMTP, RNF-17) se ve solo el buzón personal, no los de departamento, y no se admite copia oculta (decidido el 16 dic 2026). |
| **RF-95**  | Dar a todos los trabajadores un correo corporativo con el que comunicarse con el resto de trabajadores y con los colaboradores validados y registrados (RF-98). No reciben correo de remitentes no registrados (aclaración del 13 dic 2026). |
| **RF-96**  | Entregar el correo de un colaborador validado al trabajador al que va dirigido. El correo de remitentes no registrados solo llega a los rangos superiores (administrador, superadministrador y jefes de departamento), como solicitud (RF-98). El correo externo solo se envía a colaboradores validados o a contactos del círculo de confianza (aclaración del 13 dic 2026). |
| **RF-98**  | Gestionar las solicitudes de colaboración antes de habilitar el correo con un externo. El correo que un remitente no registrado envía a cualquier trabajador no se entrega: tras el filtro de spam (RF-99) entra en una cola única de solicitudes, con una sola solicitud pendiente por remitente. Un administrador, el superadministrador o un jefe de departamento la acepta o la rechaza a mano (RN-16), puede responder al solicitante dentro de la propia solicitud, y el solicitante recibe un aviso con el resultado (aclaración del 13 dic 2026). |
| **RF-99**  | Filtrar los correos externos y controlar el spam. Cada correo de fuera se puntúa con reglas al estilo de Gmail y, desde 4 puntos (umbral configurable), va a spam. El spam de un remitente no registrado y el correo de remitentes automáticos (`no-reply@`, `mailer-daemon@`…) que no son colaboradores se descartan sin abrir solicitud; solo queda un apunte, sin el texto (decidido el 16 dic 2026, PI-88). |
| **RF-100** | Proporcionar la mensajería interna entre trabajadores mediante el correo corporativo interno; no hay un sistema de mensajería separado (decisión del 11 dic 2026, PI-90). |

**Colaborador y cliente del portal (aclaración del 13 dic 2026).** Una *empresa colaboradora* es una empresa que quiere utilizar los servicios de amaSón, ser punto de recogida o entrega, o vender sus productos a través de amaSón (definición del Product Owner, PI-114). Pasa a ser *colaborador validado* cuando queda dada de alta en el sistema como empresa cliente, comercio colaborador o proveedor, por una solicitud aceptada (RF-98) o por el alta directa del departamento responsable (RF-03, RF-17, RF-112). Un *cliente del portal* es quien tiene cuenta para consultar el estado y el historial de sus pedidos (RF-26, RF-70) y comprar: no se registra él mismo, sino que solicita el alta y se la da administración (PI-68, precisión del 17 dic 2026), no interviene en el correo y solo recibe avisos del sistema (PI-77). Como el correo es simulado (PI-86), el correo entrante de un externo se simula con un formulario público «Escribir a amaSón».

### 4.4. Clientes, empleados, proveedores y actividad comercial

| **ID**     | **Requisito funcional**                                                                                                                       |
|------------|-----------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-03**  | Dar de alta, consultar, modificar y dar de baja manualmente clientes y sus perfiles completos; campos pendientes.                             |
| **RF-04**  | Dar de alta, consultar, modificar y dar de baja manualmente trabajadores y sus perfiles completos; campos pendientes.                         |
| **RF-05**  | Dar de alta, consultar, modificar (incluido el precio) y dar de baja manualmente los artículos y sus datos.                                   |
| **RF-112** | Dar de alta, consultar, modificar y dar de baja manualmente proveedores y sus datos.                                                          |
| **RF-113** | Gestionar el catálogo de productos, las compras y las ventas de la actividad de distribución.                                                 |
| **RF-114** | Consultar listados de clientes, proveedores y artículos con filtros seleccionables y combinables, incluidos existencia y precio de artículos. |
| **RF-118** | Gestionar horarios, vacaciones, contratos y nóminas de los empleados; detalle por definir.                                                    |

### 4.5. Pedidos comerciales, facturación, pagos y contabilidad

| **ID**     | **Requisito funcional**                                                                                                                                        |
|------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-18**  | Registrar y gestionar pedidos comerciales con cliente, uno o varios artículos, precio, fecha, total e impuestos; distinguir pedido, albarán, factura y envío.  |
| **RF-07**  | Generar albaranes vinculados a pedidos y facturas vinculadas a albaranes, manteniendo ambos documentos diferenciados. Precisión (16 dic 2026, PI-66): si la factura se emite al pagar, se vincula al pedido y los albaranes posteriores apuntan a ella. |
| **RF-122** | Permitir agrupar varios albaranes en una misma factura, según las condiciones del cliente.                                                                     |
| **RF-123** | Generar automáticamente facturas cuando el cliente las solicite, manteniendo el control del proceso de emisión; otras automatizaciones pendientes de definir. Precisión (16 dic 2026, PI-66): la factura se emite sola al registrarse el pago, y a mes vencido para los clientes con pagos acumulados, sin validación previa de administración. |
| **RF-124** | Gestionar modalidades de pago: efectivo, tarjeta, pago a plazos y cobro acumulado.                                                                             |
| **RF-83**  | Gestionar y registrar pagos de servicios de envío, incluidos los costes de transporte de devoluciones.                                                         |
| **RF-85**  | Consultar el estado de los pagos y filtrar facturas pagadas y pendientes, comprobando si se ha realizado el pago.                                              |
| **RF-86**  | Permitir a clientes especiales acumular pagos pendientes hasta final de mes o una fecha de cobro acordada.                                                     |
| **RF-126** | Gestionar ingresos, gastos, presupuestos e impuestos; alcance contable detallado pendiente.                                                                    |
| **RF-127** | Gestionar reclamaciones, reembolsos, cancelaciones y pagos pendientes, vinculando la documentación correspondiente; procedimiento y autorizaciones pendientes. |

### 4.6. Paneles, informes e inventario

| **ID**     | **Requisito funcional**                                                                            |
|------------|----------------------------------------------------------------------------------------------------|
| **RF-09**  | Generar informes.                                                                                  |
| **RF-129** | Mostrar un panel de administración intuitivo con información relevante y acceso a las operaciones. |
| **RF-30**  | Gestionar el almacén de la empresa.                                                                |
| **RF-31**  | Gestionar el inventario de artículos y sus existencias, además de los paquetes.                    |
| **RF-117** | Alertar sobre existencias bajas de artículos.                                                      |
| **RF-32**  | Registrar entradas, salidas y recepciones de paquetes devueltos en el centro logístico.            |

### 4.7. Envíos, identificación y trazabilidad

| **ID**    | **Requisito funcional**                                                                                                                                                                                                              |
|-----------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-19** | Permitir a los clientes contratar un servicio de envío de paquetes.                                                                                                                                                                  |
| **RF-20** | Gestionar el ciclo completo de envío y recepción de paquetes, diferenciándolo del pedido comercial.                                                                                                                                  |
| **RF-21** | Identificar individualmente los paquetes mediante QR y permitir su lectura en la aplicación móvil y en las operaciones de recogida.                                                                                                  |
| **RF-23** | Configurar diferentes tipos de paquetería, como cartas y paquetes.                                                                                                                                                                   |
| **RF-24** | Configurar los precios de los diferentes tipos de envío.                                                                                                                                                                             |
| **RF-25** | Consultar la trazabilidad completa de un paquete.                                                                                                                                                                                    |
| **RF-26** | Consultar el estado de pedidos y envíos en tiempo real: clientes registrados y no registrados (sin cuenta para seguimiento), y personal de gestión sin necesidad de ver todo el recorrido; datos visibles y verificación pendientes. Sin cuenta se consulta con el número de pedido (compras) o con el código de seguimiento (envíos de paquetería) (PI-71, 17 dic 2026). |
| **RF-27** | Disponer de un panel de gestión de pedidos automatizado.                                                                                                                                                                             |
| **RF-28** | Calcular una fecha estimada de entrega mediante parámetros configurables y mostrarla al cliente.                                                                                                                                     |
| **RF-88** | Notificar al cliente cambios de estado de sus pedidos y estimaciones de entrega. En la aplicación, todos los cambios; por correo, la confirmación de la compra con su factura y los momentos clave del envío (decisión del Product Owner del 17 dic 2026, PI-86, RN-20, ADR-0025). |

### 4.8. Flota, rutas y simulación

| **ID**     | **Requisito funcional**                                                                                                                                                     |
|------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-35**  | Gestionar la información de la flota de vehículos.                                                                                                                          |
| **RF-36**  | Asignar vehículos a los repartidores.                                                                                                                                       |
| **RF-37**  | Asignar paquetes automáticamente a los repartidores.                                                                                                                        |
| **RF-38**  | Tener en cuenta las características del vehículo y del paquete para realizar las asignaciones.                                                                              |
| **RF-39**  | Consultar la efectividad de las entregas realizadas.                                                                                                                        |
| **RF-40**  | Realizar seguimiento de vehículos durante el reparto: inicialmente simulado (RF-48); seguimiento real en una fase posterior por acordar.                                    |
| **RF-41**  | Detectar desviaciones de ruta y alertar al personal responsable con parámetros configurables, evitando avisos repetitivos; umbral de distancia y paradas por definir.       |
| **RF-44**  | Generar y optimizar automáticamente rutas de reparto y organizar los paquetes por ruta para evitar desplazamientos innecesarios.                                            |
| **RF-47**  | Incorporar recogidas de devoluciones a las rutas de reparto cuando coincidan.                                                                                               |
| **RF-48**  | Simular los desplazamientos de los vehículos para demostrar el funcionamiento del seguimiento.                                                                              |
| **RF-132** | Permitir a administración añadir y modificar paradas asignadas, comprobar su coherencia, advertir si están fuera de ruta sin impedir el cambio y notificarlo al repartidor. |

### 4.9. Aplicación del repartidor y comunicación de entrega

| **ID**     | **Requisito funcional**                                                                                                                    |
|------------|--------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-49**  | Permitir al repartidor consultar sus rutas y pedidos asignados.                                                                            |
| **RF-51**  | Registrar la recepción de paquetes.                                                                                                        |
| **RF-52**  | Registrar la entrega desde la app móvil y verificarla mediante DNI y firma del receptor, sujeto a validación de privacidad y alternativas. |
| **RF-55**  | Notificar al repartidor en tiempo real la cancelación de un pedido que está en reparto.                                                    |
| **RF-56**  | Gestionar la recogida de paquetes correspondientes a devoluciones.                                                                         |
| **RF-130** | Permitir enviar notificaciones o mensajes al repartidor desde la aplicación.                                                               |
| **RF-131** | Permitir comunicación bidireccional entre el repartidor y el cliente para resolver dudas.                                                  |

### 4.10. Puntos físicos de recogida

| **ID**    | **Requisito funcional**                                                              |
|-----------|--------------------------------------------------------------------------------------|
| **RF-58** | Gestionar puntos físicos de recogida: dar de alta, activar y desactivar.             |
| **RF-61** | Permitir a los comercios solicitar convertirse en puntos de recogida.                |
| **RF-17** | Permitir al administrador aprobar solicitudes y dar de alta comercios colaboradores. |
| **RF-63** | Permitir a los clientes consultar los puntos de recogida disponibles.                |
| **RF-64** | Permitir enviar y recibir paquetes mediante puntos físicos de recogida.              |

### 4.11. Portal, devoluciones y cancelaciones

| **ID**     | **Requisito funcional**                                                                                                                                                                                              |
|------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-70**  | Permitir consultar el historial completo del cliente.                                                                                                                                                                |
| **RF-71**  | Permitir consultar las facturas del cliente.                                                                                                                                                                         |
| **RF-73**  | Permitir solicitar devoluciones.                                                                                                                                                                                     |
| **RF-74**  | Permitir cancelar pedidos, incluso durante su reparto. Durante el reparto, el paquete cancelado se queda en la furgoneta y vuelve a la sede al final de la ruta (Logística, 17 dic 2026; §7.3). |
| **RF-75**  | Gestionar devoluciones como envíos independientes, desde su traslado al centro logístico hasta el destino de devolución correspondiente.                                                                             |
| **RF-57**  | Comprobar el pago del envío de devolución y habilitar su recogida únicamente cuando proceda según las condiciones aplicables; bloquear la admisión no autorizada tanto en la app de reparto como en el punto físico. |
| **RF-78**  | Controlar el plazo permitido para solicitar devoluciones.                                                                                                                                                            |
| **RF-82**  | Impedir la entrega de pedidos cancelados durante el reparto y gestionar su retorno al almacén.                                                                                                                       |
| **RF-135** | **[PROPUESTA · RF-135, RN-26]** Mostrar en la simulación un mapa con la ubicación del repartidor durante todo el reparto de forma predeterminada (umbral N = 0). Con N positivo, mostrarla cuando queden menos de N paradas antes de la entrega. Si la furgoneta no se muestra, el mapa indica el almacén para las órdenes sin recogidas en `recibida`, `en_preparacion` o con ruta pendiente de salir, y para las órdenes en `incidencia` cuyo último intento de entrega fue `direccion_erronea`, `ausente`, `rechazado` o `sin_firma` (PI-34, PI-49, PI-50). En pedidos con stock del vendedor (PI-120) y envíos directos (RF-145) en `recibida` o `recogida_pendiente`, muestra la localidad y el centro del primer código postal de recogida, redondeado a tres decimales (PI-110). Lo ve cualquier persona con el número de seguimiento, y el comprador recibe además avisos con la posición en su correo, por la cuenta de Gmail y solo en momentos clave: al salir a reparto, al quedar menos de N paradas y al entregar (Logística y Product Owner, 17 dic 2026; PI-110, RN-20). |

### 4.12. Propuestas de ampliación pendientes de aprobación

| **ID**     | **Requisito funcional**                                                                                                                                                  |
|------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-136** | Registrar incidencias logísticas (pérdida, daño, entrega fallida), responsables, estado y resolución, con vínculo al envío. Las registran el repartidor y el personal de almacén y las resuelve una persona de Logística con ese rol. Aprobado por Logística el 17 dic 2026 (PI-21, PI-58). |
| **RF-137** | Registrar el mantenimiento de los vehículos: revisiones, ITV, averías y otras entradas en taller, con taller, fechas de entrada y salida, kilómetros, coste y factura, y la fecha de la próxima revisión y de la próxima ITV de cada vehículo. Cuando falten N días para una de ellas, la aplicación avisa a Logística con un aviso interno (N es un parámetro). Aprobado por el Product Owner el 16 dic 2026 (PI-111). |
| **RF-138** | Propuesta por validar: permitir recuperar documentos o información ante pérdida accidental; mecanismo y plazos por definir (PI-74, PI-93).                               |

Redsys es la pasarela actual; el alcance de su integración sigue pendiente. Los RF-136 y RF-138 son propuestas añadidas en esta revisión, no requisitos aprobados; RF-137 lo aprobó el Product Owner el 16 dic 2026.

### 4.13. Marketplace y orden de envío a Logística [PROPUESTA · RL2]

Propuestas de la 2ª reunión con Logística (15 dic 2026, RL2 §2–§5). Reabren PI-09 y siguen siendo propuestas hasta que las aprueben ambos departamentos y se cierre el MVP (PI-80). Marketplace y Logística son bloques separados que solo se comunican por interfaz, dentro del mismo servidor (ADR-0015, RNF-03).

| **ID**     | **Requisito funcional**                                                                                                                                                                                                                                                       |
|------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RF-142** | [PROPUESTA · RL2] Ofrecer un escaparate del Marketplace, de acceso público y sin sesión, con los artículos del catálogo, su precio e impuesto y su disponibilidad; el comprador los añade a un carrito y confirma la compra con su cuenta de cliente (RF-30, RF-113, RL2 §2–§3). Sin API pública ni pago real en esta fase (PI-123, PI-112). Logística aprobó el 17 dic 2026 los vendedores externos (PR 100); falta que lo confirme Ventas (PI-09). |
| **RF-143** | [PROPUESTA · RL2] Al confirmar una compra en el Marketplace, crear sin pasos manuales el pedido comercial (canal «marketplace», con el precio y el impuesto copiados del catálogo, RN-22) y una orden de envío de Logística con el manifiesto: unidades, origen de la mercancía (almacén propio o vendedor), destino, plazo de entrega y estado. La orden es distinta del pedido (RF-20, RF-18) y Logística la trata con su propio lenguaje: admisión, transporte, ruteo y entrega, nunca venta (RL2 §4, §6.3). Enrutado real según el origen del stock en PI-120. |
| **RF-144** | [PROPUESTA · RL2] Devolver al comprador el estado de la orden de envío: lo ve en «Mis compras» y en el seguimiento público por número de pedido (RF-26, PI-71), y recibe un aviso en cada cambio (RF-88). Esquema de eventos de retorno en PI-122. |
| **RF-145** | [PROPUESTA · RL2] Permitir que un cliente dado de alta, particular o empresa, contrate con su cuenta un envío directo desde el portal de Logística, sin pasar por el Marketplace: cotización pública sin sesión con el tipo de paquete, el peso y los códigos postales (precio del tramo de tarifa vigente, RF-24, y fecha estimada, RF-28), recogida en su dirección o en la que indique y entrega a domicilio, código de seguimiento y pago simulado sin pasarela (RF-19). El envío no cita ningún pedido comercial (RF-18, RN-22); Logística lo gestiona en su bandeja junto a las órdenes del Marketplace y entra en el reparto automático una vez pagado; cada cambio de estado avisa al cliente (RF-88), que puede cancelarlo hasta que se recoja (RN-10). Lo pidió RL2 §3 y Logística lo confirmó en la 3ª reunión (PI-124). Rescatado de la PR 100 el 18 dic 2026. Plazos [PROVISIONAL · PI-31]; pago real en PI-112. |
| **RF-146** | [PROPUESTA] Vendedores externos del Marketplace: un cliente dado de alta por administración (PI-68) propone productos para vender rellenando una ficha (nombre, descripción, marca, EAN, precio sin impuestos, peso y medidas) y sigue su estado. Administración revisa cada ficha: la publica, fijando el precio de venta y el impuesto, o la rechaza con un motivo que el cliente lee para corregirla y volver a enviarla; también puede retirar de la venta un producto publicado, y el cliente retirar el suyo. Al publicarla se crea el artículo del catálogo con la mercancía en el local del cliente (origen «vendedor», sin existencias propias) y Logística la recoge allí al venderse (RF-143). Cada paso queda en la auditoría (RF-106) y se avisa a la otra parte (RF-88). [PROVISIONAL · PI-119] El cliente figura como proveedor del artículo, reconocido por su documento fiscal, sin comisión ni liquidación hasta que se acuerden (PI-112). Petición del Product Owner del 18 dic 2026; recoge los vendedores externos de la PR 100, que se descarta (su solicitud pública de vendedor chocaba con PI-68). Falta el sí de Ventas (PI-09). |
| **RF-147** | [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123] Ofrecer a las empresas cliente una API en la red local para contratar y seguir sus envíos directos (RF-145) desde sus propios sistemas, sin entrar en el portal. Logística emite a una empresa cliente de alta y con cuenta del portal una o varias claves (como mucho 5 activas), que se enseñan una sola vez, se guardan cifradas y se revocan sin borrarse (RNF-08); la empresa las envía en la cabecera `X-Api-Key`. Con la clave puede contratar, listar, consultar, pagar (simulado) y cancelar sus envíos directos, con los mismos permisos que su cuenta del portal. Lo pidió RL2 §3 y §6.5; Logística pidió en la 3ª reunión que el acceso de empresas de fuera se simule en la red local (RNF-18). Las operaciones definitivas (PI-121) y el procedimiento de alta de claves (PI-123) siguen pendientes. Rescatado de la PR 100 el 18 dic 2026. |
| **RF-148** | [PROPUESTA] La empresa vendedora del Marketplace recibe la orden de su venta y decide si el envío lo hace la logística de amaSón o su propio transportista (logística externa). Si elige su transportista, la orden de Logística no entra en el reparto y la empresa informa del seguimiento. Decisión del Product Owner del 17 dic 2026; enlaza con RF-143, PI-120 y los vendedores externos de la PR 100 (que propone RF-145 a RF-147). |

## 5. Requisitos no funcionales (RNF)

| **ID**     | **Categoría**  | **Requisito**                                                                                                                                |
|------------|----------------|----------------------------------------------------------------------------------------------------------------------------------------------|
| **RNF-01** | Usabilidad     | Interfaz intuitiva para usuarios acostumbrados a Excel y software antiguo; filtros combinables sencillos y panel comprensible de un vistazo. |
| **RNF-03** | Rendimiento    | Debe funcionar correctamente en portátiles de gama media-baja.                                                                               |
| **RNF-04** | Capacidad      | Debe soportar aproximadamente 50 usuarios internos.                                                                                          |
| **RNF-05** | Seguridad      | Proteger los datos sensibles y aplicar el control de acceso de RF-14 y RF-16.                                                                |
| **RNF-07** | Legalidad      | Debe cumplir la normativa aplicable.                                                                                                         |
| **RNF-08** | Integridad     | Debe evitar la pérdida de información y documentos.                                                                                          |
| **RNF-09** | Diseño         | Debe presentar una imagen moderna y renovada.                                                                                                |
| **RNF-10** | Documentación  | Debe disponer de un manual de usuario comprensible que recoja todas las funcionalidades de la aplicación, explique cómo utilizar cada una e incluya capturas de pantalla e imágenes que faciliten su comprensión. El manual explica también cómo se presentan y gestionan los textos e imágenes de la aplicación guardados en la base de datos (RF-139, RF-140). Ampliado el 14 dic 2026 a petición del Product Owner. |
| **RNF-11** | Compatibilidad | Debe disponer de acceso desde dispositivos móviles para las operaciones de reparto.                                                          |
| **RNF-12** | Rendimiento    | El seguimiento y las notificaciones críticas deben funcionar en tiempo real.                                                                 |
| **RNF-13** | Auditabilidad  | Proteger la integridad del registro de auditoría de RF-106 y restringir su consulta; retención de un año (PI-94).                                  |
| **RNF-14** | Privacidad     | El mapa del cliente debe mostrar únicamente la información necesaria de su entrega; alcance y protección pendientes de definir.              |
| **RNF-16** | Internacionalización | El sistema debe estar preparado para varios idiomas y monedas: los importes se registran con su moneda y los textos de la interfaz son traducibles y se guardan por idioma en la base de datos (RF-139). La primera versión se entrega en español y en euros; idiomas, monedas y conversión de divisas por definir (PI-113). Añadido el 11 dic 2026 a petición del Product Owner. |
| **RNF-17** | Comunicaciones | La aplicación debe dar un uso real a estos protocolos de red: HTTP/HTTPS para la API y las aplicaciones (HTTPS fuera del equipo de desarrollo); WebSocket para los avisos y el seguimiento en tiempo real (RNF-12); SMTP para enviar correo, también entre trabajadores: el correo que se envía desde la aplicación viaja por el servidor SMTP propio, que lo deja en el buzón de cada destinatario (decisión del Product Owner del 16 dic 2026); POP3/IMAP para recibir y consultar el correo (RF-93); FTP/SFTP para subir y bajar documentos (RF-141); SSH como transporte cifrado de SFTP y para administrar el servidor, y Telnet con un uso acotado (PI-118). DNS no se exige como parte de la aplicación. Ninguna contraseña ni dato sensible viaja sin cifrar fuera del propio equipo (RNF-05). Añadido el 14 dic 2026 a petición del Product Owner. Desde el 16 dic 2026 todos estos servicios funcionan solo en la red local (RNF-18). |
| **RNF-18** | Despliegue     | La aplicación se usa solo dentro de la red local de la empresa, con servidor propio y sin servicios en la nube: el servidor de la aplicación, el acceso SFTP a los documentos (RF-141) y el correo corporativo (RF-93, RF-100) funcionan en un equipo propio y no se publican en Internet ni pasan por túneles ni servicios de terceros. El correo entre trabajadores es interno, sin servicios externos ni de pago, y viaja por el servidor SMTP propio (RNF-17). La única conexión a Internet es la de la base de datos MariaDB proporcionada y, solo para el correo con el exterior (RF-95, RF-96), una cuenta gratuita de Gmail: el Product Owner decidió el 16 dic 2026 que el correo debe poder hablar con el exterior y que esa cuenta se mantiene, solo con quien esté dado de alta como colaborador validado o contacto de confianza (PI-86, RF-96, ver §10), y con los clientes y comercios dados de alta para los avisos automáticos en momentos clave: confirmación de compra con su factura y seguimiento del envío (RF-135, RF-88, PI-86, 17 dic 2026). Los documentos se guardan en el disco del propio servidor, sin servicios de almacenamiento aparte (ADR-0020). Requisito del cliente comunicado por el Product Owner el 16 dic 2026. |

Pendiente concretar criterios medibles de aceptación (tiempos de respuesta, concurrencia, disponibilidad, recuperación y actualización).

## 6. Reglas de negocio (RN)

| **ID**    | **Regla de negocio**                                                                                                                                                                                     |
|-----------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **RN-01** | Un vehículo debe ser adecuado para el peso y las características del paquete asignado.                                                                                                                   |
| **RN-02** | La entrega debe verificarse mediante DNI y firma.                                                                                                                                                        |
| **RN-03** | La empresa solicita que el cliente pague el envío de devolución antes de su recogida; ni repartidor ni punto físico lo admiten sin pago cuando sea exigible. Excepciones y legalidad pendientes (RF-57). |
| **RN-07** | Las devoluciones se gestionan como envíos independientes.                                                                                                                                                |
| **RN-08** | Las devoluciones pasan por el centro logístico.                                                                                                                                                          |
| **RN-09** | Plazo solicitado: máximo tres días para devolver; no aplicar como límite general sin validar derechos aplicables y excepciones (PI-55/56).                                                               |
| **RN-10** | Si un pedido se cancela durante el reparto, no debe entregarse y debe regresar al almacén.                                                                                                               |
| **RN-11** | No es obligatorio registrarse para consultar el estado de un envío.                                                                                                                                      |
| **RN-12** | Determinados clientes pueden acumular pagos hasta una fecha de cobro establecida.                                                                                                                        |
| **RN-13** | Los comercios colaboradores deben ser dados de alta por un administrador tras realizar una solicitud.                                                                                                    |
| **RN-14** | Las alertas por desviaciones de ruta deben ser configurables.                                                                                                                                            |
| **RN-15** | Un repartidor puede realizar entregas y recogidas de devoluciones en la misma ruta.                                                                                                                      |
| **RN-16** | Las altas, bajas y modificaciones administrativas se realizan manualmente.                                                                                                                               |
| **RN-17** | Los permisos se conceden y retiran manualmente, por rol y departamento.                                                                                                                                  |
| **RN-18** | Los archivos se guardan y eliminan manualmente; no se automatizan estas operaciones.                                                                                                                     |
| **RN-19** | El correo de los trabajadores se limita a comunicaciones dentro de amaSón y con colaboradores validados y registrados (aclaración del 13 dic 2026). |
| **RN-20** | Solo los rangos superiores (administrador, superadministrador y jefes de departamento) reciben el correo de remitentes no registrados, y lo reciben como solicitud. El correo externo solo se envía a colaboradores validados o a contactos de confianza (aclaración del 13 dic 2026). Excepción (17 dic 2026, Product Owner): los avisos automáticos de seguimiento a los clientes dados de alta (RF-135, PI-110). **Ampliación (17 dic 2026, Product Owner):** la excepción cubre todos los avisos automáticos del sistema a los clientes y comercios dados de alta que se envían también por correo: la confirmación de la compra con su factura (PI-65) y los momentos clave del envío o la devolución (RF-88). Los trabajadores reciben los avisos solo en la aplicación y quien no está dado de alta no recibe correo (ADR-0025). **Ampliación (18 dic 2026, Product Owner):** la excepción cubre también el correo de bienvenida que recibe una sola vez cada cliente o comercio al cambiar su contraseña inicial; el trabajador recibe su bienvenida en el buzón corporativo, no por Gmail (PI-68, ADR-0025). |
| **RN-21** | Los interesados en colaborar solicitan el alta antes de habilitar comunicaciones externas con ellos. Los clientes del portal no se registran ellos mismos: solicitan el alta y se la da administración (PI-68, 17 dic 2026); no intervienen en el correo (aclaración del 13 dic 2026). |
| **RN-22** | Un pedido puede incluir varios artículos; el flujo comercial distingue pedido, albarán, factura y pago.                                                                                                  |
| **RN-23** | Una factura puede agrupar varios albaranes, con un periodo de hasta tres meses según el cliente (condición solicitada, pendiente de validación).                                                         |
| **RN-24** | Los jefes de departamento deben poder acceder a documentos generados por otros departamentos: consultan los de todos y modifican solo los del suyo; los datos sensibles quedan fuera de ese acceso (§8.1). |
| **RN-25** | Administración puede añadir una parada fuera de la ruta, incluso tras recibir una advertencia.                                                                                                           |
| **RN-26** | **[PROPUESTA · RF-135, RN-26]** La posición de la furgoneta se muestra desde que sale la ruta hasta que la parada deja de estar pendiente si el umbral es 0. Si es positivo, se muestra cuando quedan menos paradas pendientes antes de la del cliente que el umbral (PI-109). Si la furgoneta no se muestra, el mapa indica el almacén para las órdenes sin recogidas en `recibida`, `en_preparacion` o con ruta pendiente de salir, y para las órdenes en `incidencia` cuyo último intento de entrega fue `direccion_erronea`, `ausente`, `rechazado` o `sin_firma` (PI-34, PI-49, PI-50). En pedidos con stock del vendedor (PI-120) y envíos directos (RF-145) en `recibida` o `recogida_pendiente`, muestra la localidad y el centro del primer código postal de recogida, redondeado a tres decimales (PI-110). |
| **RN-27** | Ningún texto ni imagen que vea el usuario se escribe fijo en el código: la aplicación los lee de la base de datos por su clave. Si un contenido falta o no se puede leer, se muestra una versión de respaldo y el fallo queda registrado, nunca una pantalla vacía (14 dic 2026; RF-139, RNF-08). |
| **RN-28** | El cliente puede modificar o borrar un archivo que ha subido a su zona de documentos (RF-150) durante 30 minutos desde la subida. Pasado ese plazo solo puede hacerlo un responsable de amaSón, a petición del cliente; el archivo no se borra para siempre, va a la papelera (PI-93, RNF-08). Decisión del Product Owner del 17 dic 2026. |

Pendiente de validación normativa: plazo y coste de devoluciones, DNI, geolocalización y auditoría de trabajadores, datos sensibles de RR. HH. y plazos de facturación. Se registran como peticiones, no como reglas definitivas ni asesoramiento legal.

## 7. Procesos principales del negocio

Flujos propuestos, pendientes de validación.

### 7.1. Envío de un paquete

Solicitud de envío → Registro e identificación → Recepción y clasificación logística → Asignación de vehículo y repartidor → Generación de ruta → En reparto → Verificación mediante DNI y firma → Entregado.

### 7.2. Devolución

Solicitud → Comprobación de condiciones → Comprobación del pago. Si no está pagado, no se admite la recogida. Si está pagado, se autoriza la recogida por repartidor o punto de recogida → Centro logístico → Destino de devolución.

### 7.3. Cancelación durante el reparto

Cliente cancela → El sistema recibe la cancelación → Notificación inmediata al repartidor → Se impide la entrega → El paquete se queda en la furgoneta y vuelve a la sede al terminar la ruta (Logística, 17 dic 2026).

### 7.4. Flujo comercial y facturación

Pedido (uno o varios artículos) → Albarán → Factura (puede agrupar varios albaranes) → Pago según modalidad. Deben conservarse las relaciones entre documentos y operaciones. La gestión registra reclamaciones y reembolsos cuando corresponda.

### 7.5. Modificación de ruta

Administración añade o modifica parada → Sistema comprueba coherencia → Si está fuera de ruta, avisa a administración (puede continuar) → Se comunica el cambio al repartidor. En la simulación, el cliente ve el mapa cuando faltan menos de siete paradas.

## 8. Roles identificados

| **Rol**                      | **Responsabilidades iniciales**                                                       |
|------------------------------|---------------------------------------------------------------------------------------|
| **Superadministrador**       | Administración general del sistema.                                                   |
| **Administrador**            | Gestión del sistema, permisos y colaboradores.                                        |
| **Administrativo**           | Información, documentos, clientes y facturas.                                         |
| **Empleado de logística**    | Pedidos, paquetes y operaciones logísticas.                                           |
| **Empleado de almacén**      | Inventario, entradas y salidas.                                                       |
| **Repartidor**               | Entregas, recogidas, rutas y confirmaciones.                                          |
| **Cliente registrado**       | Envíos, historial, facturas y devoluciones.                                           |
| **Cliente no registrado**    | Consulta del estado de un envío.                                                      |
| **Comercio colaborador**     | Gestión de paquetes en puntos físicos de recogida.                                    |
| **Empleado de compras**      | Gestión de artículos, proveedores y compras.                                          |
| **Empleado de ventas**       | Gestión de clientes y pedidos comerciales; consulta los albaranes de sus pedidos, sin gestionarlos. |
| **Empleado de contabilidad** | Facturación, albaranes y operaciones económicas.                                      |
| **Jefe de departamento**     | Gestiona su departamento y consulta los documentos generados por los demás (§8.1). |

Se solicita separación por departamento y rol, concesión manual y acceso transversal de los jefes a documentos generados por otros departamentos. Las reglas generales quedaron decididas el 13 dic 2026 (§8.1). La tabla completa de permisos por rol está en [`permisos/matriz-permisos.md`](permisos/matriz-permisos.md), aprobada por el Product Owner el 13 dic 2026 (PI-67); los cambios posteriores entran por PR.

### 8.1. Reglas de permisos acordadas (13 dic 2026)

Decididas por el Product Owner en la página de decisiones de permisos (P-01 a P-23). Concretan RF-11, RF-14, RF-16, RF-108, RN-17 y RN-24.

1. **Acciones (P-01).** Sobre cada tipo de dato se distinguen ver, crear, modificar, dar de baja y eliminar definitivamente (PI-98), más las acciones propias de cada módulo.
2. **Ámbito (P-02).** Un empleado trabaja, por defecto, solo con los datos de su departamento; ver los de otro exige una concesión expresa.
3. **Jefes de departamento (P-03).** Consultan los documentos de todos los departamentos y modifican solo los del suyo, salvo que el superadministrador les dé acceso de edición a otro departamento concreto.
4. **Quién concede (P-04).** Solo el administrador y el superadministrador conceden y retiran permisos; un jefe lo solicita.
5. **Datos sensibles (P-05).** Recursos humanos, DNI y firma, y datos de pago solo se ven con un permiso sensible concedido expresamente; no entran en el acceso transversal de los jefes y cada consulta queda en la auditoría. Su tratamiento sigue pendiente de validación legal (PI-112).
6. **Sin permisos personales (P-06, P-20).** En la primera versión todo se concede por rol y departamento. Una excepción se resuelve con otro rol, salvo en las carpetas de documentos, donde el privilegio se da también a un usuario concreto (RF-149, 17 dic 2026); el administrador puede crear roles nuevos además de los de este apartado, que no se pueden borrar.
7. **Administrador y superadministrador (P-07).** El superadministrador lo puede todo. El administrador no puede crear ni modificar superadministradores ni cambiar los parámetros del sistema.
8. **Eliminación definitiva (P-08).** Pueden eliminar definitivamente el superadministrador, el administrador y cada jefe en su departamento; el resto solo da de baja o envía a la papelera (PI-93, PI-98).
9. **Ventas y albaranes (P-09).** Ventas consulta los albaranes de sus pedidos sin crearlos ni cambiarlos; contabilidad los gestiona.
10. **Varios roles (P-10, P-19).** Una persona puede tener varios roles, cada uno en un departamento, y sus permisos se suman. Un rol puede asignarse con fecha de fin; concederlo sigue siendo manual (RN-17).
11. **Auditoría (P-11).** El administrador y el superadministrador consultan toda la auditoría; cada jefe, la de su departamento (PI-94).
12. **Altas y bajas de usuarios (P-12, P-13).** Un jefe da altas en su departamento y solo asigna roles de empleado (PI-68); los roles de administrador, jefe y superadministrador los asigna administración. Las bajas las da administración a solicitud del jefe. Los clientes del portal no se registran ellos mismos: solicitan el alta y se la da administración (PI-68, 17 dic 2026, sustituye lo decidido el 13 dic).
13. **Externos (P-14, P-15).** El comercio colaborador ve de cada paquete de su punto solo el código, el nombre del destinatario y el estado. El repartidor ve solo sus rutas y entregas asignadas.
14. **Documentos (P-16, sustituida el 17 dic 2026).** Los privilegios sobre documentos se dan por carpeta, a usuarios y a roles, con los niveles oculto, leer, escribir y gestionar, heredados hacia abajo (RF-149). El departamento ya no da acceso por sí solo: quien no tiene privilegio en una rama no la ve. Los clientes y empresas solo entran en la parte pública de su zona y ven lo que han subido ellos, y, desde su primera compra, sus facturas en la carpeta «Facturas», solo para leer (RF-150, RN-28; ampliación del 21 dic 2026). Los jefes ya no ven los documentos de otros departamentos por ser jefes: lo hacen con los privilegios que se les den en esas ramas (P-03, RN-24 y RF-108 se aplican así a los documentos; confirmado por el Product Owner el 17 dic 2026).
15. **Pagos aplazados (P-17).** Los autorizan administración, el superadministrador y los jefes de contabilidad y de ventas (PI-64), que también cambian el periodo de facturación de un cliente (PI-103).
16. **Recursos humanos (P-18).** No es un departamento aparte: queda dentro de administración y sus datos se protegen con permisos sensibles.
17. **Efecto y control (P-21, P-22).** Un cambio de permisos o una baja surten efecto al instante. No hay doble confirmación: basta con que la operación quede en la auditoría.

## 9. Pendientes de investigación (PI)

Registro único de investigación: Resuelto = respuesta suficiente para esta fase; Parcial = respuesta con detalles pendientes; Pendiente = sin respuesta suficiente. Las respuestas resueltas se conservan como historial, no como trabajo abierto. Los IDs fusionados figuran en el anexo.

### 9.1. Administración y gestión

| **ID**    | **Cuestión pendiente**                                                                                                                                                                            | **Estado** |
|-----------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-01** | ¿Qué documentos y archivos se gestionan exactamente? — Excel y Word; gestión de archivos integrada. **Respuesta (11 dic 2026; prototipo, pestaña PI):** Excel, word y docs. | Resuelto |
| **PI-02** | ¿Qué datos debe contener el perfil de un cliente? — Solicitan todos los datos; definir campos y obligatoriedad. **Respuesta (11 dic 2026; prototipo, pestaña PI):** Nombre, apellido, correo, dni, calle, telefono, foto de perfil | Resuelto |
| **PI-03** | ¿Qué datos debe contener el perfil de un trabajador? — Perfil completo; definir campos y datos de RR. HH. **Respuesta (11 dic 2026; prototipo, pestaña PI):** Lo mismo que el de cliente, ademas de sector y estado trabajador :alta, baja | Resuelto |
| **PI-04** | ¿Qué datos se guardan de los artículos? — Precio, existencias y datos del artículo; concretar ficha. **Respuesta (11 dic 2026; prototipo, pestaña PI):** tamaño, descripcion, precio, fabricante etc | Resuelto |
| **PI-05** | ¿Qué información histórica, formatos y volúmenes habrá que migrar? AmaSón migra sus datos; el equipo diseña estructura y usa datos ficticios. Falta definir el conjunto de datos y su validación. **Respuesta (11 dic 2026; prototipo, pestaña PI):** todo | Resuelto |
| **PI-06** | ¿Qué tipos de facturas, albaranes e informes necesitan? — Facturas básicas, agrupación de albaranes; concretar modelos e informes. **Respuesta (11 dic 2026; prototipo, pestaña PI):** basicas | Resuelto |
| **PI-07** | ¿Cómo debe funcionar la comunicación entre departamentos? — Correo corporativo y mensajería interna; reglas y canales por concretar. **Respuesta (11 dic 2026; prototipo, pestaña PI):** correo corporativo interno, para solo comunicarse con gente con correo corporativo, solo peude enviar y recibir a correo corporativo. Correo externo para poder enviar correos a gente de corporativo y RECIBIR correos externos. **Aclaración (13 dic 2026; Product Owner):** todos los trabajadores tienen correo corporativo y escriben, además, a los colaboradores validados; el correo de remitentes no registrados solo llega a los rangos superiores, como solicitud (RF-95, RF-96, RF-98). | Resuelto |
| **PI-08** | ¿Qué procesos administrativos necesitan control manual? — Altas, bajas, modificaciones, permisos y archivos manuales; automatizar facturas solicitadas. **Respuesta (11 dic 2026; prototipo, pestaña PI):** todo lo de v0.3 | Resuelto |

### 9.2. Pedidos y actividad comercial

| **ID**    | **Cuestión pendiente**                                                                                                                                   | **Estado** |
|-----------|----------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-09** | ¿Se necesita una tienda online completa o únicamente un portal logístico? — Distribución mediante dropshipping; sin tienda propia. **Reabierto (15 dic 2026; RL2 §2–§4):** la 2ª reunión con Logística pide un Marketplace con escaparate público, carrito y compra que deriva el despacho a Logística. Se recoge como propuesta en RF-142 a RF-144; falta que lo aprueben ambos departamentos y decidir si el Marketplace admite vendedores externos (PI-119, PI-123). **Respuesta de Logística (3ª reunión, 17 dic 2026):** sí al Marketplace y sí a los vendedores externos en esta fase (PR 100, RF-142). Falta que lo confirme Ventas. | Parcial |
| **PI-10** | ¿Cómo se registrarán los pedidos recibidos por teléfono y correo electrónico? **Respuesta (11 dic 2026; prototipo, pestaña PI):** igual que los recibidos online | Resuelto |
| **PI-11** | ¿Qué información debe contener cada pedido y paquete? — Pedido comercial: cliente, artículos, precio, fecha, total e impuestos; faltan datos de paquete. | Parcial    |
| **PI-12** | ¿Cuáles serán los estados de un pedido? **Respuesta (11 dic 2026; prototipo, pestaña PI):** en preparacion, preparado, enviado, en reparto, recibido, problema o fallo. **Equivalencia (16 dic 2026; ADR-0023):** se usa una sola lista, la de las órdenes de envío: *en preparación* → `en_preparacion`, *preparado* → `en_transito` (preparado y asignado a ruta), *enviado* y *en reparto* → `en_reparto`, *recibido* → `entregada`, *problema o fallo* → `incidencia`. | Resuelto |
| **PI-13** | ¿Un pedido puede contener varios paquetes? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si | Resuelto |
| **PI-14** | ¿Cómo se diferencia un pedido comercial de una solicitud de envío particular? **Respuesta (11 dic 2026; prototipo, pestaña PI):** por etiqueta | Resuelto |
| **PI-15** | ¿Qué tipos de paquetería existen (cartas, paquetes, etc.) y cómo se calculan sus tarifas de envío? **Respuesta (11 dic 2026; prototipo, pestaña PI):** tarifa fija customizable, tamaños de paquete y pesos **Respuesta de Logística (3ª reunión, 17 dic 2026):** todo configurable: tipos y tarifas por tamaño, peso, extras y otros conceptos que defina Logística (RF-24). | Resuelto |
| **PI-16** | ¿Qué significa exactamente que la empresa se autoabastece? **Respuesta (11 dic 2026; prototipo, pestaña PI):** que pueden comprar stock para tener en su inventario | Resuelto |

### 9.3. Almacén e inventario

| **ID**    | **Cuestión pendiente**                                                                                                    | **Estado** |
|-----------|---------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-17** | ¿Cómo está organizado físicamente el almacén? **Respuesta (11 dic 2026; prototipo, pestaña PI):** como un almacen normal | Resuelto |
| **PI-18** | ¿Hay que registrar la ubicación exacta de cada paquete? **Respuesta (11 dic 2026; prototipo, pestaña PI):** dentro de lo posible | Resuelto |
| **PI-19** | ¿Cómo se realizan las entradas y salidas de mercancía? **Respuesta (11 dic 2026; prototipo, pestaña PI):** por orden de ruta las salidas, las entradas segun envien | Resuelto |
| **PI-20** | ¿Hay que gestionar el stock de artículos además de los paquetes? — Sí, stock de artículos y alertas de existencias bajas. **Respuesta (11 dic 2026; prototipo, pestaña PI):** si | Resuelto |
| **PI-21** | ¿Cómo se gestionan los paquetes perdidos o dañados? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se gestiona y registra la incidencia segun ubicacion emitida por el repartidor o si es en almacen. | Resuelto |
| **PI-22** | ¿Cómo se realizan los inventarios? **Respuesta (11 dic 2026; prototipo, pestaña PI):** automatizados, escaneando qr en la entrada | Resuelto |
| **PI-23** | ¿Existe realmente una cinta transportadora que deba integrarse con el software? **Respuesta (11 dic 2026; prototipo, pestaña PI):** supuestamente si | Resuelto |

### 9.4. Vehículos y rutas

| **ID**    | **Cuestión pendiente**                                                                                                                    | **Estado** |
|-----------|-------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-24** | ¿Cuántos vehículos tienen y de qué tipos? — 10 furgonetas.                                                                                | Resuelto   |
| **PI-25** | ¿Cuál es la capacidad de carga de cada vehículo? **Respuesta (11 dic 2026; prototipo, pestaña PI):** 500kg | Resuelto |
| **PI-26** | ¿Qué información se debe registrar de cada vehículo? **Respuesta (11 dic 2026; prototipo, pestaña PI):** estado, matricula, conductor asignado, localizacion, taller asignado, kms realizados | Resuelto |
| **PI-27** | ¿Cuántos repartidores existen? **Respuesta (11 dic 2026; prototipo, pestaña PI):** 15 | Resuelto |
| **PI-28** | ¿Qué horarios y zonas de reparto tienen? **Respuesta (11 dic 2026; prototipo, pestaña PI):** simulado | Resuelto |
| **PI-29** | ¿Qué criterio debe priorizar la optimización de rutas: distancia, tiempo o coste? **Respuesta (11 dic 2026; prototipo, pestaña PI):** distancia y tiempo | Resuelto |
| **PI-30** | ¿Se podrán modificar manualmente las rutas automáticas? — Administración puede añadir y modificar paradas; aviso si quedan fuera de ruta. | Resuelto   |
| **PI-31** | ¿Cómo se calcularán las fechas estimadas de entrega? **Respuesta (11 dic 2026; prototipo, pestaña PI):** por distancia | Resuelto |
| **PI-32** | ¿Qué indicadores se utilizarán para medir la efectividad del reparto? **Respuesta (11 dic 2026; prototipo, pestaña PI):** tu mandas | Resuelto |

### 9.5. Seguimiento y simulación

| **ID**    | **Cuestión pendiente**                                                                                                                         | **Estado** |
|-----------|------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-33** | ¿El seguimiento real se realizará mediante GPS del móvil o dispositivos del vehículo? **Respuesta (11 dic 2026; prototipo, pestaña PI):** gps del movil | Resuelto |
| **PI-34** | ¿Cómo debe funcionar exactamente la simulación? — Simulación de vehículos y mapa para cliente a menos de siete paradas; falta diseño. **Respuesta (16 dic 2026; el Product Owner pide aplicar las decisiones del equipo; ADR-0023):** un solo centro logístico (`ALM-MLG-01`, Málaga) que prepara y reparte, sin delegaciones. El envío avanza solo por sus estados con la misma lógica de rutas, alertas y avisos que usarán los repartidores reales; solo se simula el mundo físico: la preparación, el movimiento de la furgoneta y lo que pasa en cada puerta (RF-40, RF-48). El simulador viene con el servidor, arranca apagado y se enciende y apaga desde la pantalla «Tráfico»; solo toca las órdenes creadas después de encenderlo por primera vez. Hay un solo reloj, la hora real, con un multiplicador de velocidad configurable (x1, x10, x60…) que acorta las esperas; nunca se guardan fechas futuras. La posición de la furgoneta se calcula en memoria cada 2 s y se envía por WebSocket; se guarda al salir, en cada parada y cada minuto a x1 (PI-35). Tras un cambio manual de estado, la orden sigue sola si el estado es normal, se para en incidencia hasta que alguien la resuelva y, si se cancela, sale de la ruta (RF-74). Como mucho dos intentos de entrega (PI-50). **Respuesta de Logística (3ª reunión, 17 dic 2026):** confirmado: una sola sede. | Resuelto |
| **PI-35** | ¿Cada cuánto tiempo se actualizará la ubicación? **Respuesta (11 dic 2026; prototipo, pestaña PI):** 1 minuto | Resuelto |
| **PI-36** | ¿Qué umbral de desviación activa la alerta? Se mencionaron 50 km como estimación, no como valor definitivo; concretar frecuencia y tolerancia. **Respuesta (11 dic 2026; prototipo, pestaña PI):** 50 km aprox **Propuesta provisional (16 dic 2026; ADR-0023):** 1 km de desvío respecto a la línea de la ruta (parámetro `reparto.alerta_desvio_km`), comprobado con cada posición recibida y con una sola alerta por episodio. | Parcial |
| **PI-37** | ¿Cómo se controlarán las paradas prolongadas y los descansos autorizados? **Respuesta (11 dic 2026; prototipo, pestaña PI):** por tiempo cronometrado activado por conductor | Resuelto |
| **PI-38** | ¿Quién recibirá las alertas? — Administración recibe advertencias de nuevas paradas fuera de ruta; resto por concretar. **Respuesta (11 dic 2026; prototipo, pestaña PI):** administracion y jefes de departamento, y kefe supremo **Propuesta provisional (16 dic 2026; ADR-0023):** quien tenga `reparto.alertas_gestionar` en la matriz de permisos (administración, jefes de departamento y Logística) y el superadministrador. | Parcial |
| **PI-39** | ¿Cómo debe funcionar el sistema si se pierde la conexión? **Respuesta (11 dic 2026; prototipo, pestaña PI):** local | Resuelto |
| **PI-40** | ¿Qué límites de privacidad se aplicarán al seguimiento de trabajadores? **Respuesta (11 dic 2026; prototipo, pestaña PI):** los posibles | Resuelto |

### 9.6. Puntos de recogida

| **ID**    | **Cuestión pendiente**                                                                          | **Estado** |
|-----------|-------------------------------------------------------------------------------------------------|------------|
| **PI-41** | ¿Qué datos debe proporcionar un comercio para solicitar el alta? **Respuesta (11 dic 2026; prototipo, pestaña PI):** cif, direccion, nombre, reseñas | Resuelto |
| **PI-42** | El administrador aprueba las solicitudes de puntos de recogida. ¿Qué criterios y pasos utiliza? **Respuesta (11 dic 2026; prototipo, pestaña PI):** criterio propio segun informacion recibida | Parcial |
| **PI-43** | ¿Cada punto tendrá capacidad máxima de almacenamiento? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si | Resuelto |
| **PI-44** | ¿Qué horarios tendrá cada punto? **Respuesta (11 dic 2026; prototipo, pestaña PI):** los propios de apertura | Resuelto |
| **PI-45** | ¿Cuánto tiempo puede permanecer un paquete en un punto de recogida? **Respuesta (11 dic 2026; prototipo, pestaña PI):** 3 dias | Resuelto |
| **PI-46** | ¿Qué sucede con los paquetes que nadie recoge? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se devuelven a almacen | Resuelto |
| **PI-47** | ¿Los comercios reciben una comisión por gestionar paquetes? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si | Resuelto |
| **PI-48** | ¿Cómo se identifica al cliente que recoge el paquete? **Respuesta (11 dic 2026; prototipo, pestaña PI):** dni, firma nombre | Resuelto |

### 9.7. Entregas, devoluciones e incidencias

| **ID**    | **Cuestión pendiente**                                                                                                           | **Estado** |
|-----------|----------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-49** | ¿Qué ocurre si el destinatario no está disponible? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se avisa a destinatario, se pregunta localizacion para dejar paquete o se devuelve a almacen o se intenta entregar de nuevo si coincide con ruta de ida o vuelta y entra dentro del horario del repartidor | Resuelto |
| **PI-50** | ¿Cuántos intentos de entrega se permiten? **Respuesta (11 dic 2026; prototipo, pestaña PI):** 2 | Resuelto |
| **PI-51** | ¿Puede recibir el paquete otra persona? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si, con autorizacion | Resuelto |
| **PI-52** | ¿Cómo se debe registrar el DNI del receptor? **Respuesta (11 dic 2026; prototipo, pestaña PI):** a mano o escaneado | Resuelto |
| **PI-53** | ¿Qué sucede si el cliente se niega a firmar? **Respuesta (11 dic 2026; prototipo, pestaña PI):** no se entrega | Resuelto |
| **PI-54** | ¿Qué motivos de devolución existen? **Respuesta (11 dic 2026; prototipo, pestaña PI):** mal funcionamiento, equivocado, viene roto, lo he encontrado mas barato | Resuelto |
| **PI-55** | ¿Desde qué momento se cuentan los tres días de devolución solicitados? **Respuesta (11 dic 2026; prototipo, pestaña PI):** desde que se recibe | Resuelto |
| **PI-56** | ¿Existen excepciones al pago o al plazo de devolución? **Respuesta (11 dic 2026; prototipo, pestaña PI):** no | Resuelto |
| **PI-57** | ¿Qué sucede con el dinero de un pedido cancelado? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se devuelve al comprador descontando el envio | Resuelto |
| **PI-58** | ¿Quién gestiona y resuelve las incidencias? — Gestión atiende reclamaciones y reembolsos; falta flujo de incidencias logísticas. **Respuesta de Logística (3ª reunión, 17 dic 2026):** las incidencias logísticas las registran el repartidor y el personal de almacén, y las resuelve una persona de Logística con ese rol (RF-136). Pendiente: ajustar la matriz de permisos para separar registrar y resolver. | Resuelto |

### 9.8. Pagos y facturación

| **ID**    | **Cuestión pendiente**                                                                                                                        | **Estado** |
|-----------|-----------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-59** | ¿Debe integrarse Redsys en todas las operaciones de pago? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si | Resuelto |
| **PI-60** | ¿Qué métodos de pago se aceptarán? — Efectivo, tarjeta, plazos y pagos acumulados.                                                            | Resuelto   |
| **PI-62** | ¿Cómo se calcula el precio de las devoluciones? **Respuesta (11 dic 2026; prototipo, pestaña PI):** precio del producto menos el del envio | Resuelto |
| **PI-63** | ¿Qué clientes pueden acumular pagos? — Pago acumulado como modalidad; criterios de autorización pendientes. **Respuesta (11 dic 2026; prototipo, pestaña PI):** clientes autorizados por administracion | Resuelto |
| **PI-64** | ¿Quién puede autorizar pagos aplazados? **Respuesta (11 dic 2026; prototipo, pestaña PI):** adminstracion, super admin, jefes de departamento Precisión (13 dic 2026; decisiones de permisos, P-17): de los jefes de departamento, solo los de contabilidad y de ventas. | Resuelto |
| **PI-65** | ¿Qué sucede si un cliente no paga en la fecha acordada? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se le avisa **Decisión (17 dic 2026; Product Owner):** la factura de una compra del Marketplace le llega al cliente por correo, en PDF, con la confirmación de la compra (RN-20, PI-86, ADR-0025). El aviso de impago sigue pendiente de programar. | Resuelto |
| **PI-66** | ¿Las facturas deben generarse automáticamente o manualmente? — Automatizar generación a solicitud del cliente; concretar emisión y controles. **Respuesta (16 dic 2026; Product Owner, chat del proyecto):** automáticamente (11 dic 2026). Concreción del 16 dic 2026: (1) Momento: la factura se genera sola cuando se registra el pago del pedido (Redsys, PI-59). A los clientes con pagos acumulados o aplazados (PI-63, PI-64) se les factura igual de forma automática, a mes vencido: al cerrar cada mes se emite una factura con lo que tengan pendiente de ese mes. El mes es el periodo por defecto; se puede seguir configurando por cliente hasta tres meses (RN-23, PI-103). Como la factura de un pago al contado existe antes de que salga el albarán, la factura se vincula al pedido y los albaranes que salen después apuntan a ella (RF-07, PI-102). (2) Emisión: sale directa, emitida sin validación previa de administración. (3) Numeración: como en otros ERP; series por tipo de factura y año (ordinarias y rectificativas en series distintas), número correlativo y sin huecos dentro de cada serie, asignado al emitirla. Una factura emitida no se edita ni se borra; se corrige con una rectificativa (PI-104). Queda sujeto a la validación legal de la facturación (PI-112). | Resuelto |

### 9.9. Usuarios, seguridad y tecnología

| **ID**    | **Cuestión pendiente**                                                                                                                                                                                                  | **Estado** |
|-----------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-67** | ¿Qué matriz de permisos tendrá cada rol y departamento? Concesión manual, acceso transversal de jefes y restricciones sobre datos sensibles; concretar consulta, modificación y eliminación, incluidas las excepciones. **Respuesta (13 dic 2026; página de decisiones de permisos, P-01 a P-23):** reglas generales decididas y recogidas en §8.1. La tabla completa por rol y módulo está en `permisos/matriz-permisos.md`, aprobada por el Product Owner el 13 dic 2026; los cambios posteriores entran por PR. | Resuelto |
| **PI-68** | ¿Cómo se registran y autentican los usuarios? — Cuenta corporativa como identidad de acceso; alta y autenticación por concretar. **Respuesta (11 dic 2026; prototipo, pestaña PI):** alta a traves de administracion, jefatura o jefe supremo, solo ellos pueden dar de alta **Precisión (13 dic 2026; decisión del Product Owner):** los clientes del portal se registran ellos mismos; esa cuenta solo sirve para consultar sus pedidos. Trabajadores y colaboradores siguen dados de alta por administración o jefatura. **Precisión (17 dic 2026; decisión del Product Owner, sustituye la del 13 dic):** los clientes no pueden registrarse ellos mismos; solicitan el alta y se la da administración. | Resuelto |
| **PI-69** | ¿Cómo se recuperan las contraseñas? **Respuesta (11 dic 2026; prototipo, pestaña PI):** desde administracion | Resuelto |
| **PI-70** | ¿Qué información puede consultar un cliente no registrado? **Respuesta (11 dic 2026; prototipo, pestaña PI):** estado de su pedido, cancelarlo, devolverlo | Resuelto |
| **PI-71** | ¿Cómo se verificará que ese cliente puede consultar el envío? **Respuesta (11 dic 2026; prototipo, pestaña PI):** un codigo enviado a su correo con el numero de pedido y la informacion necesaria **Cambio (13 dic 2026; Product Owner):** el cliente sin cuenta consulta el estado de su pedido solo con el número de pedido, sin código ni otra verificación. Sustituye a la respuesta anterior. **Precisión (17 dic 2026; Product Owner):** la misma pantalla de seguimiento sin cuenta admite los dos datos: el número de pedido para las compras y el código de seguimiento para los envíos de paquetería (RF-26). | Resuelto |
| **PI-72** | ¿Se necesita aplicación web, móvil y de escritorio, o solo dos de ellas? **Respuesta (11 dic 2026; prototipo, pestaña PI):** movil, web o escritorio, aun estamos debatiendo esto | Resuelto |
| **PI-73** | ¿Qué dispositivos utilizan los repartidores? **Respuesta (11 dic 2026; prototipo, pestaña PI):** moviles corporativos | Resuelto |
| **PI-74** | ¿Cómo se realizarán las copias de seguridad? **Respuesta (11 dic 2026; prototipo, pestaña PI):** diariamente | Resuelto |
| **PI-75** | ¿Cuánto tiempo debe conservarse la información? **Respuesta (11 dic 2026; prototipo, pestaña PI):** lo permitido por proteccion de datos | Resuelto |
| **PI-76** | ¿Cuántos usuarios externos se espera que utilicen el sistema? — 200–300 clientes mensuales; falta concurrencia y usuarios externos totales. **Respuesta (11 dic 2026; prototipo, pestaña PI):** 300-500 mensuales | Resuelto |
| **PI-77** | ¿Qué canales se utilizarán para las notificaciones? — Correo corporativo, mensajería y avisos al repartidor; definir canales por evento. **Respuesta (11 dic 2026; prototipo, pestaña PI):** desde el propio erp | Resuelto |
| **PI-113** | ¿Qué idiomas y monedas concretos debe admitir el sistema, quién los configura y cómo se aplican los tipos de cambio en facturas y pagos? (RNF-16) | Pendiente |
| **PI-118** | ¿Qué uso tienen SSH y Telnet en la aplicación (RNF-17)? **Propuesta del equipo (14 dic 2026):** SSH es el transporte cifrado del acceso SFTP a los documentos (RF-141) y la vía para administrar el servidor (copias y despliegue) con claves, nunca con contraseña. Telnet no cifra, así que se limita a una consola de diagnóstico de solo lectura del servidor: muestra versión, entorno, módulos activos, tiempo en marcha y si responde la base de datos; está desactivada por defecto, solo escucha en el propio equipo (127.0.0.1), no pide contraseñas y no muestra datos personales ni de negocio. **Respuesta (14 dic 2026; Product Owner):** aceptada la propuesta. | Resuelto |

### 9.10. Proyecto y metodología Scrum

| **ID**    | **Cuestión pendiente**                                                                                                                                                              | **Estado** |
|-----------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-78** | ¿Cuál es la fecha límite de entrega? **Respuesta (11 dic 2026; prototipo, pestaña PI):** sin problema | Resuelto |
| **PI-79** | ¿Cuál es el presupuesto disponible? **Respuesta (11 dic 2026; prototipo, pestaña PI):** infinito | Resuelto |
| **PI-80** | ¿Qué funcionalidades exactas debe incluir la primera versión? — Gestión: comunicación externa, mensajería interna y archivos; logística: cliente y puntos físicos. Falta MVP común. **Propuesta RL2 (15 dic 2026):** el primer flujo de valor sería la compra en el Marketplace con despacho automático a Logística (RF-142 a RF-144); la contratación directa del particular queda como segundo flujo (PI-124). **Respuesta de Logística (3ª reunión, 17 dic 2026):** del módulo de Logística, en la primera entrega todo lo que se pueda enseñar (portal de cliente, puntos, reparto, simulador y app del repartidor) y los dos flujos de PI-124. Falta acordar el MVP común con Gestión. | Parcial |
| **PI-81** | ¿Quién validará las funcionalidades de cada Sprint? **Respuesta (11 dic 2026; prototipo, pestaña PI):** indiferente | Resuelto |
| **PI-82** | ¿Cómo se medirá el éxito del proyecto? **Respuesta (11 dic 2026; prototipo, pestaña PI):** indiferente | Resuelto |
| **PI-83** | ¿Qué criterios debe cumplir el software para ser aceptado? **Respuesta (11 dic 2026; prototipo, pestaña PI):** indiferente | Resuelto |
| **PI-84** | Se solicita un manual; si el software es complejo puede ser necesaria formación. ¿Qué alcance tendrá cada uno? **Respuesta (11 dic 2026; prototipo, pestaña PI):** manual completo, totalmente explicado todo | Resuelto |
| **PI-85** | ¿Qué elementos de la imagen corporativa deben renovarse? **Respuesta (11 dic 2026; prototipo, pestaña PI):** todos | Resuelto |

### 9.11. Correo corporativo y mensajería

| **ID**    | **Cuestión pendiente**                                                                                       | **Estado** |
|-----------|--------------------------------------------------------------------------------------------------------------|------------|
| **PI-86** | ¿Se construirá un sistema de correo real, se integrará un proveedor existente o se simulará para la entrega? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se simula para la entrega **Precisión (13 dic 2026):** el correo entrante de un externo se simula con un formulario público «Escribir a amaSón». **Precisión (16 dic 2026; Product Owner, requisito del cliente):** el correo interno no usa servicios externos ni de pago (RNF-18): el correo entre trabajadores va por el servidor propio (también con programas de correo por POP3/IMAP/SMTP en la red local) y el correo con el exterior sigue saliendo y entrando por la cuenta gratuita de Gmail probada el 15 dic (`despliegue/correo-exterior-gmail.md`), que el Product Owner decidió mantener ese mismo día: el correo entre trabajadores no pasa por ella. **Decisión (16 dic 2026; Product Owner):** el correo debe poder hablar con el exterior, así que la cuenta de Gmail se mantiene y deja de ser provisional; el correo entre trabajadores que se envía desde la aplicación viaja por el servidor SMTP propio («el correo viaja por SMTP», RNF-17). **Precisión (16 dic 2026; Product Owner):** Gmail vale para el exterior si el de fuera está dado de alta: solo se escribe a colaboradores validados o a contactos del círculo de confianza (RF-96, RN-20), y el correo de quien no está dado de alta no se entrega a su destinatario, sino que abre una solicitud de colaboración (RF-98). **Ampliación (17 dic 2026; Product Owner):** los avisos del sistema a los clientes y comercios dados de alta salen también por correo real, por la misma cuenta de Gmail, cuando son momentos clave, «como en Amazon»: la confirmación de la compra con la factura adjunta y, en el envío, la salida del almacén, la salida a reparto, la llegada al punto de recogida, la entrega, las incidencias y la cancelación; en la devolución, su registro, su final, las incidencias y la cancelación. El resto de cambios de estado solo llegan a la campana de la aplicación (RN-20, RF-88, ADR-0025). | Resuelto |
| **PI-87** | ¿Quién crea cuentas internas y externas, y quién administra el círculo de confianza? **Respuesta (11 dic 2026; prototipo, pestaña PI):** administracion, autorizados y superadmin | Resuelto |
| **PI-88** | ¿Qué reglas de filtrado, spam, adjuntos y límites debe aplicar el correo? **Respuesta (11 dic 2026; prototipo, pestaña PI):** filtros de spam de gmail por ejemplo **Decisión (16 dic 2026; Product Owner):** se dan por buenas las reglas propuestas por el equipo: puntuación con umbral de 4 puntos, descarte del spam de remitentes no registrados con un apunte sin el texto, descarte de los remitentes automáticos (`no-reply@` y similares) para que no abran solicitudes, hasta 20 adjuntos y 25 MB por correo, y los adjuntos de quien aún no es colaborador no se guardan (solo se avisa en su solicitud). | Resuelto |
| **PI-89** | ¿Qué proceso de alta permite autorizar a un cliente o proveedor como contacto externo? **Respuesta (11 dic 2026; prototipo, pestaña PI):** manual por aministrascion, jefes de dept, super admin **Precisión (13 dic 2026; Product Owner):** el correo de un remitente no registrado se convierte en una solicitud de una cola única; quien la resuelve puede responder al solicitante y este recibe un aviso con el resultado (RF-98). «Jefes de sector» son los jefes de departamento. | Resuelto |
| **PI-90** | ¿La mensajería interna es independiente del correo? ¿Incluye grupos, adjuntos, historial y avisos? **Respuesta (11 dic 2026; prototipo, pestaña PI):** no, va todo por correo. Confirmado: la mensajería interna es el correo electrónico corporativo (RF-100). | Resuelto |
| **PI-114** | ¿Qué terceros cuentan como «empresa colaboradora» a efectos del correo y cuáles pasan por solicitud? **Respuesta (13 dic 2026; Product Owner):** es una empresa que quiere utilizar los servicios de amaSón, quiere estar como punto de recogida o entrega, o quiere poder vender sus productos a través de amaSón. En el sistema corresponde a empresa cliente, comercio colaborador y proveedor; los clientes particulares del portal no son colaboradores. | Resuelto |

### 9.12. Documentación y permisos

| **ID**    | **Cuestión pendiente**                                                                                  | **Estado** |
|-----------|---------------------------------------------------------------------------------------------------------|------------|
| **PI-91** | ¿Qué propiedades, estructura de carpetas, nombres y filtros deben usar los documentos? **Respuesta (11 dic 2026; prototipo, pestaña PI):** una reconocible | Resuelto |
| **PI-92** | ¿Se requiere edición de archivos dentro de la aplicación o únicamente subir, descargar y eliminar? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si es posible editar, mejor **Decisión (16 dic 2026; Product Owner):** los documentos se ven dentro de la aplicación y Word y Excel se editan con un editor sencillo integrado (Excel como tabla, celda a celda; Word, párrafo a párrafo), además de los de texto y CSV; cada guardado crea una versión nueva y la anterior se conserva (RNF-08). Los documentos también se suben arrastrándolos. | Resuelto |
| **PI-93** | ¿Qué ocurre al eliminar un archivo: papelera, recuperación, borrado definitivo y plazo de conservación? **Respuesta (11 dic 2026; prototipo, pestaña PI):** plazo de recuperacion de 1 semana **Decisión (16 dic 2026; Product Owner):** la papelera se vacía a mano. Lo eliminado se puede recuperar durante una semana, pero nada se borra solo al cumplirse el plazo (RN-18): quien puede eliminar definitivamente (P-08) vacía lo que ya lo ha cumplido o, si hace falta, todo. | Resuelto |
| **PI-94** | ¿Qué datos registra la auditoría, quién puede consultarla y durante cuánto tiempo? **Respuesta (11 y 13 dic 2026; decisiones del Product Owner):** se registran los cambios y los accesos a documentos y datos (quién, cuándo, qué y con qué resultado) y se conservan un año. Consultan toda la auditoría el administrador y el superadministrador; cada jefe, la de su departamento (§8.1). La auditoría de la actividad de los trabajadores sigue sujeta a validación legal (PI-112). | Resuelto |
| **PI-96** | ¿Qué formatos, tamaños máximos, almacenamiento y versiones de archivos se necesitan? **Respuesta (11 dic 2026; prototipo, pestaña PI):** todos los posibles, almacenamiento sin limte **Decisión (16 dic 2026; Product Owner):** los ficheros se guardan en el disco del servidor propio (directorio `AMASON_DOCS_DIRECTORIO`), no en MinIO; la base de datos guarda la ficha, las versiones y la huella de cada fichero. La copia diaria (PI-74) incluye ese directorio (RNF-08, RNF-18, ADR-0020). | Resuelto |
| **PI-115** | ¿Quién puede modificar los textos e imágenes de la aplicación (RF-140), desde dónde y cómo se publican los cambios: al momento o tras revisión, y si se pueden preparar antes de una versión? **Propuesta del equipo (14 dic 2026):** los gestiona el administrador y el superadministrador desde una pantalla de «Contenidos» de la propia aplicación; cada cambio se publica al guardarlo, queda en el historial con su versión anterior y se audita. **Respuesta (14 dic 2026; Product Owner):** administrador y superadministrador, como en la propuesta. El permiso `ident.contenidos_gestionar` se añade a la matriz de permisos para el administrador. | Resuelto |
| **PI-116** | ¿Qué abarca «todos los textos e imágenes» (RF-139)? Además de las pantallas: mensajes de error, avisos y correos automáticos, textos legales, documentos generados (facturas, albaranes, etiquetas) y el propio manual. **Propuesta del equipo (14 dic 2026):** entran todas las pantallas de todas las aplicaciones (gestión, portal, punto de recogida y repartidor), los avisos y mensajes de error que ve el usuario y las plantillas de notificaciones; los documentos con validez legal (facturas, albaranes) quedan fuera hasta PI-112, y el manual se mantiene aparte (RNF-10). Los datos de negocio (artículos, clientes, pedidos) ya están en la base de datos y no son «contenidos». **Respuesta (14 dic 2026; Product Owner):** de acuerdo con la propuesta. | Resuelto |
| **PI-117** | ¿Cómo se ofrece FTP/SFTP para los documentos (RF-141): un servidor SFTP de la propia aplicación que muestra a cada usuario las carpetas que puede ver, o un servidor de ficheros aparte donde se guardan? ¿Se admite FTP sin cifrar? **Respuesta (14 dic 2026; Product Owner):** los documentos deben subirse y bajarse por FTP/SFTP. **Propuesta del equipo (14 dic 2026):** servidor SFTP integrado en el backend, sobre las mismas reglas de la gestión documental (permisos, versiones, papelera y auditoría), con la cuenta corporativa; la aplicación sigue ofreciendo subir y bajar desde sus pantallas para quien no use un cliente SFTP (RNF-01). FTP sin cifrar no se ofrece porque enviaría la contraseña en claro (RNF-05); si se pide FTP, solo con TLS (FTPS). Dónde se guardan los ficheros (disco o MinIO, D-08) no cambia. **Respuesta (16 dic 2026; Product Owner, requisito del cliente):** SFTP obligatorio con servidor propio en marcha y sin nube, solo en la red local y sin acceso desde fuera (RNF-18). Queda el servidor SFTP integrado en el backend; no se ofrece FTP ni FTPS. | Resuelto |

### 9.13. Gestión comercial y económica

| **ID**     | **Cuestión pendiente**                                                                                                                                                       | **Estado** |
|------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-97** | Definir identificadores, campos obligatorios y validaciones comunes de clientes, empleados, proveedores y artículos; los detalles de cada ficha se recogen en PI-02 a PI-04. **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: Identificador interno correlativo con prefijo (CLI-000123, EMP-, PRV-, ART-) más documento fiscal único (DNI/NIE/CIF) en clientes, empleados y proveedores, y SKU/EAN en artículos. Campos obligatorios comunes: nombre o razón social, documento fiscal, correo, teléfono, dirección, estado (alta/baja) y fecha de alta. Validaciones: letra de DNI/NIE y formato de CIF, correo válido, teléfono de 9 dígitos o con prefijo internacional, código postal de 5 dígitos, sin duplicados de documento fiscal ni de correo, precios ≥ 0 con dos decimales y existencias enteras ≥ 0. | Resuelto |
| **PI-98** | ¿Qué diferencia existe entre la baja de un registro y su eliminación definitiva? **Respuesta (11 dic 2026; prototipo, pestaña PI):** baja permite alta posterior, eliminacion es definitiva | Resuelto |
| **PI-99** | ¿Cómo se gestionan compras, ventas y proveedores en el flujo de dropshipping? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: amaSón vende al cliente y cada artículo tiene un proveedor preferente y un precio de compra. Al confirmar un pedido comercial, si no hay stock propio (PI-16) se genera automáticamente un pedido de compra al proveedor. El proveedor envía la mercancía al centro logístico, donde se etiqueta con QR y sale con la logística propia para mantener la trazabilidad. Se registran la factura del proveedor (compra) y la del cliente (venta); el margen es venta menos compra. | Resuelto |
| **PI-100** | ¿Cómo se calcula el stock y cuándo se considera bajo? ¿Quién recibe el aviso? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se calcula automaticamente segun entradas y salidas, se recibe el aviso en los departamentos correspondientes, menos de 50 unidades deberia considerarse bajo stock en ciertos productos, debe dejar personalizarlo. | Resuelto |
| **PI-101** | ¿Qué operaciones de RR. HH. y contabilidad entran en la primera versión? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: Primera versión de RR. HH.: fichas de empleado (PI-03), alta y baja, departamento y rol, y un calendario sencillo de horarios y vacaciones; contratos y nóminas solo se archivan como documentos, sin cálculo de nóminas. Contabilidad: registro de facturas emitidas y recibidas, cobros y pagos, resumen trimestral de IVA repercutido y soportado y exportación a Excel para la gestoría; sin asientos contables completos en esta versión. | Resuelto |
| **PI-102** | ¿Cuándo se generan los albaranes, qué ocurre con entregas parciales y cómo se agrupan facturas? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: El albarán se genera al salir la mercancía del almacén (de preparado a enviado), uno por cada salida. Si un pedido sale en varias veces, cada albarán recoge solo las líneas enviadas y el pedido queda como parcialmente servido. La factura agrupa los albaranes aún no facturados del mismo cliente: al momento por defecto o al cierre de su periodo de facturación (PI-103). Un albarán solo puede estar en una factura. Precisión (16 dic 2026, PI-66): cuando se factura al pagar, la factura se vincula al pedido y los albaranes que salen después apuntan a ella. | Resuelto |
| **PI-103** | ¿Cómo se configura y valida el periodo de facturación de hasta tres meses según cliente, distinguiéndolo del vencimiento de pago? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: En la ficha del cliente se configuran dos datos distintos: el periodo de facturación (por envío, mensual, bimestral o trimestral; máximo 3 meses, RN-23) y el vencimiento en días desde la fecha de factura (por ejemplo, 30). Al cerrar el periodo el sistema prepara la factura agrupada y administración la revisa y emite (RF-123). Precisión (16 dic 2026, PI-66): la factura agrupada se emite sola al cerrar el periodo, sin revisión previa de administración; el periodo por defecto es el mes vencido. Solo los roles que autorizan aplazados (PI-64) pueden cambiar el periodo, y el cambio queda en auditoría (RF-106). | Resuelto |
| **PI-104** | ¿Cómo se registran pagos parciales, vencimientos, impuestos, reembolsos y rectificaciones? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: Cada factura tiene estado de cobro: pendiente, parcial, pagada o vencida. Se admiten varios cobros por factura (fecha, importe y método) y el saldo se calcula solo. Al vencer se avisa al cliente y a administración (PI-65). El IVA va por línea con tipo configurable (21, 10, 4 % o exento). Los reembolsos se registran vinculados a la factura y al motivo (PI-57, PI-62). Una factura emitida no se edita: se corrige con una factura rectificativa de serie propia que referencia la original. **Concreción (18 dic 2026; Product Owner, chat del proyecto):** cuando hay reembolso, la factura del cliente pasa a «reembolsada»; si el reembolso es parcial, se emite una factura rectificativa por lo reembolsado. Queda sujeto a la validación legal de la facturación (PI-112). | Resuelto |
| **PI-105** | ¿Qué indicadores, filtros y acciones exactas debe incluir el panel de administración? **Respuesta (11 dic 2026; prototipo, pestaña PI):** todos los posibles | Resuelto |

### 9.14. Nuevas operaciones logísticas

| **ID**     | **Cuestión pendiente**                                                                                                                                                                                                | **Estado** |
|------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-106** | ¿Quién puede iniciar mensajes entre cliente, repartidor y administración? ¿Cómo se protege la información de contacto? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: El repartidor puede iniciar contacto con el cliente (aviso de llegada o ausencia) y el cliente puede escribir al repartidor solo mientras su envío está en reparto; administración puede escribir a ambos. El contacto pasa por la aplicación, que no muestra teléfonos ni correos personales: se usan canales corporativos. El canal se cierra al confirmar la entrega y los mensajes quedan asociados al envío. | Resuelto |
| **PI-107** | ¿Qué ocurre si el repartidor no recibe o no confirma un cambio de ruta? **Respuesta (11 dic 2026; prototipo, pestaña PI):** se le avisa y se le puede llamar | Resuelto |
| **PI-108** | ¿Qué criterio define que una parada está fuera de ruta y cómo se recalculan las estimaciones? **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: Una parada está fuera de ruta si cae fuera de la zona asignada a la ruta o si añadirla alarga el recorrido más de un 15 % o de 5 km (valores configurables). Al añadirla se recalcula el orden de paradas y la hora estimada de las siguientes con distancia y velocidad media (PI-31); se avisa a los clientes cuya estimación cambie más de 30 minutos. | Resuelto |
| **PI-109** | ¿Las siete paradas se cuentan antes de la entrega o incluyen la parada del cliente? ¿Cuándo deja de mostrarse el mapa? **Respuesta (11 dic 2026; prototipo, pestaña PI):** antes de la entrega. se deja de mostrar en el mapa cuando se confirma la entrega | Resuelto |
| **PI-110** | ¿Cómo se simula la ubicación y qué nivel de precisión se mostrará al cliente? **Respuesta (11 dic 2026; prototipo, pestaña PI):** pendiente de decision **Propuesta provisional (16 dic 2026; ADR-0023):** la furgoneta se mueve en línea recta entre paradas a velocidad media (PI-31). Solo ven su posición el cliente dueño del envío con sesión iniciada y el personal con `reparto.posiciones_ver`; al cliente se le da redondeada a 3 decimales (unos 100 m). El seguimiento público por número de pedido muestra el estado, las paradas que quedan y la hora estimada, sin posición. **Respuesta de Logística (3ª reunión, 17 dic 2026):** cualquier persona con el número de seguimiento ve por dónde va el paquete; el comprador recibe además mensajes con la posición en su correo. Las «siete paradas» de RF-135 son un ejemplo: es un parámetro. Sustituye la propuesta provisional de ADR-0023 sobre quién ve la posición. [PROVISIONAL · PI-112] Mostrar la posición en público toca el seguimiento de trabajadores: se mantiene redondeada a unos 100 m. **Decisión del Product Owner (17 dic 2026):** esos correos salen por la cuenta de Gmail solo en momentos clave: al salir a reparto, al quedar menos de N paradas y al entregar (RNF-18, RN-20). | Resuelto |
| **PI-111** | ¿Hay que gestionar averías, revisiones y mantenimiento de las diez furgonetas o únicamente sus datos? **Respuesta (11 dic 2026; prototipo, pestaña PI):** si | Resuelto |
| **PI-112** | ¿Qué excepciones legales y operativas se aplican al plazo y coste de devolución, verificación del DNI, seguimiento de trabajadores, auditoría y facturación? Validar con responsable competente antes de desarrollar. **Respuesta (11 dic 2026; «defínelo tú»; propuesta de Claude):** Delegado al equipo. Propuesta provisional: Propuesta de trabajo que debe validar un asesor legal antes de desarrollar: (1) Devoluciones: los consumidores tienen por ley 14 días naturales de desistimiento, por lo que el plazo de 3 días (RN-09, PI-55) no puede aplicarse a ellos como límite general; el coste de devolución puede repercutirse si se informa antes de la compra. (2) DNI: dato personal mínimo; registrar solo lo necesario para acreditar la entrega e informar al receptor (RGPD). (3) Seguimiento de trabajadores: solo en horario laboral y con información previa a la plantilla. (4) Auditoría: acceso restringido y plazo de conservación definido. (5) Facturación: conservar facturas y registros al menos el plazo que exige la normativa fiscal y mercantil. | Parcial |

### 9.15. Integración Marketplace y Logística [PROPUESTA · RL2]

Cuestiones abiertas de la 2ª reunión con Logística (15 dic 2026, RL2 §6 y §7). Mientras sigan pendientes, lo que dependa de ellas se marca [PROVISIONAL] con su ID.

| **ID**     | **Cuestión pendiente**                                                                                                                                                                                                                       | **Estado** |
|------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------|
| **PI-119** | [PROPUESTA · RL2] ¿«Colaborador» es una entidad única o fichas separadas (puntos de recogida en Logística y vendedores en el Marketplace) que solo comparten interfaces de liquidación? ¿Cómo se identifica a quien es punto y vendedor a la vez? ¿Administración es un backoffice central que expone interfaces a ambos bloques o una consola por bloque, y dónde residen las liquidaciones y los contratos? (RL2 §5, §6.1, §6.4, §7.1, §7.3) **Respuesta parcial (17 dic 2026; decisión del Product Owner):** una administración por bloque, con una consola para Logística y otra para el Marketplace, en lugar de un backoffice central. Siguen abiertos el modelo de «Colaborador» y dónde residen las liquidaciones y los contratos. [PROVISIONAL] Para los productos de clientes (RF-146, 18 dic 2026): el cliente vendedor no tiene ficha propia; figura como proveedor del artículo, reconocido por su documento fiscal, y lo que propuso queda como precio de compra, sin comisión. | Parcial |
| **PI-120** | [PROPUESTA · RL2] ¿El origen del stock («depende») es un atributo fijo del proveedor, del artículo o de cada orden? ¿Quién decide entre almacén propio, recogida en el local del vendedor o consolidación previa (cross-docking) antes de crear la ruta? Provisional: el artículo indica almacén propio o vendedor y la orden lo copia; no hay cross-docking (RL2 §6.2, §7.2). **Respuesta de Logística (3ª reunión, 17 dic 2026):** el Marketplace cuenta como una empresa más de Logística, y es la orden que llega por la API la que dice dónde está la mercancía. [PROVISIONAL] Interpretación del equipo: cada orden trae su origen (almacén propio o local del vendedor), sea del Marketplace o de otra empresa; el cross-docking no se ha pedido. Para el Marketplace, esa «API» es la interfaz interna del mismo servidor (ADR-0015, mantenido por el Product Owner el 17 dic 2026); la vuelta sigue por HTTP firmado (ADR-0018). | Resuelto |
| **PI-121** | [PROPUESTA · RL2] ¿Qué catálogo de operaciones tendrá la API de Logística para terceros: cotización, guías, confirmación de stock, etiquetas y conciliación de facturas? (RL2 §3, §7.5) **Respuesta de Logística (3ª reunión, 17 dic 2026):** las empresas y particulares de fuera se simulan dentro de la red local (RNF-18); el catálogo de operaciones sigue sin concretar. | Pendiente |
| **PI-122** | [PROPUESTA · RL2] ¿Cuál es el esquema de eventos de retorno de Logística al Marketplace: seguimiento, entrega fallida, incidencias por rotura y devoluciones? Provisional: cada cambio de estado de la orden avisa al comprador por las notificaciones internas (RF-88, RF-144) (RL2 §7.4). **Respuesta de Logística (3ª reunión, 17 dic 2026):** Logística devuelve todo el seguimiento del envío con todos sus detalles: cada cambio de estado, entregas fallidas, incidencias (rotura, pérdida) y devoluciones, con su fecha y su nota (RF-144). | Resuelto |
| **PI-123** | [PROPUESTA · RL2] ¿Cuál es el ciclo de vida de las credenciales de API de empresas externas y vendedores: emisión solo tras la aprobación manual del expediente, suspensión, rotación y revocación? (RL2 §6.5) | Pendiente |
| **PI-124** | [PROPUESTA · RL2] ¿Cuál es el flujo de valor mínimo para la primera demostración: la compra en el Marketplace con despacho automático, o la contratación directa de un envío por un particular en el portal de Logística? ¿Con qué tarifas entra el segundo? Enlaza con PI-80 y PI-15 (RL2 §3, §7.6). **Respuesta de Logística (3ª reunión, 17 dic 2026):** los dos flujos: la compra en el Marketplace con despacho automático y la contratación directa de un envío por un particular. Las tarifas del segundo, en PI-15. | Resuelto |

## 10. Contradicciones y cuestiones ambiguas

| **Cuestión**             | **Información recopilada**                                                                                                                                  | **Pendiente de aclarar**                                                       |
|--------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------|
| **Automatización**       | Gestión: control manual de registros, permisos y archivos; generación automática de factura solicitada. Logística: rutas, asignaciones y panel automáticos. | Aclarado el 16 dic 2026 para Logística (ADR-0023): el sistema planifica las rutas y hace avanzar solo los envíos por sus estados; Administración y Logística pueden cambiar cualquier estado a mano. Pendiente: qué otros documentos y acciones se automatizan. |
| **Plataformas**          | Respondieron «ambos» al ofrecer tres plataformas.                                                                                                           | Web, móvil y/o escritorio.                                                     |
| **Integraciones**        | Sin integración de sistemas antiguos; Redsys y correo corporativo.                                                                                          | Confirmar proveedor de correo, pasarela de pago y alcance de integraciones.    |
| **Seguimiento**          | Tiempo real, inicialmente mediante simulación.                                                                                                              | Decidido el 16 dic 2026 para esta versión (ADR-0023): solo simulación; la posición en el mapa requiere sesión del cliente dueño y el seguimiento por número de pedido no la muestra [PROVISIONAL · PI-110]. Pendiente: alcance del GPS real (RF-40). |
| **Desviaciones de ruta** | Se mencionan 50 km como estimación.                                                                                                                         | Distancia definitiva y criterios de alerta.                                    |
| **Modelo de negocio**    | Distribución mediante dropshipping, sin tienda propia; logística con clientes propios. RL2 (15 dic 2026) describe un Marketplace con escaparate público, vendedores externos y API para empresas. | Definir flujo de compras y ventas y distinción entre pedido comercial y envío; si el Marketplace entra en el alcance y con qué vendedores (PI-09, PI-119, PI-123). |
| **Cinta transportadora** | Se menciona un sistema de reparto inteligente de paquetes.                                                                                                  | Si debe integrarse maquinaria física o simularse la clasificación.             |
| **Primera versión**      | Gestión: correo externo, mensajería interna, archivos. Logística: portal de clientes y puntos de recogida.                                                  | Acordar MVP compartido y orden de implementación.                              |
| **Imagen corporativa**   | Quieren un cambio completo de imagen.                                                                                                                       | Si incluye logotipo, identidad corporativa y página pública.                   |
| **Facturación**          | Se solicita automatizar factura a petición y agrupar albaranes hasta tres meses. El 16 dic 2026 el Product Owner decide que la factura se emite sola al pagar, y a mes vencido para los clientes con pagos acumulados, sin validación de administración, con series por tipo y año (PI-66). | Aclarado el 16 dic 2026: el mes es el periodo por defecto y se puede configurar hasta tres meses (RN-23, PI-103); si se factura al pagar, la factura se vincula al pedido y los albaranes posteriores apuntan a ella (RF-07, PI-102). Pendiente: validación legal (PI-112). |
| **Visibilidad del mapa** | Cliente ve ubicación simulada a menos de siete paradas.                                                                                                     | Definir conteo, privacidad, momento de cierre y transición a GPS real.         |
| **Protocolos de red**    | El 14 dic 2026 se pide un uso real de HTTP/HTTPS, WebSocket, SMTP, POP3/IMAP, FTP/SFTP, SSH y Telnet (RNF-17) y documentos por FTP/SFTP (RF-141). El 16 dic 2026 el cliente exige además que todo funcione en la red local, sin nube ni servicios externos de correo (RNF-18). Choca con: la aplicación en la red local va por HTTP **[PROVISIONAL]**, así que las contraseñas cruzan la red sin cifrar frente a RNF-05 (el SFTP y el correo sí van cifrados); el túnel de Cloudflare de las aplicaciones conectadas (ADR-0014) queda retirado (ADR-0016); el correo con el exterior sigue por una cuenta de Gmail, servicio externo aunque gratuito: el Product Owner confirmó el 16 dic 2026 que el correo debe poder hablar con el exterior y que se mantiene (PI-86), mientras que el correo entre trabajadores es interno y viaja por el SMTP propio; más servicios en marcha frente a RNF-03. | Si la aplicación debe ir por HTTPS también en la red local, con un certificado propio instalado en cada dispositivo; correo con el exterior por Gmail decidido (PI-86); uso de Telnet y SSH ya decidido (PI-118) y modalidad de SFTP decidida (PI-117). |
| **Marketplace y Logística** | RL2 pide bloques desacoplados que se comunican por API, con Logística como plataforma autónoma. Choca con RNF-03 (portátiles de gama media-baja) si se lee como servidores separados. | [PROPUESTA] Módulos separados del mismo servidor que solo se hablan por interfaz (ADR-0015); revisar si algún bloque necesita despliegue propio. |
| **Accesos documentales** | Permisos por rol y departamento; jefes con acceso transversal. Decidido el 13 dic 2026 (§8.1): los jefes consultan todo y modifican lo suyo; los datos sensibles quedan fuera. | Resuelto: matriz de permisos aprobada el 13 dic 2026 (PI-67).                  |

## 11. Priorización provisional (MoSCoW)

Propuesta de orden basada en las prioridades declaradas por gestión y logística. No es un MVP acordado ni un compromiso de entrega; debe validarse con ambos departamentos y los Developers.

| **Prioridad**          | **Módulos y funcionalidades**                                                                                                                                                                                    |
|------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **Must have**          | Propuesta: correo externo con filtros y antispam, mensajería interna, gestión documental, permisos, portal de cliente y puntos de recogida; textos e imágenes de la interfaz guardados en la base de datos desde la primera pantalla (RF-139), porque condiciona todas las demás; flujo mínimo de pedidos y trazabilidad necesario para que funcionen. |
| **Should have**        | Gestión de clientes, artículos y proveedores, facturación y pagos, almacén, app de reparto, asignaciones, rutas, devoluciones, simulación y avisos de cambios de ruta; pantalla de gestión de contenidos (RF-140).                                           |
| **Could have**         | Informes avanzados, análisis de efectividad y automatizaciones adicionales; alcance de RR. HH. y contabilidad a priorizar con el cliente.                                                                        |
| **Won’t have for now** | Propuesta: seguimiento GPS real sustituido inicialmente por simulación; no se había solicitado una tienda online propia ([PROPUESTA · RL2] el escaparate del Marketplace, RF-142 a RF-144, se propone como MVP; API pública y pago real siguen fuera, PI-123, PI-112; los vendedores externos los aprobó Logística el 17 dic 2026, a falta de Ventas, PI-09).                                                                                            |

## 12. Estado actual y próximos pasos

| **Indicador**                 | **Total**                                                           |
|-------------------------------|---------------------------------------------------------------------|
| **Requisitos funcionales**    | 88 requisitos recopilados + 9 propuestas por validar (97 registros; RF-142 a RF-145 y RF-147 de RL2, RF-146 y RF-148) |
| **Requisitos no funcionales** | 14                                                                  |
| **Reglas de negocio**         | 25                                                                  |
| **Cuestiones por investigar** | 122 registradas; respuestas del 11 dic 2026 incorporadas; PI-119 a PI-124 de RL2 |
| **Módulos identificados**     | 11 bloques funcionales + propuestas                                 |
| **Roles identificados**       | 13 perfiles iniciales                                               |
| **Investigación: resuelto**   | 111                                                                  |
| **Investigación: parcial**    | 8                                                                  |
| **Investigación: pendiente**  | 3                                                                  |

Próximos pasos: acordar un MVP común con Enrique y Fran; responder PI-11, PI-58, PI-80, y PI-113; llevar a la próxima reunión con Logística y Gestión el MVP propuesto por RL2 (RF-142 a RF-144) y los PI-119 a PI-124, empezando por PI-122 y PI-123, y cerrar PI-09; cerrar los parciales (PI-15, 36, 38, 42, 66, 110, 112); validar con un asesor legal PI-112, en especial el plazo de devolución de 3 días frente al desistimiento de 14 días de los consumidores (RN-09, PI-55, PI-56); revisar si PI-72 sigue abierto. Refinar épicas, historias de usuario y criterios de aceptación; ordenar el Product Backlog y solicitar estimaciones a los Developers. **Tras la 3ª reunión con Logística (17 dic 2026):** quedan pendientes PI-119 (colaborador, liquidaciones y contratos), PI-121 (operaciones de la API para empresas, que se simulan en la red local) y PI-123 (claves de API); falta el sí de Ventas a los vendedores externos (PI-09), el MVP común con Gestión (PI-80) y separar en la matriz registrar y resolver incidencias (RF-136).

## Anexo A. Trazabilidad de identificadores fusionados

Los identificadores no incluidos en estas equivalencias conservan su significado y siguen activos. Los IDs absorbidos no deben aparecer como elementos independientes del Product Backlog. Las reglas de negocio y los RNF son restricciones de los RF, no funcionalidades adicionales. Fuentes: documentos amaSón v0.1 y v0.2 aportados; las tres propuestas nuevas y PI-112 se identifican como ampliaciones de revisión.

| **ID activo ← IDs absorbidos**     | **ID activo ← IDs absorbidos** |
|------------------------------------|--------------------------------|
| RF-02 ← RF-101                     | RF-03 ← RF-109                 |
| RF-04 ← RF-110                     | RF-05 ← RF-111, RF-116         |
| RF-07 ← RF-08, RF-121              | RF-11 ← RF-12, RF-13           |
| RF-14 ← RF-15                      | RF-16 ← RF-105                 |
| RF-17 ← RF-62                      | RF-18 ← RF-119, RF-120         |
| RF-21 ← RF-22, RF-50, RF-66        | RF-26 ← RF-68, RF-69, RF-128   |
| RF-28 ← RF-29, RF-72               | RF-32 ← RF-33, RF-34           |
| RF-41 ← RF-42, RF-43, RF-91, RF-92 | RF-44 ← RF-45, RF-46           |
| RF-52 ← RF-53, RF-54               | RF-55 ← RF-81, RF-90           |
| RF-57 ← RF-67, RF-77               | RF-58 ← RF-59, RF-60           |
| RF-64 ← RF-65                      | RF-75 ← RF-79, RF-80           |
| RF-83 ← RF-76, RF-84               | RF-85 ← RF-125                 |
| RF-86 ← RF-87                      | RF-88 ← RF-89                  |
| RF-93 ← RF-10                      | RF-96 ← RF-97                  |
| RF-102 ← RF-104                    | RF-106 ← RF-107                |
| RF-114 ← RF-115                    | RF-132 ← RF-133, RF-134        |
| RNF-01 ← RNF-02, RNF-15            | RNF-05 ← RNF-06                |
| RN-03 ← RN-04, RN-05, RN-06        | PI-15 ← PI-61                  |
| PI-67 ← PI-95                      |                                |

Cambios de alcance respecto a v0.1: prevalece la descripción de dropshipping y ausencia de tienda propia; la migración real corresponde a amaSón; la automatización queda limitada a los procesos expresamente acordados. Se reabren preguntas cuya respuesta era insuficiente (por ejemplo PI-05 y PI-42).
