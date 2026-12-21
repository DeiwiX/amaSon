---
id: usuarios.auditoria
titulo: Consultar la auditoría y la actividad de cada empleado
roles: [Superadministrador, Administrador]
requisitos: [RF-106, RNF-13, RNF-05]
pi_abiertos: [PI-112]
pantallas: [auditoria]
estado: provisional
version_erp: "2026-12-21"
---

# Consultar la auditoría y la actividad de cada empleado

**Para qué sirve.** Saber **quién hizo qué y cuándo** en el ERP: entradas y salidas de la sesión
(también los intentos fallidos, y por qué vía: aplicación, web o SFTP), **correos enviados y
recibidos**, **operaciones por FTP/SFTP** (subir, descargar, crear carpeta, renombrar y borrar), altas,
cambios y bajas de datos, roles y permisos concedidos o retirados, descargas de documentos, **fichas de
clientes y proveedores que se abren** y todo lo que el sistema denegó por falta de permiso, también
las consultas. Una consulta denegada aparece como
«Consulta de /ruta», con la dirección que se pidió y, en «Detalle», el permiso que faltaba. Se puede ver todo junto o **la actividad de un
empleado concreto**. Los apuntes se conservan un año (PI-94).

> **Provisional (PI-112).** La auditoría de la actividad de los trabajadores está pendiente de
> validación legal. Hasta entonces, úsala solo para lo que se necesite y con la plantilla informada.

**Lo que no es.** No registra cada pantalla ni cada listado que abre el empleado, sino las acciones
que hace y las fichas de datos personales que consulta. Del correo se guardan el remitente, los
destinatarios y por dónde llegó o salió, **nunca el asunto ni el contenido**, por protección de datos.

**Antes de empezar.** Entra en **Auditoría** (apartado «Administración»). **Solo el administrador y el
superadministrador** ven y exportan la auditoría (§8.1 de los requisitos, regla 11, cambiada el 21 de
diciembre de 2026). Aunque se conceda el permiso a otro rol, el servidor responde «No tienes permiso».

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

El título cambia a «Auditoría · *nombre*». Combina el empleado con **Tipo**, **Desde** y **Hasta**
(fechas incluidas), **Acción**, **Módulo** y **Resultado**. «Quitar filtros» vuelve a enseñarlo todo.

## Filtrar por tipo y resultado

El desplegable **Tipo** agrupa los apuntes:

| Tipo | Qué reúne |
|---|---|
| Sesiones | Inicios de sesión, intentos fallidos y cierres de sesión, por la aplicación o por SFTP |
| Correo enviado y recibido | Correos que salen (desde la aplicación o hacia el exterior) y que llegan (de otros empleados o del exterior), también los rechazados |
| FTP / SFTP | Subidas, descargas, carpetas nuevas, renombrados y borrados por SFTP, y las entradas por SFTP |
| Documentos | Todo lo de la gestión documental |
| Altas, cambios y bajas | Cualquier dato creado, cambiado, dado de baja o eliminado |
| Roles y permisos | Permisos y roles concedidos o retirados |
| Consultas y descargas | Fichas abiertas, consultas (también las denegadas) y descargas |

En **Resultado**, «Éxito» enseña lo que salió bien y **«Fallido»** junta lo denegado y los errores.
Por ejemplo, Tipo «Sesiones» + Resultado «Fallido» + unas fechas da los intentos de entrada fallidos
de esos días; añade un empleado para ver solo los suyos. La exportación a CSV o PDF lleva exactamente
lo filtrado.

Pulsa «Detalle» para ver el apunte completo: el objeto afectado, la dirección IP y, campo a campo, el
valor de **antes** y el de **después**. Las contraseñas y los tokens nunca se guardan, y los documentos
de identidad aparecen ocultos en parte.

![Actividad de una empleada con el detalle de un alta de cliente](../capturas/auditoria/02-por-empleado.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| No aparece «Auditoría» en el menú | Tu rol no tiene el permiso `ident.auditoria_ver` | Solo administración ve la auditoría |
| «No tienes permiso para esta acción» | No eres administrador ni superadministrador, aunque tu rol tenga el permiso | Pídelo a administración |
| «debe ser posterior a «desde»» | La fecha «Hasta» es anterior a «Desde» | Corrige las fechas |

## Preguntas frecuentes

**¿Por qué salen tantas «Consulta · Auditoría»?** Porque cada vez que alguien abre o filtra la
auditoría queda apuntado. Filtra por **Acción** para quitarlas de la vista.

**¿Se pueden borrar o cambiar apuntes?** No. La auditoría solo se consulta (RNF-13).
