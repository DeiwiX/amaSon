---
id: documentos.gestion
titulo: Guardar, ver, editar, buscar y recuperar documentos
roles: [SUPERADMIN, ADMIN, ADMINISTRATIVO, JEFE_DEPTO, COMPRAS, VENTAS, CONTABILIDAD, LOGISTICA, ALMACEN]
requisitos: [RF-149, RF-02, PI-92, RF-102, RF-103, RF-106, RF-108, RF-16, RN-24, RN-18, RNF-08]
pi_abiertos: [PI-112]
pantallas: [documentos.carpetas, documentos.ficha, documentos.visor, documentos.papelera]
estado: borrador
version_erp: "2026-12-17"
---

# Guardar, ver, editar, buscar y recuperar documentos

**Para qué sirve.** Para tener los contratos, hojas de Excel, facturas en PDF y demás ficheros de la
empresa en un único sitio, ordenados en carpetas, con todas sus versiones y sin
perder ninguno: lo que se borra va a una papelera de la que se recupera durante una semana.

**Antes de empezar.** Entra con tu cuenta y pulsa «Documentos» en el menú de la izquierda (en el
móvil, en la tarjeta «Documentos» de «Mi panel»). En cada carpeta puedes hacer lo que te deje tu
**privilegio** en ella, que te da administración o quien gestiona la carpeta (ver [Dar privilegios en
una carpeta](privilegios.md)):

| Privilegio | Qué puedes hacer en la carpeta y en sus subcarpetas |
|---|---|
| Sin privilegio u «Oculto» | Nada: ni siquiera la ves |
| Leer | Ver y descargar los documentos |
| Escribir | Además, subir documentos y versiones nuevas, cambiarlos, mandarlos a la papelera y crear subcarpetas |
| Gestionar | Además, renombrar, mover y mandar carpetas a la papelera y dar privilegios a otros |

El administrador y el superadministrador lo ven y lo gestionan todo, y son los únicos que crean
carpetas principales. Al estrenar los privilegios, cada jefe de departamento gestiona la carpeta de
su departamento y sus trabajadores pueden escribir en ella; los jefes ven otros departamentos solo si
se les da privilegio allí. Eliminar para siempre pide además que tu rol pueda hacerlo.

Los documentos marcados como **sensibles** solo los ven su departamento y administración, aunque
tengas privilegio en la carpeta.

## Pasos

1. **Elige una carpeta.** Arriba está el buscador y debajo, las carpetas que puedes ver. Pulsa una para
   abrirla.

   ![Carpetas de cada departamento](../capturas/documentos/01-carpetas.jpg)

2. **Muévete por las carpetas.** Dentro ves sus subcarpetas y sus documentos con el tipo (Word, Excel,
   PDF…), la versión, el tamaño y la fecha del último cambio. La línea de arriba («Todas las carpetas ›
   Almacén › Inventarios») te dice dónde estás: pulsa cualquiera de sus nombres para volver atrás. La
   etiqueta de color indica el departamento dueño de la carpeta.

   ![Documentos de una carpeta](../capturas/documentos/02-carpeta.jpg)

3. **Sube un documento.** Pulsa «Subir documento», elige el fichero y, si quieres, cambia el nombre con
   el que se verá y añade un comentario. Marca «Documento sensible» si solo debe verlo tu departamento y
   administración. Pulsa «Subir». Para crear una subcarpeta, pulsa «Nueva carpeta». Las carpetas principales
   (en «Todas las carpetas») solo las crea administración, que elige también su departamento.

   ![Subir un documento](../capturas/documentos/03-subir.jpg)

   **Más rápido: arrástralos.** Con la carpeta abierta, arrastra uno o varios ficheros desde el
   explorador de Windows (o el escritorio) y suéltalos sobre la pantalla cuando aparezca el recuadro
   naranja. Cada uno se sube con su nombre. Si en la carpeta ya hay un documento con ese nombre, no se
   duplica: se sube como versión nueva de ese documento. Las carpetas no se pueden arrastrar.

   ![Arrastrar ficheros a una carpeta](../capturas/documentos/07-arrastrar.jpg)

4. **Abre la ficha del documento.** Pulsa sobre su fila. A la derecha ves su departamento, sus
   versiones y a qué cliente, pedido o empleado está vinculado. Desde aquí puedes:
   - «Descargar» la versión actual, o una anterior con el botón de la flecha de su línea.
   - «Subir versión nueva»: las anteriores se conservan y se pueden seguir descargando.
   - Cambiar el nombre y pulsar «Guardar», o marcarlo como sensible.
   - Vincularlo a un registro: elige «Cliente», «Proveedor», «Pedido» o «Empleado», escribe su número y
     pulsa «Vincular».

   Para subir una versión nueva también puedes arrastrar el fichero sobre la ficha.

   ![Ficha de un documento con sus versiones](../capturas/documentos/04-ficha.jpg)

