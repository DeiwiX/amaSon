# Catálogo de pruebas · Gestión documental (`docs`) y SFTP

**Responsable:** David · **Revisa:** Carlos · **Requisitos:** RF-02, RF-102, RF-103, RF-106, RF-108,
RF-141, RF-16, RN-18, RN-24, RNF-08, RNF-17, P-03, P-08, P-16, PI-93, PI-98, ADR-0020

## Lo que ya hay

- Unitarias (12). `modulos/docs/tests/bd_real.rs` e `interfaz_real.rs`;
  `crates/api/tests/docs_real.rs`; `crates/sftp/tests/sftp_real.rs`.
- Frontend: `docs.page.spec.ts` y el visor.

## Casos

Marca: **[P]** provisional, **(hay)** ya cubierto.

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-A01 | RF-102 | Nombres de carpeta y documento: sin `..`, `/`, caracteres de control ni nombres reservados de Windows |
| T-DOCS-A02 | RF-02 | Tipos admitidos (Excel, Word, PDF, imágenes…) y tamaño máximo |
| T-DOCS-A03 | PI-93 | La papelera caduca a la semana (fecha calculada, no reloj real) |
| T-DOCS-A04 | P-16 | El permiso se decide por el departamento dueño de la carpeta, no por documento |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-B01 | RF-102 | Árbol de carpetas por departamento; mover una carpeta no crea ciclos |
| T-DOCS-B02 | RF-106 | Subir una versión nueva conserva las anteriores |
| T-DOCS-B03 | RF-103 | Buscar por nombre, propiedad libre, vínculo (cliente, pedido, empleado) y combinaciones |
| T-DOCS-B04 | ADR-0020 | El fichero se guarda en disco con su huella; al descargarlo se comprueba la huella y, si no coincide, error (no se sirve un fichero dañado) |
| T-DOCS-B05 | RN-18 | Nada se borra solo: la papelera solo se vacía a mano (decisión del 16 dic) |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-C01 | — | El correo guarda y lee adjuntos por la interfaz (hay) |
| T-DOCS-C02 | RF-118 | RR. HH. archiva contratos y nóminas por la interfaz con permiso sensible |
| T-DOCS-C03 | RF-137 | Flota guarda la factura de un mantenimiento por la interfaz |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-D01 | RF-02 | Subir, descargar (`/contenido`) y comprobar que los bytes coinciden |
| T-DOCS-D02 | RF-02 | Dar de baja → papelera; restaurar; eliminar definitivamente |
| T-DOCS-D03 | — | `POST /docs/papelera/vaciar` vacía solo lo de la papelera |
| T-DOCS-D04 | RF-102 | Vínculos: añadir y quitar; un vínculo a un registro inexistente → 422 |
| T-DOCS-D05 | — | Nombre repetido en la misma carpeta → 409 |
| T-DOCS-D06 | — | Fichero vacío, demasiado grande o de tipo no permitido → 422 con `campo` |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-E01 | RF-16 | Empleado de otro departamento sin concesión no ve la carpeta (403 o no aparece) |
| T-DOCS-E02 | RF-108, RN-24, P-03 | Jefe ve las carpetas de todos y solo modifica las de su departamento |
| T-DOCS-E03 | RF-108 | Con concesión del superadmin, el jefe modifica en ese otro departamento concreto |
| T-DOCS-E04 | P-08 | Solo superadmin, admin y el jefe de su departamento eliminan definitivamente |
| T-DOCS-E05 | P-05 | Los documentos de RR. HH. no los ve un jefe por el acceso transversal |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-F01 | RF-106 | Consultar, descargar, modificar, mover y eliminar quedan en la auditoría |
| T-DOCS-F02 | RNF-08 | Si falla la escritura en disco, no queda la fila en BD (y al revés) |
| T-DOCS-F03 | RNF-08 | Dos subidas a la vez de versión del mismo documento no pierden ninguna |

### G. SFTP (RF-141, RNF-17)

| ID | Requisito | Caso |
|---|---|---|
| T-DOCS-G01 | RF-141 | Entrar por SFTP con la cuenta corporativa; con contraseña mala no entra (hay en parte) |
| T-DOCS-G02 | RF-141 | Subir y bajar por SFTP da el mismo fichero que por la aplicación |
| T-DOCS-G03 | RF-141 | Los mismos permisos que la API: sin acceso a la carpeta, SFTP no la lista ni deja escribir |
| T-DOCS-G04 | RF-141 | Lo hecho por SFTP queda en la misma auditoría |
| T-DOCS-G05 | — | Rutas con `..` o enlaces no salen de la raíz |
| T-DOCS-G06 | RF-141, RF-150 | Las carpetas raíz sin departamento («Clientes y empresas») salen en `/` para quien tiene privilegio, se puede crear y subir dentro, y quien no lo tiene no las ve |

### H. Frontend (Juanjo, ver [frontend.md](frontend.md))

Pantalla de documentos, visor, edición de Excel y Word, arrastrar y soltar.
