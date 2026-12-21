# Catálogo de pruebas · Avisos (`notif`) y eventos en tiempo real

**Responsable:** David · **Revisa:** Kenneth · **Requisitos:** RF-55, RF-88, RF-130, RF-41, RF-132,
RNF-12, RNF-17 (WebSocket), RNF-08, PI-77, PI-86, PI-107

## Lo que ya hay

Unitarias (9), `modulos/notif/tests/bd_real.rs`, `crates/api/tests/notif_real.rs` y
`eventos_real.rs` (WebSocket).

## Casos

Marca: **[P]** provisional, **(hay)** ya cubierto.

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-NOTIF-A01 | PI-116 | `rellenar` sustituye `{datos}` y deja intacto lo que no es dato |
| T-NOTIF-A02 | RNF-12 | Prioridad: los avisos críticos (cancelación en reparto) se marcan como tales |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-NOTIF-B01 | — | Resumen de no leídos y no confirmados por usuario correcto |
| T-NOTIF-B02 | RNF-08 | Leer y confirmar no borran el aviso |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-NOTIF-C01 | — | Un aviso creado dentro de la transacción de otro módulo desaparece si esa transacción falla |
| T-NOTIF-C02 | RF-88 | Aviso al cliente no registrado por el canal `correo` [P · PI-86] queda como enviado |
| T-NOTIF-C03 | — | Avisos a todos los de un departamento o permiso llegan a cada uno una sola vez |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-NOTIF-D01 | — | Listar los míos con filtros (leído, tipo), leer uno, leer todos, confirmar |
| T-NOTIF-D02 | — | Confirmar un aviso que no lo exige → 409 o sin efecto, según contrato |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-NOTIF-E01 | — | Nadie lee ni confirma avisos de otro usuario (404 para no revelar que existe) |

### G. Tiempo real (RNF-12, RNF-17)

| ID | Requisito | Caso |
|---|---|---|
| T-NOTIF-G01 | RNF-17 | `GET /eventos` sube a WebSocket solo con token válido (hay) |
| T-NOTIF-G02 | RNF-12 | Un aviso nuevo llega por el WebSocket en menos de 1 s en local |
| T-NOTIF-G03 | — | Un usuario no recibe eventos de otro |
| T-NOTIF-G04 | — | Al cerrar sesión o dar de baja, el WebSocket se corta |
| T-NOTIF-G05 | — | Reconexión: lo que llegó con el socket cerrado se recupera con el listado |
