# Catálogo de pruebas · Pedidos comerciales (`pedidos`)

**Responsable:** Carlos · **Revisa:** Pablo · **Requisitos:** RF-18, RF-26, RF-70, RF-74, RN-22,
PI-10, PI-11 (parcial), PI-12

## Lo que ya hay

Unitarias (4), `modulos/pedidos/tests/bd_real.rs`, `crates/api/tests/pedidos_real.rs`; frontend
sin pruebas de la pantalla de pedidos.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-PED-A01 | RF-18 | Total = Σ(cantidad × precio) + impuestos, con redondeo a céntimos por línea (ADR-0007) |
| T-PED-A02 | RF-18 | Impuestos distintos por línea se suman bien |
| T-PED-A03 | PI-12 | Máquina de estados: solo las transiciones permitidas; cancelado y entregado son finales |
| T-PED-A04 | RN-22 | Cantidad 0 o negativa, precio negativo → error |
| T-PED-A05 | RNF-16 | El importe lleva moneda (EUR) [P · PI-113] |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-PED-B01 | RF-18 | Pedido con varias líneas se guarda y se lee igual |
| T-PED-B02 | PI-10 | El canal (portal, teléfono, correo, marketplace) se guarda |
| T-PED-B03 | — | Numeración del pedido única y correlativa |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-PED-C01 | RF-143 | El Marketplace crea pedidos por la interfaz con precio e impuesto copiados del catálogo [R] |
| T-PED-C02 | RN-22 | Un pedido no es albarán, factura, pago ni envío: esos documentos solo lo citan |
| T-PED-C03 | — | Cambiar el precio del artículo después no cambia el pedido ya hecho |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-PED-D01 | RF-18 | Crear, ver, modificar (solo en estados editables), cambiar estado |
| T-PED-D02 | RF-74 | Cancelar un pedido no enviado; cancelarlo en reparto avisa a logística (ver `envios`) |
| T-PED-D03 | PI-98 | Eliminar y reactivar |
| T-PED-D04 | RF-70, RF-26 | `mis-pedidos`: el cliente ve solo los suyos |
| T-PED-D05 | RF-114 | Filtros por cliente, estado, canal y fechas |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-PED-E01 | — | Ventas crea y modifica; logística solo consulta |
| T-PED-E02 | RF-70 | Un cliente que pide `mis-pedidos/{id}` de otro → 404 |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-PED-F01 | RF-106 | Cambios de estado con quién y cuándo |
| T-PED-F02 | RNF-08 | Pedido con albarán o factura no se elimina definitivamente |

### H. Frontend

Pantallas de pedidos (lista, nuevo, ficha): Juanjo, ver [frontend.md](frontend.md).
