# amaSón · Documento maestro de requisitos

> **Versión 0.1** · Borrador de trabajo · Convertido desde `original/amaSon_Requisitos_v0.1.docx`.
> Este Markdown es ahora la fuente viva: las nuevas versiones se editan aquí y el historial queda en git.


Documento vivo de toma de requisitos basado en las reuniones con gestión y logística. Separa necesidades recopiladas, reglas de negocio, cuestiones pendientes y propuestas provisionales. No constituye un Product Backlog definitivo ni una especificación aprobada.

RF: requisito funcional · RNF: requisito no funcional · RN: regla de negocio · PI: pendiente de investigación.

## 1. Información general del proyecto

| **Campo**                    | **Información**                                    |
|------------------------------|----------------------------------------------------|
| **Empresa**                  | amaSón                                             |
| **Sector**                   | Comercio, paquetería y logística                   |
| **Modelo de negocio**        | Similar a Amazon                                   |
| **Objetivo**                 | Renovación completa del sistema de información     |
| **Sistema actual**           | Programas antiguos y hojas de cálculo Excel        |
| **Usuarios internos**        | Aproximadamente 50                                 |
| **Almacenes**                | 1                                                  |
| **Infraestructura**          | Portátiles de gama media-baja                      |
| **Responsable de gestión**   | Enrique                                            |
| **Responsable de logística** | Fran                                               |
| **Plazo de entrega**         | Relativamente pronto; primera versión funcional    |
| **Diseño**                   | Libertad de diseño y renovación completa de imagen |
| **Pasarela de pago actual**  | Redsys                                             |

La división logística opera como una subempresa con clientes propios. Debe distinguirse la actividad comercial de la empresa de sus servicios de paquetería.

## 2. Problemas detectados

| **ID**   | **Problema**                                       |
|----------|----------------------------------------------------|
| **P-01** | Pérdida de información y documentación.            |
| **P-02** | Pérdida de paquetes y pedidos.                     |
| **P-03** | Pérdida de clientes.                               |
| **P-04** | Falta de comunicación entre departamentos.         |
| **P-05** | Ausencia de trazabilidad de los envíos.            |
| **P-06** | Desconocimiento de la ubicación de los vehículos.  |
| **P-07** | Gestión de información mediante hojas de cálculo.  |
| **P-08** | Sistemas antiguos no integrados.                   |
| **P-09** | Planificación ineficiente de rutas.                |
| **P-10** | Gestión deficiente de devoluciones.                |
| **P-11** | Dificultad para estimar las fechas de entrega.     |
| **P-12** | Falta de control sobre las operaciones logísticas. |
| **P-13** | Imagen corporativa y software anticuados.          |

## 3. Módulos del software

División organizativa propuesta; no implica aplicaciones independientes.

| **Área**          | **Módulos**                                                        |
|-------------------|--------------------------------------------------------------------|
| **Gestión**       | Administración, usuarios y permisos, informes                      |
| **Operaciones**   | Logística, almacén, rutas y flota, devoluciones                    |
| **Canales**       | Portal de clientes, puntos de recogida, aplicación de repartidores |
| **Transversales** | Pagos y facturación, notificaciones                                |

## 4. Requisitos funcionales (RF)

Inventario inicial procedente de las reuniones; los detalles no definidos se mantienen pendientes de investigación. Algunas formulaciones son interpretaciones iniciales que deben validarse.

### 4.1. Administración y gestión documental

| **ID**    | **Requisito funcional**                                                |
|-----------|------------------------------------------------------------------------|
| **RF-01** | Gestionar de forma centralizada la información de la empresa.          |
| **RF-02** | Gestionar la documentación y los archivos.                             |
| **RF-03** | Gestionar los datos y perfiles de los clientes.                        |
| **RF-04** | Gestionar los datos y perfiles de los trabajadores.                    |
| **RF-05** | Gestionar la información de los artículos que comercializa la empresa. |
| **RF-06** | Incorporar la información existente en los sistemas antiguos.          |
| **RF-07** | Generar facturas.                                                      |
| **RF-08** | Generar albaranes.                                                     |
| **RF-09** | Generar informes.                                                      |
| **RF-10** | Facilitar la comunicación entre departamentos.                         |

