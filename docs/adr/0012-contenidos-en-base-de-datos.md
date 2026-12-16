# ADR-0012 · Textos e imágenes de la aplicación en la base de datos

**Estado:** Aceptado (requisito RF-139, RF-140 y RN-27 del 14 dic 2026; PI-115 y PI-116 resueltos el mismo día)

## Contexto

El Product Owner pide que todos los textos e imágenes que muestra la aplicación estén en la base de
datos, para poder modificarlos, actualizarlos o sustituirlos sin cambiar el código, y que el manual de
usuario explique cómo se presentan y se gestionan (RNF-10). Hoy los textos están escritos en las
plantillas de Angular y las imágenes en `frontend/public`. ADR-0007 ya preveía identificar los mensajes
por claves traducibles (RNF-16), y los documentos de negocio se guardaban en MinIO (decisión D-08; desde el 16 dic 2026, en el disco
del servidor, ADR-0020).

## Decisión

- Tres tablas en `nucleo`, porque las usan todos los módulos: `nucleo_contenido_texto`,
  `nucleo_contenido_imagen` y `nucleo_contenido_version` (modelo en `docs/bd/modelo`).
- Cada contenido se identifica por una **clave estable** `pantalla.elemento` y un **idioma** (`es` en la
  primera versión, PI-113). El código solo conoce claves; el texto o la imagen sale de la base de datos.
- Las **imágenes de la interfaz se guardan en la propia base de datos** (`MEDIUMBLOB`, 2 MB como máximo
  por el parámetro `contenidos.imagen_max_bytes`), tal como pide el requisito. Son pocas y pequeñas
  (logotipos, iconos, ilustraciones), y así la copia diaria de la base de datos las incluye. Los
  documentos de negocio siguen aparte, en el almacén de `docs` (disco del servidor, ADR-0020).
- Cada cambio sube la `version` y guarda la anterior en `nucleo_contenido_version` (solo inserción), para
  poder consultarla y restaurarla (RNF-08); además se registra en `nucleo_auditoria` (RF-106).
- La API sirve los contenidos de una pantalla en una sola llamada pública, con `ETag`, y cada imagen por
  separado con su huella SHA-256 para que el navegador y la aplicación Tauri la guarden en caché
  (RNF-03). Implementado el 14 dic 2026: rutas `/api/v1/contenidos` en `backend/openapi/openapi.json`.
  Las imágenes nuevas se suben con el fichero tal cual en el cuerpo (`PUT` con `Content-Type` de
  imagen) en lugar de un formulario multiparte, para no añadir dependencias (RNF-03); el formato se
  reconoce por el contenido y los SVG con guiones o eventos se rechazan y se sirven con una política
  de seguridad que impide ejecutarlos.
- Cada cambio indica la versión que se editó: si otra persona guardó antes, se rechaza (409). Un
  texto nuevo debe conservar los marcadores `{nombre}` del vigente y caber en su `longitud_max`.
- Cada módulo siembra en su migración los textos de sus pantallas (como hace con sus parámetros). El
  frontend lleva una **copia de respaldo** generada desde esos datos iniciales: si falta una clave o el
  servidor no responde, la usa y registra el fallo (RN-27). Esa copia es también la que usan el
  simulado y los ejecutables de demostración.
- Editan el administrador y el superadministrador desde una pantalla «Contenidos», con el permiso
  `ident.contenidos_gestionar` (en la matriz de permisos); el cambio se publica al guardar (PI-115).

## Alternativas

- **Ficheros de traducción en la compilación (i18n de Angular, JSON en `public/`):** más simple y sin
  coste en el servidor, pero cada cambio exige compilar y desplegar: no cumple el requisito.
- **Imágenes en MinIO con la ficha en la base de datos:** coherente con los documentos y aligera las
  copias, pero el requisito pide expresamente la base de datos y añade una dependencia más a pantallas
  tan básicas como el acceso.
- **Gestor de contenidos externo (CMS):** demasiado pesado para portátiles de gama media-baja y para el
  alcance (RNF-03).

## Consecuencias

- Hay que sacar los textos que ya están escritos en las plantillas del frontend a claves, pantalla por
  pantalla, y sembrarlos en las migraciones de cada módulo.
- Los textos de los errores que devuelve el servidor se resuelven en el cliente por su `codigo`
  (ADR-0010), que pasa a ser también una clave de contenido.
- El manual de usuario (`docs/manual/`) cita las claves de cada pantalla y explica cómo se editan.
- Por PI-116, los documentos con validez legal (facturas, albaranes) quedan fuera hasta PI-112: sus
  textos siguen en su módulo. El manual también se mantiene aparte.
