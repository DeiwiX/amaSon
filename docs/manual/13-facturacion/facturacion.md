---
id: facturacion.facturas
titulo: Consultar las facturas, cobrar y rectificar
roles: [administracion, contabilidad, jefe_departamento]
requisitos: [RF-07, RF-123, PI-66, PI-102, PI-103, PI-104]
pi_abiertos: []
pantallas: [facturacion]
estado: borrador
version_erp: "2026-12-16"
---

# Consultar las facturas, cobrar y rectificar

**Para qué sirve.** Ver las facturas emitidas, saber qué está cobrado y qué no, descargar el PDF,
corregir una factura con una rectificativa y consultar el IVA de cada trimestre.

**Cómo salen las facturas.** Al cobrar un pedido al contado, la factura se emite automáticamente y
queda ligada al pedido. Los cobros de clientes con pagos acumulados o a plazos quedan a cuenta y
se aplican al facturar sus albaranes al vencer el periodo (un mes, salvo que se acuerde otro de hasta
tres). Las facturas se numeran por tipo y año sin saltos: `A2026-000001` las ordinarias y
`R2026-000001` las rectificativas.

**Antes de empezar.** Entra en **Facturación**, en el menú de Gestión.

1. En la pestaña **Facturas**, filtra por estado (pendiente, pagada, vencida, reembolsada…), tipo o fechas.
2. Pulsa una factura para ver su ficha: cliente, pedido, albaranes, líneas con su IVA, totales y cobros.
3. **Descargar PDF** baja la factura en PDF.
4. Si queda algo por cobrar, **Cobrar lo pendiente** apunta el cobro en efectivo.
5. Para corregir una factura emitida, pulsa **Rectificar**, escribe el motivo y pulsa
   **Emitir rectificativa**. Sale una factura de la serie R por el importe completo, en negativo. La
   original no cambia.
   Si la factura ya tiene rectificativas de reembolsos parciales, no se puede anular entera.
6. **Facturar periodos vencidos** adelanta lo que el servidor hace solo cada hora con los clientes de
   pagos acumulados o a plazos.

**Reembolsos.** Cuando se reembolsa un cobro, la factura cambia sola:

- Si con el reembolso se ha devuelto todo lo facturado, la factura pasa a **Reembolsada**.
- Si se devuelve solo una parte, sale sola una **rectificativa** de la serie R por lo devuelto, en
  negativo y con su IVA, que apunta a la factura original. La ficha de la factura la enseña en
  **Reembolsos parciales** y muestra cuánto se ha reembolsado.

Las pestañas **Albaranes** (cada salida de mercancía y la factura a la que apunta), **Cobros** e
**IVA** (base y cuota por trimestre y tipo) solo salen a quien tiene esos permisos.

> Capturas pendientes: se añadirán con datos ficticios en la próxima revisión del manual.

## Archivo de facturas

Cada vez que se entrega un pedido del Marketplace, su factura en PDF se guarda en «Documentos»,
en la carpeta **Facturación › Facturas** (de Contabilidad). Solo la ven los roles que pueden
consultar facturas (`facturacion.facturas_ver`) y la administración; quien gestiona la carpeta
puede dar acceso a otros desde «Documentos».

Lo mismo pasa con los pedidos que no son del Marketplace (teléfono, portal…) cuando alguien los
marca como «Recibido» en **Gestión › Pedidos**: la factura se archiva y el cliente recibe un aviso
y un correo con la factura en PDF. Solo se escribe a los clientes que tienen cuenta (RN-20); si el
pedido aún no tiene factura emitida, el correo va sin ella.

Además, el cliente tiene su propia copia en **Mis documentos › Facturas** (RF-150, 21 dic 2026):
la carpeta se crea con su primera compra en el Marketplace y en ella aparece cada factura emitida a
su nombre, solo para verla y descargarla. Ver [Documentos de cada cliente](../07-documentos/zonas-de-clientes.md).

