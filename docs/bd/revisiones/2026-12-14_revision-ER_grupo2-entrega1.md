---
titulo: Revisión de la entrega 1 del grupo 2 (MER v0.3)
fecha: 2026-12-14
entrega: MER_amaSon_v0.3GRUPO2.drawio (9 páginas por módulo, 65 entidades dibujadas contando las copias, sin citas a supuestos)
base_de_la_entrega: Enunciado de la base de datos v0.3
referencia: Modelo de datos de referencia AMS-BD-MOD v1.0-borrador y enunciado v0.6
enunciado_para_el_grupo: amaSon_enunciado_BD_v0.6_grupo2.pdf (enunciado de modificación: 39 modificaciones M-xx sobre esta entrega, con el enunciado v0.6 en anexo)
---

# Revisión de la entrega 1 · MER v0.3 (grupo 2)

## 1. Valoración

Es una buena base. Lo mejor es que está ordenada por módulos, una página para cada uno, y que ya separa pedido, albarán, factura, pago y envío (RF-18, RN-22). Las líneas guardan precio e impuesto del momento, el inventario se identifica por artículo y almacén, y la trazabilidad es un histórico. La última página trae notas de diseño que aciertan: las referencias polimórficas (aplicación de pago, vínculo de documentos), los solapes de asignaciones de vehículo y la parada con orden único dentro de la ruta.

El problema principal es de método. El diagrama mezcla el modelo conceptual con el lógico: las entidades llevan claves ajenas y no se indica la participación mínima en ninguna relación. Por eso no se puede leer qué es opcional, y ese es justo el punto donde el grupo 1 tuvo más errores (E2, E3, E8). Además se basa en el enunciado v0.3, no cita supuestos y le faltan varias partes que la v0.3 ya pedía.

Como en el grupo 1, faltan el modelo relacional y la normalización.

## 2. Errores y carencias

| # | Dónde | Qué está mal |
|---|---|---|
| G1 | Todas las páginas | Claves ajenas como atributos del E-R. Unas veces repiten una relación dibujada; otras no tienen relación: el artículo de la línea de pedido, la dirección del almacén, el envío del albarán, el pedido de venta del de compra, la parada del intento, la ruta de la posición, la carpeta padre, el autor del mensaje. |
| G2 | Todas las relaciones | Solo hay razón (1:N, N:M), sin participación mínima. No se puede expresar un envío sin cliente (S-36), una auditoría sin usuario (S-06) ni un albarán sin envío de amaSón (S-29). |
| G3 | Varias entidades | Atributos que agrupan varios datos o esconden relaciones: «fechas», «horas», «dimensiones», «nombre/razón_social», «envío/pedido», «dirección/punto», «factura/envío/devolución», «usuario/destino», «cliente/proveedor». |
| G4 | Cliente, Proveedor, Albarán, Paquete, Repartidor | Repetidas en varias páginas con atributos distintos (Proveedor tiene NIF único y condiciones en la pág. 2 y no en la 3). Ningún elemento cita su supuesto. |
| G5 | Pág. 1 · Usuario | La nota habla de especializar Usuario en Empleado, Cliente o Punto, pero el diagrama solo une Usuario con Empleado. En el enunciado no es una jerarquía: cada uno tiene como mucho un usuario y cada usuario es como mucho de uno (S-02). |
| G6 | Pág. 1 · Usuario_rol | El departamento y quién concedió el rol son texto, no relaciones (S-04). Rol–Permiso N:M sin departamento ni alcance (S-05, cambio de la v0.5). |
| G7 | Pág. 2 · Solicitud_alta | Cuelga de Cliente: quien pide el alta aún no es cliente. Falta la ficha que se crea al aprobar, y «revisada_por» es texto (S-13, S-16). |
| G8 | Pág. 2 · Punto_recogida | Aislado: sin dirección, horario, capacidad, custodia ni comisión, y sin relación con envíos, paquetes o paradas (S-15, S-17). |
| G9 | Pág. 2 · Cliente y Proveedor | Faltan las condiciones de facturación y pago del cliente (S-11). Proveedor las resume en un atributo. La baja es una marca sin fecha ni motivo. |
| G10 | Pág. 3 · Artículo y Alerta_stock | El impuesto es un atributo del artículo: falta el tipo de impuesto con su vigencia (S-20). La alerta no está ligada al almacén (S-24). |
| G11 | Pág. 4–6 · Albarán, Devolución, Factura | Albarán y Devolución guardan el cliente, que ya se conoce por el pedido o el envío original (S-29, S-42). Factura–Albarán es N:M, pero un albarán va en una sola factura (S-30). |
| G12 | Pág. 6 · Envío | Origen, destino y tarifa son atributos. No hay entidades de tarifa ni de tipo de paquete (S-34, S-36). «cancelado» duplica Cancelación. El código de verificación se guarda en claro. |
| G13 | Pág. 6–7 · Paquete y Vehículo | El QR es la clave de Paquete y la matrícula, la de Vehículo. Si se reetiqueta un paquete o se cambia una matrícula, habría que tocar todas sus referencias (S-37, S-46). Es el mismo error que el E9 del grupo 1. |
| G14 | Pág. 6 · Intento_entrega | Falta la verificación de la entrega (receptor, documento cifrado, firma con SHA-256), que la v0.3 ya pedía. No se ve dónde queda la negativa a firmar (S-53, S-54). |
| G15 | Pág. 6 · Devolución y Cancelación | Apuntan a «envío/pedido». La devolución no está unida al envío que la devuelve (S-42, S-43, S-45). |
| G16 | Pág. 8 · Carpeta y Versión | La carpeta padre es un atributo y no se indica el algoritmo de la huella (S-58, S-60). |
| G17 | Pág. 8 · Buzón, Notificación | Buzón sin titular y con tipo interno/externo (que la v0.5 quita). Falta el círculo de confianza. Notificación sin relación con el usuario (S-62, S-63, S-65). |
| G18 | Pág. 8 · Conversación y Mensaje | Con la v0.4 desaparece la conversación entre usuarios: solo quedan los mensajes cliente–repartidor de un envío (S-57). Participante_conversación no tiene relaciones. |

