# ADR-0024 · Privilegios por carpeta en la gestión documental, para usuarios y roles

**Estado:** Aceptado (17 dic 2026). Decisión del Product Owner, a petición del cliente (RF-149,
§8.1 punto 14). Sustituye P-16 (permisos por departamento de la carpeta) y precisa P-06 para los
documentos.

## Contexto

Hasta ahora los permisos de `docs` se daban por el departamento propietario de la carpeta raíz:
el empleado veía y tocaba lo de su departamento, y el jefe consultaba lo de todos (P-03, P-16,
RN-24). El cliente quiere un árbol de carpetas, sobre todo para el Marketplace (facturas que
genera la aplicación, otras que llegan por correo, otras escaneadas), en el que cada rama diga
quién puede qué: un usuario crea, modifica y sube; otro solo lee; otro ni ve que la rama existe.
El Product Owner decidió el 17 dic 2026 que:

- quien no tiene ningún privilegio asignado en una carpeta no ve nada (el departamento ya no da
  acceso por sí solo);
- los privilegios se dan a usuarios y a roles;
- los jefes ven los documentos de otros departamentos solo si se les da privilegio en esas ramas;
- cada cliente o empresa tendrá una zona con parte privada y parte pública (RF-150, RN-28), que
  se programará después sobre esta base.

## Decisión

1. **Cuatro niveles por rama.** `oculto` (no ve la rama), `leer` (ve y descarga), `escribir`
   (además sube, modifica y da de baja documentos y crea subcarpetas) y `gestionar` (además
   renombra, mueve y envía carpetas a la papelera y concede privilegios en la rama).
2. **Tabla `docs_privilegio`.** Cada fila da un nivel en una carpeta a un usuario (`usuario_id`) o
   a un rol (`rol_id`, opcionalmente limitado a quien lo tiene en un departamento). Una asignación
   por destinatario y carpeta.
3. **Herencia y precedencia.** El privilegio se hereda hacia abajo y manda la asignación más
   cercana a la carpeta, también si es `oculto` (corta la herencia). En una misma carpeta, la
   asignación personal pesa más que las de los roles; entre varios roles, gana el nivel más alto.
4. **Administración.** El administrador y el superadministrador lo ven y lo gestionan todo, y son
   los únicos que crean carpetas raíz. Quien gestiona una rama concede y quita privilegios en ella.
   Cada concesión y retirada queda en la auditoría (RF-106) y surte efecto al instante (P-21),
   porque el árbol y los privilegios se leen en cada operación.
5. **Lo que no cambia.** Los documentos sensibles siguen pidiendo, además, poder verlos (P-05,
   **[PROVISIONAL · PI-112]**). La eliminación definitiva pide gestionar la rama y, además, el
   permiso `docs.documentos_eliminar` de la matriz (P-08). El permiso `docs.documentos_ver`, en
   cualquier ámbito, dice quién usa la gestión documental (no la usan repartidores, clientes ni
   comercios: para ellos todo queda oculto); qué carpetas ve cada uno lo deciden los privilegios.
   Los demás permisos `docs.*` de la matriz ya no deciden el acceso a las carpetas.
6. **Lo oculto no existe.** Quien no ve una carpeta o un documento recibe 404, nunca 403: así no
   sabe que la rama existe. Las carpetas de primer nivel de cada persona son las que ve y cuya
   carpeta padre no ve; la ruta (migas de pan) empieza en la primera que ve.
7. **SFTP igual.** El acceso por SFTP (RF-141) usa los mismos casos de uso y, por tanto, los mismos
   privilegios: en `/` aparecen los departamentos de las carpetas de primer nivel que se ven.
8. **Paso de lo que había.** La migración da a cada carpeta raíz que ya existía asignaciones
   normales que repiten el acceso anterior (el jefe del departamento la gestiona y los roles de
   empleado del departamento escriben), para que nadie pierda de golpe lo que usaba. La
   administración las cambia o las quita cuando quiera. Las carpetas nuevas no reciben ninguna.

## Alternativas

