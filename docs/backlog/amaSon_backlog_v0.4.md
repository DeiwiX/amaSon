# Product Backlog de amaSón · v0.4

- **Referencia:** AMS-PB · **Fecha:** 15 de diciembre de 2026 · **Destinatario:** Scrum Master y Developers
- **Base:** requisitos v0.4 (`docs/requisitos/requisitos.md`)
- **Fuente adicional (RL2):** Guía de Arquitectura y Toma de Requisitos — 2ª Reunión con Logística (Proyecto amaSon) → [`docs/requisitos/reuniones/2026-12-15_reunion-logistica-2.md`](../requisitos/reuniones/2026-12-15_reunion-logistica-2.md)
- **MVP propuesto:** flujo Marketplace → Logística, según las instrucciones de la reunión con Logística (RL2 §4 y §7.6). PI-80 sigue abierto.
- Todo lo marcado **RL2** es **[PROPUESTA]** hasta que sus RF y PI se aprueben en `requisitos.md`. Los PI-119 a PI-124 son numeración propuesta.
- Estimaciones en blanco: las ponen los Developers (el Planning Poker del 14 dic es por módulo).

**100 historias · 19 épicas** · P1 15 · P2 27 · P3 54 · P4 4 · Bloqueadas 8

**Leyenda:** Lista = sin cuestiones abiertas · Provisional = avanza con solución provisional marcada · Bloqueada = esperar al PI · RL2 = viene de la reunión con Logística · main = su módulo ya está en `main` (por confirmar).

## Épicas

| ID | Épica | Descripción | Historias |
|---|---|---|---:|
| E0 | Base técnica y datos | Arquitectura ligera, esquema de BD mínimo y datos ficticios que necesitan las primeras historias. | 4 |
| E1 | Identidad, usuarios y permisos | Acceso con cuenta corporativa, acceso de clientes, roles y permisos manuales por rol y departamento. | 3 |
| E2 | Correo interno corporativo | Correo corporativo interno, que es también la mensajería interna (RF-100, PI-90); simulado para la entrega (PI-86). | 4 |
| E3 | Panel del cliente: ver mi pedido | Panel donde el cliente consulta sus pedidos, su estado y su historial. | 6 |
| E4 | Correo externo | Correo con el exterior limitado a contactos autorizados, con filtros tipo Gmail; simulado para la entrega (PI-86, PI-88). | 4 |
| E5 | Gestión documental y auditoría | Archivos, carpetas, búsqueda, historial y auditoría de accesos. | 6 |
| E6 | Puntos de recogida | Alta de comercios colaboradores y envío y recogida de paquetes en ellos. | 5 |
| E7 | Envíos y trazabilidad | Ciclo del envío, QR, trazabilidad, tipos, tarifas y fecha estimada. | 7 |
| E8 | Maestros: clientes, empleados, artículos y proveedores | Altas, bajas y modificaciones manuales y listados con filtros. | 5 |
| E9 | Comercial, facturación y pagos | Pedido comercial, albarán, factura, pago, reclamaciones y portal de facturas. | 11 |
| E10 | Almacén e inventario | Almacén, existencias, movimientos y alertas de stock bajo. | 4 |
| E11 | Flota, rutas y simulación | Vehículos, asignaciones, rutas, simulación, desviaciones y cambios de parada. | 9 |
| E12 | Aplicación del repartidor | Rutas, recepción, entrega, cancelaciones y comunicación en reparto. | 7 |
| E13 | Devoluciones y cancelaciones | Solicitud, plazo, pago, recogida y retorno de devoluciones y cancelaciones. | 6 |
| E14 | Paneles, informes, RR. HH. y contabilidad | Panel de administración, informes, efectividad, RR. HH. y contabilidad. | 5 |
| E15 | Manual de usuario y contenidos de la aplicación | Manual con capturas de cada funcionalidad (RNF-10) y gestión de los textos e imágenes de la aplicación guardados en la base de datos (RF-140). | 2 |
| E16 | Portal y API de Logística [PROPUESTA · RL2] | Contratación directa de particulares y acceso de empresas externas por API o panel, con sus credenciales (RL2 §3). | 4 |
| E17 | Integración Marketplace ↔ Logística [PROPUESTA · RL2] | Órdenes de envío del Marketplace, enrutado según el origen del stock y eventos de retorno, por API y sin pasos manuales (RL2 §4). | 4 |
| E18 | Colaboradores y vendedores [PROPUESTA · RL2] | Etiqueta Colaborador, ubicación del stock y alta contractual de empresas vendedoras (RL2 §5). | 4 |

## Backlog ordenado


### Prioridad 1 · Jefes de departamento

| Nº | ID | Historia | Épica | Estado | PI | Marcas | Est. |
|---:|---|---|---|---|---|---|---|
| 1 | HU-01 | Arquitectura base ligera y entorno de trabajo | E0 | Provisional | PI-72 |  | |
| 2 | HU-02 | Esquema de BD mínimo y datos ficticios para P1 | E0 | Provisional | PI-05, PI-11, PI-12, PI-13, PI-14 |  | |
| 3 | HU-03 | Textos e imágenes de la interfaz desde la base de datos | E0 | Lista | PI-116, PI-113 |  | |
| 4 | HU-04 | Acceso de trabajadores con cuenta corporativa | E1 | Lista | PI-68, PI-69 | main·ident | |
| 5 | HU-05 | Acceso de clientes registrados al portal | E1 | Lista | PI-68, PI-69 | main·ident | |
| 6 | HU-06 | Roles y permisos manuales por rol y departamento | E1 | Provisional | PI-67 | main·ident | |
| 7 | HU-07 | Enviar y recibir correo interno entre trabajadores | E2 | Lista | PI-86, PI-90, PI-07, PI-96 | main·correo | |
| 8 | HU-08 | Carpetas, historial y búsqueda del correo interno | E2 | Lista | PI-75, PI-93 | main·correo | |
| 9 | HU-09 | Avisos de correo nuevo | E2 | Lista | PI-77 | main·notif | |
| 10 | HU-10 | Alta y administración de cuentas de correo | E2 | Lista | PI-87, PI-86 | main·ident | |
| 11 | HU-11 | Registro mínimo de pedidos y envíos para el panel | E3 | Provisional | PI-10, PI-11, PI-12, PI-13, PI-14 | main·pedidos | |
| 12 | HU-12 | El cliente ve la lista de sus pedidos y su estado | E3 | Lista | PI-12 |  | |
| 13 | HU-13 | Detalle de un pedido con su historial de estados | E3 | Lista | PI-12, PI-13 |  | |
| 14 | HU-14 | Gestión consulta el estado de un pedido | E3 | Provisional | PI-67 |  | |
| 15 | HU-15 | Consulta de un envío sin registrarse | E3 | Lista | PI-70, PI-71 |  | |

### Prioridad 2 · Must have y flujo Marketplace → Logística

| Nº | ID | Historia | Épica | Estado | PI | Marcas | Est. |
|---:|---|---|---|---|---|---|---|
| 16 | HU-16 | Decidir la topología de Administración (ADR) | E0 | Lista | PI-119 | RL2 | |
| 17 | HU-17 | Orden de envío del Marketplace a Logística | E17 | Provisional | PI-120, PI-122, PI-09 | RL2 | |
| 18 | HU-18 | Marketplace simulado que emite órdenes para la demo | E17 | Provisional | PI-09, PI-80 | RL2 | |
| 19 | HU-19 | Enrutado de la orden según el origen del stock | E17 | Provisional | PI-120, PI-99 | RL2 | |
| 20 | HU-20 | Eventos de retorno al Marketplace | E17 | Provisional | PI-122, PI-58, PI-77 | RL2 | |
| 21 | HU-21 | Ubicación del stock configurable («depende») | E18 | Provisional | PI-120, PI-99, PI-16 | RL2 | |
| 22 | HU-22 | Gestionar los textos e imágenes de la aplicación | E15 | Lista | PI-115, PI-116 |  | |
| 23 | HU-23 | Aviso al cliente de cambios de estado | E3 | Lista | PI-77, PI-12 | main·notif | |
| 24 | HU-24 | Recibir correo externo | E4 | Lista | PI-86, PI-88 | main·correo | |
| 25 | HU-25 | Enviar solo a contactos autorizados | E4 | Lista | PI-86, PI-87, PI-89 | main·correo | |
| 26 | HU-26 | Filtros y antispam del correo externo | E4 | Lista | PI-86, PI-88 | main·correo | |
| 27 | HU-27 | Solicitudes de alta de interesados | E4 | Lista | PI-89 | main·terceros | |
| 28 | HU-28 | Subir, descargar y eliminar archivos | E5 | Lista | PI-01, PI-92, PI-93, PI-96 | main·docs | |
| 29 | HU-29 | Carpetas, propiedades y vínculos de documentos | E5 | Lista | PI-91 | main·docs | |
| 30 | HU-30 | Buscar documentos | E5 | Lista | PI-91 | main·docs | |
| 31 | HU-31 | Permisos sobre documentos y datos sensibles | E5 | Provisional | PI-67 | main·docs | |
| 32 | HU-32 | Acceso de jefes a documentos de otros departamentos | E5 | Provisional | PI-67 |  | |
| 33 | HU-33 | Historial y auditoría de documentos | E5 | Provisional | PI-94, PI-75, PI-112 | main·docs | |
| 34 | HU-34 | Solicitud de un comercio para ser punto de recogida | E6 | Lista | PI-41 | RL2 main·puntos | |
| 35 | HU-35 | Aprobación de comercios colaboradores | E6 | Provisional | PI-42 | RL2 main·puntos | |
| 36 | HU-36 | Alta, activación y desactivación de puntos | E6 | Lista | PI-43, PI-44 | main·puntos | |
| 37 | HU-37 | Consultar puntos de recogida disponibles | E6 | Lista | — | main·puntos | |
| 38 | HU-38 | Enviar y recibir paquetes en puntos de recogida | E6 | Provisional | PI-45, PI-46, PI-48, PI-112 |  | |
| 39 | HU-39 | Ciclo de envío diferenciado del pedido | E7 | Lista | PI-13, PI-14 |  | |
| 40 | HU-40 | Identificar paquetes con QR | E7 | Provisional | PI-11 |  | |
| 41 | HU-41 | Trazabilidad completa de un paquete | E7 | Lista | PI-12, PI-18 |  | |
| 42 | HU-42 | Panel de gestión de pedidos automatizado | E7 | Lista | PI-12 |  | |

### Prioridad 3 · Should have

