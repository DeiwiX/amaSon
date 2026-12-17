# Catálogo de pruebas · Facturación y pagos (`facturacion`)

**Responsable:** Carlos · **Revisa:** David · **Requisitos:** RF-07, RF-18, RF-71, RF-83, RF-85,
RF-86, RF-122, RF-123, RF-124, RF-126, RF-127, RN-12, RN-22, RN-23, P-09, P-17, PI-64, PI-66,
PI-101–PI-104, **[PROVISIONAL · PI-112]** (pago ficticio, datos legales del PDF)

## Lo que ya hay

Unitarias (9), `modulos/facturacion/tests/bd_real.rs`, `crates/api/tests/facturacion_real.rs`,
`core/mock/mock-facturacion.spec.ts`. La pantalla de facturación no tiene pruebas.

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-FACT-A01 | — | Numeración: serie por tipo y año (`A2026`, `R2026`), correlativa y sin huecos |
| T-FACT-A02 | — | Cambio de año: la serie empieza en 1 |
| T-FACT-A03 | PI-104 | Rectificativa: importes en negativo y referencia a la original |
| T-FACT-A04 | RF-85 | Estado de cobro: pendiente, parcial, cobrada y con reembolso según los cobros |
| T-FACT-A05 | RN-23 | Periodo de facturación: mes por defecto, hasta 3 meses; 4 → error |
| T-FACT-A06 | PI-101 | Resumen trimestral de IVA: bases y cuotas por tipo |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-FACT-B01 | RF-07 | Albarán vinculado al pedido; entregas parciales (PI-102) |
| T-FACT-B02 | RF-122 | Una factura agrupa varios albaranes del mismo cliente; de clientes distintos, no |
| T-FACT-B03 | — | Dos emisiones a la vez no repiten número (concurrencia) |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-FACT-C01 | RF-123, PI-66 | Al registrarse el pago de un pedido se emite sola la factura vinculada al pedido |
| T-FACT-C02 | PI-66 | Albaranes posteriores al pago apuntan a esa factura |
| T-FACT-C03 | RF-86, RN-12 | Cliente con cobro acumulado: no se factura al pagar, sino en el cierre del periodo |
| T-FACT-C04 | RF-143 | El Marketplace cobra por la interfaz [R] |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-FACT-D01 | RF-07 | Albaranes: crear, ver, entregar, anular; anular uno facturado → 409 |
| T-FACT-D02 | — | Facturas: emitir, ver, PDF (se descarga y es un PDF válido) |
| T-FACT-D03 | — | Una factura emitida no se edita ni se borra: `PATCH`/`DELETE` → 405 |
| T-FACT-D04 | PI-104 | Rectificar crea una factura `R` |
| T-FACT-D05 | RF-124 | Cobros totales y parciales; cobrar de más → 422 |
| T-FACT-D06 | RF-127 | Reembolsos y reclamaciones con sus estados |
| T-FACT-D07 | RN-23 | `facturas/cierre` factura el periodo; lanzarlo dos veces no duplica |
| T-FACT-D08 | RF-71 | `mis-facturas`: el cliente ve, descarga y paga solo las suyas |
| T-FACT-D09 | RF-85 | Filtrar pagadas y pendientes |
| T-FACT-D10 | PI-64 | Condiciones de cobro del cliente: leer y cambiar |
| T-FACT-D11 | RF-83 | Pago de servicios de envío y del transporte de devoluciones (cuando `envios` tenga tarifas, PR 100) [P · PI-15] |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-FACT-E01 | P-09 | Ventas consulta los albaranes de sus pedidos y recibe 403 al crearlos o anularlos |
| T-FACT-E02 | — | Contabilidad gestiona albaranes y facturas |
| T-FACT-E03 | P-17 | Solo administración, superadmin y jefes de contabilidad y ventas cambian condiciones de cobro |
| T-FACT-E04 | P-05 | Datos de pago solo con permiso sensible |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-FACT-F01 | RF-106 | Emisión, cobro, reembolso y rectificación en la auditoría |
| T-FACT-F02 | RNF-08 | Si falla la emisión a medias, no queda número consumido ni factura a medias |

### H. Frontend

Pantalla de facturación y «Mis facturas»: Juanjo, ver [frontend.md](frontend.md).

## Aviso

Cobros con tarjeta ficticios y PDF sin menciones legales: **[PROVISIONAL · PI-112]**.
