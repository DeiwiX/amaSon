---
titulo: Revisión de la entrega 2 de la subcontrata (grupo 1, E-R corregido)
fecha: 2026-12-14
entrega: amaSon_modelo_ER_corregido.drawio (notación Chen, 12 páginas, supuestos S-01..S-57)
base_de_la_entrega: Enunciado de la base de datos v0.3
referencia: Modelo de datos de referencia AMS-BD-MOD v1.0-borrador y enunciado v0.6
revision_anterior: 2026-12-11_revision-ER_grupo1-entrega1.md
---

# Revisión de la entrega 2 · E-R corregido (grupo 1)

## 1. Valoración

Han corregido 6 de los 9 errores, y bien: además del cambio en el diagrama, explican el motivo en las notas de cada página. Quedan 3 errores pendientes, y siguen faltando el modelo relacional y la normalización.

El diagrama sigue basándose en el enunciado v0.3 (S-01 a S-57). Los cambios de los requisitos v0.4 y v0.5 todavía no están: era de esperar si solo se les pidió corregir.

## 2. Estado de los errores de la entrega 1

| # | Error | Estado | Comprobación |
|---|---|---|---|
| E1 | Conversación–participa–Usuario invertida | Corregido | Conversación (2,n), Usuario (0,n). Ojo: con la v0.4 la conversación entre usuarios desaparece (§3). |
| E2 | Devolución–genera–Envío con Envío (1,1) | Corregido | Envío de devolución (0,1). |
| E3 | Usuario–realiza–Registro_auditoría (1,n) | Corregido | Usuario (0,n), registro (0,1), con nota sobre los procesos automáticos. |
| E4 | Condiciones_pago como entidad débil 1:1 | Corregido | Sus atributos pasan a Cliente; modalidad habitual y autorización relacionan Cliente directamente. |
| E5 | cantidad_reservada marcada como derivada | Corregido | Pasa a atributo propio de la relación almacena; solo la disponible es derivada. |
| E6 | MD5 en firma y versiones | Corregido | hash_sha256 en Verificación_entrega y en Versión_documento. |
| E7 | se_nego_firmar en Verificación_entrega | **Pendiente** | Sigue en la verificación. Si no firma no hay entrega (PI-53): debe ser un resultado de Intento_entrega. |
| E8 | Cliente–contrata–Envío con Envío (1,1) y Envío–aplica–Tarifa (1,1) | **Pendiente** | Siguen igual. Envío debe ser (0,1) con Cliente (particulares sin ficha) y con Tarifa (hasta que se calcula el precio). |
| E9 | Paquete con clave codigo_qr | **Pendiente** | Sigue como clave primaria. Debe haber un identificador interno y codigo_qr como clave alternativa. |

## 3. Lo que falta para alcanzar el modelo de referencia

1. **Corregir E7, E8 y E9.**
2. **Pasar al enunciado v0.6** (en su versión para el grupo 1, `amaSon_enunciado_BD_v0.6_grupo1.pdf`, un enunciado de modificación sobre esta entrega, página a página, que incluye E7, E8 y E9). La entrega todavía cita la v0.3, así que también deben aplicar los de la v0.4. Los que más afectan a su diagrama son estos:
   - Importes en céntimos con moneda (RNF-16).
   - Desaparecen Conversación y Mensaje entre usuarios: la mensajería interna es el correo. Solo queda el mensaje cliente–repartidor de un envío (RF-100, PI-106).
   - Cola única de solicitudes, con mensajes dentro de la solicitud; buzones sin interno/externo (RF-95, RF-96, RF-98).
   - Sesiones, alcance de los permisos y auditoría por departamento.
   - Recursos humanos dentro de administración, con horarios y ausencias de empleados.
   - Ubicaciones, zonas, talleres y mantenimiento, incidencias, facturas y pagos de proveedor, y código de consulta de un solo uso.
3. **Modelo relacional completo**, con claves primarias, ajenas y alternativas.
4. **Normalización justificada hasta 3FN**, indicando qué datos derivados se guardan y por qué.
