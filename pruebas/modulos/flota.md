# Catálogo de pruebas · Flota (`flota`)

**Responsable:** Kenneth · **Revisa:** Pablo · **Requisitos:** RF-35, RF-36, RF-137, RN-01, PI-24,
PI-25, PI-26, PI-98, PI-111

## Lo que ya hay

Unitarias (11), `modulos/flota/tests/bd_real.rs`, `crates/api/tests/flota_real.rs`, frontend
`flota.page.spec.ts`.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-A01 | PI-26 | Matrícula española válida; repetida → conflicto |
| T-FLO-A02 | PI-25 | Capacidad por defecto del parámetro `flota.capacidad_kg_defecto` |
| T-FLO-A03 | RF-137 | Próxima revisión e ITV: aviso cuando faltan N días (`flota.dias_aviso_mantenimiento`), una vez por fecha |
| T-FLO-A04 | RF-36 | Asignaciones sin solape por vehículo ni por repartidor |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-B01 | RF-35 | Vehículos: alta, cambio, baja, reactivación, eliminación (PI-98) |
| T-FLO-B02 | RF-137 | Talleres: el mismo ciclo |
| T-FLO-B03 | RF-137 | Mantenimientos con taller, fechas, km, coste y factura |
| T-FLO-B04 | — | Kilómetros no bajan |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-C01 | RF-36 | Solo se asigna a empleados de alta que reparten y tienen permiso de conducir (`rrhh`) |
| T-FLO-C02 | — | Repartidor con ausencia aprobada ese día: se avisa sin impedir |
| T-FLO-C03 | RF-137 | Vehículo en taller no se asigna ni entra en la planificación de `reparto` |
| T-FLO-C04 | RF-137 | Factura del mantenimiento en `docs` |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-D01 | RF-35 | CRUD de vehículos y talleres con 422, 404 y 409 |
| T-FLO-D02 | RF-36 | Asignar y terminar asignación; asignar con solape → 409 |
| T-FLO-D03 | RF-137 | Mantenimientos y su factura |
| T-FLO-D04 | — | `mi-vehiculo`: el repartidor ve el suyo; sin asignación → vacío, no error |
| T-FLO-D05 | — | `repartidores` lista solo los que pueden conducir |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-E01 | P-02 | Datos de flota del departamento de Logística: un empleado de otro departamento sin concesión → 403 |
| T-FLO-E02 | — | El repartidor no ve otros vehículos |

### G. Avisos

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-G01 | RF-137 | Aviso de próxima revisión e ITV a Logística, sin repetir |

### H. Frontend (Kenneth)

| ID | Requisito | Caso |
|---|---|---|
| T-FLO-H01 | — | Pantalla de flota: vehículos, talleres, mantenimientos, asignaciones (hay en parte) |
| T-FLO-H02 | RNF-11 | «Mi vehículo» en vista móvil |
