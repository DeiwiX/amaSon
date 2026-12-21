---
id: catalogo.articulos
titulo: Buscar artículos, darlos de alta y cambiar su precio
roles: [administracion, compras, jefe_departamento, ventas, almacen]
requisitos: [RF-05, RF-113, RF-114, RNF-01, RNF-05, PI-99]
pi_abiertos: [PI-99, PI-113, PI-119, PI-120]
pantallas: [catalogo-articulos]
estado: borrador
version_erp: "2026-12-18"
---

# Buscar artículos, darlos de alta y cambiar su precio

**Para qué sirve.** Encontrar un artículo del catálogo, ver quién nos lo vende, dar de alta uno nuevo
o cambiar su precio de venta.

**Antes de empezar.** Entra en **Artículos**, en el menú de Gestión. Todos los que consultan el
catálogo ven la lista; dar de alta y editar lo hacen Compras y Administración. Los precios van en
euros **[PROVISIONAL · PI-113]**.

## Pasos

1. Filtra la lista como en una hoja de Excel: escribe parte del nombre o del código, elige
   **Existencias** (con unidades en almacén o sin ellas) y pon un **Precio mínimo** y un **Precio
   máximo** en euros, con coma para los céntimos. Los filtros se combinan. **Quitar filtros** los
   borra todos.
2. Pulsa el título de una columna (**Código**, **Artículo** o **Precio**) para ordenar la página por
   ella; vuelve a pulsarlo para darle la vuelta.
3. **Ver ficha** enseña los datos del artículo y sus **Proveedores**. El marcado como **Preferente**
   es al que se compra **[PROVISIONAL · PI-99]**. El precio de compra solo lo ve quien mantiene los
   artículos.
4. **Nuevo artículo**: escribe el nombre, el precio de venta sin impuestos (por ejemplo `12,50`), el
   impuesto y, si quieres, el fabricante. Pulsa **Guardar**.
5. **Editar** en la fila de un artículo abre el mismo formulario con sus datos. Solo se guarda lo que
   cambias; un cambio de precio queda apuntado con el precio anterior y el nuevo (RF-05).
6. **Dónde está la mercancía** dice si la guarda amaSón o el vendedor
   **[PROVISIONAL · PI-119, PI-120]**.

> Capturas pendientes: se añadirán con datos ficticios cuando la pantalla esté revisada.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Escribe un importe, por ejemplo 12,50» | El precio del filtro no es un número | Corrígelo; mientras tanto ese filtro no se aplica |
| «El precio de venta no es válido…» | Has escrito un precio negativo o con letras | Escribe cero o más, con coma para los céntimos |
| No sale **Nuevo artículo** ni **Editar** | No tienes permiso para mantener artículos | Pídeselo a Administración |