### 4.2. Usuarios, roles y permisos

| **ID**    | **Requisito funcional**                                                                        |
|-----------|------------------------------------------------------------------------------------------------|
| **RF-11** | Gestionar diferentes tipos de usuarios.                                                        |
| **RF-12** | Disponer de un rol de administrador.                                                           |
| **RF-13** | Disponer de un rol de superadministrador.                                                      |
| **RF-14** | Permitir configurar los permisos de los usuarios.                                              |
| **RF-15** | Permitir asignar y retirar permisos.                                                           |
| **RF-16** | Restringir el acceso a información sensible según los permisos.                                |
| **RF-17** | Permitir que los administradores den de alta a los comercios colaboradores tras una solicitud. |

### 4.3. Gestión de pedidos y paquetería

| **ID**    | **Requisito funcional**                                                |
|-----------|------------------------------------------------------------------------|
| **RF-18** | Registrar y gestionar pedidos.                                         |
| **RF-19** | Permitir a los clientes contratar un servicio de envío de paquetes.    |
| **RF-20** | Gestionar el proceso completo de envío y recepción.                    |
| **RF-21** | Identificar individualmente los paquetes.                              |
| **RF-22** | Permitir identificar los paquetes mediante códigos QR.                 |
| **RF-23** | Configurar diferentes tipos de paquetería, como cartas y paquetes.     |
| **RF-24** | Configurar los precios de los diferentes tipos de envío.               |
| **RF-25** | Consultar la trazabilidad completa de un paquete.                      |
| **RF-26** | Consultar el estado de los pedidos en tiempo real.                     |
| **RF-27** | Disponer de un panel de gestión de pedidos automatizado.               |
| **RF-28** | Estimar la fecha de entrega de un paquete.                             |
| **RF-29** | Permitir configurar parámetros relacionados con los plazos de entrega. |

### 4.4. Almacén e inventario

| **ID**    | **Requisito funcional**                                    |
|-----------|------------------------------------------------------------|
| **RF-30** | Gestionar el almacén de la empresa.                        |
| **RF-31** | Gestionar el inventario.                                   |
| **RF-32** | Gestionar la recepción de paquetes en el centro logístico. |
| **RF-33** | Gestionar la salida de paquetes del centro logístico.      |
| **RF-34** | Gestionar los paquetes devueltos que lleguen al almacén.   |

### 4.5. Gestión de vehículos y repartidores

| **ID**    | **Requisito funcional**                                                                        |
|-----------|------------------------------------------------------------------------------------------------|
| **RF-35** | Gestionar la información de la flota de vehículos.                                             |
| **RF-36** | Asignar vehículos a los repartidores.                                                          |
| **RF-37** | Asignar paquetes automáticamente a los repartidores.                                           |
| **RF-38** | Tener en cuenta las características del vehículo y del paquete para realizar las asignaciones. |
| **RF-39** | Consultar la efectividad de las entregas realizadas.                                           |
| **RF-40** | Realizar un seguimiento de los vehículos durante el reparto.                                   |
| **RF-41** | Detectar desviaciones respecto a la ruta asignada.                                             |
| **RF-42** | Generar alertas cuando un repartidor se desvíe de su ruta.                                     |
| **RF-43** | Permitir configurar los parámetros de las alertas.                                             |

### 4.6. Gestión y optimización de rutas

| **ID**    | **Requisito funcional**                                                                        |
|-----------|------------------------------------------------------------------------------------------------|
| **RF-44** | Generar rutas de reparto automáticamente.                                                      |
| **RF-45** | Optimizar las rutas para evitar desplazamientos innecesarios.                                  |
| **RF-46** | Organizar los paquetes según las rutas de reparto.                                             |
| **RF-47** | Incorporar recogidas de devoluciones a las rutas de reparto cuando coincidan.                  |
| **RF-48** | Simular los desplazamientos de los vehículos para demostrar el funcionamiento del seguimiento. |

