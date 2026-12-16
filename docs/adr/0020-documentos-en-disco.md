# ADR-0020 · Los ficheros de la gestión documental se guardan en el disco del servidor

**Estado:** Aceptado (16 dic 2026). Decisión del Product Owner («los archivos se guardarán en
disco»). Sustituye la decisión D-08 (MinIO) que recogía ADR-0008 y cierra el **[PROVISIONAL]** del
almacén del módulo `docs`.

## Contexto

La decisión D-08 (11 dic 2026) preveía guardar el contenido de los documentos en MinIO, un
almacenamiento compatible con S3 que se levantaba con `despliegue/docker-compose.yml`. Mientras
llegaba su adaptador, el módulo `docs` guardaba los ficheros en un directorio del servidor
(`AMASON_DOCS_DIRECTORIO`, por defecto `datos/documentos`), marcado como **[PROVISIONAL]**.

Desde entonces el cliente exige que todo funcione en la red local con servidor propio y sin
servicios en la nube (RNF-18, ADR-0016), el servidor vive en un portátil (RNF-03) y el SFTP de los
documentos (RF-141, PI-117) es otra puerta a los mismos ficheros. MinIO no se llegó a usar.

## Decisión

1. **Disco del servidor.** El contenido de cada versión de un documento se guarda como fichero en
   el directorio `AMASON_DOCS_DIRECTORIO` del equipo servidor, con la clave de
   `docs_version.clave_objeto`. La base de datos sigue guardando la ficha, las versiones, los
   vínculos y la huella de cada fichero.
2. **Sin MinIO.** No se añade el adaptador de MinIO ni ningún otro almacén de objetos. Si algún día
   hiciera falta, la interfaz del almacén (`docs::almacen`) no cambia y basta con copiar el
   directorio con las mismas claves.
3. **Lo que ya había, se queda.** La escritura segura del almacén (fichero temporal, volcado a disco
   y renombrado; nunca se sobrescribe un fichero existente) es la que protege los documentos
   (RNF-08), junto con las versiones y la papelera que se vacía a mano (PI-93, RN-18).

## Alternativas

- **MinIO (D-08):** almacenamiento compatible con S3, con versiones y réplicas propias, pero es un
  servicio más en marcha en un portátil de gama media-baja (RNF-03), con credenciales propias, y no
  añade nada en una red local con un solo servidor.
- **Contenido dentro de la base de datos (`LONGBLOB`):** las copias de la BD los incluirían, pero la
  BD proporcionada está fuera del equipo y es compartida; subir y bajar documentos de hasta 100 MiB
  la cargaría y haría lentas las copias.

## Consecuencias

- Un servicio menos: el bloque `minio` de `despliegue/docker-compose.yml` y las variables
  `AMASON_S3_*` del `.env.example` dejan de usarse. Se retiran en una PR aparte, porque esta solo
  registra la decisión.
- **Copias de seguridad (PI-74, RNF-08):** los documentos están solo en el disco del servidor. La
  copia diaria tiene que incluir el directorio `AMASON_DOCS_DIRECTORIO` además del volcado de la
  BD; si se pierde ese disco sin copia, se pierden los ficheros aunque quede la ficha.
- Los comentarios de tabla y columna de la migración `20261213140000_docs_tablas_iniciales.sql`
  siguen diciendo «MinIO/S3»: no se tocan porque cambiar una migración ya aplicada rompe su
  comprobación en sqlx. El modelo de datos de referencia (`docs/bd/modelo`) se ajustará en su
  próxima versión.
