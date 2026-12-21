---
id: usuarios.auditoria
titulo: Consultar la auditoría y la actividad de cada empleado
roles: [Superadministrador, Administrador, Jefe de departamento]
requisitos: [RF-106, RNF-13, RNF-05]
pi_abiertos: [PI-112]
pantallas: [auditoria]
estado: provisional
version_erp: "2026-12-21"
---

# Consultar la auditoría y la actividad de cada empleado

**Para qué sirve.** Saber **quién hizo qué y cuándo** en el ERP: altas, cambios y bajas de datos,
roles y permisos concedidos o retirados, descargas de documentos, **fichas de clientes y proveedores
que se abren**, entradas y salidas de la sesión (también los intentos fallidos) y todo lo que el
sistema denegó por falta de permiso, también las consultas. Una consulta denegada aparece como
«Consulta de /ruta», con la dirección que se pidió y, en «Detalle», el permiso que faltaba. Se puede ver todo junto o **la actividad de un
empleado concreto**. Los apuntes se conservan un año (PI-94).

> **Provisional (PI-112).** La auditoría de la actividad de los trabajadores está pendiente de
> validación legal. Hasta entonces, úsala solo para lo que se necesite y con la plantilla informada.

**Lo que no es.** No registra cada pantalla ni cada listado que abre el empleado, sino las acciones
que hace y las fichas de datos personales que consulta. Del
correo no se guarda el contenido ni los destinatarios, por protección de datos.

**Antes de empezar.** Entra en **Auditoría** (apartado «Administración»). Lo que ves depende de tu rol
(§8.1 de los requisitos, regla 11):

| Quién | Qué apuntes ve |
|---|---|
| Superadministrador y administrador | Todos |
| Jefe de departamento | Los de datos de su departamento y los de lo que hacen las personas de su departamento |

**Tu consulta también queda apuntada**: la auditoría es un dato sensible (P-05).

## Ver la actividad

La pantalla enseña los apuntes del más reciente al más antiguo, de 50 en 50 («Anterior» y «Siguiente»
abajo). Cada fila dice **cuándo**, **quién**, **qué acción** y en qué módulo, **sobre qué** dato y con
qué **resultado** («Hecho», «Denegado» o «Error»).

![Pantalla «Auditoría» con la actividad de todos](../capturas/auditoria/01-auditoria.jpg)

Pulsa «Actualizar» para ver lo que haya pasado desde que abriste la pantalla.

## Exportar a CSV o PDF

Con los filtros que tengas puestos, pulsa **«Exportar a CSV»** (se abre con Excel; las columnas van
separadas por punto y coma) o **«Exportar a PDF»** (una tabla apaisada, con los denegados en
negrita). Se exportan como mucho 10.000 apuntes, del más reciente al más antiguo, hasta el instante
en que hiciste la búsqueda. La descarga también queda apuntada en la auditoría.

## Ver solo lo que ha hecho un empleado

Hay tres formas:

1. Elige a la persona en el desplegable **Empleado**.
2. Pulsa su **nombre** en cualquier fila.
3. Desde **Usuarios y roles**, pulsa «Actividad» en la fila de la persona.

   ![Botón «Actividad» en la lista de cuentas](../capturas/auditoria/03-enlace-actividad.jpg)

El título cambia a «Auditoría · *nombre*». Combina el empleado con **Desde** y **Hasta** (fechas
incluidas), **Acción**, **Módulo** y **Resultado**. «Quitar filtros» vuelve a enseñarlo todo.

Pulsa «Detalle» para ver el apunte completo: el objeto afectado, la dirección IP y, campo a campo, el
valor de **antes** y el de **después**. Las contraseñas y los tokens nunca se guardan, y los documentos
de identidad aparecen ocultos en parte.

![Actividad de una empleada con el detalle de un alta de cliente](../capturas/auditoria/02-por-empleado.jpg)

## Lo que ve un jefe de departamento

Un jefe ve lo de su departamento y lo que hace su gente. En el desplegable **Empleado** solo aparecen
las personas que puede ver en «Usuarios y roles».

![Auditoría vista por la jefa de Almacén](../capturas/auditoria/04-jefe.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| No aparece «Auditoría» en el menú | Tu rol no tiene el permiso `ident.auditoria_ver` | Pídelo a administración |
| «No tienes permiso para esta acción» | Has pedido datos de otro departamento | Quita ese filtro |
| «debe ser posterior a «desde»» | La fecha «Hasta» es anterior a «Desde» | Corrige las fechas |
| Un empleado de otro departamento no tiene apuntes | Como jefe no ves su actividad | Pídelo a administración |

## Preguntas frecuentes

**¿Por qué salen tantas «Consulta · Auditoría»?** Porque cada vez que alguien abre o filtra la
auditoría queda apuntado. Filtra por **Acción** para quitarlas de la vista.

**¿Se pueden borrar o cambiar apuntes?** No. La auditoría solo se consulta (RNF-13).
