# amaSón · frontend

Aplicación Angular 22 del ERP de amaSón: web y, con Tauri 2 (`src-tauri/`), escritorio y Android (ADR-0004; plataformas definitivas pendientes de PI-72).

```powershell
npm ci
npm start                # con el backend simulado → http://localhost:4200
npm run start:servidor   # con el servidor real del equipo (backend/, puerto 8080)
npm run start:demo       # servidor real + correo y seguimiento por pedido simulados (demostraciones)
npm test
npm run build
```

- Conexión con el backend, qué es real y qué es propuesta: [`docs/INTEGRACION.md`](docs/INTEGRACION.md).
- Contrato real: [`../backend/openapi/openapi.json`](../backend/openapi/openapi.json) (acceso, usuarios, roles y correo). Propuesta para el seguimiento público: [`docs/api/openapi.yaml`](docs/api/openapi.yaml).
- Permisos por rol (matriz aprobada el 13 dic 2026, PI-67): `npm run permisos` los genera desde [`../docs/requisitos/permisos/matriz-permisos.csv`](../docs/requisitos/permisos/matriz-permisos.csv).
- Requisitos que cubre: RF-14, RF-16 y RNF-05 (acceso por rol y departamento), RF-95 y RF-100 (correo), RF-26 (seguimiento sin cuenta, simulado), RNF-01 y RNF-03 (interfaz ligera).

## Ruta con tráfico real (TomTom) **[PROVISIONAL · PI-72]**

En el seguimiento simulado, la furgoneta va a velocidad real (x1). Si existe `public/tomtom.local.json` con `{"key": "…"}` (copia `public/tomtom.example.json`), la ruta va por calles y la velocidad y el tiempo estimado salen de TomTom con tráfico real (una consulta cada 5 min), y al acercar el mapa (zoom 15+) se ven los nombres de las calles (capa de etiquetas de TomTom). Sin ese archivo, línea entre paradas a 30 km/h. La furgoneta sigue siendo simulada (RF-40, RF-48).

- La clave **nunca** va al repositorio: el archivo está en `.gitignore`.
- Ojo: si el archivo existe al compilar, la clave entra en la app. Bórralo antes de generar ejecutables que se vayan a subir a `ejecutables/`.

## Ejecutables de demostración **[PROVISIONAL]**

```powershell
npm run ejecutables              # los tres; también: -- escritorio, -- web, -- android
npm run ejecutables:apple        # en un Mac: macOS, web e iOS; también: -- macos, -- web, -- ios
npm run ejecutables:android      # la APK desde un Mac o Linux (Android SDK con NDK)
```

| Fichero en [`../ejecutables/`](../ejecutables/LEEME.md) (se sube al repositorio) | Qué es |
|---|---|
| `escritorio/amaSon-escritorio.exe` | Aplicación Tauri 2 para Windows (`src-tauri/`); necesita WebView2, incluido en Windows 11 |
| `web/amaSon-web.exe` | Sirve la web en `127.0.0.1:4300` y abre el navegador (`ejecutable-web/`) |
| `android/amaSon-android.apk` | La misma aplicación Tauri para Android 8 o posterior, con firma de pruebas |
| `apple/macos/amaSon-macos.zip` y `apple/macos/amaSon-web` | La aplicación Tauri y el ejecutable web para macOS 11 o posterior (universal), con firma ad hoc |
| `apple/ios/amaSon-ios.ipa` | La aplicación Tauri para iOS 14 o posterior, sin firmar (se firma al instalarla) |

- Usan la configuración `demo-local`: el backend simulado de `environment.development.ts` va dentro y **no se conectan al servidor**. Son solo para enseñar el producto; los cambios se pierden al cerrar.
- Son demostraciones: no cierran la decisión de plataformas (PI-72 y §10 de los requisitos).
- Al regenerarlos, actualiza la tabla de versiones de [`../ejecutables/LEEME.md`](../ejecutables/LEEME.md) y súbelos en una PR propia.
- Requisitos para compilar: Rust (con los destinos `aarch64-linux-android` y `armv7-linux-androideabi`), C++ de Visual Studio y, para la APK, Android SDK con NDK. Los de Apple necesitan macOS con Xcode; sin Mac se compilan con el flujo «Ejecutables Apple» de GitHub Actions (`scripts/ejecutables-apple.sh`).