| Nº | ID | Historia | Épica | Estado | PI | Marcas | Est. |
|---:|---|---|---|---|---|---|---|
| 43 | HU-43 | Altas, bajas y modificaciones de clientes | E8 | Lista | PI-02, PI-97, PI-98 | main·terceros | |
| 44 | HU-44 | Altas, bajas y modificaciones de empleados | E8 | Provisional | PI-03, PI-97, PI-98, PI-112 |  | |
| 45 | HU-45 | Altas, bajas y modificaciones de artículos | E8 | Lista | PI-04, PI-97 | main·catalogo | |
| 46 | HU-46 | Altas, bajas y modificaciones de proveedores | E8 | Lista | PI-97 | main·terceros | |
| 47 | HU-47 | Listados con filtros combinables | E8 | Lista | — |  | |
| 48 | HU-48 | Pedido comercial completo | E9 | Provisional | PI-10, PI-11 |  | |
| 49 | HU-49 | Catálogo, compras y ventas en dropshipping | E9 | Provisional | PI-99, PI-16, PI-120 | RL2 | |
| 50 | HU-50 | Albaranes y facturas vinculados | E9 | Provisional | PI-06, PI-102, PI-112 |  | |
| 51 | HU-51 | Agrupar albaranes en una factura | E9 | Provisional | PI-103, PI-112 |  | |
| 52 | HU-52 | Factura automática a petición del cliente | E9 | Provisional | PI-66 |  | |
| 53 | HU-53 | Modalidades de pago | E9 | Provisional | PI-59, PI-104 |  | |
| 54 | HU-54 | Pagos de servicios de envío | E9 | Lista | PI-62 |  | |
| 55 | HU-55 | Estado de pagos y facturas pendientes | E9 | Provisional | PI-104 |  | |
| 56 | HU-56 | Pago acumulado de clientes especiales | E9 | Lista | PI-63, PI-64, PI-65 |  | |
| 57 | HU-57 | Reclamaciones, reembolsos y cancelaciones | E9 | Provisional | PI-57, PI-58 |  | |
| 58 | HU-58 | El cliente consulta sus facturas | E9 | Lista | PI-06 |  | |
| 59 | HU-59 | Contratar un servicio de envío | E7 | Provisional | PI-14, PI-15 |  | |
| 60 | HU-60 | Tipos de paquetería y precios | E7 | Provisional | PI-15 |  | |
| 61 | HU-61 | Fecha estimada de entrega | E7 | Lista | PI-31 |  | |
| 62 | HU-62 | Gestión del almacén | E10 | Lista | PI-17, PI-23 | main·almacen | |
| 63 | HU-63 | Inventario de artículos y paquetes | E10 | Lista | PI-18, PI-20, PI-22 | main·almacen | |
| 64 | HU-64 | Entradas, salidas y devoluciones recibidas | E10 | Lista | PI-19 | main·almacen | |
| 65 | HU-65 | Alerta de existencias bajas | E10 | Lista | PI-100 | main·almacen | |
| 66 | HU-66 | Ficha de la flota | E11 | Lista | PI-25, PI-26 |  | |
| 67 | HU-67 | Asignar vehículos a repartidores | E11 | Lista | PI-27 |  | |
| 68 | HU-68 | Asignación automática de paquetes | E11 | Lista | PI-25 |  | |
| 69 | HU-69 | Generar y optimizar rutas | E11 | Lista | PI-29, PI-28 |  | |
| 70 | HU-70 | Recogidas de devoluciones en la ruta | E11 | Lista | — |  | |
| 71 | HU-71 | Simulación del seguimiento de vehículos | E11 | Provisional | PI-33, PI-34, PI-35, PI-110 |  | |
| 72 | HU-72 | Alertas de desviación de ruta | E11 | Provisional | PI-36, PI-37, PI-38 |  | |
| 73 | HU-73 | Modificar paradas con aviso de fuera de ruta | E11 | Provisional | PI-107, PI-108 |  | |
| 74 | HU-74 | Mapa del repartidor para el cliente | E11 | Provisional | PI-109, PI-110 |  | |
| 75 | HU-75 | Rutas y pedidos asignados en la app | E12 | Provisional | PI-72, PI-73 |  | |
| 76 | HU-76 | Registrar recepción de paquetes | E12 | Lista | — |  | |
| 77 | HU-77 | Aviso inmediato de cancelación en reparto | E12 | Lista | PI-39 |  | |
| 78 | HU-78 | Recogida de devoluciones | E12 | Lista | — |  | |
| 79 | HU-79 | Mensajes de la oficina al repartidor | E12 | Lista | PI-77, PI-90 |  | |
| 80 | HU-80 | Chat entre repartidor y cliente | E12 | Provisional | PI-106 |  | |
| 81 | HU-81 | Solicitar una devolución | E13 | Lista | PI-54 |  | |
| 82 | HU-82 | Devolución como envío independiente | E13 | Lista | — |  | |
| 83 | HU-83 | Cancelar un pedido, incluso en reparto | E13 | Lista | PI-57 |  | |
| 84 | HU-84 | Impedir la entrega de un pedido cancelado | E13 | Lista | — |  | |
| 85 | HU-85 | Panel de administración | E14 | Lista | PI-105 |  | |
| 86 | HU-86 | Manual de usuario por módulo | E15 | Lista | PI-84 |  | |
| 87 | HU-87 | Particular cotiza y contrata en el portal de Logística | E16 | Provisional | PI-14, PI-15, PI-124 | RL2 | |
| 88 | HU-88 | Etiqueta transversal «Colaborador» | E18 | Provisional | PI-119 | RL2 | |
| 89 | HU-89 | Panel para empresas externas | E16 | Provisional | PI-121, PI-119 | RL2 | |
| 90 | HU-90 | Registrar la entrega con verificación | E12 | Bloqueada | PI-49, PI-50, PI-51, PI-52, PI-53, PI-112 |  | |
| 91 | HU-91 | Control del plazo de devolución | E13 | Bloqueada | PI-55, PI-56, PI-112 |  | |
| 92 | HU-92 | Comprobar el pago antes de la recogida | E13 | Bloqueada | PI-56, PI-62, PI-112 |  | |
| 93 | HU-93 | Credenciales de API para empresas externas | E16 | Bloqueada | PI-123 | RL2 | |
| 94 | HU-94 | API pública de Logística para terceros | E16 | Bloqueada | PI-121, PI-123 | RL2 | |
| 95 | HU-95 | Alta contractual de empresas vendedoras | E18 | Bloqueada | PI-119, PI-123 | RL2 | |
| 96 | HU-96 | Catálogo y pedidos de vendedor | E18 | Bloqueada | PI-09, PI-119 | RL2 | |

### Prioridad 4 · Could have

| Nº | ID | Historia | Épica | Estado | PI | Marcas | Est. |
|---:|---|---|---|---|---|---|---|
| 97 | HU-97 | Informes | E14 | Lista | PI-06 |  | |
| 98 | HU-98 | Efectividad de las entregas | E14 | Provisional | PI-32 |  | |
| 99 | HU-99 | Ingresos, gastos, presupuestos e impuestos | E14 | Provisional | PI-101, PI-104 |  | |
| 100 | HU-100 | Horarios, vacaciones, contratos y nóminas | E14 | Bloqueada | PI-101, PI-112 |  | |

## Detalle de las historias

### HU-01 · Arquitectura base ligera y entorno de trabajo

`P1` · **Provisional** · E0 Base técnica y datos

_Como equipo de desarrollo quiero una base técnica común y ligera para poder entregar las primeras funcionalidades en portátiles de gama media-baja._

**Requisitos:** RNF-03, RNF-01, RNF-09, RNF-04 · **PI:** PI-72

**Criterios de aceptación**

- Funciona con fluidez en un portátil de gama media-baja de referencia (RNF-03).
- Aplicación web para gestión y portal de cliente; móvil del repartidor queda para más adelante. Provisional: PI-72 sigue en debate (móvil, web o escritorio).
- Guía visual básica (colores, tipografía, componentes) coherente con el prototipo aprobado.

**Tareas**

- Elegir stack ligero y documentar la decisión.
- Repositorio, ramas, revisión por PR e integración continua.
- Entornos de desarrollo y pruebas.
- Guía de estilo y componentes base de la interfaz.

### HU-02 · Esquema de BD mínimo y datos ficticios para P1

`P1` · **Provisional** · E0 Base técnica y datos

_Como equipo quiero implementar la parte del modelo de datos que necesitan el correo interno y el panel de pedidos, con datos ficticios, para poder desarrollar sin datos reales._

**Requisitos:** RF-06, RNF-08, RN-22 · **PI:** PI-05, PI-11, PI-12, PI-13, PI-14

**Criterios de aceptación**

- Tablas de usuarios, roles, departamentos, buzones y correos, clientes, pedidos, líneas, paquetes, envíos y estados creadas a partir del modelo de la subcontrata.
- Juego de datos ficticios cargable y repetible (no se usan datos reales de amaSón).
- Pedido comercial y envío son entidades distintas y se distinguen por etiqueta (RN-22, PI-14); un pedido puede tener varios paquetes (PI-13).
- Datos de paquete provisionales (tamaño, peso, QR) hasta cerrar PI-11.

**Tareas**

- Tomar del modelo de la subcontrata las entidades de P1.
- Script de creación y migraciones.
- Generador de datos ficticios.
- Copias de seguridad básicas del entorno de pruebas (RNF-08).

### HU-03 · Textos e imágenes de la interfaz desde la base de datos

`P1` · **Lista** · E0 Base técnica y datos

_Como Product Owner quiero que todos los textos e imágenes que muestra la aplicación se lean de la base de datos para poder cambiarlos sin tocar el código._

**Requisitos:** RF-139, RN-27, RNF-16, RNF-03 · **PI:** PI-116, PI-113

**Criterios de aceptación**

- Tablas nucleo_contenido_texto, nucleo_contenido_imagen y nucleo_contenido_version creadas según el modelo de referencia (ADR-0012).
- La API sirve los contenidos de una pantalla en una llamada pública con ETag, y cada imagen con su huella para la caché (RNF-03).
- Ninguna pantalla nueva lleva texto ni imagen escritos en el código: usa claves pantalla.elemento; las pantallas ya hechas (acceso, panel, usuarios, correo, seguimiento) se pasan a claves.
- Si falta un contenido o el servidor no responde, se usa la copia de respaldo y se registra el fallo; nunca se ve la clave ni una pantalla vacía (RN-27).
- Solo español en la primera versión, con el idioma ya en el modelo (PI-113). Alcance según PI-116: todas las pantallas, avisos, mensajes de error y plantillas de notificaciones; sin facturas ni albaranes hasta PI-112.

