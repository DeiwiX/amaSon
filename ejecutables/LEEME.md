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

Los de Windows y Android, compilados el 14 dic 2026 desde `efa1ceb` (main tras las PR 61 y 62:
correo simulado con un buzón por cuenta y gestión de roles y permisos). Los cambios del backend no les
afectan, porque no se conectan a él.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `amaSon-escritorio.exe` | 17,1 MB | `27340bcd306bffbcc99f33c462594351e59d46ddcec83ba24fa52830c4ea2601` |
| `amaSon-web.exe` | 15,3 MB | `ca324ce93f142cacc8bf4b92eb8cbc337ae9dd4be620d548ec7cf2c19147610b` |
| `amaSon-android.apk` | 36,6 MB | `8bfc88177d86067b24c13696e8efa4c40cfb27aadd0df6478a7248782198c2ee` |

Los de Apple, compilados el 14 dic 2026 en GitHub Actions (macOS, flujo «Ejecutables Apple»)
desde `efa1ceb` (main tras las PR 61 y 62: correo simulado con un buzón por cuenta y gestión de roles y permisos):

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `apple/macos/amaSon-macos.zip` | 29,5 MB | `f5086cc327b19ea5b0e4f0388242357e11065b898b6dde060ec5f9c2e1c2a258` |
| `apple/macos/amaSon-web` | 29,6 MB | `d7569166a2a92d18c58b21bdcb10be638b710e79d6143fa691ef7c1520a0b56a` |
| `apple/ios/amaSon-ios.ipa` | 14,8 MB | `cebd0a24b386b79ced2cdb99e618796c1f5789a383a9ba423c1aa902ab2db457` |

## Al actualizarlos

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
