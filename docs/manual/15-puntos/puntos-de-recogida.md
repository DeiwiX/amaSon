---
id: puntos.gestion
titulo: Gestionar los puntos de recogida
roles: [administrador, administrativo, jefe_departamento, ventas, logistica, almacen]
requisitos: [RF-58, RF-17, RN-13]
pi_abiertos: [PI-42]
pantallas: [puntos]
estado: borrador
version_erp: "2026-12-21"
---

# Gestionar los puntos de recogida

**Para qué sirve.** Consultar los comercios que hacen de punto de recogida, cambiar sus datos,
condiciones y horario, dejar de ofrecerlos a los clientes, darlos de baja y vincular la cuenta con la
que el comercio entra a ver su punto.

**Antes de empezar.** Entra en **Puntos de recogida** (menú, apartado «Operaciones»). Lo ven
administración, administrativos, jefes, ventas, logística y almacén; solo algunos pueden cambiar cosas.

![Listado de puntos de recogida](../capturas/puntos/01-listado.jpg)

## Pasos

1. Busca el punto por código, nombre, correo o CIF. Con los desplegables eliges si ves los **de alta**,
   **de baja** o todos, y si se **ofrecen a clientes** o están desactivados.
2. Pulsa «Ficha» para ver sus datos, condiciones (capacidad, días de custodia y comisión), horario,
   cuenta del comercio y de qué solicitud salió. En **Actividad del punto** salen tres contadores:
   **servicios** (envíos dirigidos al punto, sin los cancelados), **entregados en el punto** (los que
   el repartidor ya ha dejado allí) y **recogidos por el cliente**.

   ![Ficha de un punto](../capturas/puntos/02-ficha.jpg)

3. Para cambiar algo, pulsa «Modificar», cambia los campos y el horario y pulsa «Guardar». En el horario
   cada día admite hasta 4 turnos; un día sin turnos es un día cerrado. «Copiar el lunes al resto de
   laborables» ahorra escribirlo cinco veces.

   ![Modificar un punto](../capturas/puntos/03-modificar.jpg)

4. **Dejar de ofrecer a clientes** lo quita de la lista que ven los clientes, pero sigue de alta.
   **Volver a ofrecer** lo deshace.
5. **Dar de baja** guarda la ficha y se puede **reactivar**. Solo un punto de baja se puede **eliminar**
   para siempre: pide una segunda confirmación y la ficha queda copiada en la auditoría.
6. **Vincular una cuenta**: busca la cuenta de tipo comercio por su correo o nombre y pulsa «Vincular».
   Si no existe, créala antes en «Usuarios y roles».

## Dar de alta un punto nuevo

Un punto no se crea a mano: sale de la solicitud del comercio (RN-13). Abre **Solicitudes**, elige la
del comercio, marca «Punto de recogida», rellena capacidad, condiciones y horario y acéptala. Al
terminar, el aviso trae un enlace para abrir la ficha del punto.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «la cuenta ya está vinculada a otro punto» | Cada cuenta de comercio es de un solo punto. | Desvincúlala del otro punto o usa otra cuenta. |
| «el punto está dado de baja: reactívalo antes» | No se ofrece a clientes un punto de baja. | Pulsa «Reactivar» y después «Volver a ofrecer». |
| «Horario: hay turnos que se solapan» | Dos turnos del mismo día se pisan. | Corrige las horas de ese día. |

## Preguntas frecuentes

**¿Qué paquetes hay ahora en un punto?** Los ve el comercio en **Mi punto** (RF-64); en Logística
salen en la bandeja de órdenes con el estado **En el punto de recogida**.
