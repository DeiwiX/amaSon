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

Compilados el 13 dic 2026 desde `main` en `6ab8d93` (PR 26). Los cambios posteriores del backend
no les afectan, porque no se conectan a él.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `amaSon-escritorio.exe` | 17,0 MB | `836a5e9dc6d5f546702659aa5c5227b0f3ddd3927ea0304539311f7cdc1b571e` |
| `amaSon-web.exe` | 15,0 MB | `45646ffc8e4fe463f73d31ec554c29b0c25664992bd2d7d61228c74a8d9ed7d9` |
| `amaSon-android.apk` | 36,3 MB | `d4919326cf01d1dd8ab47031cb075a9cded8b73d4a5bd4af16053acccd7f6a93` |

**Rama `feature/ios-xcodeproj` (14 dic 2026, desde `574694b`):** APK de Android y ejecutables de Apple
recompilados en un Mac con el escaneo de bultos por cámara, la ficha del bulto y la entrega con DNI
y firma (RF-21, RF-25, RF-49; DNI y firma [PROVISIONAL] por PI-112). Piden permiso de cámara.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `amaSon-android.apk` | 36,4 MB | `db8e1bfe0a44c93890b24d7178e1f39e1140c316226711f470a339b2ca06fd3e` |
| `amaSon-macos.zip` | 30,8 MB | `34511ef3627f17e46cdc25a3867f422960096a17e8bcae2303f79a5b2c15fdf4` |
| `amaSon-web` (macOS) | 30,6 MB | `745cab86d22db12adaaa49d1537900bf23e39a198ad8a4f4e5bac0edea535664` |
| `amaSon-ios.ipa` | 15,3 MB | `eaa28e479bf332f03f564a6f7ad8727c91452e507867ab089e81d306c859cc91` |

Los de Apple se compilan en GitHub Actions (flujo «Ejecutables Apple», necesita un Mac); su
fecha, tamaños y SHA-256 salen en el resumen de cada ejecución.

## Al actualizarlos

Android desde un Mac o Linux: `npm run ejecutables:android` en `frontend/`.

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