Inicialmente se solicita una simulación del seguimiento de vehículos; el seguimiento real se incorporaría después.

### 4.7. Aplicación móvil del repartidor

| **ID**    | **Requisito funcional**                                            |
|-----------|--------------------------------------------------------------------|
| **RF-49** | Permitir al repartidor consultar sus rutas y pedidos asignados.    |
| **RF-50** | Permitir escanear los códigos QR de los paquetes.                  |
| **RF-51** | Registrar la recepción de paquetes.                                |
| **RF-52** | Registrar la entrega de paquetes.                                  |
| **RF-53** | Verificar la entrega mediante el DNI del receptor.                 |
| **RF-54** | Recoger la firma del receptor como justificante de entrega.        |
| **RF-55** | Recibir avisos de cancelaciones en tiempo real.                    |
| **RF-56** | Gestionar la recogida de paquetes correspondientes a devoluciones. |
| **RF-57** | Impedir la recogida de devoluciones cuyo envío no esté pagado.     |

### 4.8. Puntos físicos de recogida

| **ID**    | **Requisito funcional**                                                 |
|-----------|-------------------------------------------------------------------------|
| **RF-58** | Gestionar los puntos físicos de recogida.                               |
| **RF-59** | Dar de alta nuevos puntos de recogida.                                  |
| **RF-60** | Activar y desactivar puntos de recogida.                                |
| **RF-61** | Permitir a los comercios solicitar convertirse en puntos de recogida.   |
| **RF-62** | Permitir a los administradores aprobar las solicitudes de colaboración. |
| **RF-63** | Permitir a los clientes consultar los puntos de recogida disponibles.   |
| **RF-64** | Permitir utilizar los puntos de recogida para enviar paquetes.          |
| **RF-65** | Permitir utilizar los puntos de recogida para recibir paquetes.         |
| **RF-66** | Identificar los paquetes durante su recogida.                           |
| **RF-67** | Impedir la admisión de devoluciones cuyo envío no esté pagado.          |

### 4.9. Portal de clientes

| **ID**    | **Requisito funcional**                                                |
|-----------|------------------------------------------------------------------------|
| **RF-68** | Permitir a los clientes consultar sus envíos.                          |
| **RF-69** | Permitir consultar el estado de un envío sin necesidad de registrarse. |
| **RF-70** | Permitir consultar el historial completo del cliente.                  |
| **RF-71** | Permitir consultar las facturas del cliente.                           |
| **RF-72** | Permitir consultar la fecha estimada de entrega.                       |
| **RF-73** | Permitir solicitar devoluciones.                                       |
| **RF-74** | Permitir cancelar pedidos, incluso durante su reparto.                 |

### 4.10. Devoluciones y cancelaciones

| **ID**    | **Requisito funcional**                                                        |
|-----------|--------------------------------------------------------------------------------|
| **RF-75** | Gestionar las devoluciones como nuevos envíos.                                 |
| **RF-76** | Gestionar el pago del coste de envío de las devoluciones.                      |
| **RF-77** | Habilitar la recogida de una devolución una vez realizado el pago.             |
| **RF-78** | Controlar el plazo permitido para solicitar devoluciones.                      |
| **RF-79** | Gestionar el traslado de las devoluciones al centro logístico.                 |
| **RF-80** | Gestionar el envío posterior de las devoluciones a su destino correspondiente. |
| **RF-81** | Notificar inmediatamente al repartidor la cancelación de un pedido en reparto. |
| **RF-82** | Gestionar el retorno al almacén de los pedidos cancelados durante el reparto.  |

### 4.11. Pagos y facturación

| **ID**    | **Requisito funcional**                                                     |
|-----------|-----------------------------------------------------------------------------|
| **RF-83** | Gestionar los pagos de los servicios de envío.                              |
| **RF-84** | Gestionar los pagos de las devoluciones.                                    |
| **RF-85** | Consultar el estado de los pagos.                                           |
| **RF-86** | Permitir acumular pagos pendientes para clientes especiales.                |
| **RF-87** | Permitir establecer fechas específicas de cobro para determinados clientes. |

