---
id: facturacion.tipos-de-impuesto
titulo: Dar de alta y cerrar tipos de impuesto
roles: [Administrador, Contabilidad, Jefe de departamento de Contabilidad]
requisitos: [PI-104, RF-126, RF-18, RN-22, RNF-05, RF-106]
pi_abiertos: []
pantallas: [catalogo/impuestos]
estado: borrador
version_erp: "2026-12-17"
---

# Dar de alta y cerrar tipos de impuesto

**Para qué sirve.** Mantener la lista de impuestos (IVA general, reducido, superreducido, exento…)
que se puede poner en los artículos. Cuando cambia un IVA, se da de alta el tipo nuevo y se cierra el
anterior: los pedidos y facturas ya hechos conservan el porcentaje que tenían.

**Antes de empezar.** Ver la lista puede cualquiera que consulte artículos. Darlos de alta o cambiarlos
solo Administración y Contabilidad (y el jefe de Contabilidad); a ellos les sale «Impuestos» en el
menú, en **Gestión**.

## Pasos

1. Pulsa «Impuestos» en el menú. Verás cada tipo con su código, nombre, porcentaje, desde y hasta
   cuándo vale, y si está **Vigente**, **Cerrado** o es **Futuro** (aún no ha empezado). Marca «Solo
   los vigentes hoy» para ver solo los que se pueden poner ahora en un artículo.

   ![Lista de tipos de impuesto](../capturas/impuestos/01-tipos-de-impuesto.jpg)

2. Para dar de alta uno, pulsa «Nuevo tipo», rellena código (por ejemplo `IVA5`), nombre, porcentaje
   (entre 0 y 100, hasta dos decimales) y desde cuándo vale. «Vigente hasta» es opcional. Pulsa «Guardar».

   ![Formulario de un tipo nuevo](../capturas/impuestos/02-nuevo-tipo.jpg)

3. Para cambiar el nombre o la fecha de fin, pulsa «Modificar» en su fila. El código y el porcentaje
   no se pueden cambiar.

   ![Modificar un tipo de impuesto](../capturas/impuestos/03-modificar-tipo.jpg)

4. Para dejar de usar un tipo, pulsa «Cerrar hoy»: hoy será su último día y desde mañana no se podrá
   poner en artículos nuevos.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Ya existe un tipo con ese código» | El código está cogido, aunque el tipo esté cerrado | Usa otro código, por ejemplo con el año |
| Un mensaje en rojo bajo el porcentaje | Está fuera de 0–100 o tiene más de dos decimales | Corrígelo; puedes escribir la coma |
| No ves «Nuevo tipo» ni los botones | Tu cuenta solo puede consultar | Pídelo a Administración o Contabilidad |

## Preguntas frecuentes

**¿Por qué no puedo cambiar el porcentaje?** Porque los pedidos y las facturas copian el porcentaje
al hacerse. Si sube el IVA, da de alta otro tipo con el porcentaje nuevo y cierra el anterior.

**¿Se puede borrar un tipo?** No: se cierra. Así los pedidos antiguos siguen sabiendo qué impuesto llevaban.
