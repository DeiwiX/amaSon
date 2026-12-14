# Ejecutables de demostración **[PROVISIONAL]**

Versiones compiladas de la aplicación para enseñar el producto sin instalar nada más. Se generan
desde `frontend/` con `npm run ejecutables` (detalles en
[`frontend/README.md`](../frontend/README.md#ejecutables-de-demostración-provisional)).

| Fichero | Qué es |
|---|---|
| [`escritorio/amaSon-escritorio.exe`](escritorio/amaSon-escritorio.exe) | Aplicación Tauri 2 para Windows; necesita WebView2 (incluido en Windows 11) |
| [`web/amaSon-web.exe`](web/amaSon-web.exe) | Sirve la web en `127.0.0.1:4300` y abre el navegador |
| [`android/amaSon-android.apk`](android/amaSon-android.apk) | La misma aplicación para Android 8 o posterior, con firma de pruebas |

- Llevan la configuración `demo-local`: el backend simulado va dentro y **no se conectan al
  servidor**. Los datos son ficticios y los cambios se pierden al cerrar.
- Son demostraciones: **no cierran la decisión de plataformas** (PI-72 y §10 de los requisitos;
  RNF-03, RNF-11).
- Windows puede avisar de que el programa no está firmado («Más información» → «Ejecutar de todas
  formas»). La APK pide permitir orígenes desconocidos.

## Versión actual

Compilados el 13 dic 2026 desde `main` en `6ab8d93` (PR 26). Los cambios posteriores del backend
no les afectan, porque no se conectan a él.

| Fichero | Tamaño | SHA-256 |
|---|---|---|
| `amaSon-escritorio.exe` | 17,0 MB | `836a5e9dc6d5f546702659aa5c5227b0f3ddd3927ea0304539311f7cdc1b571e` |
| `amaSon-web.exe` | 15,0 MB | `45646ffc8e4fe463f73d31ec554c29b0c25664992bd2d7d61228c74a8d9ed7d9` |
| `amaSon-android.apk` | 36,3 MB | `d4919326cf01d1dd8ab47031cb075a9cded8b73d4a5bd4af16053acccd7f6a93` |

## Al actualizarlos

1. Desde `frontend/`, `npm run ejecutables` (sobrescribe esta carpeta).
2. Actualiza la tabla de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
3. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade unos 70 MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar.
