# Catálogo de pruebas · Marketplace [PROPUESTA · RL2]

**Responsable:** Carlos · **Revisa:** Kenneth · **Requisitos:** RF-142, RF-143, RF-144, RF-73,
RF-78, RF-26, RF-88, ADR-0015, ADR-0018, PI-09, PI-119–PI-124 (abiertos)

Todo este catálogo es **[PROPUESTA · RL2]**: se prueba lo que hay en `main`; si el alcance cambia
al cerrarse PI-09 o PI-124, se rehacen los casos.

## Lo que ya hay

Unitarias (11), `modulos/marketplace/tests/bd_real.rs`, `crates/api/tests/marketplace_real.rs`,
frontend (`carrito.service.spec.ts`, `marketplace-barra.spec.ts`, `mock-marketplace.spec.ts`).

## Casos

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-MKT-A01 | RF-142 | Disponibilidad: con existencias, bajo pedido o agotado según almacén |
| T-MKT-A02 | RF-143 | Plazo de entrega: días laborables desde la compra (salta fines de semana) |
| T-MKT-A03 | RF-78, RN-09 | Plazo de devolución leído del parámetro (14 por defecto): día N sí, día N+1 no. Ver aviso |

### B / C. Repositorio e interfaz

| ID | Requisito | Caso |
|---|---|---|
| T-MKT-C01 | RF-143 | Confirmar compra crea en **una** transacción pedido (canal `marketplace`), orden de envío y factura |
| T-MKT-C02 | RF-143 | Si falla cualquiera de los tres, no queda ninguno |
| T-MKT-C03 | ADR-0015 | El Marketplace no lee tablas de `envios` ni de `pedidos` (revisión de código o prueba de dependencias) |
| T-MKT-C04 | ADR-0018 | Aviso de Logística con firma válida se apunta; firma mala → 401; aviso repetido → idempotente |
| T-MKT-C05 | RF-150 | La compra crea, si falta, la carpeta «Facturas» de «Mis documentos» con la factura (una sola carpeta, sin duplicados); el cliente la descarga pero no la cambia ni la borra (409); una factura que falte se recoge al abrir «Mis documentos» |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-MKT-D01 | RF-142 | Escaparate público sin sesión: solo artículos de alta, con precio, impuesto y disponibilidad |
| T-MKT-D02 | RF-142 | Ficha de un artículo dado de baja → 404 |
| T-MKT-D03 | RF-143 | Comprar sin sesión → 401; carrito vacío o cantidad 0 → 422 |
| T-MKT-D04 | RF-144 | «Mis compras» con el estado de la orden de envío |
| T-MKT-D05 | RF-73 | Pedir devolución dentro de plazo; fuera de plazo o sin entregar → 409; segunda devolución en curso → 409 |
| T-MKT-D06 | — | Límite de peticiones en el escaparate público |
| T-MKT-D07 | RF-124, PI-59 | Pago en las pruebas de Redsys: aceptado → un solo pedido aunque se repita la vuelta; denegado, cancelado, firma falsa u otro importe → ningún pedido; artículo retirado mientras se paga → `sin_pedido` [P · PI-112] |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-MKT-E01 | — | Un cliente no ve las compras de otro |
| T-MKT-E02 | — | Un empleado sin rol de cliente no puede comprar (o según matriz) |

### G. Avisos

| ID | Requisito | Caso |
|---|---|---|
| T-MKT-G01 | RF-88, RF-144 | Cada cambio de estado de la orden genera un aviso al comprador [P · PI-122] |

## Aviso: plazo de devolución

RN-09 pide «máximo tres días» pendiente de validar (PI-55, PI-56) y el código siembra **14 días**
(desistimiento legal) por parámetro. Las pruebas no fijan ninguno de los dos: leen el parámetro.
Lo tiene que decidir el Product Owner.
