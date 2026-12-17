---
id: compras.facturas
titulo: Registrar facturas de proveedor y sus pagos
roles: [administracion, contabilidad, jefe_departamento]
requisitos: [HU-49, PI-101]
pi_abiertos: [PI-112, PI-113]
pantallas: [compras-facturas]
estado: provisional
version_erp: "2026-12-17"
---

# Registrar facturas de proveedor y sus pagos

**Para qué sirve.** Apuntar las facturas que mandan los proveedores, saber qué está pagado y qué no,
registrar los pagos y consultar el IVA soportado de cada trimestre.

**Antes de empezar.** Entra en **Compras** y pulsa **Facturas de proveedor**. Desde la ficha de un
pedido de compra, **Registrar factura** abre el alta con el pedido y el proveedor ya puestos.

1. El listado muestra cada factura con su total, lo pagado y el estado del pago (pendiente, pagada en
   parte, pagada o vencida). Filtra por número, proveedor o estado.

   ![Facturas de proveedor e IVA soportado del trimestre](../capturas/compras/04-facturas.jpg)

2. **Registrar factura**: elige el proveedor, escribe el número de su factura, las fechas, el total y
   el desglose de IVA (base y cuota de cada tipo). Si las bases más las cuotas no suman el total, no
   se guarda. Si la factura es de un pedido, avisa cuando no cuadra con lo recibido.
3. En la ficha de la factura, **Registrar pago** con el importe, la fecha, el método y una referencia.
   Un pago no puede pasar de lo que queda por pagar. Los pagos son datos sensibles: cada consulta
   queda registrada.

   ![Ficha de una factura pagada en parte](../capturas/compras/05-factura.jpg)

4. La tarjeta **IVA soportado** suma la base y la cuota de cada tipo en el año y trimestre elegidos.

Las facturas y los pagos no se borran, y una factura con pagos ya no se corrige
**[PROVISIONAL · PI-112]**.

> Capturas hechas con datos ficticios en el modo simulado.