**Tareas**

- Migración de las tres tablas y siembra de los textos de cada módulo.
- Rutas GET /contenidos y GET /contenidos/imagenes/{clave}.
- Servicio de contenidos y tubería de traducción en el frontend, con caché y copia de respaldo generada.
- Pasar a claves las pantallas existentes y el simulado de la demo.
- Pruebas: clave ausente, servidor caído y caché.

### HU-04 · Acceso de trabajadores con cuenta corporativa

`P1` · **Lista** · E1 Identidad, usuarios y permisos · En main (ident, por confirmar)

_Como trabajador quiero entrar en la aplicación con mi cuenta corporativa para usar una sola identidad en todo el sistema._

**Requisitos:** RF-94, RF-11 · **PI:** PI-68, PI-69

**Criterios de aceptación**

- El trabajador entra con su cuenta corporativa y sale de forma segura.
- El sistema distingue el rango del usuario (superadministrador, administrador, jefe de departamento, resto).
- Solo administración, jefatura o superadministrador dan de alta usuarios (PI-68).
- Las contraseñas se restablecen desde administración (PI-69).

**Tareas**

- Modelo de usuario y sesión.
- Pantalla de acceso.
- Gestión de sesión y cierre.
- Pruebas de acceso correcto e incorrecto.

### HU-05 · Acceso de clientes registrados al portal

`P1` · **Lista** · E1 Identidad, usuarios y permisos · En main (ident, por confirmar)

_Como cliente registrado quiero entrar en el portal con mi usuario para consultar mis pedidos._

**Requisitos:** RF-11, RF-26 · **PI:** PI-68, PI-69

**Criterios de aceptación**

- El cliente registrado accede solo a su propia información.
- Las cuentas de cliente están separadas de las cuentas corporativas.
- Las altas las hace administración, jefatura o superadministrador (PI-68, RN-16).

**Tareas**

- Alta de cuenta de cliente (manual, RN-16).
- Pantalla de acceso del portal.
- Pruebas de aislamiento entre clientes.

### HU-06 · Roles y permisos manuales por rol y departamento

`P1` · **Provisional** · E1 Identidad, usuarios y permisos · En main (ident, por confirmar)

_Como administrador quiero conceder y retirar permisos por rol y departamento manualmente para que cada persona vea solo lo que le corresponde._

**Requisitos:** RF-14, RF-16, RF-11, RN-17, RNF-05 · **PI:** PI-67

**Criterios de aceptación**

- El administrador asigna y retira roles a un usuario, opcionalmente limitados a un departamento.
- Cada pantalla y acción comprueba el permiso antes de mostrar o ejecutar.
- Matriz inicial provisional solo para correo interno y panel de pedidos, marcada como tal hasta cerrar PI-67 (Parcial).

**Tareas**

- Catálogo de roles y permisos.
- Pantalla de administración de roles.
- Comprobación de permisos en servidor.
- Pruebas por rol.

### HU-07 · Enviar y recibir correo interno entre trabajadores

`P1` · **Lista** · E2 Correo interno corporativo · En main (correo, por confirmar)

_Como trabajador quiero enviar correos a compañeros y departamentos desde mi buzón corporativo para comunicarme sin salir de la aplicación._

**Requisitos:** RF-100, RF-93, RF-95, RN-19 · **PI:** PI-86, PI-90, PI-07, PI-96

**Criterios de aceptación**

- El correo interno es la mensajería interna: no hay un sistema de mensajes aparte (RF-100, PI-90).
- Se simula dentro de la aplicación para la entrega, sin servidor de correo real (PI-86).
- Solo se puede escribir entre cuentas corporativas de amaSón (RN-19, PI-07).
- Varios destinatarios, búsqueda por nombre y departamento, y adjuntos de cualquier formato (PI-96).

**Tareas**

- Modelo de buzón, correo y adjunto.
- Servicio de envío y entrega simulada.
- Bandeja de entrada, enviados y vista de correo.
- Selector de destinatarios.
- Pruebas.

### HU-08 · Carpetas, historial y búsqueda del correo interno

`P1` · **Lista** · E2 Correo interno corporativo · En main (correo, por confirmar)

_Como trabajador quiero organizar y buscar correos anteriores para no perder información._

**Requisitos:** RF-100, RNF-08, P-14 · **PI:** PI-75, PI-93

**Criterios de aceptación**

- Los correos se conservan y se buscan por texto, persona y fecha.
- Carpetas básicas (entrada, enviados, papelera) y carpetas propias.
- Lo eliminado pasa a la papelera y se puede recuperar durante una semana (PI-93); no se pierde nada por error (RNF-08).

**Tareas**

- Índice de búsqueda.
- Filtros por persona y fecha.
- Papelera con caducidad de 7 días.
- Pruebas de conservación.

### HU-09 · Avisos de correo nuevo

`P1` · **Lista** · E2 Correo interno corporativo · En main (notif, por confirmar)

_Como trabajador quiero ver un aviso cuando recibo un correo para responder a tiempo._

**Requisitos:** RF-100, RNF-12 · **PI:** PI-77

**Criterios de aceptación**

- Las notificaciones salen del propio sistema (PI-77).
- Contador de no leídos visible en toda la aplicación.
- El aviso aparece sin recargar la página.

**Tareas**

- Mecanismo de aviso en tiempo real.
- Marcado de leído.
- Pruebas.

### HU-10 · Alta y administración de cuentas de correo

`P1` · **Lista** · E2 Correo interno corporativo · En main (ident, por confirmar)

_Como administrador quiero crear cuentas de correo internas y externas y asignarlas a trabajadores para controlar quién se comunica con quién._

**Requisitos:** RF-93, RF-14 · **PI:** PI-87, PI-86

**Criterios de aceptación**

- Crean, suspenden y asignan cuentas administración, usuarios autorizados y superadministrador (PI-87).
- La cuenta externa solo se concede a usuarios autorizados (RN-20).
- Cada cambio queda registrado con fecha y responsable.

**Tareas**

- Pantalla de administración de cuentas.
- Asignación a trabajador y tipo de cuenta.
- Registro de cambios.
- Pruebas por rol.

### HU-11 · Registro mínimo de pedidos y envíos para el panel

`P1` · **Provisional** · E3 Panel del cliente: ver mi pedido · En main (pedidos, por confirmar)

_Como personal de gestión quiero registrar pedidos y su envío con los datos básicos para que el cliente pueda consultarlos._

**Requisitos:** RF-18, RF-20, RN-22, RN-16 · **PI:** PI-10, PI-11, PI-12, PI-13, PI-14

**Criterios de aceptación**

- Se registra un pedido con cliente, artículos, precio, fecha, total e impuestos (RF-18); los recibidos por teléfono o correo se registran igual (PI-10).
- El envío se registra aparte, se vincula al pedido y lleva etiqueta de pedido comercial o envío particular (RN-22, PI-14).
- Estados: en preparación, preparado, enviado, en reparto, recibido, problema o fallo (PI-12).
- Un pedido puede tener varios paquetes (PI-13). Datos de paquete provisionales hasta cerrar PI-11.

**Tareas**

- Formulario de alta y edición de pedido.
- Vinculación con envío.
- Cambio de estado con fecha, hora y usuario.
- Pruebas.

### HU-12 · El cliente ve la lista de sus pedidos y su estado

`P1` · **Lista** · E3 Panel del cliente: ver mi pedido

_Como cliente registrado quiero ver en un panel todos mis pedidos con su estado actual para saber cómo va cada uno sin llamar a amaSón._

**Requisitos:** RF-26, RF-70, RNF-01, RNF-14 · **PI:** PI-12

**Criterios de aceptación**

- El panel muestra los pedidos del cliente, más recientes primero, con número, fecha, total y estado.
- Filtro por estado y por fecha, sencillo y combinable (RNF-01).
- El cliente nunca ve pedidos de otros clientes.
- Se entiende de un vistazo y funciona en un portátil modesto y en el móvil.

**Tareas**

- Consulta de pedidos por cliente.
- Vista de lista con filtros.
- Diseño adaptable a móvil.
- Pruebas de permisos y de usabilidad.

### HU-13 · Detalle de un pedido con su historial de estados

`P1` · **Lista** · E3 Panel del cliente: ver mi pedido

_Como cliente registrado quiero abrir un pedido y ver sus artículos, su envío y por qué estados ha pasado para saber cuándo me llegará._

**Requisitos:** RF-26, RF-25, RF-70, RF-18 · **PI:** PI-12, PI-13

**Criterios de aceptación**

- Muestra artículos, importes, dirección de entrega, paquetes y envíos asociados y estado actual.
- Línea de tiempo con los estados y su fecha y hora.
- Solo muestra los datos necesarios para el cliente.

**Tareas**

- Vista de detalle.
- Línea de tiempo de estados.
- Pruebas.

### HU-14 · Gestión consulta el estado de un pedido

`P1` · **Provisional** · E3 Panel del cliente: ver mi pedido

_Como personal de gestión quiero buscar un pedido y ver su estado actual sin necesidad de ver todo el recorrido para atender al cliente._

**Requisitos:** RF-26, RF-16 · **PI:** PI-67

**Criterios de aceptación**

- Búsqueda por número de pedido, cliente o fecha.
- Acceso según rol y departamento.

**Tareas**

- Buscador de pedidos.
- Vista resumida de estado.
- Pruebas por rol.

### HU-15 · Consulta de un envío sin registrarse

`P1` · **Lista** · E3 Panel del cliente: ver mi pedido

_Como cliente no registrado quiero consultar el estado de mi envío sin crear una cuenta._

**Requisitos:** RF-26, RN-11 · **PI:** PI-70, PI-71

**Criterios de aceptación**

- Con el número de envío, recibe un código de verificación por correo y lo introduce (PI-71).
- Ve el estado de su envío y puede pedir cancelación o devolución (PI-70); esas acciones se completan cuando exista E13.
- No ve datos de otros envíos ni datos personales que no necesita (RNF-14).

**Tareas**

- Pantalla de consulta por número de envío.
- Envío y comprobación del código (correo simulado).
- Vista de estado.
- Pruebas de seguridad.

### HU-16 · Decidir la topología de Administración (ADR)

`P2` · **Lista** · E0 Base técnica y datos · **Fuente RL2**

_Como equipo quiero decidir si Administración es un backoffice central o una consola por bloque para no construir la integración entre Marketplace y Logística sobre una suposición._

**Requisitos:** RL2 §6.4, RL2 §7.1, RNF-05 · **PI:** PI-119

**Criterios de aceptación**

