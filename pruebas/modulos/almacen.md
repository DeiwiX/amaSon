# Catálogo de pruebas · Almacén (`almacen`)

**Responsable:** Pablo · **Revisa:** Kenneth · **Requisitos:** RF-30, RF-31, RF-32, RF-114, RF-117,
RNF-08, PI-16–PI-19, PI-22, PI-97, PI-100

## Lo que ya hay

Unitarias (6), `modulos/almacen/tests/bd_real.rs`, `crates/api/tests/almacen_real.rs`. La
pantalla de almacén llega con la PR 121.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-A01 | PI-22 | Tipos de movimiento: entrada, salida, ajuste, devolución, recuento, merma con su signo |
| T-ALM-A02 | RF-31 | Una salida que dejaría existencias negativas se rechaza |
| T-ALM-A03 | RF-117 | Umbral por artículo o general (`stock.minimo_defecto`) |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-B01 | RF-30 | Almacenes y ubicaciones: alta, cambio, baja, reactivación |
| T-ALM-B02 | RF-31 | Existencias = suma de movimientos, por artículo y almacén |
| T-ALM-B03 | RNF-08 | Los movimientos solo se añaden: no hay cambio ni borrado |
| T-ALM-B04 | — | Dos salidas a la vez del último artículo: solo una pasa (concurrencia) |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-C01 | — | Compras, facturación y envíos registran movimientos citando su documento de origen |
| T-ALM-C02 | RF-32 | Devolución recibida en el centro logístico suma existencias (con `envios`, RN-08) |
| T-ALM-C03 | — | Cierre de ruta: lo no entregado vuelve al almacén (con `reparto`, RN-10) |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-D01 | RF-30 | Almacenes y ubicaciones por la API |
| T-ALM-D02 | RF-114 | Existencias con filtros (almacén, artículo, por debajo del umbral) |
| T-ALM-D03 | RF-31 | Movimientos: registrar y listar con filtros de fecha y tipo |
| T-ALM-D04 | RF-117 | `PUT /almacen/umbrales/{articulo_id}` y alertas: abrir, atender |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-E01 | — | Almacén registra movimientos; ventas solo consulta existencias |
| T-ALM-E02 | — | Ajustes y mermas solo con su permiso |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-F01 | RF-106 | Cada movimiento con quién y documento de origen |

### G. Avisos

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-G01 | RF-117, PI-100 | Bajar del umbral abre **una** alerta y avisa al departamento; otra salida no abre otra |
| T-ALM-G02 | RF-117 | Subir por encima del umbral no cierra la alerta sola (según la regla actual) |

### H. Frontend (Pablo)

| ID | Requisito | Caso |
|---|---|---|
| T-ALM-H01 | RF-31 | Pantalla de existencias con filtros y marca de bajo umbral |
| T-ALM-H02 | — | Registrar movimiento con validación |
| T-ALM-H03 | RF-117 | Lista de alertas y «Atender» |
