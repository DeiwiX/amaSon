---
id: documentos.gestion
titulo: Guardar, buscar y recuperar documentos
roles: [SUPERADMIN, ADMIN, ADMINISTRATIVO, JEFE_DEPTO, COMPRAS, VENTAS, CONTABILIDAD, LOGISTICA, ALMACEN]
requisitos: [RF-02, RF-102, RF-103, RF-106, RF-108, RF-16, RN-24, RN-18, RNF-08]
pi_abiertos: [PI-112]
pantallas: [documentos.carpetas, documentos.ficha, documentos.papelera]
estado: borrador
version_erp: "2026-12-14"
---

# Guardar, buscar y recuperar documentos

**Para qué sirve.** Para tener los contratos, hojas de Excel, facturas en PDF y demás ficheros de la
empresa en un único sitio, ordenados en carpetas por departamento, con todas sus versiones y sin
perder ninguno: lo que se borra va a una papelera de la que se recupera durante una semana.

**Antes de empezar.** Entra con tu cuenta y pulsa «Documentos» en el menú de la izquierda (en el
móvil, en la tarjeta «Documentos» de «Mi panel»). Lo que puedes hacer depende de tu rol:

| Rol | Ve | Sube, cambia y manda a la papelera | Elimina para siempre |
|---|---|---|---|
| Superadministrador y administrador | Todos los departamentos | Todos | Todos |
| Jefe de departamento | Todos los departamentos | Solo el suyo | Solo el suyo |
| Resto de trabajadores | Su departamento | Su departamento | No |

Los documentos marcados como **sensibles** solo los ven su departamento y administración, aunque seas
jefe de otro departamento.

## Pasos

1. **Elige una carpeta.** Arriba está el buscador y debajo, las carpetas de cada departamento. Pulsa
   una para abrirla.

   ![Carpetas de cada departamento](../capturas/documentos/01-carpetas.jpg)

2. **Muévete por las carpetas.** Dentro ves sus subcarpetas y sus documentos con el tipo (Word, Excel,
   PDF…), la versión, el tamaño y la fecha del último cambio. La línea de arriba («Todas las carpetas ›
   Almacén › Inventarios») te dice dónde estás: pulsa cualquiera de sus nombres para volver atrás. La
   etiqueta de color indica el departamento dueño de la carpeta.

   ![Documentos de una carpeta](../capturas/documentos/02-carpeta.jpg)

3. **Sube un documento.** Pulsa «Subir documento», elige el fichero y, si quieres, cambia el nombre con
   el que se verá y añade un comentario. Marca «Documento sensible» si solo debe verlo tu departamento y
   administración. Pulsa «Subir». Para crear una carpeta, pulsa «Nueva carpeta»; si estás en «Todas las
   carpetas», elige también su departamento.

   ![Subir un documento](../capturas/documentos/03-subir.jpg)

4. **Abre la ficha del documento.** Pulsa sobre su fila. A la derecha ves su departamento, sus
   versiones y a qué cliente, pedido o empleado está vinculado. Desde aquí puedes:
   - «Descargar» la versión actual, o una anterior con el botón de la flecha de su línea.
   - «Subir versión nueva»: las anteriores se conservan y se pueden seguir descargando.
   - Cambiar el nombre y pulsar «Guardar», o marcarlo como sensible.
   - Vincularlo a un registro: elige «Cliente», «Proveedor», «Pedido» o «Empleado», escribe su número y
     pulsa «Vincular».

   ![Ficha de un documento con sus versiones](../capturas/documentos/04-ficha.jpg)

5. **Busca un documento** sin saber en qué carpeta está: escribe parte del nombre en «Buscar en todos
   los documentos» o elige un «Tipo». Se busca en todo lo que puedes ver. Pulsa «Quitar búsqueda» para
   volver a las carpetas.

   ![Búsqueda en todos los documentos](../capturas/documentos/05-buscar.jpg)

6. **Manda a la papelera** un documento con el botón de la papelera de su fila (o «Papelera» en su
   ficha) y confirma. Una carpeta solo se puede mandar a la papelera si está vacía.

7. **Recupera lo borrado.** Pulsa «Papelera», arriba a la derecha. Verás hasta cuándo se puede recuperar
   cada cosa; pulsa «Recuperar» y vuelve a su carpeta. Quien puede eliminar para siempre ve además la
   «×» de cada línea y «Vaciar la papelera». Nada se borra solo: hay que hacerlo a mano.

   ![Papelera de documentos](../capturas/documentos/06-papelera.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| No aparece «Subir documento» | La carpeta es de otro departamento, o tu rol no puede subir | Pide al jefe de ese departamento que lo suba, o a administración que te dé acceso |
| «ya hay un documento con ese nombre en la carpeta» | No se repiten nombres dentro de una carpeta | Abre ese documento y usa «Subir versión nueva», o cambia el nombre |
| «la carpeta tiene contenido» | Solo se borra una carpeta vacía | Manda antes a la papelera lo que contiene |
| «ha vencido el plazo para restaurar el documento» | Lleva más de 7 días en la papelera | Solo administración o el jefe del departamento pueden eliminarlo definitivamente |
| «No tienes permiso para esta acción» | El servidor ha comprobado que tu rol no puede hacerlo en ese departamento | Pídelo a administración |

## Preguntas frecuentes

**¿Puedo subir muchos ficheros de golpe?** Sí, con un programa de SFTP: ver [Subir y bajar documentos
con un programa de SFTP](sftp.md). Ves las mismas carpetas y se aplican los mismos permisos.

**¿Qué pasa con la versión anterior al subir una nueva?** Se conserva. En la ficha aparecen todas,
de la más reciente (en naranja) a la más antigua, cada una con su comentario.

**¿Quién ve un documento sensible?** Su departamento, el administrador y el superadministrador. Esta
regla es **provisional** hasta que se valide la parte legal (PI-112).