5. **Ve el documento sin descargarlo.** Pulsa el ojo de su fila (o haz doble clic en ella), o «Ver» en
   su ficha. Se abren dentro de la aplicación las imágenes, los PDF, los Word (.docx), los Excel
   (.xlsx), los CSV y los ficheros de texto. Con el ojo de cada línea de «Versiones» ves una versión
   anterior. Los PDF se ven página a página, con «−», «+» y «Ajustar al ancho» para el tamaño. Los
   formatos antiguos (.doc, .xls) y los demás se descargan.

   ![Un Excel abierto dentro de la aplicación](../capturas/documentos/08-ver.jpg)

6. **Edítalo dentro de la aplicación.** Si puedes modificar los documentos de ese departamento, pulsa
   «Editar» (en el visor o en la ficha). Se pueden editar los Word, los Excel, los CSV y los de texto:
   - **Excel y CSV:** pulsa una celda y escribe en la barra de arriba, como en Excel. Enter baja a la
     celda de abajo y Tab va a la de la derecha. Lo cambiado se ve en amarillo. Si empiezas por «=» es
     una fórmula; las sencillas (sumas, restas, SUMA, PROMEDIO, MIN, MAX, CONTAR) se recalculan al
     momento y Excel recalcula todas al abrir el fichero. Con «+ Fila» y «+ Columna» amplías la tabla.
   - **Word:** cada párrafo es un recuadro. Cambia su texto, añade uno debajo con «+» o quítalo con
     «×». Los títulos y las listas conservan su estilo; un párrafo que cambies se queda con el formato
     de su primera palabra (si tenía una palabra en negrita en medio, la pierde). Las imágenes, las
     tablas y lo que no toques se quedan como estaban.
   - **Texto:** escribe directamente.

   Escribe, si quieres, un comentario y pulsa «Guardar versión nueva». Nunca se sobrescribe nada: la
   versión anterior se conserva y se puede seguir viendo y descargando. Si cierras con cambios sin
   guardar, te lo pregunta antes. Para cambios de formato más complejos, descarga el documento, edítalo
   en Word o Excel y súbelo como versión nueva.

   ![Editar un Excel celda a celda](../capturas/documentos/09-editar-excel.jpg)

   ![Editar un Word párrafo a párrafo](../capturas/documentos/10-editar-word.jpg)

7. **Busca un documento** sin saber en qué carpeta está: escribe parte del nombre en «Buscar en todos
   los documentos» o elige un «Tipo». Se busca en todo lo que puedes ver. Pulsa «Quitar búsqueda» para
   volver a las carpetas.

   ![Búsqueda en todos los documentos](../capturas/documentos/05-buscar.jpg)

8. **Manda a la papelera** un documento con el botón de la papelera de su fila (o «Papelera» en su
   ficha) y confirma. Una carpeta solo se puede mandar a la papelera si está vacía.

9. **Recupera lo borrado.** Pulsa «Papelera», arriba a la derecha. Verás hasta cuándo se puede recuperar
   cada cosa; pulsa «Recuperar» y vuelve a su carpeta. Quien puede eliminar para siempre ve además la
   «×» de cada línea y «Vaciar la papelera». Nada se borra solo: hay que hacerlo a mano.

   ![Papelera de documentos](../capturas/documentos/06-papelera.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| No ves una carpeta | No tienes privilegio en ella, o te la han ocultado | Pide a quien la gestiona o a administración que te dé privilegio |
| No aparece «Subir documento» | Solo puedes leer en esa carpeta | Pide a quien la gestiona el privilegio «Escribir» |
| «ya hay un documento con ese nombre en la carpeta» | No se repiten nombres dentro de una carpeta | Abre ese documento y usa «Subir versión nueva», o cambia el nombre |
| «No se ha podido abrir Word/Excel aquí» | Es un formato antiguo, está protegido con contraseña o dañado | Pulsa «Descargar» y ábrelo en tu equipo |
| No aparece «Editar» | Solo puedes leer en esa carpeta, estás viendo una versión anterior o el formato no se edita en la aplicación (PDF, imágenes, .doc, .xls) | Abre la versión actual, o descarga, edita y sube una versión nueva |
| El PDF no se abre | Está dañado o tiene contraseña | Pulsa «Descargar» y ábrelo en el equipo |
| «la carpeta tiene contenido» | Solo se borra una carpeta vacía | Manda antes a la papelera lo que contiene |
| «ha vencido el plazo para restaurar el documento» | Lleva más de 7 días en la papelera | Solo quien gestiona la carpeta y puede eliminar lo borra definitivamente |
| «No tienes permiso para esta acción» | Tu privilegio en esa carpeta no llega para hacerlo | Pídelo a quien la gestiona o a administración |

## Preguntas frecuentes

**¿Puedo subir muchos ficheros de golpe?** Sí: arrástralos todos a la carpeta abierta. También con un programa de SFTP: ver [Subir y bajar documentos
con un programa de SFTP](sftp.md). Ves las mismas carpetas y se aplican los mismos privilegios.

**¿Qué pasa con la versión anterior al subir una nueva?** Se conserva. En la ficha aparecen todas,
de la más reciente (en naranja) a la más antigua, cada una con su comentario.

**¿Quién ve un documento sensible?** Su departamento, el administrador y el superadministrador. Esta
regla es **provisional** hasta que se valide la parte legal (PI-112).