La empresa utiliza Redsys; queda pendiente confirmar cómo deberá integrarse.

### 4.12. Notificaciones

| **ID**    | **Requisito funcional**                                                           |
|-----------|-----------------------------------------------------------------------------------|
| **RF-88** | Notificar a los clientes el estado de sus pedidos.                                |
| **RF-89** | Notificar a los clientes las estimaciones de entrega.                             |
| **RF-90** | Notificar a los repartidores las cancelaciones durante el reparto en tiempo real. |
| **RF-91** | Notificar al personal responsable las desviaciones de las rutas.                  |
| **RF-92** | Permitir configurar las alertas de seguimiento de vehículos.                      |

Algunos requisitos se relacionan con varios módulos. Se podrán unificar posteriormente para evitar duplicidades en el Product Backlog.

## 5. Requisitos no funcionales (RNF)

| **ID**     | **Categoría**  | **Requisito**                                                                            |
|------------|----------------|------------------------------------------------------------------------------------------|
| **RNF-01** | Usabilidad     | El software debe ser intuitivo.                                                          |
| **RNF-02** | Usabilidad     | Debe ser fácilmente utilizable por empleados acostumbrados a Excel y programas antiguos. |
| **RNF-03** | Rendimiento    | Debe funcionar correctamente en portátiles de gama media-baja.                           |
| **RNF-04** | Capacidad      | Debe soportar aproximadamente 50 usuarios internos.                                      |
| **RNF-05** | Seguridad      | Debe proteger la información sensible.                                                   |
| **RNF-06** | Seguridad      | Debe controlar el acceso a la información según los permisos.                            |
| **RNF-07** | Legalidad      | Debe cumplir la normativa aplicable.                                                     |
| **RNF-08** | Integridad     | Debe evitar la pérdida de información y documentos.                                      |
| **RNF-09** | Diseño         | Debe presentar una imagen moderna y renovada.                                            |
| **RNF-10** | Documentación  | Debe disponer de un manual de usuario comprensible.                                      |
| **RNF-11** | Compatibilidad | Debe disponer de acceso desde dispositivos móviles para las operaciones de reparto.      |
| **RNF-12** | Rendimiento    | El seguimiento y las notificaciones críticas deben funcionar en tiempo real.             |

Pendiente concretar criterios medibles de aceptación.

## 6. Reglas de negocio (RN)

| **ID**    | **Regla de negocio**                                                                                  |
|-----------|-------------------------------------------------------------------------------------------------------|
| **RN-01** | Un vehículo debe ser adecuado para el peso y las características del paquete asignado.                |
| **RN-02** | La entrega debe verificarse mediante DNI y firma.                                                     |
| **RN-03** | El cliente que solicita una devolución debe pagar su coste de envío, según lo indicado en la reunión. |
| **RN-04** | Un repartidor no puede recoger una devolución sin que esté pagada.                                    |
| **RN-05** | Un punto de recogida no puede aceptar una devolución sin que esté pagada.                             |
| **RN-06** | El pago habilita el proceso de recogida de una devolución.                                            |
| **RN-07** | Las devoluciones se gestionan como envíos independientes.                                             |
| **RN-08** | Las devoluciones pasan por el centro logístico.                                                       |
| **RN-09** | El plazo de devolución solicitado por la empresa es de un máximo de tres días.                        |
| **RN-10** | Si un pedido se cancela durante el reparto, no debe entregarse y debe regresar al almacén.            |
| **RN-11** | No es obligatorio registrarse para consultar el estado de un envío.                                   |
| **RN-12** | Determinados clientes pueden acumular pagos hasta una fecha de cobro establecida.                     |
| **RN-13** | Los comercios colaboradores deben ser dados de alta por un administrador tras realizar una solicitud. |
| **RN-14** | Las alertas por desviaciones de ruta deben ser configurables.                                         |
| **RN-15** | Un repartidor puede realizar entregas y recogidas de devoluciones en la misma ruta.                   |

