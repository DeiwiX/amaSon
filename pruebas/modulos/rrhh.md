# Catálogo de pruebas · Recursos humanos (`rrhh`)

**Responsable:** David · **Revisa:** Pablo · **Requisitos:** RF-04, RF-118, RN-16, P-05, P-18,
PI-03, PI-98, PI-101, **[PROVISIONAL · PI-112]** (solo datos ficticios)

## Lo que ya hay

Unitarias (11), `modulos/rrhh/tests/bd_real.rs`, `crates/api/tests/rrhh_real.rs`,
`frontend/.../rrhh/*.spec.ts`.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-RRHH-A01 | RF-118 | Horario semanal: tramos sin solapes, horas válidas, vigencia sin huecos ni solapes |
| T-RRHH-A02 | RF-118 | Ausencia: fecha fin ≥ inicio; no se solapa con otra aprobada del mismo empleado |
| T-RRHH-A03 | RF-118 | Estados de ausencia: pedida → aprobada / rechazada; una aprobada no se borra, se anula |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-RRHH-B01 | RF-04 | Alta, cambio, baja reactivable y eliminación definitiva de la ficha (PI-98) |
| T-RRHH-B02 | — | Enlazar la ficha con la cuenta de `ident`; una cuenta no se enlaza a dos fichas |
| T-RRHH-B03 | RF-118 | Calendario del mes con ausencias aprobadas de todos |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-RRHH-C01 | RF-36 | `flota` pregunta si un empleado reparte y tiene permiso de conducir |
| T-RRHH-C02 | — | `flota` y `reparto` saben si un repartidor está ausente un día |
| T-RRHH-C03 | PI-101 | Contratos y nóminas van a `docs` como documentos sensibles |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-RRHH-D01 | RF-04 | CRUD de empleados con filtros y paginación; DNI mal formado → 422 [P · PI-112] |
| T-RRHH-D02 | RF-118 | `mi-ficha`: el empleado ve solo la suya y pide o retira sus ausencias |
| T-RRHH-D03 | RF-118 | Aprobar o rechazar ausencias; aprobar una ya rechazada → 409 |
| T-RRHH-D04 | RF-118 | Horario de un empleado: leer y sustituir |
| T-RRHH-D05 | PI-101 | Subir y descargar documentos del empleado |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-RRHH-E01 | P-05 | Sin permiso sensible, ni los jefes ven fichas ni documentos de RR. HH. |
| T-RRHH-E02 | P-18 | RR. HH. no es departamento: no hay rol «jefe de RR. HH.» |
| T-RRHH-E03 | — | Un jefe ve los horarios de su departamento y no los de otro |
| T-RRHH-E04 | — | Un empleado no puede aprobar sus propias ausencias |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-RRHH-F01 | P-05 | Cada consulta de una ficha o de ausencias queda en la auditoría |
| T-RRHH-F02 | RNF-08 | Dar de baja no borra horarios, ausencias ni documentos |

## Aviso

Los casos que validan DNI, firma o datos legales del contrato quedan **[PROVISIONAL · PI-112]**:
se comprueba que el dato se protege, no que el formato sea legalmente suficiente.
