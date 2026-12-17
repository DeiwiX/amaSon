# Catálogo de pruebas · Catálogo de artículos (`catalogo`)

**Responsable:** Pablo · **Revisa:** Carlos · **Requisitos:** RF-05, RF-113, RF-114, RNF-16, PI-04,
PI-97, PI-98, PI-99, PI-104

## Lo que ya hay

Unitarias (7), `modulos/catalogo/tests/bd_real.rs`, `crates/api/tests/catalogo_real.rs`. La
pantalla de artículos no tiene pruebas; la de impuestos llega con la PR 122.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-A01 | RF-05 | Precio ≥ 0 en céntimos; impuesto obligatorio |
| T-CAT-A02 | PI-97 | Código de artículo con el formato acordado y único |
| T-CAT-A03 | PI-99 | Como mucho un proveedor preferente por artículo |
| T-CAT-A04 | PI-104 | Tipo de impuesto: porcentaje entre 0 y 100; no se borra uno en uso |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-B01 | RF-05 | Alta, cambio (incluido el precio), baja, reactivación y eliminación (PI-98) |
| T-CAT-B02 | RF-114 | Filtros combinables: texto, estado, existencia (vía almacén), rango de precio, proveedor |
| T-CAT-B03 | PI-99 | Proveedores del artículo: añadir, cambiar precio de compra, quitar, cambiar preferente |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-C01 | RN-22 | `pedidos` y `marketplace` copian precio e impuesto al crear la línea |
| T-CAT-C02 | — | `almacen` y `compras` leen el artículo por la interfaz |
| T-CAT-C03 | RNF-08 | No se elimina definitivamente un artículo con pedidos, movimientos o compras |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-D01 | RF-05 | CRUD completo con 422 (`campo`), 404 y 409 |
| T-CAT-D02 | RF-114 | Listado con todos los filtros a la vez y paginación |
| T-CAT-D03 | PI-104 | `GET/POST/PATCH /catalogo/impuestos` |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-E01 | — | Compras crea y modifica artículos; ventas y almacén solo consultan |
| T-CAT-E02 | — | Ver precio de compra exige permiso de compras |
| T-CAT-E03 | P-07 | Impuestos: solo quien tiene el permiso de configuración |

### F. Auditoría

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-F01 | RF-106 | Cambio de precio queda con valor anterior y nuevo |

### H. Frontend (Pablo)

| ID | Requisito | Caso |
|---|---|---|
| T-CAT-H01 | RF-114, RNF-01 | Tabla de artículos con filtros combinables y orden por columna |
| T-CAT-H02 | — | Alta y edición con validación en castellano; precio con coma decimal |
| T-CAT-H03 | — | Proveedores del artículo en la ficha |
| T-CAT-H04 | — | Tipos de impuesto (pantalla de la PR 122): alta, cambio, en uso no se borra |
| T-CAT-H05 | RNF-05 | Sin permiso, los botones de alta y edición no aparecen |