- Entrega un ADR nuevo que compara las dos opciones (backoffice central o consola por bloque) y recomienda una; no lleva código.
- Indica dónde residen el control de liquidaciones y los contratos, y qué endpoints expone Administración a cada bloque.
- Se presenta a ambos departamentos; la decisión definitiva se cierra en PI-119. [PROPUESTA · RL2]

### HU-17 · Orden de envío del Marketplace a Logística

`P2` · **Provisional** · E17 Integración Marketplace ↔ Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como Logística quiero recibir por API, en cuanto se confirma una compra en el Marketplace, una orden de envío completa para despacharla sin intervención manual._

**Requisitos:** RL2 §4, RL2 §6.3, RF-20, RN-22 · **PI:** PI-120, PI-122, PI-09

**Criterios de aceptación**

- Al confirmarse una orden se crea de forma asíncrona una orden de envío en Logística, sin puentes manuales (RL2 §4).
- Lleva el manifiesto completo: unidades, origen de la mercancía, dirección de destino, plazos y metadatos de entrega.
- Logística solo usa lenguaje de admisión, transporte, ruteo y entrega; nada de «vender» ni de intermediación comercial (RL2 §6.3).
- La orden crea un envío distinto del pedido (RN-22), con etiqueta de pedido comercial.
- Marketplace y Logística se comunican solo por API, con servicios y controladores separados (RL2 §4, §5).
- Provisional: no hay Marketplace en el alcance (PI-09); la orden la emite la historia del Marketplace simulado y el contrato se marca [PROPUESTA] hasta cerrar PI-122.

### HU-18 · Marketplace simulado que emite órdenes para la demo

`P2` · **Provisional** · E17 Integración Marketplace ↔ Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como equipo quiero un emisor de órdenes de compra ficticias que haga de Marketplace para demostrar el flujo de la compra a la entrega sin construir una tienda propia._

**Requisitos:** RL2 §4, RL2 §7.6, RF-06 · **PI:** PI-09, PI-80

**Criterios de aceptación**

- Genera órdenes con datos ficticios (RF-06) y las envía por la misma API que usaría el Marketplace real, sin atajos.
- No es un escaparate: sin carrito, sin catálogo público y sin pago.
- Vive fuera del núcleo de Logística y no entra en la compilación de producción.
- [PROPUESTA · RL2] hasta que PI-80 acuerde el MVP y se apruebe el RF del Marketplace.

### HU-19 · Enrutado de la orden según el origen del stock

`P2` · **Provisional** · E17 Integración Marketplace ↔ Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como Logística quiero que cada orden decida de dónde se retira la mercancía antes de crear la ruta, porque el stock no siempre está en el almacén central._

**Requisitos:** RL2 §5, RL2 §6.2, RF-37, RF-38 · **PI:** PI-120, PI-99

**Criterios de aceptación**

- Antes de crear la ruta se decide entre almacén propio, recogida en el local del vendedor o consolidación previa (cross-docking); nunca se asume «coger del almacén» (RL2 §6.2).
- La decisión queda en la orden con fecha y motivo.
- Provisional: funcionan almacén propio y recogida en el vendedor; el cross-docking queda registrado como pendiente hasta cerrar PI-120.
- El resultado alimenta la asignación de paquetes y la generación de rutas de E11, que no cambian.

### HU-20 · Eventos de retorno al Marketplace

`P2` · **Provisional** · E17 Integración Marketplace ↔ Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como Marketplace quiero recibir de Logística el seguimiento y las incidencias de cada orden para informar a mis compradores._

**Requisitos:** RL2 §7.4, RF-25, RF-88, RNF-12 · **PI:** PI-122, PI-58, PI-77

**Criterios de aceptación**

- Tracking en tiempo real, entrega fallida, incidencia por rotura y circuito de devolución logística.
- Aprovecha el canal de eventos de `notif` (/api/v1/eventos).
- Esquema de eventos provisional [PROPUESTA] hasta cerrar PI-122; la gestión de incidencias espera a PI-58 (Parcial).

### HU-21 · Ubicación del stock configurable («depende»)

`P2` · **Provisional** · E18 Colaboradores y vendedores [PROPUESTA · RL2] · **Fuente RL2**

_Como administrador quiero indicar dónde está el stock de cada producto (almacén propio o instalaciones del vendedor) para que Logística sepa de dónde retirarlo._

**Requisitos:** RL2 §5, RL2 §7.2, RF-30, RF-113 · **PI:** PI-120, PI-99, PI-16

**Criterios de aceptación**

- El valor se fija por proveedor y puede sobrescribirse por artículo; es un parámetro configurable sin tocar código.
- Mientras PI-120 siga abierto están disponibles los dos niveles y el del artículo prevalece.
- Alimenta el enrutado de la orden según el origen del stock. [PROPUESTA · RL2]

### HU-22 · Gestionar los textos e imágenes de la aplicación

`P2` · **Lista** · E15 Manual de usuario y contenidos de la aplicación

_Como administrador quiero cambiar textos y sustituir imágenes de cualquier pantalla desde la aplicación, ver su historial y deshacer cambios, sin pedir una versión nueva._

**Requisitos:** RF-140, RF-106, RNF-08, RN-27 · **PI:** PI-115, PI-116

**Criterios de aceptación**

- Pantalla «Contenidos»: búsqueda por pantalla o palabra, clave, dónde aparece, longitud máxima y vista previa.
- Sustituir imágenes PNG, JPG, WebP o SVG de hasta 2 MB (parámetro contenidos.imagen_max_bytes) con su texto alternativo.
- Cada cambio guarda la versión anterior, se puede restaurar y queda en la auditoría; si dos personas editan a la vez, la segunda recibe un aviso (409).
- Editan administrador y superadministrador con el permiso ident.contenidos_gestionar (PI-115); el cambio se publica al guardar.

**Tareas**

- Rutas de modificación, sustitución e historial.
- Pantalla «Contenidos» en el frontend.
- Declarar el permiso ident.contenidos_gestionar en el backend.
- Ficha del manual con capturas.

### HU-23 · Aviso al cliente de cambios de estado

`P2` · **Lista** · E3 Panel del cliente: ver mi pedido · En main (notif, por confirmar)

_Como cliente quiero recibir un aviso cuando mi pedido cambia de estado para no tener que entrar a mirarlo._

**Requisitos:** RF-88, RNF-12 · **PI:** PI-77, PI-12

**Criterios de aceptación**

- El sistema avisa por correo (simulado) al cambiar el estado (PI-77, PI-86).

### HU-24 · Recibir correo externo

`P2` · **Lista** · E4 Correo externo · En main (correo, por confirmar)

_Como usuario autorizado con correo externo quiero recibir mensajes de cualquier remitente para atender a clientes y proveedores._

**Requisitos:** RF-96, RF-93, RN-20 · **PI:** PI-86, PI-88

**Criterios de aceptación**

- Solo usuarios autorizados tienen correo externo.
- Correo simulado para la entrega (PI-86).

### HU-25 · Enviar solo a contactos autorizados

`P2` · **Lista** · E4 Correo externo · En main (correo, por confirmar)

_Como usuario con correo externo quiero que el sistema solo me deje enviar a clientes y proveedores dados de alta o del círculo de confianza._

**Requisitos:** RF-96, RN-20 · **PI:** PI-86, PI-87, PI-89

**Criterios de aceptación**

- El envío a una dirección no autorizada se bloquea con un mensaje claro.
- El círculo de confianza lo administran administración, autorizados y superadministrador (PI-87).

### HU-26 · Filtros y antispam del correo externo

`P2` · **Lista** · E4 Correo externo · En main (correo, por confirmar)

_Como usuario con correo externo quiero que se filtre el spam para trabajar solo con correo útil._

**Requisitos:** RF-99 · **PI:** PI-86, PI-88

**Criterios de aceptación**

- Filtros al estilo del spam de Gmail: carpeta de spam, marcar y desmarcar como spam y reglas por remitente (PI-88).

### HU-27 · Solicitudes de alta de interesados

`P2` · **Lista** · E4 Correo externo · En main (terceros, por confirmar)

_Como administrativo quiero gestionar las solicitudes de alta de clientes y proveedores interesados para habilitar después la comunicación con ellos._

**Requisitos:** RF-98, RN-21 · **PI:** PI-89

**Criterios de aceptación**

- La solicitud tiene estado (pendiente, aprobada, rechazada) y queda quién la revisó.
- El alta es manual: la aprueban administración, jefes de departamento o superadministrador (PI-89).
- Al aprobarla, el contacto pasa a estar autorizado.

### HU-28 · Subir, descargar y eliminar archivos

`P2` · **Lista** · E5 Gestión documental y auditoría · En main (docs, por confirmar)

_Como trabajador quiero subir, guardar, descargar, editar y eliminar manualmente archivos para tener la documentación centralizada._

**Requisitos:** RF-02, RF-01, RN-18, RNF-08 · **PI:** PI-01, PI-92, PI-93, PI-96

**Criterios de aceptación**

- Operaciones solo manuales (RN-18).
- Se admiten todos los formatos (Excel, Word y Docs como mínimo) sin límite de almacenamiento (PI-01, PI-96).
- Edición en línea cuando el formato lo permita (PI-92).
- Lo eliminado va a una papelera recuperable durante una semana (PI-93).

### HU-29 · Carpetas, propiedades y vínculos de documentos

`P2` · **Lista** · E5 Gestión documental y auditoría · En main (docs, por confirmar)

_Como trabajador quiero organizar documentos en carpetas y vincularlos a clientes, pedidos y empleados para encontrar todo lo de un caso._

**Requisitos:** RF-102 · **PI:** PI-91

**Criterios de aceptación**

- Estructura de carpetas reconocible, como la de un explorador de archivos (PI-91).
- Un documento puede vincularse a uno o varios registros de negocio.

### HU-30 · Buscar documentos

`P2` · **Lista** · E5 Gestión documental y auditoría · En main (docs, por confirmar)

_Como trabajador quiero buscar documentos por sus propiedades y por el registro al que están vinculados._

**Requisitos:** RF-103, RNF-01 · **PI:** PI-91

**Criterios de aceptación**

- Filtros combinables sencillos.

### HU-31 · Permisos sobre documentos y datos sensibles

`P2` · **Provisional** · E5 Gestión documental y auditoría · En main (docs, por confirmar)

_Como administrador quiero que la consulta, modificación y eliminación de documentos dependan del rol y del departamento._

**Requisitos:** RF-16, RNF-05 · **PI:** PI-67

**Criterios de aceptación**

- Un usuario sin permiso no ve ni descarga el documento.

### HU-32 · Acceso de jefes a documentos de otros departamentos

