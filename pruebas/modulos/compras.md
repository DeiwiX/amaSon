# Catálogo de pruebas · Compras (`compras`)

**Responsable:** Pablo · **Revisa:** Carlos · **Requisitos:** RF-112, RF-113, RF-114, RF-31,
RF-117, RN-22, RNF-08, PI-16, PI-97–PI-101, **[PROVISIONAL]** D-01–D-07, PI-112, PI-113, PI-120

El módulo **todavía no existe**. Este catálogo sale del plan del módulo
(`compras/plan-modulo-compras.md` en los archivos del proyecto) y se escribe **a la vez** que cada
PR del módulo: la PR que añade una función trae sus pruebas.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-A01 | PI-97 | Código `COM-<año>-<6 cifras>` |
| T-COMP-A02 | — | Máquina de estados: borrador → enviado → confirmado → recibido parcial → recibido; cancelar solo sin recepciones; reactivar vuelve a borrador |
| T-COMP-A03 | — | Factura de proveedor: bases + cuotas = total (tolerancia 1 céntimo) |
| T-COMP-A04 | — | Estado de pago: pendiente, parcial, pagada, vencida |
| T-COMP-A05 | PI-99 | Cálculo de faltas con varios pedidos de venta y compras abiertas [P · D-02, PI-120] |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-B01 | RF-113 | Pedido de un proveedor y un almacén, con varias líneas |
| T-COMP-B02 | RN-22 | La línea copia precio de compra e IVA del catálogo al crearse |
| T-COMP-B03 | — | Número de factura único por proveedor |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-C01 | RF-31 | Recepción en dos veces → dos entradas en `almacen`, existencias suben, estado `recibido` |
| T-COMP-C02 | RNF-08 | Si falla el movimiento de almacén, la recepción no queda a medias |
| T-COMP-C03 | PI-99 | Revisión automática: pedido de venta sin stock → borrador por proveedor preferente; dos veces no duplica [P · D-02] |
| T-COMP-C04 | — | Artículo sin proveedor preferente → aviso, sin borrador |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-D01 | — | Proveedor o artículo de baja → 422 con `campo` |
| T-COMP-D02 | PI-120 | Artículo con origen `vendedor` → 422 [P] |
| T-COMP-D03 | — | Editar fuera de `borrador` → 409 |
| T-COMP-D04 | — | Recibir de más → 409 y nada cambia |
| T-COMP-D05 | — | Cancelar con algo recibido → 409 |
| T-COMP-D06 | — | Pagos que superan el total → 409 |
| T-COMP-D07 | PI-101 | `GET /compras/iva` por trimestre cuadra con las facturas |
| T-COMP-D08 | PI-98 | Eliminar solo borrador o cancelado sin recepciones ni facturas |
| T-COMP-D09 | — | Cerrar con faltas [P · D-05] |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-E01 | — | Ventas no ve compras; almacén ve pero no crea; contabilidad registra pagos |
| T-COMP-E02 | — | Registrar recepciones: permiso nuevo para almacén [P · D-01] |
| T-COMP-E03 | P-05 | Pagos: permiso sensible, cada consulta en la auditoría |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-F01 | RF-106 | Cada cambio de estado con usuario y motivo |
| T-COMP-F02 | RNF-08 | Una factura con pagos no se edita: se anula y se registra otra |

### G. Avisos

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-G01 | — | Borrador automático nuevo avisa a quien tiene `compras.pedidos_crear` |

### H. Frontend (Pablo)

| ID | Requisito | Caso |
|---|---|---|
| T-COMP-H01 | RF-114 | Lista de pedidos de compra con filtros y totales |
| T-COMP-H02 | — | Ficha: botones de estado según permiso y estado |
| T-COMP-H03 | — | Diálogo de recepción con lo pendiente por defecto |
| T-COMP-H04 | — | Facturas y pagos; pagos ocultos sin permiso sensible |
| T-COMP-H05 | — | «Pedir al proveedor» desde una alerta de almacén |

## Pendiente de decidir

D-01 a D-07 del plan del módulo siguen sin respuesta del Product Owner; los casos con [P] se
cierran al decidirse.
