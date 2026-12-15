# Ejecutables de demostración **[PROVISIONAL]**

Versiones compiladas de la aplicación para enseñar el producto sin instalar nada más. Se generan
desde `frontend/` con `npm run ejecutables` (detalles en
[`frontend/README.md`](../frontend/README.md#ejecutables-de-demostración-provisional)).

| Fichero | Qué es |
|---|---|
| [`escritorio/amaSon-escritorio.exe`](escritorio/amaSon-escritorio.exe) | Aplicación Tauri 2 para Windows; necesita WebView2 (incluido en Windows 11) |
| [`web/amaSon-web.exe`](web/amaSon-web.exe) | Sirve la web en `127.0.0.1:4300` y abre el navegador |
| [`android/amaSon-android.apk`](android/amaSon-android.apk) | La misma aplicación para Android 8 o posterior, con firma de pruebas |
| [`apple/macos/amaSon-macos.zip`](apple/macos/) | La aplicación Tauri 2 para macOS 11 o posterior (Apple Silicon e Intel), con firma ad hoc |
| [`apple/macos/amaSon-web`](apple/macos/) | El ejecutable web para macOS: sirve la web en `127.0.0.1:4300` y abre el navegador |
| [`apple/ios/amaSon-ios.ipa`](apple/ios/) | La aplicación para iOS 14 o posterior, **sin firmar** |

- Llevan la configuración `demo-local`: el backend simulado va dentro y **no se conectan al
  servidor**. Los datos son ficticios y los cambios se pierden al cerrar.
- Los **conectados**, que sí hablan con el servidor real (ADR-0014, PROVISIONAL por PI-72), van
  aparte, en `conectados/`, con el sufijo `-conectado`. Se compilan con
  `npm run ejecutables:conectados` y el servidor se arranca con `despliegue/arrancar-conectado.ps1`
  (ver [`frontend/README.md`](../frontend/README.md#ejecutables-conectados-al-servidor-real-provisional--pi-72)).
- Son demostraciones: **no cierran la decisión de plataformas** (PI-72 y §10 de los requisitos;
  RNF-03, RNF-11).
- Windows puede avisar de que el programa no está firmado («Más información» → «Ejecutar de todas
  formas»). La APK pide permitir orígenes desconocidos.
- **Apple [PROVISIONAL]:** sin cuenta de Apple Developer no hay firma ni notarización.
  - macOS avisa de que no puede comprobar el desarrollador: clic derecho en la aplicación →
    «Abrir», o `xattr -cr amaSon-demo.app` en Terminal.
  - La `.ipa` no se instala tal cual: hay que firmarla al instalarla con un Apple ID (Sideloadly,
    AltStore o Xcode). Con Apple ID gratuito caduca a los 7 días. Para TestFlight o App Store hace
    falta la cuenta de pago (99 €/año), que depende de PI-72.

## Versión actual

El de escritorio, compilado el 15 dic 2026 desde `961e485` (main tras las PR 68 y 69: pantalla de
auditoría por empleado, con lecturas denegadas, fichas consultadas y cierre de sesión,
**[PROVISIONAL]** por PI-112). Los de web y Android, del 14 dic 2026 desde
`262a08b` (main tras las PR 65 y 66: gestión documental, clientes, proveedores y cuentas de
empleado), los de la PR 67: todavía no traen la auditoría. Los cambios del backend no les afectan,
porque no se conectan a él.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `amaSon-escritorio.exe` | `961e485` | 17,2 MB | `6c04542e9816fde50b3398cfd1fcc11ce1d3d1ebc98f7b27c6d05209267626a1` |
| `amaSon-web.exe` | `262a08b` | 15,5 MB | `80024abaf9766435dbffbd69e404b1768a370f857a9777cf14078a60d0e90d67` |
| `amaSon-android.apk` | `262a08b` | 36,7 MB | `6b7e2b4fc4b40429e7921e30b4a2e93ffbf040a95227cd59aa07786ac1bd614e` |

Los de Apple, compilados el 14 dic 2026 en GitHub Actions (macOS, flujo «Ejecutables Apple»)
desde `262a08b` (main tras las PR 65 y 66: gestión documental, clientes, proveedores y cuentas de empleado; sin la auditoría):

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `apple/macos/amaSon-macos.zip` | 31,0 MB | `b8251420afb07ce62a2210213f95930a2ee21a42722ec80581c67a6d61db57e3` |
| `apple/macos/amaSon-web` | 31,3 MB | `76751c2a5eec447c0bc61eab96f84fc8bd7accf3ce442bb4a2497107f68364e7` |
| `apple/ios/amaSon-ios.ipa` | 15,5 MB | `52aefd63f8e1d703244f38e89b7e56eadaf6f2c2cd809dd6f8ae4bd49c0b6dfb` |

### Conectados al servidor real **[PROVISIONAL · PI-72]**

Compilados el 15 dic 2026 desde `8bff2b6` (main tras la PR 82: pestaña «Solicitudes» y aviso por
correo al solicitante, RF-98; trae también la búsqueda sola del túnel y los errores en castellano,
QA-09). Llevan dentro la dirección del gist de quien los compiló (`frontend/public/conexion.local.json`,
fuera del repositorio). Probados en Windows con el servidor detrás de un túnel de Cloudflare: el de
escritorio encuentra solo el túnel y, con una sesión iniciada, la pestaña «Solicitudes» carga la
cola del servidor real.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `conectados/escritorio/amaSon-escritorio-conectado.exe` | 16,4 MB | `13bcd83b46a200d22ff8e0abfcc64c16c77222e73a155c6b5281ec6b65f0a936` |
| `conectados/web/amaSon-web-conectado.exe` | 14,7 MB | `eb7f0bb5cdf0a12ea5548899acb7fb9e7097cfffd7694d094be7cf4ce88dac03` |
| `conectados/android/amaSon-android-conectado.apk` | 35,0 MB | `dc84dd571262189b9d335e4ed6869bacd88183ec786dbb99ec7a9adfc9cd9eac` |

## Al actualizarlos

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