`P2` · **Provisional** · E5 Gestión documental y auditoría

_Como jefe de departamento quiero consultar documentos generados por otros departamentos para coordinar el trabajo._

**Requisitos:** RF-108, RN-24 · **PI:** PI-67

**Criterios de aceptación**

- Alcance y excepciones provisionales hasta PI-67.

### HU-33 · Historial y auditoría de documentos

`P2` · **Provisional** · E5 Gestión documental y auditoría · En main (docs, por confirmar) · Validación normativa

_Como administrador quiero ver el historial de cambios y quién accede, consulta, modifica o elimina cada archivo._

**Requisitos:** RF-106, RNF-13 · **PI:** PI-94, PI-75, PI-112

**Criterios de aceptación**

- El registro de auditoría no se puede modificar ni borrar.
- Consulta restringida. Validar con responsable competente (auditoría de trabajadores).

### HU-34 · Solicitud de un comercio para ser punto de recogida

`P2` · **Lista** · E6 Puntos de recogida · **Fuente RL2** · En main (puntos, por confirmar)

_Como comercio quiero solicitar ser punto de recogida para colaborar con amaSón._

**Requisitos:** RF-61, RL2 §3 · **PI:** PI-41

**Criterios de aceptación**

- Formulario con CIF, nombre, dirección y reseñas del comercio (PI-41).
- Se solicita desde la app o el registro web; la solicitud queda pendiente de aprobación manual (RL2 §3).

### HU-35 · Aprobación de comercios colaboradores

`P2` · **Provisional** · E6 Puntos de recogida · **Fuente RL2** · En main (puntos, por confirmar)

_Como administrador quiero aprobar o rechazar solicitudes de comercios y darlos de alta._

**Requisitos:** RF-17, RN-13, RL2 §3, RL2 §6.5 · **PI:** PI-42

**Criterios de aceptación**

- Solo al aprobar se crea el punto; queda motivo y responsable.
- El administrador decide con su criterio según la información recibida; criterios formales pendientes (PI-42, Parcial).
- Según RL2 §3 la valida el Gestor de Logística; la aprobación es lo que habilita después sus credenciales de API, nunca antes (RL2 §6.5). [PROPUESTA · RL2]

### HU-36 · Alta, activación y desactivación de puntos

`P2` · **Lista** · E6 Puntos de recogida · En main (puntos, por confirmar)

_Como administrador quiero gestionar los puntos de recogida y activarlos o desactivarlos._

**Requisitos:** RF-58 · **PI:** PI-43, PI-44

**Criterios de aceptación**

- Cada punto tiene capacidad máxima y su horario de apertura (PI-43, PI-44).
- Un punto desactivado no aparece al cliente.

### HU-37 · Consultar puntos de recogida disponibles

`P2` · **Lista** · E6 Puntos de recogida · En main (puntos, por confirmar)

_Como cliente quiero ver los puntos de recogida disponibles para elegir dónde dejar o recoger un paquete._

**Requisitos:** RF-63 · **PI:** —

**Criterios de aceptación**

- Lista y mapa de puntos activos con dirección.

### HU-38 · Enviar y recibir paquetes en puntos de recogida

`P2` · **Provisional** · E6 Puntos de recogida · Validación normativa

_Como comercio colaborador quiero registrar la entrada y la recogida de paquetes en mi punto._

**Requisitos:** RF-64 · **PI:** PI-45, PI-46, PI-48, PI-112

**Criterios de aceptación**

- La lectura del QR registra la entrada y la entrega.
- El paquete espera 3 días exactos; si no se recoge vuelve al almacén (PI-45, PI-46).
- Identificación con nombre, DNI y firma (PI-48); tratamiento del DNI pendiente de validación normativa (PI-112).

### HU-39 · Ciclo de envío diferenciado del pedido

`P2` · **Lista** · E7 Envíos y trazabilidad

_Como empleado de logística quiero gestionar el ciclo completo del envío por separado del pedido comercial._

**Requisitos:** RF-20, RN-22 · **PI:** PI-13, PI-14

**Criterios de aceptación**

- Estados del envío propios, vinculados al pedido cuando lo hay; la etiqueta distingue pedido comercial y envío particular (PI-14).

### HU-40 · Identificar paquetes con QR

`P2` · **Provisional** · E7 Envíos y trazabilidad

_Como empleado de logística quiero etiquetar cada paquete con un QR legible en la app y en los puntos de recogida._

**Requisitos:** RF-21 · **PI:** PI-11

**Criterios de aceptación**

- Cada paquete tiene un QR único que lo identifica.

### HU-41 · Trazabilidad completa de un paquete

`P2` · **Lista** · E7 Envíos y trazabilidad

_Como empleado de logística quiero ver todo el recorrido de un paquete para localizarlo y evitar pérdidas._

**Requisitos:** RF-25 · **PI:** PI-12, PI-18

**Criterios de aceptación**

- Cada movimiento queda con fecha, hora, lugar y usuario, con ubicación exacta en almacén cuando sea posible (PI-18).

### HU-42 · Panel de gestión de pedidos automatizado

`P2` · **Lista** · E7 Envíos y trazabilidad

_Como empleado de logística quiero un panel que ordene automáticamente los pedidos pendientes por estado._

**Requisitos:** RF-27 · **PI:** PI-12

**Criterios de aceptación**

- Los pedidos se agrupan por los estados de PI-12 sin intervención manual.

### HU-43 · Altas, bajas y modificaciones de clientes

`P3` · **Lista** · E8 Maestros: clientes, empleados, artículos y proveedores · En main (terceros, por confirmar)

_Como administrativo quiero gestionar manualmente las fichas de clientes._

**Requisitos:** RF-03, RN-16 · **PI:** PI-02, PI-97, PI-98

**Criterios de aceptación**

- Ficha con nombre, apellidos, correo, DNI, dirección, teléfono y foto (PI-02).
- Identificador, campos y validaciones según la propuesta de PI-97.
- La baja es reactivable; la eliminación es definitiva y solo para roles autorizados (PI-98).

### HU-44 · Altas, bajas y modificaciones de empleados

`P3` · **Provisional** · E8 Maestros: clientes, empleados, artículos y proveedores · Validación normativa

_Como administrador quiero gestionar manualmente las fichas de trabajadores._

**Requisitos:** RF-04, RN-16 · **PI:** PI-03, PI-97, PI-98, PI-112

**Criterios de aceptación**

- Ficha de cliente más sector y estado de alta o baja (PI-03).
- Datos de RR. HH. con validación normativa pendiente (PI-112).

### HU-45 · Altas, bajas y modificaciones de artículos

`P3` · **Lista** · E8 Maestros: clientes, empleados, artículos y proveedores · En main (catalogo, por confirmar)

_Como empleado de compras quiero gestionar los artículos y su precio._

**Requisitos:** RF-05, RN-16 · **PI:** PI-04, PI-97

**Criterios de aceptación**

- Ficha con tamaño, descripción, precio y fabricante (PI-04), con SKU/EAN (PI-97).
- Cada cambio de precio queda registrado.

### HU-46 · Altas, bajas y modificaciones de proveedores

`P3` · **Lista** · E8 Maestros: clientes, empleados, artículos y proveedores · En main (terceros, por confirmar)

_Como empleado de compras quiero gestionar manualmente los proveedores._

**Requisitos:** RF-112, RN-16 · **PI:** PI-97

**Criterios de aceptación**

- Ficha con datos de contacto y condiciones.

### HU-47 · Listados con filtros combinables

`P3` · **Lista** · E8 Maestros: clientes, empleados, artículos y proveedores

_Como trabajador quiero listar clientes, proveedores y artículos con filtros combinables, incluidos existencias y precio._

**Requisitos:** RF-114, RNF-01 · **PI:** —

**Criterios de aceptación**

- Filtros sencillos al estilo de una hoja de cálculo.

### HU-48 · Pedido comercial completo

`P3` · **Provisional** · E9 Comercial, facturación y pagos

_Como empleado de ventas quiero registrar pedidos comerciales completos, también los recibidos por teléfono o correo._

**Requisitos:** RF-18, RN-22 · **PI:** PI-10, PI-11

**Criterios de aceptación**

- Amplía el registro mínimo de P1; los pedidos por teléfono o correo se registran igual que los online (PI-10).
- Datos de paquete pendientes de cerrar (PI-11).

### HU-49 · Catálogo, compras y ventas en dropshipping

`P3` · **Provisional** · E9 Comercial, facturación y pagos · **Fuente RL2**

_Como empleado de compras quiero gestionar catálogo, compras y ventas según el flujo de dropshipping._

**Requisitos:** RF-113, RL2 §5 · **PI:** PI-99, PI-16, PI-120

**Criterios de aceptación**

- Flujo según la propuesta provisional de PI-99: pedido de compra automático al proveedor si no hay stock propio y paso por el centro logístico.
- Los comercios pueden comprar stock para su inventario (PI-16).
- Convive el stock en almacén propio con el custodiado por el vendedor: cada artículo indica su origen (RL2 §5; véase «Ubicación del stock configurable», PI-120).

### HU-50 · Albaranes y facturas vinculados

`P3` · **Provisional** · E9 Comercial, facturación y pagos · Validación normativa

_Como empleado de contabilidad quiero generar albaranes desde pedidos y facturas desde albaranes, manteniéndolos diferenciados._

**Requisitos:** RF-07, RN-22 · **PI:** PI-06, PI-102, PI-112

**Criterios de aceptación**

- Albarán al salir la mercancía, uno por salida, con entregas parciales (propuesta PI-102).
- Validación normativa de facturación pendiente (PI-112).

### HU-51 · Agrupar albaranes en una factura

`P3` · **Provisional** · E9 Comercial, facturación y pagos · Validación normativa

_Como empleado de contabilidad quiero agrupar varios albaranes en una factura según las condiciones del cliente._

**Requisitos:** RF-122, RN-23 · **PI:** PI-103, PI-112

**Criterios de aceptación**

- Periodo de facturación y vencimiento configurados por separado en la ficha del cliente (propuesta PI-103).
- Un albarán solo puede estar en una factura.
- Validación normativa pendiente (PI-112).

### HU-52 · Factura automática a petición del cliente

`P3` · **Provisional** · E9 Comercial, facturación y pagos

_Como cliente quiero obtener la factura automáticamente cuando la solicito._

**Requisitos:** RF-123 · **PI:** PI-66

**Criterios de aceptación**

- Generación automática (PI-66); controles de emisión pendientes (Parcial).
- La emisión queda controlada por contabilidad.

### HU-53 · Modalidades de pago