## 3. Lo que falta para llegar al modelo de referencia

1. **Corregir G1–G18.**
2. **Pasar al enunciado v0.6.** Los cambios de las versiones 0.4 a 0.6 son los mismos que para el grupo 1: sesiones, horarios y ausencias, ubicaciones, facturas y pagos de proveedor, importes en céntimos con moneda, entregas parciales, código de un solo uso, incidencias, talleres, zonas, pausas, cola de solicitudes, auditoría por departamento y, desde la v0.6, textos e imágenes de la aplicación en la base de datos.
3. **Modelo relacional completo**. Aquí sí van las claves ajenas que ahora están en el E-R.
4. **Normalización justificada hasta 3FN**.

## 4. Correspondencia con el modelo de referencia

| Entidad de la entrega | Referencia (tabla) | Estado |
|---|---|---|
| Departamento, Usuario, Rol, Permiso, Usuario_rol, Auditoría | ident_*, nucleo_auditoria | Coincide en lo básico (G5, G6). Faltan sesión y alcance. |
| Empleado, Repartidor | rrhh_empleado (es_repartidor, permiso_conducir) | Coincide. Faltan horario y ausencias. |
| Cliente, Proveedor, Dirección, Cliente_dirección, Contacto, Solicitud_alta | terceros_* | Coincide (G7, G9). Faltan mensajes de la solicitud. |
| Punto_recogida | puntos_punto, puntos_horario | Incompleto (G8) |
| Artículo, Artículo_proveedor, Almacén, Inventario, Movimiento_stock, Alerta_stock | catalogo_*, almacen_* | Coincide (G10). Faltan tipo de impuesto y ubicación. |
| Pedido_venta, Línea_pedido, Pedido_compra, Línea_compra | pedidos_*, compras_* | Coincide. Faltan factura y pago de proveedor. |
| Albarán, Línea_albarán, Factura, Línea_factura, Pago, Aplicación_pago, Reclamación | facturacion_* | Coincide (G11). Su nota sobre Aplicación_pago es la solución de la referencia. |
| Envío, Paquete, Evento_trazabilidad, Devolución, Cancelación | envios_* | Coincide (G12, G13, G15). Faltan tarifa, tipo de paquete, catálogo de estados, código de consulta e incidencias. |
| Intento_entrega | reparto_intento | Coincide. Falta reparto_prueba_entrega (G14). |
| Vehículo, Asignación_vehículo, Ruta, Parada, Parada_paquete, Posición, Alerta_ruta | flota_*, reparto_* | Coincide (G13). Faltan zona, pausa, taller y mantenimiento. |
| Carpeta, Documento, Versión_documento, Vínculo_documento | docs_* | Coincide (G16). Su vínculo polimórfico es el de la referencia. |
| Buzón, Correo, Participante_correo | correo_* | Coincide (G17). Faltan círculo de confianza, adjuntos y reglas. |
| Conversación, Participante_conversación, Mensaje | reparto_mensaje (solo cliente–repartidor) | Cambia (G18) |
| Notificación, Parámetro | notif_notificacion, nucleo_parametro | Coincide (G17) |

## 5. Comparación con el grupo 1

- El grupo 2 organiza y documenta mejor el diagrama.
- El grupo 1 trabaja mejor la notación Chen: participaciones, ternarias y citas a supuestos.
- Los dos comparten el error de la clave de Paquete y les faltan el modelo relacional y la normalización.
- Cada grupo recibe un enunciado de modificación hecho sobre su propia entrega (fuente `docs/bd/enunciado/fuente/enunciado_grupo.py`): recorre las páginas de su diagrama y dice qué tienen que modificar (M-xx), sin dar la solución, con los supuestos, reglas, restricciones y preguntas del enunciado v0.6 en anexo. Al grupo 2 se le piden además las condiciones de método de G1–G4.
