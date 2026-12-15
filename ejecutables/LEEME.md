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

Compilados el 15 dic 2026 desde `fd0216b` (main tras la PR 84: Marketplace → Logística, con el
escaparate público, la compra que crea pedido y orden de envío, «Mis compras», la bandeja de
Logística y el seguimiento; RF-142, RF-143, RF-144, HU-17, HU-18, **[PROPUESTA · RL2]**). Los
cambios del backend no les afectan, porque no se conectan a él.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `amaSon-escritorio.exe` | `fd0216b` | 16,4 MB | `36b092b70389ba01d967db1ecce3f11c67e0b1499ed5d6536c488e1e664e4db8` |
| `amaSon-web.exe` | `fd0216b` | 14,9 MB | `ac91708260107a8cb5c5fccec48fa2d779d58019738988142584ea828a174e3d` |
| `amaSon-android.apk` | `fd0216b` | 35,1 MB | `116516b8a83b2cb772f3b4192ff7473a8b168f00c9672ce0f636a53f1a141e02` |

Los de Apple, compilados el 14 dic 2026 en GitHub Actions (macOS, flujo «Ejecutables Apple»)
desde `262a08b` (main tras las PR 65 y 66: gestión documental, clientes, proveedores y cuentas de empleado; sin la auditoría):

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `apple/macos/amaSon-macos.zip` | 31,0 MB | `b8251420afb07ce62a2210213f95930a2ee21a42722ec80581c67a6d61db57e3` |
| `apple/macos/amaSon-web` | 31,3 MB | `76751c2a5eec447c0bc61eab96f84fc8bd7accf3ce442bb4a2497107f68364e7` |
| `apple/ios/amaSon-ios.ipa` | 15,5 MB | `52aefd63f8e1d703244f38e89b7e56eadaf6f2c2cd809dd6f8ae4bd49c0b6dfb` |

### Conectados al servidor real **[PROVISIONAL · PI-72]**

Compilados el 15 dic 2026 desde `fd0216b` (main tras la PR 84: Marketplace y bandeja de Logística,
RF-142, RF-143, RF-144, HU-17, HU-18). Llevan dentro la dirección del gist de quien los compiló
(`frontend/public/conexion.local.json`, fuera del repositorio). Para enseñar la compra, el servidor
necesita los módulos `envios` y `marketplace` en `AMASON_MODULOS` y sus migraciones aplicadas.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `conectados/escritorio/amaSon-escritorio-conectado.exe` | `fd0216b` | 16,4 MB | `35a45084520d3de31beaff9d48c143e7279ee16a5f8830030648f20096f66d53` |
| `conectados/web/amaSon-web-conectado.exe` | `fd0216b` | 14,8 MB | `5ae5f7780e2d40b3135c94635a3b80d2d3ebd9601e9e4c9575c79cf36a9c34e8` |
| `conectados/android/amaSon-android-conectado.apk` | `fd0216b` | 35,0 MB | `d1c9c9e804874ad5cd9775614956f89c0d890ac8fbebeb1e2b573b92046536eb` |

## Al actualizarlos

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