Pendiente de validación normativa: plazo y coste de devoluciones, recogida del DNI y seguimiento de trabajadores. Se recogen como peticiones, no como reglas definitivas.

## 7. Procesos principales del negocio

Flujos propuestos, pendientes de validación.

### 7.1. Envío de un paquete

Solicitud de envío → Registro e identificación → Recepción y clasificación logística → Asignación de vehículo y repartidor → Generación de ruta → En reparto → Verificación mediante DNI y firma → Entregado.

### 7.2. Devolución

Solicitud → Comprobación de condiciones → Comprobación del pago. Si no está pagado, no se admite la recogida. Si está pagado, se autoriza la recogida por repartidor o punto de recogida → Centro logístico → Destino de devolución.

### 7.3. Cancelación durante el reparto

Cliente cancela → El sistema recibe la cancelación → Notificación inmediata al repartidor → Se impide la entrega → Retorno al almacén.

## 8. Roles identificados

| **Rol**                   | **Responsabilidades iniciales**                    |
|---------------------------|----------------------------------------------------|
| **Superadministrador**    | Administración general del sistema.                |
| **Administrador**         | Gestión del sistema, permisos y colaboradores.     |
| **Administrativo**        | Información, documentos, clientes y facturas.      |
| **Empleado de logística** | Pedidos, paquetes y operaciones logísticas.        |
| **Empleado de almacén**   | Inventario, entradas y salidas.                    |
| **Repartidor**            | Entregas, recogidas, rutas y confirmaciones.       |
| **Cliente registrado**    | Envíos, historial, facturas y devoluciones.        |
| **Cliente no registrado** | Consulta del estado de un envío.                   |
| **Comercio colaborador**  | Gestión de paquetes en puntos físicos de recogida. |

Los permisos concretos están pendientes de definir.

## 9. Pendientes de investigación (PI)

Registro de cuestiones para las próximas reuniones. Todas las preguntas se encuentran inicialmente pendientes.

### 9.1. Administración y gestión

| **ID**    | **Cuestión pendiente**                                    | **Estado** |
|-----------|-----------------------------------------------------------|------------|
| **PI-01** | ¿Qué documentos y archivos se gestionan exactamente?      | Pendiente  |
| **PI-02** | ¿Qué datos debe contener el perfil de un cliente?         | Pendiente  |
| **PI-03** | ¿Qué datos debe contener el perfil de un trabajador?      | Pendiente  |
| **PI-04** | ¿Qué datos se guardan de los artículos?                   | Pendiente  |
| **PI-05** | ¿Qué información histórica debemos importar de Excel?     | Pendiente  |
| **PI-06** | ¿Qué tipos de facturas, albaranes e informes necesitan?   | Pendiente  |
| **PI-07** | ¿Cómo debe funcionar la comunicación entre departamentos? | Pendiente  |
| **PI-08** | ¿Qué procesos administrativos necesitan control manual?   | Pendiente  |

### 9.2. Pedidos y actividad comercial

| **ID**    | **Cuestión pendiente**                                                        | **Estado** |
|-----------|-------------------------------------------------------------------------------|------------|
| **PI-09** | ¿Se necesita una tienda online completa o únicamente un portal logístico?     | Pendiente  |
| **PI-10** | ¿Cómo se registrarán los pedidos recibidos por teléfono y correo electrónico? | Pendiente  |
| **PI-11** | ¿Qué información debe contener cada pedido y paquete?                         | Pendiente  |
| **PI-12** | ¿Cuáles serán los estados de un pedido?                                       | Pendiente  |
| **PI-13** | ¿Un pedido puede contener varios paquetes?                                    | Pendiente  |
| **PI-14** | ¿Cómo se diferencia un pedido comercial de una solicitud de envío particular? | Pendiente  |
| **PI-15** | ¿Qué tipos de paquetería existen y cómo se calculan sus precios?              | Pendiente  |
| **PI-16** | ¿Qué significa exactamente que la empresa se autoabastece?                    | Pendiente  |

