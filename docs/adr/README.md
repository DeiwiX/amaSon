# Decisiones de arquitectura (ADR)

Cada decisión relevante de arquitectura se registra en un fichero `NNNN-titulo.md` con este esquema:
**Estado**, **Contexto**, **Decisión**, **Alternativas** y **Consecuencias**. Un ADR aceptado no se
reescribe: si la decisión cambia, se añade otro que lo sustituye y se enlaza.

Origen de las decisiones del 11 dic 2026: páginas de decisiones C-01 a C-35 y D-01 a D-12,
respondidas por el responsable del proyecto, y plan técnico del backend v0.1. Las de permisos
(P-01 a P-23) son del 13 dic 2026.

| ADR | Decisión | Estado |
|-----|----------|--------|
| [0001](0001-monolito-modular.md) | Monolito modular en un único servidor | Aceptado |
| [0002](0002-rust-axum-sqlx-mariadb.md) | Rust, Axum, sqlx y MariaDB | Aceptado |
| [0003](0003-api-rest-openapi.md) | API REST versionada con OpenAPI generado y errores RFC 9457 | Aceptado |
| [0004](0004-estructura-repositorio.md) | Estructura del repositorio y reglas de dependencias | Aceptado |
| [0005](0005-modulos-por-configuracion.md) | Módulos compilados y activados por configuración | Aceptado |
| [0006](0006-codigo-en-espanol.md) | Código en español sin tildes ni eñes | Aceptado |
| [0007](0007-importes-y-textos.md) | Importes con moneda y textos traducibles | Aceptado, pendiente de requisito |
| [0008](0008-entorno-local.md) | Entorno local, base de datos proporcionada y copias | Aceptado; MinIO (D-08) sustituido por 0020 |
| [0009](0009-autenticacion-y-sesiones.md) | Autenticación y sesiones | Aceptado |
| [0010](0010-convenciones-api.md) | Convenciones de la API REST | Propuesto |
| [0011](0011-modelo-de-permisos.md) | Modelo de permisos por rol y departamento | Aceptado |
| [0012](0012-contenidos-en-base-de-datos.md) | Textos e imágenes de la aplicación en la base de datos | Aceptado |
| [0013](0013-protocolos-de-red.md) | Protocolos de red: uso de cada uno y límites de seguridad | Aceptado |
| [0014](0014-aplicaciones-conectadas.md) | Aplicaciones conectadas al servidor real (token, CORS y túnel) | Aceptado, provisional (PI-72); túnel sustituido por 0016 |
| [0015](0015-marketplace-y-logistica.md) | Marketplace y Logística: módulos separados que solo se hablan por interfaz | Propuesto (RL2, PI-09) |
| [0016](0016-servidor-en-red-local.md) | Servidor en la red local, sin servicios en la nube (sustituye el túnel de 0014) | Aceptado, provisional (PI-72); correo con el exterior cerrado en 0017 |
| [0017](0017-correo-interno-por-smtp.md) | El correo entre trabajadores viaja por el SMTP propio; se mantiene el correo con el exterior | Aceptado |
| [0018](0018-avisos-logistica-por-http-firmado.md) | Avisos de Logística al Marketplace por HTTP firmado, con bandeja de salida y reintentos | Aceptado, provisional (PI-122) |
| [0019](0019-actualizacion-del-escritorio.md) | La aplicación de escritorio se actualiza sola desde el servidor de la red local; fuera los ejecutables de demostración | Aceptado, provisional (PI-72) |
| [0020](0020-documentos-en-disco.md) | Los ficheros de la gestión documental se guardan en el disco del servidor (sustituye D-08, MinIO) | Aceptado |
| [0021](0021-servidor-dentro-de-la-app.md) | El servidor va dentro de la app de escritorio y lo arranca el equipo marcado como servidor (fuera el `.bat`) | Aceptado, provisional (PI-72) |
| [0022](0022-rendimiento-sesiones-y-arranque.md) | Menos viajes a la BD (memoria de sesiones y permisos, pool) y arranque más rápido de la app | Aceptado |
| [0023](0023-reparto-automatico-y-simulador.md) | Reparto automático con lógica real en los módulos y simulador del mundo físico, sin servicios externos | Aceptado, provisional (PI-36, PI-38, PI-110, PI-112) |
| [0024](0024-privilegios-por-carpeta.md) | Privilegios por carpeta en la gestión documental, para usuarios y roles (sustituye P-16) | Aceptado |
| [0025](0025-avisos-por-correo-a-clientes.md) | Avisos por correo real a los clientes dados de alta: confirmación con factura y momentos clave del envío | Aceptado |
| [0026](0026-web-servida-por-el-servidor.md) | El servidor sirve la web en `http://<servidor>:8080` y la publica junto al instalador de escritorio | Aceptado, provisional (PI-72) |
| [0027](0027-modelo-logistico-de-la-hoja.md) | Bases, rutas fijas, servicios por punto y contadores de los puntos con disparadores (hoja del cliente) | Aceptado |
| [0028](0028-pago-con-redsys-de-pruebas.md) | Pago con tarjeta en el entorno de pruebas de Redsys, por redirección y apagado por defecto | Propuesto, provisional (PI-112); excepción a RNF-18 por aceptar |

Pendientes de redactar cuando se aborden: sincronización sin conexión.
