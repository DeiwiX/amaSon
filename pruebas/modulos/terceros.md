# Catálogo de pruebas · Clientes, proveedores y solicitudes (`terceros`)

**Responsable:** Carlos · **Revisa:** David · **Requisitos:** RF-03, RF-112, RF-114, RF-17, RF-98,
RN-13, RN-16, RN-21, PI-02, PI-89, PI-97, PI-98, PI-114

## Lo que ya hay

Unitarias (6); `modulos/terceros/tests/` (`bd_real`, `clientes_real`, `proveedores_real`);
`crates/api/tests/terceros_real.rs`; frontend `terceros` y `solicitudes`.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-TERC-A01 | PI-02 | NIF/CIF con letra de control correcta; uno inválido se rechaza |
| T-TERC-A02 | — | Teléfono, correo y código postal con formato válido |
| T-TERC-A03 | RF-98 | Estados de solicitud: pendiente → aprobada / rechazada; no se vuelve atrás |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-TERC-B01 | RF-03, RN-16 | Alta, cambio, baja y reactivación de cliente con sus direcciones y contactos |
| T-TERC-B02 | RF-112 | Lo mismo con proveedores |
| T-TERC-B03 | RF-114 | Filtros combinables (estado, tipo, texto, población) con paginación estable |
| T-TERC-B04 | — | NIF duplicado → conflicto |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-TERC-C01 | RF-17 | Aprobar una solicitud de comercio deja listo el alta del punto en `puntos` |
| T-TERC-C02 | RF-98 | El correo crea solicitudes y su conversación por la interfaz |
| T-TERC-C03 | — | `pedidos` y `facturacion` leen el cliente por la interfaz, sin leer tablas |
| T-TERC-C04 | — | Un cliente dado de baja no admite pedidos nuevos |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-TERC-D01 | RF-03 | CRUD de clientes: bueno, 422 con `campo`, 404 y 409 |
| T-TERC-D02 | RF-112 | CRUD de proveedores |
| T-TERC-D03 | RF-98 | Solicitudes: listar, ver, responder, aprobar, rechazar; aprobar dos veces → 409 |
| T-TERC-D04 | RF-98 | Al aprobar o rechazar se avisa por correo al solicitante (PR 82) |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-TERC-E01 | — | Ventas gestiona clientes; compras, proveedores; cada uno 403 en lo del otro |
| T-TERC-E02 | RN-13 | Solo administración aprueba solicitudes de colaboración |
| T-TERC-E03 | P-05 | Los datos de pago del cliente solo con permiso sensible |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-TERC-F01 | RF-106 | Altas, cambios y bajas en la auditoría |
| T-TERC-F02 | RNF-08 | No se elimina definitivamente un cliente con pedidos o facturas |
