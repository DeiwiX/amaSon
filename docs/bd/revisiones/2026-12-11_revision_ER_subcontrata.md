---
titulo: Revisión de la entrega 1 de la subcontrata (modelo E-R)
fecha: 2026-12-11
entrega: amaSon_modelo_ER.drawio (notación Chen, 12 páginas, supuestos S-01..S-57)
base_de_la_entrega: Enunciado de la base de datos v0.3 (requisitos v0.3)
referencia: Modelo de datos de referencia AMS-BD-MOD v1.0-borrador (requisitos v0.4)
---

# Revisión de la entrega 1 · Modelo entidad-relación

## 1. Valoración general

Buen trabajo. El diagrama cubre los 57 supuestos del enunciado v0.3, cita su origen en cada elemento y marca bien lo provisional y lo sensible. La mayoría de las entidades coinciden con nuestro modelo de referencia.

Faltan dos de los tres entregables pedidos: el **modelo relacional** y la **normalización** justificada. Son lo siguiente que hay que entregar.

## 2. Errores que hay que corregir en el E-R

| # | Dónde | Qué está mal | Cómo debe quedar |
|---|---|---|---|
| E1 | Pág. 11 · Conversación–participa–Usuario | Cardinalidad invertida: (1,n) en Conversación y (2,n) en Usuario. | Usuario participa en (0,n) conversaciones; cada conversación tiene (2,n) participantes. |
| E2 | Pág. 8 · Devolución–genera–Envío | El envío aparece con participación (1,1): todo envío sería de una devolución. | Envío (0,1) en esa relación; Devolución (0,1) mientras no se genera el envío de vuelta. |
| E3 | Pág. 1 · Usuario–realiza–Registro_auditoría | Usuario (1,n): obligaría a que todo usuario tenga registros, y los procesos automáticos no tienen usuario. | Usuario (0,n) y Registro_auditoría (0,1). |
| E4 | Pág. 2 · Condiciones_pago | Entidad débil 1:1 con Cliente sin atributos propios ni ciclo de vida. | Sus atributos pasan a Cliente (periodo de facturación, días de vencimiento, modalidad, día de cobro). |
| E5 | Pág. 4 · Existencias | La cantidad reservada se marca como derivada de los movimientos, y no lo es: sale de los pedidos pendientes. | Atributo almacenado (no derivado) en la existencia de cada artículo en cada almacén. |
| E6 | Pág. 10 y pág. 9 · hash de firma y de versiones | MD5 no sirve para comprobar integridad. | SHA-256. |
| E7 | Pág. 9 · Verificación_entrega.se_negó_firmar | Si el receptor se niega a firmar no hay entrega (PI-53): no puede existir la verificación. | Es un resultado del Intento_entrega, no un atributo de la verificación. |
| E8 | Pág. 7 · Cliente–contrata–Envío | Envío (1,1): impide envíos de particulares sin ficha de cliente. | Envío (0,1) con Cliente. Igual con Tarifa: (0,1) hasta que se calcula el precio. |
| E9 | Pág. 7 · Paquete con clave codigo_qr | Usar un código impreso como clave primaria impide reetiquetar un paquete. | Identificador interno como clave; codigo_qr como clave alternativa. |

## 3. Cambios que vienen de los requisitos v0.4

La entrega se basa en el enunciado v0.3. Desde entonces los requisitos han pasado a la **v0.4**, con las respuestas a los puntos de investigación. Estos cambios **no son errores de la subcontrata**; se les comunicarán en el enunciado v0.4:

