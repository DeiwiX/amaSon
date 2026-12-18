---
id: marketplace.publicar-productos
titulo: Revisar y publicar los productos de los clientes
roles: [administrador]
requisitos: [RF-146, RF-142, RF-143, RF-106]
pi_abiertos: [PI-09, PI-119, PI-112]
pantallas: [marketplace-productos]
estado: provisional
version_erp: "2026-12-18 (datos ficticios)"
---

# Revisar y publicar los productos de los clientes

> **[PROPUESTA · RF-146]** Falta que Ventas confirme los vendedores externos (PI-09).
> **[PROVISIONAL · PI-119]** Al publicar, el cliente queda como proveedor del artículo (se le
> reconoce por su DNI o CIF) y su precio, como precio de compra, sin comisión.

**Para qué sirve.** Para decidir qué productos de los clientes se venden en el Marketplace.

**Antes de empezar.** Necesitas el permiso `marketplace.productos_publicar` (administración). Cada
vez que un cliente envía una ficha te llega un aviso.

## Pasos

1. En el menú, entra en **«Productos de clientes»**. Salen primero los pendientes.
2. Pulsa **«Abrir»** en el producto. Ves la ficha que rellenó el cliente.

   ![Ficha del producto con los datos para publicarlo](../capturas/marketplace/14-revisar-producto.jpg)

3. Para **publicarlo**, elige el IVA y, si quieres, otro precio de venta sin IVA (vacío: el del
   cliente) y un código propio. Pulsa **«Publicar»**. Se crea el artículo en el catálogo, con la
   mercancía en el local del cliente, y ya sale en el escaparate.

   ![Producto publicado con su código de artículo](../capturas/marketplace/15-producto-publicado.jpg)

4. Para **rechazarlo**, escribe el motivo (lo lee el cliente) y pulsa **«Rechazar»**. El cliente
   puede corregirlo y volver a enviarlo.

## Retirar un producto de la venta

Cambia el filtro a **«A la venta»**, abre el producto, escribe el motivo y pulsa **«Retirar de la
venta»**. El artículo se da de baja en el catálogo y el cliente recibe un aviso.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Explica al cliente el motivo» | Rechazar o retirar exige motivo | Escríbelo |
| «Ya existe un artículo con ese EAN» o «… con ese código» | El catálogo ya lo tiene | Cambia el código o rechaza el producto |
| «El cliente no tiene ninguna dirección» | No se sabría dónde recogerlo | Completa la ficha del cliente en «Clientes» |
| «Ya hay otro proveedor con el correo de este cliente» | Hay un proveedor con su correo pero otro CIF | Revísalo con Compras |
