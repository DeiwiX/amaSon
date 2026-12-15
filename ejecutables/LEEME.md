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

Compilados el 15 dic 2026 desde `34a86d5` (main tras las PR 84, 86, 87 y 89: barra superior común con atajos de cada pantalla según permisos; Marketplace → Logística, con el escaparate público, la compra
que crea pedido y orden de envío, la bandeja de Logística y el seguimiento, y el recorrido sin
callejones: acceso al Marketplace desde la portada y el panel, «Mi panel», salida del seguimiento
y un solo «Mis pedidos»; RF-142, RF-143, RF-144, RF-26, HU-17, HU-18, RNF-01, **[PROPUESTA · RL2]**). Los
cambios del backend no les afectan, porque no se conectan a él.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `amaSon-escritorio.exe` | `34a86d5` | 16,4 MB | `3739408cacc5ebdd591eb9cee100500346a0dd7d1e52db383af467b8e1307386` |
| `amaSon-web.exe` | `34a86d5` | 15,0 MB | `946ab1db154473427cf8fbee4c1a335d937e514f3ed6e2ab1c05f1cd43fcdc4a` |
| `amaSon-android.apk` | `34a86d5` | 35,1 MB | `f312f644bdfa1386ff5ccf269aa303d2dc6c4f630395fbd2f2343ba21cd0677b` |

Los de Apple, compilados el 14 dic 2026 en GitHub Actions (macOS, flujo «Ejecutables Apple»)
desde `262a08b` (main tras las PR 65 y 66: gestión documental, clientes, proveedores y cuentas de empleado; sin la auditoría):

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `apple/macos/amaSon-macos.zip` | 31,0 MB | `b8251420afb07ce62a2210213f95930a2ee21a42722ec80581c67a6d61db57e3` |
| `apple/macos/amaSon-web` | 31,3 MB | `76751c2a5eec447c0bc61eab96f84fc8bd7accf3ce442bb4a2497107f68364e7` |
| `apple/ios/amaSon-ios.ipa` | 15,5 MB | `52aefd63f8e1d703244f38e89b7e56eadaf6f2c2cd809dd6f8ae4bd49c0b6dfb` |

### Conectados al servidor real **[PROVISIONAL · PI-72]**

Compilados el 15 dic 2026 desde `34a86d5` (main tras las PR 84, 86, 87 y 89: barra superior común, Marketplace, bandeja de
Logística y recorrido de compra sin callejones; RF-142, RF-143, RF-144, RF-26, HU-17, HU-18). Llevan dentro la dirección del gist de quien los compiló
(`frontend/public/conexion.local.json`, fuera del repositorio). Para enseñar la compra, el servidor
necesita los módulos `envios` y `marketplace` en `AMASON_MODULOS` y sus migraciones aplicadas.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `conectados/escritorio/amaSon-escritorio-conectado.exe` | `34a86d5` | 16,4 MB | `9e65115b8d8e3785e098194854ecc3e146a6e3ef620f11b4bb4f58a7f2e38bac` |
| `conectados/web/amaSon-web-conectado.exe` | `34a86d5` | 14,8 MB | `b01928e417091cd401168dc706d2d9a773daed417abac54492d077646c3db09b` |
| `conectados/android/amaSon-android-conectado.apk` | `34a86d5` | 35,0 MB | `dd2e1ee9f44a27046a8e79b1db9be8f422fd727622723d39d4d86a8b102a13bc` |

## Al actualizarlos

Apple: desde un Mac, `npm run ejecutables:apple` en `frontend/`; o, sin Mac, lanzar a mano el flujo
«Ejecutables Apple» con «subir» marcado (o poner la etiqueta `ejecutables-apple` a la PR), que hace
el commit en `apple/`. El resto:


1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
