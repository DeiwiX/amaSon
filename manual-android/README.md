# Manual de usuario de amaSón (Android, Java)

Autor: **Grupo 1**. Aplicación Android que convierte el *Manual de usuario de amaSón* (PDF, versión 0.1) en un manual navegable, en **español e inglés**, con todas sus capturas.

## Requisito del profesor: textos e imágenes en base de datos

Ningún texto ni imagen está escrito en las pantallas. Todo se guarda en una base de datos **SQLite** del móvil y las pantallas lo piden por su clave:

| Tabla | Qué guarda |
|-------|------------|
| `idioma` | Idiomas disponibles (`es`, `en`) |
| `texto` | Cada texto: `clave`, `idioma`, `pantalla`, `valor` |
| `imagen` | Cada imagen (73 capturas y el logotipo) como BLOB, con medidas y clave de su texto alternativo |
| `capitulo`, `seccion`, `bloque` | Estructura del manual: capítulos, apartados y bloques (párrafo, paso, figura, tabla, pregunta…) |

- **Origen:** los textos de fábrica están en `res/values/strings.xml` (español) y `res/values-en/strings.xml` (inglés); las imágenes, en `res/drawable-nodpi/`; la estructura, en `res/xml/manual.xml`. La primera vez que se abre, `Cargador` lo vuelca todo en la base de datos.
- **Cambiar un contenido:** se cambia su fila en la base de datos (tabla `texto` por clave e idioma, o tabla `imagen` por clave). Las pantallas enseñan lo que haya guardado, sin tocar el código. La app no tiene pantalla de edición.
- **Copia de respaldo:** si falta un texto en la base de datos, se usa el de `strings.xml`.

## Estructura del código (`com.grupo1.manualamason`)

| Paquete | Clases |
|---------|--------|
| `datos` | `BaseDatos` (esquema SQLite), `Cargador` (carga inicial), `Repositorio` (consultas en segundo plano), `Textos` (textos del idioma elegido en memoria) |
| `modelo` | `Capitulo`, `Seccion`, `Bloque`, `TipoBloque`, `Cabecera` |
| `ui` | `MainActivity` (inicio y buscador), `CapituloActivity`, `SeccionActivity`, `ImagenActivity` (zoom), adaptadores y `ZoomImageView` |
| `util` | `Imagenes` (carga reducida y caché de imágenes) |

ViewBinding en todas las pantallas, listas con `RecyclerView` y `ArrayList`, sin librerías pesadas (solo AndroidX y Material).

## Versiones

- `compileSdk` 37.1 y `targetSdk` 37 (Android 17), `minSdk` 26 (Android 8.0).
- Android Gradle Plugin 9.5.3, Gradle 9.7.1, Java 17.

## Compilar

Ábrelo en Android Studio (*File › Open* → esta carpeta) y pulsa *Run*, o desde la terminal:

```
gradlew assembleDebug
```

## Ejecutable para probar

`ejecutable/ManualAmaSon-0.1.apk` (6 MB, versión optimizada con R8). Se genera con `gradlew assembleRelease`.

Para instalarlo en un móvil Android 8.0 o superior: copia el APK al móvil, ábrelo y, si lo pide, permite «Instalar apps de origen desconocido».

**[PROVISIONAL]** Está firmado con la clave de depuración: sirve para pruebas del grupo, no para publicarlo en Google Play.