`P3` · **Provisional** · E9 Comercial, facturación y pagos

_Como empleado de contabilidad quiero registrar pagos en efectivo, tarjeta, a plazos y acumulados._

**Requisitos:** RF-124 · **PI:** PI-59, PI-104

**Criterios de aceptación**

- Redsys en todos los pagos con tarjeta (PI-59); en la entrega, pasarela simulada.
- Cobros parciales, vencimientos y rectificativas según la propuesta de PI-104.

### HU-54 · Pagos de servicios de envío

`P3` · **Lista** · E9 Comercial, facturación y pagos

_Como empleado de contabilidad quiero registrar los pagos de envíos, incluidos los costes de devolución._

**Requisitos:** RF-83 · **PI:** PI-62

**Criterios de aceptación**

- Cada pago se vincula a su envío.
- En una devolución se reembolsa el precio del producto menos el envío (PI-62).

### HU-55 · Estado de pagos y facturas pendientes

`P3` · **Provisional** · E9 Comercial, facturación y pagos

_Como empleado de contabilidad quiero filtrar facturas pagadas y pendientes._

**Requisitos:** RF-85 · **PI:** PI-104

**Criterios de aceptación**

- Estados de cobro: pendiente, parcial, pagada o vencida (propuesta PI-104).
- Filtro por estado de pago y fecha.

### HU-56 · Pago acumulado de clientes especiales

`P3` · **Lista** · E9 Comercial, facturación y pagos

_Como empleado de contabilidad quiero permitir a ciertos clientes acumular pagos hasta la fecha acordada._

**Requisitos:** RF-86, RN-12 · **PI:** PI-63, PI-64, PI-65

**Criterios de aceptación**

- Solo clientes autorizados por administración (PI-63); autorizan administración, jefes o superadministrador (PI-64).
- Queda quién lo autorizó.
- Si hay impago, se avisa al cliente y a administración (PI-65).

### HU-57 · Reclamaciones, reembolsos y cancelaciones

`P3` · **Provisional** · E9 Comercial, facturación y pagos

_Como administrativo quiero gestionar reclamaciones, reembolsos, cancelaciones y pagos pendientes con su documentación._

**Requisitos:** RF-127 · **PI:** PI-57, PI-58

**Criterios de aceptación**

- Un pedido cancelado se reembolsa menos el envío (PI-57).
- Flujo de incidencias logísticas provisional hasta cerrar PI-58 (Parcial).

### HU-58 · El cliente consulta sus facturas

`P3` · **Lista** · E9 Comercial, facturación y pagos

_Como cliente registrado quiero ver y descargar mis facturas desde el panel._

**Requisitos:** RF-71 · **PI:** PI-06

**Criterios de aceptación**

- Amplía el panel de P1 cuando exista la facturación.

### HU-59 · Contratar un servicio de envío

`P3` · **Provisional** · E7 Envíos y trazabilidad

_Como cliente quiero contratar un envío de paquetes._

**Requisitos:** RF-19 · **PI:** PI-14, PI-15

**Criterios de aceptación**

- Distinto del pedido comercial, con su etiqueta (PI-14).
- Tarifa provisional hasta cerrar PI-15.

### HU-60 · Tipos de paquetería y precios

`P3` · **Provisional** · E7 Envíos y trazabilidad

_Como administrador quiero configurar tipos de paquetería y sus precios._

**Requisitos:** RF-23, RF-24 · **PI:** PI-15

**Criterios de aceptación**

- Tarifa fija personalizable por tamaño y peso (PI-15, Parcial).
- Tarifas configurables sin tocar código.

### HU-61 · Fecha estimada de entrega

`P3` · **Lista** · E7 Envíos y trazabilidad

_Como cliente quiero ver una fecha estimada de entrega en mi pedido._

**Requisitos:** RF-28 · **PI:** PI-31

**Criterios de aceptación**

- La fecha se calcula por distancia (PI-31) con parámetros configurables.

### HU-62 · Gestión del almacén

`P3` · **Lista** · E10 Almacén e inventario · En main (almacen, por confirmar)

_Como empleado de almacén quiero gestionar el almacén de la empresa._

**Requisitos:** RF-30 · **PI:** PI-17, PI-23

**Criterios de aceptación**

- Organización de un almacén normal por zonas y ubicaciones (PI-17).
- Se tiene en cuenta la cinta transportadora (PI-23).

### HU-63 · Inventario de artículos y paquetes

`P3` · **Lista** · E10 Almacén e inventario · En main (almacen, por confirmar)

_Como empleado de almacén quiero controlar las existencias de artículos y los paquetes._

**Requisitos:** RF-31 · **PI:** PI-18, PI-20, PI-22

**Criterios de aceptación**

- Stock de artículos y de paquetes (PI-20).
- Inventario automatizado escaneando el QR al entrar (PI-22).
- Las existencias solo cambian con movimientos registrados.

### HU-64 · Entradas, salidas y devoluciones recibidas

`P3` · **Lista** · E10 Almacén e inventario · En main (almacen, por confirmar)

_Como empleado de almacén quiero registrar entradas, salidas y paquetes devueltos._

**Requisitos:** RF-32 · **PI:** PI-19

**Criterios de aceptación**

- Las salidas siguen el orden de ruta y las entradas el orden de llegada (PI-19).
- Cada movimiento con fecha, usuario y origen.

### HU-65 · Alerta de existencias bajas

`P3` · **Lista** · E10 Almacén e inventario · En main (almacen, por confirmar)

_Como empleado de compras quiero recibir un aviso cuando un artículo tiene pocas existencias._

**Requisitos:** RF-117 · **PI:** PI-100

**Criterios de aceptación**

- Stock calculado por entradas y salidas.
- Aviso a los departamentos por debajo de 50 unidades por defecto, umbral configurable por artículo (PI-100).

### HU-66 · Ficha de la flota

`P3` · **Lista** · E11 Flota, rutas y simulación

_Como empleado de logística quiero gestionar los datos de las 10 furgonetas._

**Requisitos:** RF-35 · **PI:** PI-25, PI-26

**Criterios de aceptación**

- Carga máxima de 500 kg por furgoneta (PI-25).
- Estado, matrícula, conductor, localización, taller y kilómetros (PI-26).
- El registro de averías y mantenimiento es RF-137, aún propuesta (véase apartado 10).

### HU-67 · Asignar vehículos a repartidores

`P3` · **Lista** · E11 Flota, rutas y simulación

_Como empleado de logística quiero asignar un vehículo a cada repartidor._

**Requisitos:** RF-36 · **PI:** PI-27

**Criterios de aceptación**

- Hay 15 repartidores y 10 furgonetas (PI-27): cada vehículo tiene un solo repartidor por jornada o turno.

### HU-68 · Asignación automática de paquetes

`P3` · **Lista** · E11 Flota, rutas y simulación

_Como empleado de logística quiero que los paquetes se asignen solos a los repartidores teniendo en cuenta vehículo y paquete._

**Requisitos:** RF-37, RF-38, RN-01 · **PI:** PI-25

**Criterios de aceptación**

- Nunca se asigna un paquete a un vehículo inadecuado (RN-01).
- Recibe las órdenes ya enrutadas por origen del stock (E17).

### HU-69 · Generar y optimizar rutas

`P3` · **Lista** · E11 Flota, rutas y simulación

_Como empleado de logística quiero generar rutas optimizadas y organizar los paquetes por ruta._

**Requisitos:** RF-44 · **PI:** PI-29, PI-28

**Criterios de aceptación**

- Optimización por distancia y tiempo (PI-29).
- Horarios y zonas simulados (PI-28).
- Incluye las recogidas en local de vendedor que decida el enrutado por origen del stock (E17).

### HU-70 · Recogidas de devoluciones en la ruta

`P3` · **Lista** · E11 Flota, rutas y simulación

_Como empleado de logística quiero incluir recogidas de devoluciones en las rutas cuando coincidan._

**Requisitos:** RF-47, RN-15 · **PI:** —

**Criterios de aceptación**

- Entrega y recogida en la misma ruta.

### HU-71 · Simulación del seguimiento de vehículos

`P3` · **Provisional** · E11 Flota, rutas y simulación

_Como empleado de logística quiero ver el desplazamiento simulado de los vehículos durante el reparto._

**Requisitos:** RF-48, RF-40, RNF-12 · **PI:** PI-33, PI-34, PI-35, PI-110

**Criterios de aceptación**

- Solo simulación; GPS real fuera de alcance por ahora, aunque PI-33 indica GPS del móvil para el futuro.
- Posición actualizada cada minuto (PI-35).
- Diseño de la simulación pendiente (PI-34 Parcial, PI-110 pendiente de decisión).

### HU-72 · Alertas de desviación de ruta

`P3` · **Provisional** · E11 Flota, rutas y simulación

_Como responsable de logística quiero recibir alertas configurables si un vehículo se desvía, sin avisos repetidos._

**Requisitos:** RF-41, RN-14 · **PI:** PI-36, PI-37, PI-38

**Criterios de aceptación**

- Umbral configurable, 50 km aproximadamente (PI-36, Parcial).
- Las paradas se cronometran desde que el conductor las activa (PI-37).
- Reciben las alertas administración, jefes de departamento y superadministrador (PI-38).

### HU-73 · Modificar paradas con aviso de fuera de ruta

`P3` · **Provisional** · E11 Flota, rutas y simulación

_Como administración quiero añadir o modificar paradas, recibir un aviso si quedan fuera de ruta y notificarlo al repartidor._

**Requisitos:** RF-132, RN-25 · **PI:** PI-107, PI-108

**Criterios de aceptación**

- El aviso no impide el cambio (RN-25).
- Si el repartidor no confirma, se le avisa y se le puede llamar (PI-107).
- Fuera de ruta: fuera de zona o más de un 15 % o 5 km de desvío, configurable (propuesta PI-108).

### HU-74 · Mapa del repartidor para el cliente

`P3` · **Provisional** · E11 Flota, rutas y simulación

_Como cliente quiero ver en la simulación dónde está el repartidor cuando faltan menos de siete paradas._

**Requisitos:** RF-135, RN-26, RNF-14 · **PI:** PI-109, PI-110

**Criterios de aceptación**

- Las siete paradas son las anteriores a su entrega; el mapa se oculta al confirmarla (PI-109).
- Solo información necesaria para su entrega (RNF-14); precisión pendiente de decisión (PI-110).

### HU-75 · Rutas y pedidos asignados en la app

`P3` · **Provisional** · E12 Aplicación del repartidor

_Como repartidor quiero consultar mis rutas y pedidos asignados en el móvil._

