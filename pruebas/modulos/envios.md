# Catálogo de pruebas · Envíos y seguimiento (`envios`)

**Responsable:** Kenneth · **Revisa:** Carlos · **Requisitos:** RF-19, RF-20, RF-21, RF-23–RF-28,
RF-74, RF-75, RF-82, RF-88, RN-07, RN-08, RN-10, RN-11, PI-12, PI-14, PI-15 (parcial), PI-71,
ADR-0018, ADR-0023, **[PROPUESTA · RL2]** PI-120, PI-122

## Lo que ya hay

Unitarias (16), `modulos/envios/tests/bd_real.rs`, `crates/api/tests/envios_real.rs` (órdenes,
bandeja, seguimiento y límite de peticiones del seguimiento público), frontend `logistica`,
`tracking` y `package`.

El resto del modelo de envíos (paquetes con QR completos, tarifas, devoluciones, incidencias) llega
con sus historias: sus casos se escriben a la vez que el código.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-A01 | PI-12 | Transiciones de estado de la orden: solo las permitidas; entregada y cancelada son finales |
| T-ENV-A02 | RN-10 | Cancelación en reparto: la orden no puede pasar a entregada |
| T-ENV-A03 | PI-120 | Origen vendedor → la orden empieza por la recogida en el local [R] |
| T-ENV-A04 | RF-28 | Fecha estimada con parámetros configurables (días por zona, festivos, fines de semana) |
| T-ENV-A05 | RF-23, RF-24 | Tipos de paquete y tarifa por peso y tipo [P · PI-15] |
| T-ENV-A06 | RF-21 | Código del paquete y su QR: formato, unicidad y lectura (ida y vuelta) |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-B01 | RF-25 | Cada cambio de estado deja una entrada en el historial con hora y quién |
| T-ENV-B02 | RF-20 | Envío y paquetes por orden (PR 118, 119) |
| T-ENV-B03 | RF-20, RN-22 | La orden no es el pedido comercial: tiene su propio número y solo cita al pedido |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-C01 | RF-143 | `crear_orden` desde el Marketplace con origen, destino y plazo [R] |
| T-ENV-C02 | RF-144 | `estado_por_pedido` para «Mis compras» [R] |
| T-ENV-C03 | RF-74, RF-55 | Cancelar una orden en reparto emite `envios.orden_cancelada` y `reparto` la atiende |
| T-ENV-C04 | ADR-0018 | Cada cambio de estado guarda un aviso firmado para el Marketplace; si el Marketplace no responde, se reintenta y no se pierde [P · PI-122] |
| T-ENV-C05 | RF-75, RN-07, RN-08 | Devolución como envío independiente que pasa por el centro logístico (cuando exista) |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-D01 | RF-27 | Bandeja de órdenes (panel de gestión) con filtros (estado, fecha, origen) |
| T-ENV-D07 | RF-19 | Un cliente contrata un envío de paquetes (cuando exista, PR 100) [P · PI-124] |
| T-ENV-D02 | — | Cambio de estado no permitido → 409 con problema en castellano |
| T-ENV-D03 | RF-26, RN-11 | Seguimiento público por número de pedido, sin sesión (PI-71) (hay) |
| T-ENV-D04 | RNF-14 | El seguimiento público no muestra datos personales (nombre completo, dirección exacta, teléfono) |
| T-ENV-D05 | — | Número inexistente y número de otro cliente dan la misma respuesta (no revela) |
| T-ENV-D06 | — | Límite de peticiones del seguimiento público (hay) |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-E01 | — | Logística cambia estados; ventas solo consulta; repartidor solo lo suyo |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-F01 | RNF-08 | El historial no se modifica ni se borra |

### G. Avisos

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-G01 | RF-88 | Cada cambio de estado avisa al cliente (app o correo si no tiene cuenta) |

### H. Frontend (Kenneth)

| ID | Requisito | Caso |
|---|---|---|
| T-ENV-H01 | — | Bandeja de órdenes y ficha con historial |
| T-ENV-H02 | RF-26 | Seguimiento público: número válido, inválido y sin conexión |
| T-ENV-H03 | RF-21 | Etiqueta del paquete con su QR |
