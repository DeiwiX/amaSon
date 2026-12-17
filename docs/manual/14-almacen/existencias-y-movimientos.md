---
id: almacen.existencias
titulo: Consultar existencias y registrar movimientos de almacén
roles: [almacén, jefes de departamento, administración, compras, ventas, contabilidad, logística]
requisitos: [RF-30, RF-31, RF-114, PI-16, PI-18, PI-19, PI-22, PI-97, RNF-01, RNF-05, RNF-08]
pi_abiertos: []
pantallas: [almacen]
estado: borrador
version_erp: "2026-12-17"
---

# Consultar existencias y registrar movimientos de almacén

**Para qué sirve.** Ver cuántas unidades hay de cada artículo, cuántas están reservadas y cuántas quedan
libres, y apuntar lo que entra y lo que sale del almacén.

**Antes de empezar.** Entra en **Almacén** (menú «Operaciones»). Todos los departamentos pueden
consultar; registrar movimientos solo lo hacen el personal de almacén, su jefe y administración.
Solo salen los artículos que amaSón guarda en su almacén: los que envía el proveedor directamente no
tienen existencias.

## Consultar las existencias

1. La pestaña «Existencias» es una tabla como la de Excel: artículo, lo que **hay**, lo **reservado**,
   lo **disponible**, el **mínimo** y si está bien o **bajo mínimo** (en rojo).

   ![Existencias con dos artículos bajo mínimo](../capturas/almacen/01-existencias.jpg)

2. Para buscar, escribe parte del código, el nombre, el EAN o el fabricante. Marca «Solo bajo mínimo»
   para ver solo los que hay que reponer. Los filtros se combinan; «Quitar filtros» los borra todos.

## Registrar un movimiento

1. Pulsa la fila del artículo (o «Registrar movimiento» arriba a la derecha, y busca el artículo
   escribiendo al menos dos letras).
2. Elige el **tipo**:
   - **Entrada** o **Devolución**: suman.
   - **Salida** o **Merma** (rotura, pérdida): restan.
   - **Ajuste**: corrige un error; en negativo para restar.
   - **Inventario (recuento)**: escribe las unidades que has **contado**. La aplicación apunta la
     diferencia con lo que había.
3. Si sabes en qué hueco está, elige la **ubicación** (no es obligatoria).
4. Escribe las unidades y, si quieres, una observación (por ejemplo el número de pedido). Pulsa
   «Registrar».

   ![Salida de 100 unidades desde la ubicación A-01-01](../capturas/almacen/02-registrar.jpg)

5. Arriba del panel verás cuántas unidades quedan. Si han bajado del mínimo, se abre una **alerta**
   y el número de la pestaña «Alertas» sube.

   ![Movimiento registrado con alerta nueva](../capturas/almacen/03-registrado.jpg)

## Ver el historial

En el panel del artículo, pulsa «Ver sus movimientos», o abre la pestaña «Movimientos» y filtra por
tipo y fechas. Las entradas salen en verde (+) y las salidas en rojo (−). La columna «Origen» dice si se
apuntó a mano, por un recuento o desde una compra o un albarán.

![Movimientos de un artículo](../capturas/almacen/04-movimientos.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «No hay tantas unidades: hay N» | La salida dejaría las existencias en negativo | Revisa la cantidad o haz antes un recuento |
| «El recuento coincide con lo que había» | Lo contado es igual a lo que dice la aplicación | Nada: no se apunta ningún movimiento |
| «Escribe un número entero» | Has puesto decimales o letras | Las existencias son siempre unidades enteras |
| No ves «Registrar movimiento» | Tu rol solo consulta | Pídeselo a alguien de almacén |

## Preguntas frecuentes

**¿Puedo borrar un movimiento que he apuntado mal?** No. Para no perder información, los movimientos
no se cambian ni se borran: registra un **ajuste** que lo corrija.

**¿Por qué «Reservado» sale a 0?** Las reservas de los pedidos aún no se descuentan solas; llegarán
cuando los pedidos pasen por el almacén.