- **Importes**: enteros en céntimos y moneda ISO 4217 en cada registro (RNF-16, varios idiomas y monedas), en lugar de decimal.
- **Mensajería interna = correo corporativo** (RF-100, PI-90): desaparece Conversación entre usuarios. Solo queda el mensaje cliente–repartidor ligado a un envío (PI-106).
- **Pedido con varios envíos y paquetes** (PI-13, PI-14): el envío lleva etiqueta comercial, particular o devolución.
- **Consulta sin registro con código de un solo uso** enviado al correo (PI-70, PI-71).
- **Un albarán por cada salida, entregas parciales** (PI-102) y **una factura por albarán** (RF-122); periodo de facturación por cliente (PI-103); estado de cobro pendiente, parcial, pagada o vencida calculado, no guardado (PI-104).
- **Compras**: pedido a proveedor generado desde el pedido de venta, facturas y pagos de proveedor (PI-99, PI-101).
- **Entran en el modelo** partes que el enunciado v0.3 dejó como ampliación: horarios y ausencias de empleados (PI-101), ubicaciones de almacén (PI-17, PI-18), zonas de reparto (PI-28), talleres y mantenimiento de vehículos (PI-111; RF-137 sigue como propuesta), incidencias de paquetes (PI-21; RF-136 sigue como propuesta).
- **Puntos de recogida** con capacidad, días de custodia y comisión (PI-43 a PI-47).

## 4. Comparación con el modelo de referencia

| Entidad de la entrega | Referencia (tabla) | Estado |
|---|---|---|
| Departamento, Rol, Permiso, Usuario, Registro_auditoría | ident_departamento, ident_rol, ident_permiso, ident_usuario, nucleo_auditoria | Coincide (corregir E3) |
| tiene_rol, otorga (ternarias con Departamento) | ident_usuario_rol, ident_rol_permiso | Coincide |
| Empleado, Repartidor (ISA) | rrhh_empleado con es_repartidor y permiso_conducir | Coincide; la jerarquía se resuelve en una tabla |
| Cliente, Proveedor, Contacto, Dirección, Solicitud_alta | terceros_* | Coincide (aplicar E4) |
| Condiciones_pago, Modalidad_pago | Atributos de terceros_cliente | Cambia (E4) |
| Punto_recogida, Horario_punto | puntos_punto, puntos_horario | Coincide; añadir capacidad, custodia y comisión |
| Artículo, Impuesto, Almacén, Existencias, Movimientos_Almacén, Alerta_stock | catalogo_*, almacen_* | Coincide (corregir E5); falta ubicación |
| Pedido_compra, Línea_compra | compras_pedido, compras_linea | Coincide; faltan factura y pago de proveedor |
| Pedido_venta, Línea_pedido | pedidos_pedido, pedidos_linea | Coincide |
| Albarán, Línea_albarán, Factura, Línea_factura, Pago | facturacion_* | Coincide; el pago se aplica a facturas, envíos o devoluciones |
| Reclamación, Devolución, Cancelación | facturacion_reclamacion, envios_devolucion, envios_cancelacion | Coincide (corregir E2) |
| Tarifa, Tipo_paquete, Estado, Envío, Paquete, Evento_trazabilidad | envios_* | Coincide (corregir E8, E9) |
| Intento_entrega, Verificación_entrega | reparto_intento, reparto_prueba_entrega | Coincide (corregir E6, E7) |
| Vehículo, Ruta, Parada, Telemetría_flota, Alerta_ruta | flota_vehiculo, reparto_* | Coincide |
| Carpeta, Documento, Versión_documento | docs_* | Coincide (E6) |
| Buzón, Correo, Participante_correo, Filtro_antispam, Contacto_confianza | correo_* | Coincide |
| Conversación, Mensaje | reparto_mensaje (solo cliente–repartidor) | Cambia (RF-100) |
| Notificación, Parámetro | notif_notificacion, nucleo_parametro | Coincide |
| — | envios_codigo_consulta, envios_incidencia, rrhh_horario, rrhh_ausencia, almacen_ubicacion, reparto_zona, flota_taller, flota_mantenimiento, compras_factura, compras_pago | Nuevo en v0.4 |

## 5. Qué pedimos en la siguiente entrega

1. E-R corregido con E1 a E9.
2. E-R ampliado con el enunciado v0.4 cuando se les envíe.
3. Modelo relacional completo (claves primarias, ajenas y alternativas).
4. Normalización justificada hasta 3FN, indicando qué datos derivados se guardan y por qué.