- **Mantener el departamento como base y añadir excepciones:** descartada por el Product Owner
  («sin privilegio, nada»).
- **Privilegios por documento:** más fino, pero multiplica las asignaciones y es difícil de
  entender para usuarios acostumbrados a Excel (RNF-01). La carpeta basta.
- **Guardar el código del rol en vez de su identificador:** evitaría leer los roles, pero las
  migraciones solo admiten claves foráneas hacia la clave primaria de otros módulos.

## Consecuencias

- Hace falta una pantalla para ver y cambiar los privilegios de cada carpeta (fase 2) y la zona de
  documentos de cada cliente con la regla de los 30 minutos (fase 3, RF-150, RN-28).
- La lista de carpetas y la ficha devuelven el `nivel` de quien consulta, para que la interfaz
  oculte lo que no puede hacer (el servidor es quien protege, RNF-05).
- Un árbol muy grande obligaría a calcular los niveles en SQL; con el tamaño de amaSón se cargan
  enteros en cada operación (RNF-03).

## Añadido: zonas de los clientes (fase 3, 17 dic 2026)

- Las carpetas de la zona de cada cliente (RF-150) llevan en `docs_carpeta` una marca `zona`
  (`clientes`, `cliente`, `privada`, `publica`) y, las del cliente, su `cliente_id` (sin clave
  foránea: `terceros` depende de `docs` y no al revés). Se crean solas: la raíz «Clientes y
  empresas», una carpeta por cliente («Nombre (CLI-…)») y dentro «Privada» y «Pública». No se
  renombran, ni se mueven, ni van a la papelera.
- Los privilegios de la gente de amaSón funcionan igual que en el resto del árbol: al principio solo
  administración ve las zonas.
- El cliente no usa la gestión documental (`docs.documentos_ver`): entra por `/api/v1/docs/mi-zona`
  con el permiso `docs.mi_zona_usar`, que solo le deja subir a la parte pública (o a una de sus
  subcarpetas) y ver, descargar, cambiar o borrar lo que ha subido él; cambiar y borrar, solo
  durante 30 minutos (RN-28). La ficha del cliente la resuelve la capa `api` con
  `terceros::interfaz::cliente_de_usuario`.
- Si el nombre está ocupado en la carpeta, al archivo del cliente se le añade un número, para que
  no sepa qué hay que no puede ver.

## Añadido: propietario de cada documento (hoja del cliente, 21 dic 2026)

- `docs_documento.propietario_id` (FK a `ident_usuario`, `ON DELETE RESTRICT`; migración
  `20261221190100_docs_propietario.sql`): al subirlo, quien lo sube; los documentos que ya había
  toman a quien los creó.
- Con `escribir` se crean subcarpetas y se suben documentos y versiones nuevas, pero **renombrar,
  mover y mandar a la papelera un documento** solo lo hacen su propietario, quien tiene `gestionar`
  en la carpeta y la administración. Lo comprueba `ServicioDocs` (`puede_tocar_ajeno`), así que el
  SFTP, que llama a los mismos métodos, aplica la misma regla; cada intento denegado queda en la
  auditoría. Subir una versión nueva sobre un documento ajeno sigue permitido: no se pierde nada
  (RNF-08).
- Cambiar el propietario (`PATCH /docs/documentos/{id}` con `propietario_id`) solo lo hacen quien
  gestiona la carpeta y la administración, y solo a una cuenta activa.
- Los listados y fichas llevan `propietario_id`, `propietario_nombre` y `puede_tocar`; por SFTP, el
  `uid` y el nombre de usuario del fichero son los del propietario (columna «Propietario» de WinSCP).
- `GET /docs/privilegios?usuario_id=…` o `?rol=…[&departamento=…]` (solo administración) devuelve
  las asignaciones de una cuenta o de un rol en todo el árbol, con la ruta de cada carpeta: es lo que
  enseña el panel de administración («Usuarios y roles» → «Documentos y FTP»), que da y quita
  privilegios con las rutas de siempre (`PUT`/`DELETE /docs/carpetas/{id}/privilegios`).

