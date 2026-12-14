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

El de escritorio, compilado el 14 dic 2026 desde `main` en `8e0af31` (tras la PR 57: integración de la
PR 53 y protocolos de las PR 55 a 58); el web y la APK siguen siendo los de `b917d40` (PR 36, logotipo
nuevo). Los cambios del backend no les afectan, porque no se conectan a él.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `amaSon-escritorio.exe` | 17,0 MB | `0eb8cdcb5a13f8b7b4d77fff7484488e6e54edc48c781cac2c7f2dc68ef1445f` |
| `amaSon-web.exe` | 15,0 MB | `e3869d5baf1e32d1e2194bb5de7dea33a14b71498bf21dcfd517c3da73a566d5` |
| `amaSon-android.apk` | 36,4 MB | `db08d1e3f609a6a8b7523061f54d78bb5154eda3082ae6a2c8ea181426667878` |

Los de Apple, compilados el 14 dic 2026 en GitHub Actions (macOS, flujo «Ejecutables Apple»)
desde `b917d40` (PR 36, logotipo nuevo):

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `apple/macos/amaSon-macos.zip` | 29,3 MB | `aee563f55549b2ccf46b066c285c1d1db3dc66c41faa76499fd52cbf0f58d7cf` |
| `apple/macos/amaSon-web` | 28,9 MB | `31dfe1a0d6ef81e04ef9791f0866c3bb33800b6be60f07ffb6f78e81b10604e9` |
| `apple/ios/amaSon-ios.ipa` | 14,7 MB | `e13a47825931cd8a9e5b43ddb45bfd8e007b2216815ea308887fe832e1105c22` |

## Al actualizarlos

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
