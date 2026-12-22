# ADR-0028 · Pago con tarjeta en el entorno de pruebas de Redsys

**Estado:** Propuesto, provisional (PI-112). Petición de Carlos del 22 dic 2026.

## Contexto

Redsys es la pasarela del cliente (PI-59), pero el pago del Marketplace era una simulación nuestra.
Se quiere enseñar un pago con el simulador de Redsys sin mover dinero. El servidor solo se ve en la
red local (RNF-18), así que Redsys no puede llamarlo para notificar el resultado.

## Decisión

1. **Solo pruebas.** La dirección (`sis-t.redsys.es`), el comercio y la clave son los genéricos que
   Redsys publica, y están en el código: no son un secreto y con ellos no se puede cobrar. Cobrar de
   verdad necesitaría otra decisión, credenciales en `.env` y validación legal (PI-112).
2. **Apagado por defecto.** Lo enciende el superadministrador en «Configuración» con
   `marketplace.redsys_pruebas`. Apagado, o sin Internet, queda la simulación de siempre.
3. **Por redirección**, en otra ventana del navegador: los datos de la tarjeta no pasan por amaSón.
   Firma `HMAC_SHA512_V2`, la vigente en la documentación de Redsys.
4. **El resultado llega por el navegador del cliente**, firmado por Redsys, a
   `/marketplace/pagos/vuelta`. Se comprueban firma, comercio, moneda e importe.
5. **El pedido se crea al volver con el pago aceptado.** Antes solo se ensaya la compra y se guarda lo
   pedido en `marketplace_pago`. Así no hay pedidos sin pagar ni unidades retenidas.

## Consecuencias

- **Choca con RNF-18**, que solo admite Internet para la base de datos y Gmail: hace falta que el
  Product Owner acepte esta excepción. El servidor no se conecta a Redsys; lo hace el navegador.
- Si el cliente paga y cierra la ventana antes de que Redsys lo devuelva, el pago queda `pendiente` y
  no hay pedido.
- Si al volver ya no quedan unidades o ha cambiado el precio, el pago queda `sin_pedido`, con el
  motivo y su apunte de auditoría. El reembolso no se pide a Redsys.
- Solo cubre la tarjeta en las compras del Marketplace. Los envíos directos (RF-145), los de la API y
  los reembolsos siguen simulados.