### 9.3. Almacén e inventario

| **ID**    | **Cuestión pendiente**                                                          | **Estado** |
|-----------|---------------------------------------------------------------------------------|------------|
| **PI-17** | ¿Cómo está organizado físicamente el almacén?                                   | Pendiente  |
| **PI-18** | ¿Hay que registrar la ubicación exacta de cada paquete?                         | Pendiente  |
| **PI-19** | ¿Cómo se realizan las entradas y salidas de mercancía?                          | Pendiente  |
| **PI-20** | ¿Hay que gestionar el stock de artículos además de los paquetes?                | Pendiente  |
| **PI-21** | ¿Cómo se gestionan los paquetes perdidos o dañados?                             | Pendiente  |
| **PI-22** | ¿Cómo se realizan los inventarios?                                              | Pendiente  |
| **PI-23** | ¿Existe realmente una cinta transportadora que deba integrarse con el software? | Pendiente  |

### 9.4. Vehículos y rutas

| **ID**    | **Cuestión pendiente**                                                            | **Estado** |
|-----------|-----------------------------------------------------------------------------------|------------|
| **PI-24** | ¿Cuántos vehículos tienen y de qué tipos?                                         | Pendiente  |
| **PI-25** | ¿Cuál es la capacidad de carga de cada vehículo?                                  | Pendiente  |
| **PI-26** | ¿Qué información se debe registrar de cada vehículo?                              | Pendiente  |
| **PI-27** | ¿Cuántos repartidores existen?                                                    | Pendiente  |
| **PI-28** | ¿Qué horarios y zonas de reparto tienen?                                          | Pendiente  |
| **PI-29** | ¿Qué criterio debe priorizar la optimización de rutas: distancia, tiempo o coste? | Pendiente  |
| **PI-30** | ¿Se podrán modificar manualmente las rutas automáticas?                           | Pendiente  |
| **PI-31** | ¿Cómo se calcularán las fechas estimadas de entrega?                              | Pendiente  |
| **PI-32** | ¿Qué indicadores se utilizarán para medir la efectividad del reparto?             | Pendiente  |

### 9.5. Seguimiento y simulación

| **ID**    | **Cuestión pendiente**                                                                | **Estado** |
|-----------|---------------------------------------------------------------------------------------|------------|
| **PI-33** | ¿El seguimiento real se realizará mediante GPS del móvil o dispositivos del vehículo? | Pendiente  |
| **PI-34** | ¿Cómo debe funcionar exactamente la simulación?                                       | Pendiente  |
| **PI-35** | ¿Cada cuánto tiempo se actualizará la ubicación?                                      | Pendiente  |
| **PI-36** | ¿Qué distancia de desviación debe provocar una alerta?                                | Pendiente  |
| **PI-37** | ¿Cómo se controlarán las paradas prolongadas y los descansos autorizados?             | Pendiente  |
| **PI-38** | ¿Quién recibirá las alertas?                                                          | Pendiente  |
| **PI-39** | ¿Cómo debe funcionar el sistema si se pierde la conexión?                             | Pendiente  |
| **PI-40** | ¿Qué límites de privacidad se aplicarán al seguimiento de trabajadores?               | Pendiente  |

### 9.6. Puntos de recogida

| **ID**    | **Cuestión pendiente**                                              | **Estado** |
|-----------|---------------------------------------------------------------------|------------|
| **PI-41** | ¿Qué datos debe proporcionar un comercio para solicitar el alta?    | Pendiente  |
| **PI-42** | ¿Quién aprueba las solicitudes y con qué criterios?                 | Pendiente  |
| **PI-43** | ¿Cada punto tendrá capacidad máxima de almacenamiento?              | Pendiente  |
| **PI-44** | ¿Qué horarios tendrá cada punto?                                    | Pendiente  |
| **PI-45** | ¿Cuánto tiempo puede permanecer un paquete en un punto de recogida? | Pendiente  |
| **PI-46** | ¿Qué sucede con los paquetes que nadie recoge?                      | Pendiente  |
| **PI-47** | ¿Los comercios reciben una comisión por gestionar paquetes?         | Pendiente  |
| **PI-48** | ¿Cómo se identifica al cliente que recoge el paquete?               | Pendiente  |