**Requisitos:** RF-49, RNF-11 · **PI:** PI-72, PI-73

**Criterios de aceptación**

- Funciona en el móvil corporativo del repartidor (PI-73).
- Tipo de aplicación provisional mientras PI-72 siga en debate.

### HU-76 · Registrar recepción de paquetes

`P3` · **Lista** · E12 Aplicación del repartidor

_Como repartidor quiero registrar los paquetes que recibo leyendo su QR._

**Requisitos:** RF-51, RF-21 · **PI:** —

**Criterios de aceptación**

- La lectura del QR cambia el estado del paquete.

### HU-77 · Aviso inmediato de cancelación en reparto

`P3` · **Lista** · E12 Aplicación del repartidor

_Como repartidor quiero recibir al momento la cancelación de un pedido que llevo para no entregarlo._

**Requisitos:** RF-55, RNF-12 · **PI:** PI-39

**Criterios de aceptación**

- El aviso llega en tiempo real.
- Sin conexión, la app guarda en local y sincroniza al recuperarla (PI-39).

### HU-78 · Recogida de devoluciones

`P3` · **Lista** · E12 Aplicación del repartidor

_Como repartidor quiero gestionar la recogida de paquetes devueltos._

**Requisitos:** RF-56 · **PI:** —

**Criterios de aceptación**

- Solo se recoge si está autorizada (RF-57).

### HU-79 · Mensajes de la oficina al repartidor

`P3` · **Lista** · E12 Aplicación del repartidor

_Como administración quiero enviar notificaciones o mensajes al repartidor desde la aplicación._

**Requisitos:** RF-130 · **PI:** PI-77, PI-90

**Criterios de aceptación**

- Se hace con el correo interno de P1 y los avisos del propio sistema (PI-90, PI-77).

### HU-80 · Chat entre repartidor y cliente

`P3` · **Provisional** · E12 Aplicación del repartidor

_Como cliente quiero hablar con el repartidor para resolver dudas de la entrega._

**Requisitos:** RF-131 · **PI:** PI-106

**Criterios de aceptación**

- Según la propuesta de PI-106: el cliente escribe solo mientras su envío está en reparto y el canal se cierra al entregar.
- No se muestran teléfonos ni correos personales.

### HU-81 · Solicitar una devolución

`P3` · **Lista** · E13 Devoluciones y cancelaciones

_Como cliente quiero solicitar la devolución de un pedido._

**Requisitos:** RF-73 · **PI:** PI-54

**Criterios de aceptación**

- Motivos: mal funcionamiento, producto equivocado, roto o más barato en otro sitio (PI-54).

### HU-82 · Devolución como envío independiente

`P3` · **Lista** · E13 Devoluciones y cancelaciones

_Como empleado de logística quiero gestionar cada devolución como un envío propio que pasa por el centro logístico._

**Requisitos:** RF-75, RN-07, RN-08 · **PI:** —

**Criterios de aceptación**

- La devolución tiene su propio ciclo hasta su destino.

### HU-83 · Cancelar un pedido, incluso en reparto

`P3` · **Lista** · E13 Devoluciones y cancelaciones

_Como cliente quiero cancelar un pedido aunque ya esté en reparto._

**Requisitos:** RF-74 · **PI:** PI-57

**Criterios de aceptación**

- Se reembolsa el importe menos el envío (PI-57).

### HU-84 · Impedir la entrega de un pedido cancelado

`P3` · **Lista** · E13 Devoluciones y cancelaciones

_Como empleado de logística quiero que un pedido cancelado en reparto no se entregue y vuelva al almacén._

**Requisitos:** RF-82, RN-10 · **PI:** —

**Criterios de aceptación**

- La app bloquea la entrega y crea el retorno.

### HU-85 · Panel de administración

`P3` · **Lista** · E14 Paneles, informes, RR. HH. y contabilidad

_Como administrador quiero un panel intuitivo con la información relevante y acceso a las operaciones._

**Requisitos:** RF-129, RNF-01 · **PI:** PI-105

**Criterios de aceptación**

- Todos los indicadores disponibles, organizados y filtrables (PI-105).
- La topología definitiva (central o por bloque) depende del ADR de Administración (PI-119).

### HU-86 · Manual de usuario por módulo

`P3` · **Lista** · E15 Manual de usuario y contenidos de la aplicación

_Como usuario quiero un manual que recoja todas las funcionalidades, explique cómo usar cada una y tenga capturas e imágenes._

**Requisitos:** RNF-10 · **PI:** PI-84

**Criterios de aceptación**

- Manual completo, con todo explicado (PI-84), en docs/manual/: una ficha por tarea, con pasos y capturas con datos ficticios.
- Cada épica entregada incluye su capítulo del manual.
- Cada ficha indica qué pantallas de contenidos aparecen en sus capturas, para revisarlas si cambian los textos.
- Incluye el capítulo «Textos e imágenes de la aplicación»: cómo se presentan y cómo se gestionan (RF-139, RF-140).

### HU-87 · Particular cotiza y contrata en el portal de Logística

`P3` · **Provisional** · E16 Portal y API de Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como particular quiero cotizar y contratar un envío de origen a destino en el portal de Logística, sin pasar por el Marketplace._

**Requisitos:** RL2 §3, RL2 §7.6, RF-19, RF-23, RF-28 · **PI:** PI-14, PI-15, PI-124

**Criterios de aceptación**

- Acceso libre al portal; cotización previa por tamaño, peso y distancia; recogida y entrega a domicilio de paquetería o cartas (RL2 §3).
- Amplía «Contratar un servicio de envío» y «Tipos de paquetería y precios»; no los sustituye.
- Es el segundo flujo: entra después del flujo Marketplace → Logística, salvo que PI-124 decida otra cosa. [PROPUESTA · RL2]

### HU-88 · Etiqueta transversal «Colaborador»

`P3` · **Provisional** · E18 Colaboradores y vendedores [PROPUESTA · RL2] · **Fuente RL2**

_Como administrador quiero clasificar como Colaborador tanto a las empresas vendedoras como a los puntos de recogida sin mezclar sus servicios._

**Requisitos:** RL2 §5, RL2 §6.1, RL2 §7.3, RF-17, RF-61 · **PI:** PI-119

**Criterios de aceptación**

- Etiqueta común para empresas vendedoras y puntos de recogida, sin controladores ni servicios compartidos: son módulos y endpoints separados (RL2 §5).
- Sin tabla polimórfica única: fichas separadas; si una misma empresa es punto y vendedor, dos fichas vinculadas por identificador fiscal y con permisos propios (RL2 §6.1).
- La decisión definitiva del modelo se cierra en PI-119. [PROPUESTA · RL2]

### HU-89 · Panel para empresas externas

`P3` · **Provisional** · E16 Portal y API de Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como empresa externa quiero gestionar mis envíos desde un panel, por ejemplo con carga masiva desde un fichero, si no integro la API._

**Requisitos:** RL2 §3, RL2 §6.4, RNF-01 · **PI:** PI-121, PI-119

**Criterios de aceptación**

- Alta de envíos masivos desde un fichero al estilo de una hoja de cálculo (RNF-01).
- Ubicación (panel propio o Administración central) pendiente de PI-119. [PROPUESTA · RL2]

### HU-90 · Registrar la entrega con verificación

`P3` · **Bloqueada** · E12 Aplicación del repartidor · Validación normativa

_Como repartidor quiero registrar la entrega y verificarla con DNI y firma del receptor._

**Requisitos:** RF-52, RN-02 · **PI:** PI-49, PI-50, PI-51, PI-52, PI-53, PI-112

**Criterios de aceptación**

- Sin firma no se entrega (PI-53); puede recoger otra persona autorizada (PI-51); DNI escrito o escaneado (PI-52).
- Ausente: se avisa, se pregunta dónde dejarlo y hay 2 intentos antes de volver al almacén (PI-49, PI-50).
- Bloqueada hasta validar el tratamiento del DNI (PI-112).

### HU-91 · Control del plazo de devolución

`P3` · **Bloqueada** · E13 Devoluciones y cancelaciones · Validación normativa

_Como administrativo quiero que el sistema controle el plazo para solicitar devoluciones._

**Requisitos:** RF-78, RN-09 · **PI:** PI-55, PI-56, PI-112

**Criterios de aceptación**

- El plazo cuenta desde la recepción (PI-55).
- No aplicar tres días como límite general: choca con el desistimiento de 14 días de los consumidores (PI-112).

### HU-92 · Comprobar el pago antes de la recogida

`P3` · **Bloqueada** · E13 Devoluciones y cancelaciones · Validación normativa

_Como repartidor o punto de recogida quiero que solo se admita la devolución si está pagada cuando sea exigible._

**Requisitos:** RF-57, RN-03 · **PI:** PI-56, PI-62, PI-112

**Criterios de aceptación**

- Sin excepciones según el cliente (PI-56), pero la legalidad está pendiente de validar (PI-112).

### HU-93 · Credenciales de API para empresas externas

`P3` · **Bloqueada** · E16 Portal y API de Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como Gestor de Logística quiero que una empresa solo obtenga credenciales de API cuando su expediente esté aprobado, para impedir el uso programático antes de la validación humana._

**Requisitos:** RL2 §6.5, RF-14, RF-106, RNF-05 · **PI:** PI-123

**Criterios de aceptación**

- La clave solo se emite tras la aprobación manual del Gestor; se puede suspender, rotar y revocar.
- Cada cambio queda en la auditoría con fecha y responsable (RF-106).
- Bloqueada hasta cerrar PI-123 (ciclo de vida de las credenciales). [PROPUESTA · RL2]

### HU-94 · API pública de Logística para terceros

`P3` · **Bloqueada** · E16 Portal y API de Logística [PROPUESTA · RL2] · **Fuente RL2**

_Como empresa externa quiero cotizar, crear guías, descargar etiquetas, consultar el seguimiento y conciliar facturas por API._

**Requisitos:** RL2 §3, RL2 §7.5 · **PI:** PI-121, PI-123

**Criterios de aceptación**

- Catálogo de endpoints por definir en PI-121; contrato en backend/openapi/openapi.json y lo no implementado marcado como [PROPUESTA].
- Sin acceso hasta que existan credenciales aprobadas. Bloqueada hasta PI-121 y PI-123. [PROPUESTA · RL2]

### HU-95 · Alta contractual de empresas vendedoras

`P3` · **Bloqueada** · E18 Colaboradores y vendedores [PROPUESTA · RL2] · **Fuente RL2**

_Como Gestor quiero dar de alta a las empresas vendedoras tras un convenio comercial previo._

**Requisitos:** RL2 §3, RL2 §6.5 · **PI:** PI-119, PI-123

