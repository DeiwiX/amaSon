# amaSón

Renovación completa del sistema de información de **amaSón**, empresa de comercio (dropshipping, sin tienda propia; Marketplace propuesto en RL2, PI-09), paquetería y logística. El nuevo sistema sustituirá los programas antiguos y las hojas de cálculo Excel actuales por una plataforma integrada para gestión, almacén, reparto, devoluciones, pagos y atención al cliente.

Proyecto gestionado con **Scrum**.

## Documentación

| Documento | Descripción |
|-----------|-------------|
| [Requisitos (v0.4)](docs/requisitos/requisitos.md) | Documento maestro de requisitos: RF, RNF, reglas de negocio, pendientes de investigación y priorización provisional. Incluye los cambios del 13 dic 2026 (permisos, correo con colaboradores y seguimiento por número de pedido) y del 14 dic 2026 (textos e imágenes de la aplicación en la base de datos, manual ampliado y uso real de los protocolos de red: RNF-17, RF-141, PI-117, PI-118). El 15 dic 2026 se reabre PI-09 y se proponen el flujo Marketplace → Logística (RF-142 a RF-144) y los PI-119 a PI-124 de la 2ª reunión con Logística, marcados [PROPUESTA · RL2]. |
| [Requisitos v0.4 .docx](docs/requisitos/amaSon_Requisitos_v0.4.docx) | Copia en Word, generada desde el Markdown (al día con él a 15 dic 2026, con el flujo Marketplace → Logística propuesto). |
| [Matriz de permisos](docs/requisitos/permisos/matriz-permisos.md) · [CSV](docs/requisitos/permisos/matriz-permisos.csv) | Permisos por rol y módulo según las reglas del §8.1, aprobada el 13 dic 2026 (PI-67). El 15 dic 2026 se añaden, como [PROPUESTA · RL2], `envios.ordenes_ver`, `envios.ordenes_gestionar` y `marketplace.comprar`. |
| [2ª reunión con Logística (RL2)](docs/requisitos/reuniones/2026-12-15_reunion-logistica-2.md) | Guía de la reunión del 15 dic 2026: bloques Marketplace y Logística, integración por interfaz e incongruencias (fuente de RF-142 a RF-144 y PI-119 a PI-124, [PROPUESTA]). |
| [Originales .docx](docs/requisitos/original/) | v0.3 consolidada y v0.1 (histórico). |
| [CLAUDE.md](CLAUDE.md) | Reglas de trabajo: leer y respetar los requisitos antes de cualquier cambio, convenciones de backend, frontend y ejecutables. |
| [Modelo de datos v1.0-borrador](docs/bd/modelo/README.md) | Base de datos de referencia sobre los requisitos v0.4: PDF, un script SQL por módulo y fuente para regenerarlo. |
| [Enunciado BD v0.7](docs/bd/enunciado/amaSon_enunciado_BD_v0.7.pdf) · [cambios en la BD](docs/bd/enunciado/amaSon_cambios_BD_v0.7.pdf) | Enunciado de la base de datos para la subcontrata (vigente), que describe exactamente la base de datos que crean hoy las migraciones, y documento con los cambios desde la v0.6. Junto a ellos, los enunciados de modificación de la v0.6 para cada grupo ([grupo 1](docs/bd/enunciado/amaSon_enunciado_BD_v0.6_grupo1.pdf), [grupo 2](docs/bd/enunciado/amaSon_enunciado_BD_v0.6_grupo2.pdf)). Las versiones anteriores están en el historial de git. |
| [Revisiones de la BD](docs/bd/revisiones/) | Revisiones de las entregas de la subcontrata frente al modelo de referencia. |
| [Informe de QA](docs/qa/informe-qa.md) | Revisión de calidad del 14 dic 2026: pruebas de permisos, sesiones y correo público, defectos (5 siguen abiertos), cómo ejecutar las pruebas y prompt para corregirlos. |
| [Batería E2E](pruebas/e2e/README.md) | Pruebas de extremo a extremo de todo el sistema (API, protocolos y pantallas, un perfil por rol) con informe HTML de lo que hay que corregir; para lanzarla en el portátil contra un servidor de pruebas. |
| [Backlog v0.4 (PDF)](docs/backlog/amaSon_backlog_v0.4.pdf) · [CSV](docs/backlog/amaSon_backlog_v0.4.csv) · [Markdown](docs/backlog/amaSon_backlog_v0.4.md) | Product Backlog alineado con requisitos v0.4 y la 2ª reunión con Logística (RL2): épicas e historias de usuario trazadas a RF y PI. Las versiones anteriores están en el historial de git. |
| [Planning Poker](docs/backlog/planning-poker/README.md) | Estimaciones del equipo por módulo (sesión del 14 dic 2026) y registro original de la sesión. |
| [Decisiones de arquitectura (ADR)](docs/adr/README.md) | Decisiones técnicas y su justificación (ADR-0001 a ADR-0026; las últimas, el reparto automático con simulador, los privilegios por carpeta , los avisos por correo real a los clientes dados de alta y la web servida por el propio servidor). |
| [Guía de módulos](docs/guia-modulos.md) | Cómo crear o ampliar un módulo del backend, paso a paso y con plantilla de prompt para Claude. |
| [Backend](backend/README.md) | Servidor Rust: estructura, puesta en marcha y cómo añadir un módulo. |
| [Frontend](frontend/README.md) · [Integración](frontend/docs/INTEGRACION.md) | Aplicación Angular: puesta en marcha, modos (simulado, servidor real y demo), tecnologías, estructura del código, decisiones y qué partes del contrato son reales. |
| [Correo con el exterior (Gmail)](despliegue/correo-exterior-gmail.md) | Cómo conectar el correo de fuera a una cuenta de Gmail (SMTP e IMAP) sin pagar dominio, con una dirección `cuenta+usuario@gmail.com` por buzón. |
| [Ejecutables](ejecutables/LEEME.md) | Aplicación compilada que habla con el servidor real en la red local: instalador de escritorio que se actualiza solo, web y Android. |
| [Manual de usuario](docs/manual/README.md) | Manual con capturas de cada funcionalidad y capítulo de textos e imágenes de la aplicación (RNF-10, RF-139, RF-140); primer borrador. |
| [Plan del manual de usuario](https://claude.ai/artifact/SHbMu27GXfMAV1nAcbdZdo) | Plan del manual de usuario (RNF-10); documento externo al repositorio. |

## Estructura

```
docs/
  requisitos/   Requisitos (documento vivo), copia .docx, originales, matriz de permisos y actas de reuniones
  bd/           Base de datos: modelo de referencia (modelo/), enunciado para la subcontrata (enunciado/) y revisiones de sus entregas (revisiones/)
  backlog/      Product Backlog (PDF, CSV, Markdown y fuente/ para regenerarlo) y Planning Poker
  adr/          Decisiones de arquitectura
  qa/           Informe de QA: defectos, cómo ejecutar las pruebas y lo pendiente
  manual/       Manual de usuario: una ficha por tarea, con capturas (RNF-10)
  guia-modulos.md
backend/        Servidor Rust (workspace de Cargo): núcleo, API, servidor, POP3/IMAP, SFTP, módulos y xtask
frontend/       Aplicación Angular, Tauri 2 (src-tauri/) y ejecutable web (ejecutable-web/)
pruebas/e2e/    Batería de pruebas de extremo a extremo e informe (python pruebas/e2e/ejecutar.py --ayuda)
ejecutables/    Ejecutables compilados que hablan con el servidor (escritorio, web y Android)
despliegue/     Docker Compose de servicios locales, .env.example y guía del correo con el exterior (Gmail)
.github/        CI, CODEOWNERS y plantilla de PR
tools/
  pi_sync.py        Vuelca respuestas de PI (JSON) en las filas del §9 de requisitos.md
  qa_rendimiento.py Mide el rendimiento del servidor (informe de QA, §6)
  poblar_modulos.py Carga por la API datos ficticios de RR. HH., flota, facturación y Mi ficha/Mi vehículo
```

## Probarlo rápido

| Quiero… | Cómo |
|---------|------|
| Enseñar la aplicación con el servidor real | Instala la app de escritorio de [`ejecutables/`](ejecutables/LEEME.md) y, en el equipo que hace de servidor, márcalo una vez en la pantalla «Servidor»: al abrir la app, arranca el servidor (ADR-0021, provisional por PI-72). El de escritorio se actualiza solo (ADR-0019). Desde otro equipo, también basta con abrir `http://<servidor>:8080` en el navegador: el servidor sirve la web (ADR-0026). |
| Ver la web con el backend simulado | `cd frontend && npm ci && npm start` → <http://localhost:4200> |
| Probar contra el servidor real | MariaDB (`docker compose --profile bd` en `despliegue/`), luego en `backend/`: `cargo run -p servidor -- migrar`, `alta-superadmin` y `cargo run -p servidor`; en `frontend/`: `npm run start:servidor` (o `start:demo` para correo y seguimiento simulados). Detalles en [`backend/README.md`](backend/README.md). |
| Llenar RR. HH., flota y facturación con datos de ejemplo | Con el servidor en marcha: `python tools/poblar_modulos.py --correo <cuenta de administración>` (pide la contraseña; `--simular` solo cuenta). Datos ficticios, repetible sin duplicar [PROVISIONAL · PI-112]. También enlaza cada cuenta interna a una ficha y da una furgoneta de ejemplo a repartidores y superadministración, para que «Mi ficha» y «Mi vehículo» no salgan vacíos (solo eso: `--solo cuentas`). |
| Probar todo de extremo a extremo | Con un servidor **de pruebas** en marcha: `python pruebas/e2e/ejecutar.py --servidor http://127.0.0.1:8090 --correo <superadmin de pruebas> --entorno pruebas --escritura --abrir`. Deja un informe HTML con fallos, hallazgos y cobertura; ver [`pruebas/e2e/README.md`](pruebas/e2e/README.md). |
| Enviar y recibir correo con el exterior | Con una cuenta gratuita de Gmail: el Product Owner decidió el 16 dic que el correo debe poder hablar con el exterior (PI-86). El correo entre trabajadores es interno, no la usa y viaja por el SMTP propio (RNF-17, RNF-18): [`despliegue/correo-exterior-gmail.md`](despliegue/correo-exterior-gmail.md). |
| Usar Thunderbird u otro programa de correo | El servidor abre POP3, IMAP y SMTP (este solo para administración, superadministración y jefes) en la red local, cifrados con un certificado propio; ver [`backend/README.md`](backend/README.md). |

## Estado (16 dic 2026)

- **Requisitos:** v0.4. El 16 dic se registró que los ficheros de la gestión documental se guardan en el disco del servidor (ADR-0020) y que el correo con el exterior por Gmail solo llega a destinatarios dados de alta (PI-86). De los 116 PI activos, 106 están resueltos, 9 parciales y 1 pendiente (PI-113, idiomas y monedas). El alcance del MVP sigue ligado a PI-80. PI-66 (facturación) quedó resuelto el 16 dic: la factura sale sola al pagar y, para los clientes con pagos acumulados, a mes vencido. También el 16 dic se resolvió PI-34 (diseño de la simulación, ADR-0023) y PI-110 pasó a Parcial con una propuesta provisional; el total de resueltos y parciales no cambia.
- **Backend:** 14 módulos en marcha sobre la fase 1.
  - `ident`: sesiones, usuarios, roles, permisos, parámetros y auditoría; desde el 15 dic la auditoría apunta también las lecturas denegadas, las fichas consultadas y los cierres de sesión **[PROPUESTA]** (RF-106, PI-94); desde el 21 dic, también los correos enviados y recibidos y las operaciones por SFTP, se filtra por tipo y resultado, se exporta a CSV y PDF y solo la ve administración (P-11 cambiada).
  - `terceros`: fichas de clientes y proveedores y cola de solicitudes de colaboración; desde el 15 dic la respuesta y el resultado de una solicitud le llegan por correo al solicitante **[PROPUESTA]** (RF-98).
  - `correo`: buzón por trabajador y de departamento, borradores, archivo, spam, reglas y adjuntos; envío real por SMTP con cola de salida, recogida por POP3 o IMAP y servidor POP3/IMAP/SMTP propio para programas de correo (RNF-17). El correo de fuera ya funciona con una cuenta de Gmail (`cuenta+usuario@gmail.com`), probado de punta a punta el 15 dic. El correo de un desconocido o sin destinatario llega en copia a administración, jefes y superadministración **[PROPUESTA]**, y la recogida lee también la carpeta de Spam de Gmail (`AMASON_IMAP_CARPETA`).
  - `docs`: gestión documental con subida y bajada por SFTP en la red local (RF-141, PI-117 resuelto el 16 dic).
  - `notif`: avisos del ERP y canal WebSocket `/api/v1/eventos` en tiempo real.
  - `puntos`, `catalogo`, `pedidos` y `almacen`: puntos de recogida, catálogo, pedidos comerciales y almacén.
  - Consola Telnet de diagnóstico solo en local (ADR-0013).
  - Avisos por correo real a los clientes dados de alta (17 dic, ADR-0025): confirmación de compra con la factura en PDF y momentos clave del envío y la devolución, por la cuenta de Gmail.
  - `envios` y `marketplace`: órdenes de envío del Marketplace, bandeja de Logística, seguimiento público y escaparate con compra **[PROPUESTA · RL2]**. Desde el 16 dic, artículos «del vendedor» con recorrido de recogida, avisos de Logística al Marketplace por HTTP firmado en la red local (ADR-0018) y devoluciones con 14 días de plazo y envío de vuelta sin cobro real, todo **[PROVISIONAL · PI-112, PI-119, PI-120, PI-122]**. Desde el 18 dic, los clientes dados de alta proponen sus productos en «Mis productos» y administración los publica en «Productos de clientes» (RF-146, **[PROPUESTA]**, recoge los vendedores externos de la PR 100).
  - `rrhh` (16 dic): fichas de empleados, horarios, ausencias con solicitudes del propio empleado, calendario, contratos y nóminas **[PROVISIONAL · PI-112]** (RF-04, RF-118, PI-101).
  - `flota` (16 dic): vehículos, talleres, mantenimiento y averías con su factura (RF-137, aprobado ese día), asignaciones a repartidores (RF-36, RN-01) y aviso a Logística antes de la revisión y la ITV.
  - `facturacion` (16 dic): factura emitida sola al cobrar el pedido (también al comprar con tarjeta en el Marketplace) y a periodo vencido para pagos acumulados, series por tipo y año sin huecos, albaranes ligados a la factura, rectificativas, cobros, reembolsos, reclamaciones, IVA, PDF y «Mis facturas» (RF-07, RF-123, PI-66). Con `marketplace` activo hay que activar también `facturacion`.
  - `compras` (17 dic, primera parte de HU-49): pedidos de compra a mano a un proveedor y a un almacén, ligados o no a un pedido de venta, con precio de compra e IVA copiados del catálogo, envío y confirmación a mano, cancelación, reactivación y eliminación, y recepción de la mercancía en el almacén (RF-113, RF-114, PI-16, PI-99). Solo en euros **[PROVISIONAL · PI-113]**; la mercancía del vendedor no se compra **[PROVISIONAL · PI-120]**. Tercera parte: facturas de proveedor con desglose de IVA, pagos (sensibles) e IVA soportado por trimestre (PI-101); no se borran **[PROVISIONAL · PI-112]**. Cuarta parte: una tarea del servidor (y el botón «Revisar ahora») crea borradores de compra para los pedidos de venta sin existencias, uno por pedido y proveedor preferente, y avisa a Compras; no los manda al proveedor **[PROVISIONAL · PI-99, D-02]**. Sexta parte: margen venta − compra por pedido de venta **[PROVISIONAL · PI-99]** y exportación en CSV para Excel de facturas, pagos e IVA soportado para la gestoría **[PROVISIONAL · D-06]**.
  - Falta `reparto`; `envios` aún sin envíos ni paquetes (ver la [guía de módulos](docs/guia-modulos.md#4-qué-módulos-hay-y-cuáles-se-pueden-hacer-ya)).
- **Frontend:** contra el servidor real, acceso, panel, correo, gestión de usuarios con roles y permisos, cuentas de empleado, clientes, proveedores, solicitudes de colaboración (pestaña «Solicitudes», RF-98), artículos con dónde está su mercancía, documentos (desde el 16 dic se ven y se editan dentro de la app, Word por párrafos y Excel celda a celda, y se suben arrastrándolos; PI-92), pedidos, auditoría por empleado y, desde el 16 dic, «Plantilla» y «Mi ficha» de RR. HH. (provisionales por PI-112), «Flota» y «Mi vehículo» y, desde el 17 dic, «Puntos de recogida», «Mi punto» del comercio con sus paquetes (llegada y entrega con DNI y firma), la elección de punto al comprar y la consulta pública de puntos (RF-58, RF-63, RF-64) y «Almacén» (existencias, movimientos y alertas). Con datos simulados, seguimiento por número de pedido (PI-71), «Mi reparto» y escaneo de bultos con entrega por DNI y firma (provisional por PI-112), a falta de los módulos de envíos y reparto.
- **Ejecutables:** desde el 16 dic no hay ejecutables de demostración (ADR-0019). Los que quedan en `ejecutables/` hablan con el servidor real; el de escritorio es un instalador que, cada vez que se abre, busca una versión nueva en el servidor de la red local y, si la hay, se actualiza y se vuelve a abrir. La versión nueva se publica con `npm run ejecutables -- escritorio` en el equipo del servidor.
- **Red local:** desde el 16 dic todo funciona solo en la red local, sin servicios en la nube (requisito del cliente, RNF-18, ADR-0016): la app de escritorio del equipo marcado como servidor arranca el servidor que lleva dentro, lo pone a escuchar en la red local y abre el cortafuegos solo para la red local (ADR-0021); ya no hay `.bat`. La app encuentra el servidor sola en su red. Ya no hay túnel de Cloudflare ni gist. Los ejecutables del repositorio son del 16 dic (PR 110), anteriores al servidor dentro de la app (ADR-0021); si el servidor cambia de IP, la dirección se escribe a mano en la pantalla «Servidor».