### 9.7. Entregas, devoluciones e incidencias

| **ID**    | **Cuestión pendiente**                                                 | **Estado** |
|-----------|------------------------------------------------------------------------|------------|
| **PI-49** | ¿Qué ocurre si el destinatario no está disponible?                     | Pendiente  |
| **PI-50** | ¿Cuántos intentos de entrega se permiten?                              | Pendiente  |
| **PI-51** | ¿Puede recibir el paquete otra persona?                                | Pendiente  |
| **PI-52** | ¿Cómo se debe registrar el DNI del receptor?                           | Pendiente  |
| **PI-53** | ¿Qué sucede si el cliente se niega a firmar?                           | Pendiente  |
| **PI-54** | ¿Qué motivos de devolución existen?                                    | Pendiente  |
| **PI-55** | ¿Desde qué momento se cuentan los tres días de devolución solicitados? | Pendiente  |
| **PI-56** | ¿Existen excepciones al pago o al plazo de devolución?                 | Pendiente  |
| **PI-57** | ¿Qué sucede con el dinero de un pedido cancelado?                      | Pendiente  |
| **PI-58** | ¿Quién gestiona y resuelve las incidencias?                            | Pendiente  |

### 9.8. Pagos y facturación

| **ID**    | **Cuestión pendiente**                                       | **Estado** |
|-----------|--------------------------------------------------------------|------------|
| **PI-59** | ¿Debe integrarse Redsys en todas las operaciones de pago?    | Pendiente  |
| **PI-60** | ¿Qué métodos de pago se aceptarán?                           | Pendiente  |
| **PI-61** | ¿Cómo se calcula el precio de los envíos?                    | Pendiente  |
| **PI-62** | ¿Cómo se calcula el precio de las devoluciones?              | Pendiente  |
| **PI-63** | ¿Qué clientes pueden acumular pagos?                         | Pendiente  |
| **PI-64** | ¿Quién puede autorizar pagos aplazados?                      | Pendiente  |
| **PI-65** | ¿Qué sucede si un cliente no paga en la fecha acordada?      | Pendiente  |
| **PI-66** | ¿Las facturas deben generarse automáticamente o manualmente? | Pendiente  |

### 9.9. Usuarios, seguridad y tecnología

| **ID**    | **Cuestión pendiente**                                                   | **Estado** |
|-----------|--------------------------------------------------------------------------|------------|
| **PI-67** | ¿Qué permisos tendrá exactamente cada rol?                               | Pendiente  |
| **PI-68** | ¿Cómo se registran y autentican los usuarios?                            | Pendiente  |
| **PI-69** | ¿Cómo se recuperan las contraseñas?                                      | Pendiente  |
| **PI-70** | ¿Qué información puede consultar un cliente no registrado?               | Pendiente  |
| **PI-71** | ¿Cómo se verificará que ese cliente puede consultar el envío?            | Pendiente  |
| **PI-72** | ¿Se necesita aplicación web, móvil y de escritorio, o solo dos de ellas? | Pendiente  |
| **PI-73** | ¿Qué dispositivos utilizan los repartidores?                             | Pendiente  |
| **PI-74** | ¿Cómo se realizarán las copias de seguridad?                             | Pendiente  |
| **PI-75** | ¿Cuánto tiempo debe conservarse la información?                          | Pendiente  |
| **PI-76** | ¿Cuántos usuarios externos se espera que utilicen el sistema?            | Pendiente  |
| **PI-77** | ¿Qué canales se utilizarán para las notificaciones?                      | Pendiente  |

### 9.10. Proyecto y metodología Scrum

