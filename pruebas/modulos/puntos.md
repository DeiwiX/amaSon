# Catálogo de pruebas · Puntos de recogida (`puntos`)

**Responsable:** Kenneth · **Revisa:** Carlos · **Requisitos:** RF-58, RF-61, RF-63, RF-64, RF-17,
RF-57, RN-03, RN-13, P-14, PI-41–PI-47, **[PROVISIONAL]** PI-42

## Lo que ya hay

Unitarias (9), `modulos/puntos/tests/bd_real.rs`, `crates/api/tests/puntos_real.rs`. Las pantallas
de puntos se están haciendo ahora en otro trabajo; sus casos H se escriben con ellas.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-PUN-A01 | RF-58 | Horario semanal sin solapes y con horas válidas |
| T-PUN-A02 | — | Capacidad máxima de paquetes del punto (si está en el modelo) |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-PUN-B01 | RF-58 | Alta desde una solicitud aprobada (RN-13), cambio, activar, desactivar, baja, reactivar, eliminar |
| T-PUN-B02 | RF-63 | Solo los activos y de alta salen como disponibles |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-PUN-C01 | RF-17 | La dirección viene de `terceros` y la cuenta del comercio de `ident` |
| T-PUN-C02 | PI-114 | Un punto de alta cuenta como colaborador validado para el correo |
| T-PUN-C03 | RF-64 | Paquetes del punto: dejar y recoger (cuando `envios` lo tenga) |
| T-PUN-C05 | RF-61 | La solicitud de un comercio para ser punto entra en la cola de `terceros` |
| T-PUN-C04 | RF-57, RN-03 | El punto no admite una devolución sin pago exigible [P · PI-112] |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-PUN-D01 | RF-58 | CRUD y activar/desactivar por la API |
| T-PUN-D02 | — | Dar y quitar la cuenta del comercio |
| T-PUN-D03 | RF-63 | `disponibles`: público, con filtro por código postal o población |
| T-PUN-D04 | — | `mi-punto` para el comercio |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-PUN-E01 | RN-13 | Solo administración da de alta comercios |
| T-PUN-E02 | P-14 | El comercio ve de cada paquete solo código, nombre del destinatario y estado |
| T-PUN-E03 | — | Un comercio no ve otro punto |

### H. Frontend (Kenneth)

| ID | Requisito | Caso |
|---|---|---|
| T-PUN-H01 | RF-58 | Gestión de puntos para administración |
| T-PUN-H02 | RF-63 | Consulta pública de puntos disponibles |
| T-PUN-H03 | P-14 | «Mi punto» del comercio |

## Pendiente de decidir

PI-42 (criterios para aprobar un comercio): solo se prueba que lo aprueba administración.
