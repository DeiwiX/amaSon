---
id: almacen.almacenes
titulo: Dar de alta almacenes y organizar sus ubicaciones
roles: [jefes de departamento, administración]
requisitos: [RF-30, PI-17, PI-18, RNF-05, RNF-08]
pi_abiertos: []
pantallas: [almacen]
estado: borrador
version_erp: "2026-12-17"
---

# Dar de alta almacenes y organizar sus ubicaciones

**Para qué sirve.** Tener los datos del almacén (hoy hay uno, el centro logístico) y sus huecos
(pasillo-estante-hueco), para apuntar dónde se deja cada cosa.

**Antes de empezar.** Abre «Almacén» y la pestaña «Almacenes». Todos pueden consultarla; crear y
cambiar almacenes y ubicaciones solo lo hacen el jefe de almacén y administración.

## Ver un almacén

Pulsa «Ficha» en su fila. Ves las unidades que guarda, su fecha de alta, su dirección y sus
ubicaciones.

![Ficha del almacén con sus ubicaciones](../capturas/almacen/06-almacen-ficha.jpg)

## Dar de alta un almacén

1. Pulsa «Nuevo almacén».
2. Escribe el **código** (letras, números, guiones y puntos; se guarda en mayúsculas y no se puede
   cambiar después), el nombre y la dirección.
3. Pulsa «Dar de alta».

![Alta de un almacén](../capturas/almacen/07-nuevo-almacen.jpg)

## Ubicaciones

- **Añadir:** abajo de la ficha, escribe el código (por ejemplo `A-01-03`), elige el uso (artículos,
  paquetes, devoluciones, pedidos cancelados o muelle de carga) y, si quieres, la capacidad. Pulsa
  «Añadir».
- **Cambiar:** cambia el uso o la capacidad en la tabla y pulsa «Guardar» en su fila. Capacidad vacía
  = sin límite.
- **Borrar:** «Borrar» en su fila. Si algún movimiento ya la usó, no se puede: cambia su uso.

## Dar de baja o reactivar un almacén

Escribe el motivo y pulsa «Dar de baja». Solo se puede si el almacén está **vacío**. La baja se deshace
con «Reactivar» (filtra por «De baja» para verlo).

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «El almacén guarda existencias…» | No está vacío | Saca o mueve antes sus existencias |
| «Ya hay un almacén con el código…» | El código está repetido | Elige otro |
| «Esta ubicación ya aparece en movimientos…» | Se usó y se perdería el rastro | Cambia su uso en vez de borrarla |
| El código postal se marca en rojo | En España son 5 dígitos | Corrígelo |
