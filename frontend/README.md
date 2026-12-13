# amaSón · frontend

Aplicación Angular 22 del ERP de amaSón (web; más adelante, Tauri 2 para escritorio y móvil, ADR-0004).

```powershell
npm ci
npm start                # con el backend simulado → http://localhost:4200
npm run start:servidor   # con el servidor real del equipo (backend/, puerto 8080)
npm run start:demo       # servidor real + correo y seguimiento por pedido simulados (demostraciones)
npm test
npm run build
```

- Conexión con el backend, qué es real y qué es propuesta: [`docs/INTEGRACION.md`](docs/INTEGRACION.md).
- Contrato real: [`../backend/openapi/openapi.json`](../backend/openapi/openapi.json). Propuesta para correo y seguimiento: [`docs/api/openapi.yaml`](docs/api/openapi.yaml).
- Permisos por rol (provisional, PI-67): `npm run permisos` los genera desde [`../docs/requisitos/permisos/matriz-permisos.csv`](../docs/requisitos/permisos/matriz-permisos.csv).
- Requisitos que cubre: RF-14, RF-16 y RNF-05 (acceso por rol y departamento), RNF-01 y RNF-03 (interfaz ligera).

## Ejecutables de demostración **[PROVISIONAL]**

```powershell
npm run ejecutables              # los tres; también: -- escritorio, -- web, -- android
```

| Fichero en `../ejecutables/` (no se sube) | Qué es |
|---|---|
| `escritorio/amaSon-escritorio.exe` | Aplicación Tauri 2 para Windows (`src-tauri/`); necesita WebView2, incluido en Windows 11 |
| `web/amaSon-web.exe` | Sirve la web en `127.0.0.1:4300` y abre el navegador (`ejecutable-web/`) |
| `android/amaSon-android.apk` | La misma aplicación Tauri para Android 8 o posterior, con firma de pruebas |

- Usan la configuración `demo-local`: el backend simulado de `environment.development.ts` va dentro y **no se conectan al servidor**. Son solo para enseñar el producto; los cambios se pierden al cerrar.
- Son demostraciones: no cierran la decisión de plataformas (PI-72 y §10 de los requisitos).
- Requisitos para compilar: Rust (con los destinos `aarch64-linux-android` y `armv7-linux-androideabi`), C++ de Visual Studio y, para la APK, Android SDK con NDK.