| **ID**    | **Cuestión pendiente**                                        | **Estado** |
|-----------|---------------------------------------------------------------|------------|
| **PI-78** | ¿Cuál es la fecha límite de entrega?                          | Pendiente  |
| **PI-79** | ¿Cuál es el presupuesto disponible?                           | Pendiente  |
| **PI-80** | ¿Qué funcionalidades exactas debe incluir la primera versión? | Pendiente  |
| **PI-81** | ¿Quién validará las funcionalidades de cada Sprint?           | Pendiente  |
| **PI-82** | ¿Cómo se medirá el éxito del proyecto?                        | Pendiente  |
| **PI-83** | ¿Qué criterios debe cumplir el software para ser aceptado?    | Pendiente  |
| **PI-84** | ¿Será suficiente un manual o se necesitará formación?         | Pendiente  |
| **PI-85** | ¿Qué elementos de la imagen corporativa deben renovarse?      | Pendiente  |

## 10. Contradicciones y cuestiones ambiguas

| **Cuestión**             | **Información recopilada**                                                                            | **Pendiente de aclarar**                                           |
|--------------------------|-------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------|
| **Automatización**       | Gestión quiere control manual; logística quiere automatizar rutas, asignaciones y panel.              | Qué procesos serán manuales y cuáles automáticos.                  |
| **Plataformas**          | Respondieron «ambos» al ofrecer tres plataformas.                                                     | Web, móvil y/o escritorio.                                         |
| **Integraciones**        | No quieren integrar sistemas antiguos, pero utilizan Redsys.                                          | Integraciones externas necesarias.                                 |
| **Seguimiento**          | Tiempo real, inicialmente mediante simulación.                                                        | Alcance del seguimiento en cada versión.                           |
| **Desviaciones de ruta** | Se mencionan 50 km como estimación.                                                                   | Distancia definitiva y criterios de alerta.                        |
| **Modelo de negocio**    | Empresa similar a Amazon; división logística con clientes propios.                                    | Si también se desarrollará el comercio electrónico completo.       |
| **Cinta transportadora** | Se menciona un sistema de reparto inteligente de paquetes.                                            | Si debe integrarse maquinaria física o simularse la clasificación. |
| **Primera versión**      | Gestión prioriza documentación y flujo de envíos; logística, portal de clientes y puntos de recogida. | Alcance común de la primera entrega.                               |
| **Imagen corporativa**   | Quieren un cambio completo de imagen.                                                                 | Si incluye logotipo, identidad corporativa y página pública.       |

## 11. Priorización provisional (MoSCoW)

Propuesta inicial, no aprobada por el cliente.

| **Prioridad**          | **Módulos y funcionalidades**                                                                                                                      |
|------------------------|----------------------------------------------------------------------------------------------------------------------------------------------------|
| **Must have**          | Gestión de pedidos, usuarios y permisos, documentación, trazabilidad, envío y recepción, portal del cliente y puntos de recogida.                  |
| **Should have**        | Gestión de vehículos, asignación de repartidores, optimización de rutas, devoluciones, pagos, facturación, notificaciones y aplicación de reparto. |
| **Could have**         | Informes avanzados, análisis de efectividad y funcionalidades avanzadas de configuración.                                                          |
| **Won’t have for now** | Seguimiento GPS real de vehículos, sustituido inicialmente por una simulación; calendario pendiente de confirmar.                                  |

## 12. Estado actual y próximos pasos

| **Indicador**                 | **Total** |
|-------------------------------|-----------|
| **Requisitos funcionales**    | 92        |
| **Requisitos no funcionales** | 12        |
| **Reglas de negocio**         | 15        |
| **Cuestiones por investigar** | 85        |
| **Módulos identificados**     | 12        |
| **Roles identificados**       | 9         |

En próximas reuniones: actualizar los requisitos existentes, añadir nuevos, eliminar duplicidades, resolver cuestiones pendientes y detectar contradicciones. Una vez definidos y validados, elaborar las épicas, historias de usuario, criterios de aceptación y Product Backlog priorizado.
