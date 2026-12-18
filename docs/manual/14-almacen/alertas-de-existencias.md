---
id: almacen.alertas
titulo: Atender las alertas de existencias bajas y cambiar el mínimo
roles: [almacén, jefes de departamento, administración]
requisitos: [RF-117, RF-113, PI-100, RNF-05]
pi_abiertos: []
pantallas: [almacen]
estado: borrador
version_erp: "2026-12-18"
---

# Atender las alertas de existencias bajas y cambiar el mínimo

**Para qué sirve.** Enterarte de qué artículos se están acabando y decidir el mínimo de cada uno.

**Antes de empezar.** Cualquiera que vea el almacén ve las alertas. Marcarlas como atendidas y cambiar
el mínimo lo hacen el personal de almacén, su jefe y administración.

## Cómo saltan

Cuando un movimiento deja un artículo por debajo de su **mínimo**, se abre una alerta. El mínimo es el
propio del artículo o, si no tiene, el **general** (50 unidades), que solo cambia el superadministrador
en Configuración. Hay como mucho una alerta abierta por artículo y almacén.

## Atender una alerta

1. Abre la pestaña «Alertas». El número junto al nombre es el de alertas abiertas.

   ![Alertas abiertas](../capturas/almacen/05-alertas.jpg)

2. Cuando lo hayas resuelto (has pedido más, o has decidido que no hace falta), pulsa «Marcar como
   atendida». Para verlas después, elige «Atendidas» en el filtro.

Una alerta **no se cierra sola** al reponer: alguien tiene que marcarla, para que el aviso no se pierda
sin que nadie lo vea.

## Pedir más al proveedor

Si tienes permiso para crear pedidos de compra, cada alerta tiene el botón «Pedir al proveedor». Abre
un pedido de compra nuevo con ese artículo como primera línea y ese almacén como destino. Elige el
proveedor, ajusta la cantidad y guárdalo como en [Pedidos de compra](../16-compras/pedidos-de-compra.md).

## Cambiar el mínimo de un artículo

1. En «Alertas», pulsa «Cambiar mínimo»; o en «Existencias», pulsa la fila del artículo.
2. Abajo del panel, escribe el nuevo mínimo y pulsa «Guardar mínimo». Para volver al general, deja el
   campo **vacío** y pulsa «Guardar mínimo».
3. Si con el mínimo nuevo el artículo queda por debajo, se abre una alerta.

## Preguntas frecuentes

**¿Me llega un aviso cuando salta una alerta?** Sí: cuando se abre una alerta, quien puede atenderla
en el departamento de almacén recibe un aviso en la campana. Solo uno por alerta, aunque el artículo
siga bajando.
