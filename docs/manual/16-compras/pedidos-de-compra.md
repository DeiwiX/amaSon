---
id: compras.pedidos
titulo: Pedir mercancía a un proveedor y registrar lo que llega
roles: [administracion, compras, jefe_departamento]
requisitos: [HU-49, RF-113, RF-114, PI-16, PI-99]
pi_abiertos: [PI-99, PI-113, PI-120]
pantallas: [compras]
estado: provisional
version_erp: "2026-12-17"
---

# Pedir mercancía a un proveedor y registrar lo que llega

**Para qué sirve.** Pedir artículos a un proveedor para tener existencias o para servir un pedido de
venta, seguir el pedido hasta que llega y apuntar la mercancía que entra en el almacén.

**Antes de empezar.** Entra en **Compras**, en el menú de Gestión. Solo se compra en euros
**[PROVISIONAL · PI-113]** y los artículos cuya mercancía guarda el vendedor no se compran
**[PROVISIONAL · PI-120]**.

1. El listado muestra los pedidos de compra con su proveedor, almacén, lo recibido y el estado. Filtra
   por código, artículo, estado, proveedor o fechas.

   ![Listado de pedidos de compra con sus estados](../capturas/compras/01-pedidos.jpg)

2. **Nuevo pedido de compra**: elige el proveedor y el almacén destino, escribe el pedido de venta si
   la compra es para servirlo y añade los artículos. El precio de compra y el IVA se copian del
   catálogo. **Guardar borrador** lo deja sin enviar.

   ![Alta de un pedido de compra](../capturas/compras/02-nuevo.jpg)

3. En la ficha del pedido, **Enviar** cuando se lo hayas mandado al proveedor y **Confirmar** cuando
   lo acepte. Un borrador se puede cancelar, reactivar o eliminar.
4. Cuando llega la mercancía, en **Registrar lo que llega** escribe el número del albarán del
   proveedor y cuántas unidades llegan de cada línea. Entran en el almacén destino y el pedido pasa a
   «Recibido en parte» o «Recibido». No se puede apuntar más de lo pedido.
   **[PROVISIONAL · D-01: la recepción la registra Compras]**

   ![Ficha de un pedido recibido en parte](../capturas/compras/03-pedido.jpg)

**Pedidos sin existencias.** El servidor revisa cada cierto tiempo los pedidos de venta en
preparación que no tienen existencias y crea un borrador de compra por pedido y proveedor preferente;
avisa a Compras, pero no lo manda al proveedor. **Revisar pedidos sin existencias** hace la revisión
en el momento. **[PROVISIONAL · PI-99, D-02]**

> Capturas hechas con datos ficticios en el modo simulado.