**Criterios de aceptación**

- El acceso a catálogo y a la API solo se activa tras la aprobación del convenio.
- Bloqueada: el Marketplace no está en el alcance acordado (PI-09). [PROPUESTA · RL2]

### HU-96 · Catálogo y pedidos de vendedor

`P3` · **Bloqueada** · E18 Colaboradores y vendedores [PROPUESTA · RL2] · **Fuente RL2**

_Como empresa vendedora quiero publicar mi catálogo y gestionar mis pedidos por API o por un panel._

**Requisitos:** RL2 §3, RL2 §4 · **PI:** PI-09, PI-119

**Criterios de aceptación**

- Entra en el alcance solo si se aprueba el Marketplace y su RF (PI-09, PI-80).
- Separada del módulo de puntos de recogida (RL2 §5). [PROPUESTA · RL2]

### HU-97 · Informes

`P4` · **Lista** · E14 Paneles, informes, RR. HH. y contabilidad

_Como jefe de departamento quiero generar informes de la actividad._

**Requisitos:** RF-09 · **PI:** PI-06

**Criterios de aceptación**

- Informes básicos, facturas y albaranes (PI-06), exportables a Excel.

### HU-98 · Efectividad de las entregas

`P4` · **Provisional** · E14 Paneles, informes, RR. HH. y contabilidad

_Como responsable de logística quiero consultar la efectividad de las entregas._

**Requisitos:** RF-39 · **PI:** PI-32

**Criterios de aceptación**

- Indicadores propuestos por el equipo (PI-32 delegado): entregas al primer intento, puntualidad frente a la fecha estimada, intentos fallidos e incidencias por ruta y repartidor.

### HU-99 · Ingresos, gastos, presupuestos e impuestos

`P4` · **Provisional** · E14 Paneles, informes, RR. HH. y contabilidad

_Como empleado de contabilidad quiero gestionar ingresos, gastos, presupuestos e impuestos._

**Requisitos:** RF-126 · **PI:** PI-101, PI-104

**Criterios de aceptación**

- Según la propuesta de PI-101: facturas emitidas y recibidas, cobros y pagos, resumen trimestral de IVA y exportación a Excel; sin asientos completos.

### HU-100 · Horarios, vacaciones, contratos y nóminas

`P4` · **Bloqueada** · E14 Paneles, informes, RR. HH. y contabilidad · Validación normativa

_Como administrador quiero gestionar horarios, vacaciones, contratos y nóminas._

**Requisitos:** RF-118 · **PI:** PI-101, PI-112

**Criterios de aceptación**

- Alcance según la propuesta de PI-101: horarios y vacaciones; contratos y nóminas solo como documentos.
- Datos sensibles de RR. HH.: bloqueada hasta validar (PI-112).

## Cuestiones a cerrar con el cliente

| PI | Cuestión | Responde | Impacto |
|---|---|---|---|
| PI-112 | Validación legal: plazo de devolución, DNI, seguimiento de trabajadores, auditoría y facturación | Asesor legal o responsable competente | Bloquea la entrega con DNI, el plazo de devolución, el pago antes de la recogida y RR. HH. El plazo de 3 días choca con el desistimiento de 14 días. |
| PI-80 | Funcionalidades exactas de la primera versión (MVP) | Ambos departamentos | Este backlog propone como MVP el flujo Marketplace → Logística de RL2 §4; falta acordarlo. |
| PI-123 (propuesto) | Ciclo de vida de las credenciales de API: alta tras aprobación, suspensión y revocación (RL2 §6.5) | Gestión (Enrique) | Bloquea las credenciales, la API pública y el alta de vendedores. |
| PI-122 (propuesto) | Esquema de eventos de retorno al Marketplace: tracking, fallo, incidencias y devoluciones (RL2 §7.4) | Logística y Gestión | Condiciona la orden de envío y los eventos de retorno del MVP. |
| PI-120 (propuesto) | Dónde se decide el origen del stock (proveedor o artículo) y quién gestiona el cross-docking (RL2 §6.2, §7.2) | Logística (Fran) | Condiciona el enrutado, la ubicación del stock y el dropshipping. |
| PI-119 (propuesto) | Entidad única o tablas separadas de Colaborador; quien es punto y vendedor; Administración central o por bloque (RL2 §6.1, §6.4) | Ambos departamentos | Condiciona la etiqueta Colaborador, el ADR de Administración y el panel de empresas. |
| PI-121 (propuesto) | Catálogo de endpoints de la API de terceros (RL2 §7.5) | Logística | Bloquea la API pública y condiciona el panel de empresas. |
| PI-124 (propuesto) | Cuándo entra el portal de particulares y con qué tarifas (RL2 §7.6) | Ambos departamentos | Ordena el segundo flujo (E16); enlaza con PI-80 y PI-15. |
| PI-67 | Matriz de permisos por rol y departamento | Jefes de departamento | Condiciona los permisos de P1 y de documentos. |
| PI-72 | ¿Web, móvil o escritorio? (sigue en debate) | Ambos departamentos | Condiciona la arquitectura y la app del repartidor. |
| PI-09 | Alcance del Marketplace frente al modelo sin tienda propia | Ambos departamentos | RL2 describe un escaparate público; los requisitos v0.4 lo dejan fuera. |
| PI-11 | Datos de cada paquete | Logística (Fran) | Completa el modelo de pedido y paquete. |
| PI-94 | Qué registra la auditoría, quién la consulta y cuánto tiempo | Gestión (Enrique) | Condiciona el historial y la auditoría de documentos. |
| PI-58 | Quién gestiona y resuelve las incidencias | Ambos departamentos | Condiciona reclamaciones, los eventos de retorno y la propuesta RF-136. |
| PI-34 / PI-110 | Diseño de la simulación y precisión mostrada al cliente | Logística (Fran) | Simulación de vehículos y mapa del cliente. |
| PI-15 | Tipos de paquetería y tarifas | Logística (Fran) | Tarifas de envío y portal de particulares. |
| PI-36 / PI-38 | Umbral de desviación definitivo y destinatarios | Logística (Fran) | Alertas de desviación. |
| PI-42 / PI-66 | Criterios de aprobación de comercios y controles de factura | Gestión (Enrique) | Puntos de recogida y facturación. |

## Definición de Hecho propuesta

- Cumple los criterios de aceptación de la historia y cita sus RF, RN y RNF.
- Funciona con fluidez en un portátil de gama media-baja de referencia (RNF-03).
- Respeta los permisos por rol y departamento y no expone datos de otros usuarios (RNF-05, RF-14, RF-16).
- No pierde información: los cambios relevantes quedan guardados y auditados cuando procede (RNF-08, RF-106).
- Interfaz comprensible para usuarios acostumbrados a Excel (RNF-01) y coherente con la imagen nueva (RNF-09).
- Usa solo datos ficticios (RF-06).
- Cualquier solución provisional por un PI abierto o una propuesta delegada está marcada como tal en código y documentación.
- Revisada por PR, con pruebas, y con su apartado del manual de usuario actualizado, con capturas (RNF-10).
- Ningún texto ni imagen visible escrito en el código: se da de alta como contenido con su clave y su texto de respaldo (RF-139, RN-27).
- Lo que viene de la reunión de Logística cita RL2 y su sección, se marca [PROPUESTA] hasta aprobar su RF o PI, y mantiene separados Logística y Marketplace: sin controladores ni servicios compartidos y sin términos de venta en el dominio de Logística (RL2 §5, §6.3).

## Fuera del backlog comprometido

| ID | Elemento | Motivo |
|---|---|---|
| RF-136 | Incidencias logísticas (pérdida, daño, entrega fallida) | Propuesta por validar. PI-21 ya está respondido, pero PI-58 sigue Parcial y el RF no se ha aprobado. |
| RF-137 | Mantenimiento y averías de vehículos | Propuesta por validar. PI-111 dice que sí: falta aprobar el RF en los requisitos para pasarlo al backlog. |
| RF-138 | Recuperación de documentos ante pérdida accidental | Propuesta por validar. Ya cubierto en parte por la papelera de una semana (PI-93) y las copias diarias (PI-74). |
| — | Seguimiento GPS real | Won't have por ahora: se sustituye por simulación (RF-40, RF-48). PI-33 indica GPS del móvil si se hace en el futuro. |
| — | Servidor de correo real | Para la entrega el correo interno y externo se simula (PI-86). Hay una configuración opcional con Gmail marcada [PROPUESTA] en despliegue/correo-exterior-gmail.md. |
| — | Tienda online propia y escaparate público del Marketplace (navegación, carritos, pagos B2C) | Fuera de alcance: modelo dropshipping sin tienda (PI-09). RL2 §2 y §3 describen el escaparate; en el MVP lo sustituye el Marketplace simulado hasta que PI-80 y PI-09 se acuerden. |
| — | Liquidación de comisiones y contratos entre bloques | RL2 §7.1 pregunta dónde residen; no hay RF. Se decide en el ADR de Administración (PI-119). |
| — | Migración real de datos | La hace amaSón; el equipo usa datos ficticios (RF-06). |

## Trazabilidad RL2 → historia

| Sección | Contenido | Historias |
|---|---|---|
| RL2 §3 | Actores, roles y flujos de acceso | HU-34, HU-35, HU-87, HU-89, HU-94, HU-95, HU-96 |
| RL2 §4 | Integración entre bloques y automatización | HU-17, HU-18, HU-96 |
| RL2 §5 | Modelo de datos y reglas de negocio | HU-19, HU-21, HU-49, HU-88 |
| RL2 §6.1 | Incongruencia 1 · Colaborador y controladores | HU-88 |
| RL2 §6.2 | Incongruencia 2 · Almacenamiento «depende» | HU-19 |
| RL2 §6.3 | Incongruencia 3 · Lenguaje de la orden logística | HU-17 |
| RL2 §6.4 | Incongruencia 4 · Alcance de Administración | HU-16, HU-89 |
| RL2 §6.5 | Incongruencia 5 · Alta manual y API | HU-35, HU-93, HU-95 |
| RL2 §7.1 | Pregunta 1 · Topología de Administración | HU-16 |
| RL2 §7.2 | Pregunta 2 · Almacenamiento híbrido | HU-21 |
| RL2 §7.3 | Pregunta 3 · Modelado de Colaborador | HU-88 |
| RL2 §7.4 | Pregunta 4 · Eventos de retorno | HU-20 |
| RL2 §7.5 | Pregunta 5 · API de terceros | HU-94 |
| RL2 §7.6 | Pregunta 6 · MVP | HU-18, HU-87 |
