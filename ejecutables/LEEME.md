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

Los de Windows y Android, compilados el 14 dic 2026 desde `1b9a14a` (main tras la PR 59, con la
integración y los protocolos: escaneo de bultos, pedidos y permiso de cámara). Los cambios del backend
no les afectan, porque no se conectan a él.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `amaSon-escritorio.exe` | 17,1 MB | `df2fbb2f6406e33d67733f6466416bcf783d3cd70e7c17662b427c92eb5c0852` |
| `amaSon-web.exe` | 15,3 MB | `0d39369d2ded6f7a82232893e3525896e3281cc977f84212fc670c1ce4c06ca2` |
| `amaSon-android.apk` | 36,6 MB | `2075a52ee6939699931f40cc159300cd2282b6ed36cc40ac4d5267220765fe94` |

Los de Apple, compilados el 14 dic 2026 en GitHub Actions (macOS, flujo «Ejecutables Apple»)
desde `1b9a14a` (main tras la PR 59: integración, protocolos, escaneo de bultos y pedidos):

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `apple/macos/amaSon-macos.zip` | 29,5 MB | `1af9ca8c8961270ce1f2d8c7956151e74c595943cc12b7bcfbcbdc28037fb6b4` |
| `apple/macos/amaSon-web` | 29,5 MB | `8a4b895d923ac22c9f877b2d76d0a1be81aca220b2e1b628a489913b18e8a879` |
| `apple/ios/amaSon-ios.ipa` | 14,8 MB | `191a47649e2fe152220ea4f2b745343821d440dc7853dbb1885e9d41cca605f5` |

## Al actualizarlos

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
