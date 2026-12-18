---
id: marketplace.vender-productos
titulo: Vender tus productos en el Marketplace
roles: [cliente registrado]
requisitos: [RF-146, RF-142, RF-143, RF-88, RF-106]
pi_abiertos: [PI-09, PI-119, PI-112]
pantallas: [mis-productos]
estado: provisional
version_erp: "2026-12-18 (datos ficticios)"
---

# Vender tus productos en el Marketplace

> **[PROPUESTA · RF-146]** Falta que Ventas confirme los vendedores externos (PI-09). De momento no
> hay comisiones ni pagos a vendedores (PI-119, PI-112).

**Para qué sirve.** Para que amaSón venda en su Marketplace algo que tienes tú. Rellenas la ficha
del producto, amaSón la revisa y, cuando la publica, aparece en el escaparate. Cuando alguien lo
compra, Logística pasa a recogerlo a tu dirección.

**Antes de empezar.** Necesitas tu cuenta de cliente, que te da administración cuando aceptan tu
solicitud de alta (ver «Solicitar el alta como cliente»).

## Pasos

1. En el menú, entra en **«Mis productos»** y pulsa **«Proponer un producto»**.
2. Rellena la ficha: nombre, descripción para el comprador y precio sin IVA. La marca, el código de
   barras, el peso y las medidas son opcionales, pero ayudan a calcular el envío.

   ![Ficha de un producto nuevo](../capturas/marketplace/12-proponer-producto.jpg)

3. Pulsa **«Enviar a revisión»**. El producto queda **«Pendiente de revisión»** y amaSón recibe un
   aviso.

   ![Lista de productos con su estado](../capturas/marketplace/13-mis-productos.jpg)

4. Cuando amaSón lo revise te llega un aviso:
   - **«A la venta»**: ya está en el escaparate, con su código de artículo (ART-…). amaSón decide el
     precio final y el IVA; si cambia tu precio, lo ves en la lista.
   - **«Rechazado»**: debajo del nombre ves el motivo. Pulsa **«Corregir»**, cambia lo que te piden
     y vuelve a enviarlo.

## Retirar un producto

Pulsa **«Retirar»** en su fila. Si estaba a la venta, deja de verse en el escaparate al momento.
Las compras que ya se hicieron siguen su curso.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Tu cuenta no tiene ficha de cliente» | Administración aún no ha completado tu ficha | Habla con amaSón |
| «Escribe el precio en euros, por ejemplo 12,50» | El precio no se entiende | Usa solo números y una coma para los céntimos |
| «Solo se corrige un producto pendiente o rechazado» | Ya está a la venta | Retíralo y propón uno nuevo |
