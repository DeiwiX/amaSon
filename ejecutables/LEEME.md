# Ejecutables de amaSón **[PROVISIONAL · PI-72]**

Versiones compiladas de la aplicación que hablan con el **servidor real en la red local**, sin
túneles ni servicios en la nube (requisito del cliente, RNF-18; ADR-0014, ADR-0016). Se generan
desde `frontend/` con `npm run ejecutables` (detalles en
[`frontend/README.md`](../frontend/README.md#ejecutables-provisional--pi-72)).

Desde el 16 dic 2026 **no hay ejecutables de demostración** con datos ficticios, ni los de macOS e
iOS (ADR-0019; los de macOS conectados, ver abajo): lo que antes estaba en `conectados/` está ahora aquí.

| Fichero | Qué es |
|---|---|
| `escritorio/amaSon-escritorio-instalador.exe` | Instalador de la aplicación Tauri 2 para Windows (por usuario, sin pedir administrador). **Se actualiza sola** desde el servidor. Necesita WebView2 (incluido en Windows 11) |
| [`web/amaSon-web.exe`](web/amaSon-web.exe) | Sirve la web en `127.0.0.1:4300` y abre el navegador. Ya no hace falta: el servidor sirve la web (ver abajo) |
| [`android/amaSon-android.apk`](android/amaSon-android.apk) | La misma aplicación para Android 8 o posterior, con firma de pruebas |

- **El servidor va dentro del instalador de escritorio (ADR-0021).** En el equipo que hace de
  servidor, una sola vez: abre la app, ve a «Servidor» (enlace bajo «Entrar»), escribe la carpeta
  que tiene el `.env` del servidor (por ejemplo, la carpeta `backend` del proyecto) y pulsa «Este
  equipo es el servidor». Windows pide permiso de administrador para abrir el cortafuegos a la red
  local. Desde entonces, al abrir la app en ese equipo se arranca el servidor, que sigue en marcha
  aunque se cierre la app. Los demás equipos tienen que estar en su misma red (cable, wifi o punto
  de acceso).
- Son para enseñar la aplicación: **no cierran la decisión de plataformas** (PI-72 y §10 de los
  requisitos; RNF-03, RNF-11).
- Windows puede avisar de que el programa no está firmado («Más información» → «Ejecutar de todas
  formas»). La APK pide permitir orígenes desconocidos.

## La aplicación de escritorio se actualiza sola (ADR-0019)

- **Instalarla, una vez:** con el instalador de esta carpeta o, desde cualquier equipo de la red,
  abriendo en el navegador `http://<servidor>:8080/api/v1/app/escritorio/instalador`.
- **Después, nada:** al abrirse, pregunta al servidor si hay una versión nueva y, si la hay, la
  descarga, comprueba su firma, la instala y se vuelve a abrir.
- **Solo al abrirla**, como cualquier otro programa: mientras está abierta no vuelve a preguntar.
- **Cómo se publica una versión nueva:** en el equipo del servidor, desde `frontend/`,
  `npm run ejecutables -- escritorio` (añade `-SoloPublicar` para no tocar esta carpeta). La deja
  en `backend/datos/actualizaciones/` y las apps la cogen la próxima vez que se abran.
- Android y el `.exe` web no se actualizan solos: tardan demasiado en compilarse. Se recompilan a mano.

## La web la sirve el servidor (ADR-0026)

- Desde cualquier equipo de la red local, abre en el navegador `http://<servidor>:8080`: no hay
  que instalar nada y es la misma versión que reparte el servidor a la app de escritorio.
- Se publica a la vez que el instalador: `npm run ejecutables -- escritorio` (o `-- web`) deja la
  web en `backend/datos/actualizaciones/web/`; `-SinPublicar` lo evita. Basta con recargar la
  página para ver la versión nueva.

## Versión actual

### Escritorio

Instalador compilado el 17 dic 2026 desde `5ffec32` (main tras la PR 137: menú lateral con
nombres en ventanas no maximizadas y Mi ficha/Mi vehículo con datos de ejemplo), versión
`0.1.220`. Es la misma versión que reparte el servidor; las siguientes llegan solas al abrir la
aplicación.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `escritorio/amaSon-escritorio-instalador.exe` | `5ffec32` | 23,0 MB | `54242b0075bcbcd36331f5ec936548da58cf074f636b4e72a0720957fe10684c` |

### Web

Compilado el 17 dic 2026 desde `71b14a2` (main tras la PR 150: privilegios por carpeta en
/documentos e inicio de sesión en ventana emergente sobre el carrito del Marketplace). Lleva la
dirección del equipo que lo compila; si el servidor cambia de IP, se escribe a mano en la pantalla
«Servidor». Para enseñar la compra, el servidor necesita los módulos `envios` y `marketplace` en
`AMASON_MODULOS` y sus migraciones.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `web/amaSon-web.exe` | `71b14a2` | 15,6 MB | `d06090927f3e650685307d6a367cd15a5c9c6a00a8f1ba4e470a0aff8e1c906e` |

### Android

Compilado el 17 dic 2026 en un Mac desde `88d4261` (main tras la PR 153). No lleva la dirección del
servidor: lo busca en la red o se escribe en la pantalla «Servidor». Va firmado con la clave de
pruebas de ese Mac: si ya hay una versión firmada en otro equipo, hay que desinstalarla antes. Para
enseñar la compra, el servidor necesita los módulos `envios` y `marketplace` en `AMASON_MODULOS` y
sus migraciones.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `android/amaSon-android.apk` | `88d4261` | 35,4 MB | `ee3076bb25ea6c30ee4723b90ac301e25099e22395df1a9ef2604a9e0c0a30f7` |

### macOS [PROPUESTA · PI-72]

Compilados el 17 dic 2026 desde `88d4261`, solo para Mac con Apple Silicon. El ADR-0019 sacó del
repositorio los de macOS: se añaden aquí a petición de Pablo, pendiente de acordarlo con el equipo.
Sin notarizar: en otro Mac hay que autorizarlos en Ajustes del Sistema → Privacidad y seguridad. No
llevan el servidor dentro, ni su dirección, ni el actualizador. iOS no tiene ejecutable: se compila
con el proyecto de Xcode (`frontend/src-tauri/gen/apple/amason-demo.xcodeproj`).

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `macos/amaSon-macos.dmg` | `88d4261` | 14,9 MB | `b19567a8a89c11a247cba4c981e869c103b3f536a9f10b56ef5a4aa9a9c1500e` |
| `macos/amaSon-web-macos` | `88d4261` | 15,8 MB | `5787e341c45554c93f5908007d1750b898e05400cbda2d9cf2aff158fd416146` |

## Al actualizarlos a mano

1. En el equipo del servidor (deja su dirección en `frontend/public/conexion.local.json` y mete el
   servidor, compilado en release, dentro del instalador), desde `frontend/`, `npm run ejecutables` (o `-- escritorio`, `-- web`, `-- android`). El de
   escritorio se publica además en el servidor; `-SinPublicar` lo evita.
2. Actualiza las tablas de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade decenas de MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar. Lo que solo se
   publica en el servidor (`-SoloPublicar`) no se sube.
