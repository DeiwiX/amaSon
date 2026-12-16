# Ejecutables de amaSón **[PROVISIONAL · PI-72]**

Versiones compiladas de la aplicación que hablan con el **servidor real en la red local**, sin
túneles ni servicios en la nube (requisito del cliente, RNF-18; ADR-0014, ADR-0016). Se generan
desde `frontend/` con `npm run ejecutables` (detalles en
[`frontend/README.md`](../frontend/README.md#ejecutables-provisional--pi-72)).

Desde el 16 dic 2026 **no hay ejecutables de demostración** con datos ficticios, ni los de macOS e
iOS (ADR-0019): lo que antes estaba en `conectados/` está ahora aquí.

| Fichero | Qué es |
|---|---|
| `escritorio/amaSon-escritorio-instalador.exe` | Instalador de la aplicación Tauri 2 para Windows (por usuario, sin pedir administrador). **Se actualiza sola** desde el servidor. Necesita WebView2 (incluido en Windows 11) |
| [`web/amaSon-web.exe`](web/amaSon-web.exe) | Sirve la web en `127.0.0.1:4300` y abre el navegador |
| [`android/amaSon-android.apk`](android/amaSon-android.apk) | La misma aplicación para Android 8 o posterior, con firma de pruebas |

- El servidor se arranca con doble clic en `despliegue/arrancar-servidor.bat`, en el equipo que hace
  de servidor. Los demás equipos tienen que estar en su misma red (cable, wifi o punto de acceso).
- Son para enseñar la aplicación: **no cierran la decisión de plataformas** (PI-72 y §10 de los
  requisitos; RNF-03, RNF-11).
- Windows puede avisar de que el programa no está firmado («Más información» → «Ejecutar de todas
  formas»). La APK pide permitir orígenes desconocidos.

## La aplicación de escritorio se actualiza sola (ADR-0019)

- **Instalarla, una vez:** con el instalador de esta carpeta o, desde cualquier equipo de la red,
  abriendo en el navegador `http://<servidor>:8080/api/v1/app/escritorio/instalador`.
- **Después, nada:** al abrirse, pregunta al servidor si hay una versión nueva y, si la hay, la
  descarga, comprueba su firma, la instala y se vuelve a abrir.
- **Quién la recompila:** el equipo del servidor. `arrancar-servidor.bat` abre otra ventana con
  `despliegue/vigilar-main.ps1`, que mira main cada 10 minutos y, si ha cambiado `frontend/`,
  recompila solo el instalador de escritorio y lo deja en el servidor
  (`backend/datos/actualizaciones/`). No toca esta carpeta ni hace commits.
- Android y la web no se actualizan solos: tardan demasiado en compilarse. Se recompilan a mano.

## Versión actual

### Escritorio

El instalador todavía no compila desde `bddcd78`: falta la dependencia `serde_json` en
`frontend/src-tauri/Cargo.toml` para `--features conectado`. Cuando se arregle, se genera con
`npm run ejecutables -- escritorio`. Hasta entonces queda el ejecutable suelto anterior, sin
actualizador, compilado el 15 dic 2026 desde `12eede6`:

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `escritorio/amaSon-escritorio.exe` | `12eede6` | 16,4 MB | `37bcc65340a2fe30f0fd52ea9a8d9af5b9f44b9410d7d2d6e999475725cd955c` |

### Web y Android

Compilados el 16 dic 2026 desde `bddcd78` (main tras la PR 107: visor de documentos, flota y
servidor en la red local). Leen la dirección del servidor que deja `arrancar-servidor.bat` en el
equipo que los compila; si el servidor cambia de IP, se escribe a mano en la pantalla «Servidor».
Para enseñar la compra, el servidor necesita los módulos `envios` y `marketplace` en
`AMASON_MODULOS` y sus migraciones.

| Fichero | Origen | Tamaño | SHA-256 |
|---|---|---|---|
| `web/amaSon-web.exe` | `bddcd78` | 15,1 MB | `79c3d85390738f954f11ff539b5e5479cea97f0d4cee69c18c45f273f9a7f603` |
| `android/amaSon-android.apk` | `bddcd78` | 35,2 MB | `ea514b6877b6d09b198d667dee87443b8f2a4bbb87522a039a34bc1f5ad6b2a2` |

## Al actualizarlos a mano

1. En el equipo del servidor, arranca una vez `despliegue/arrancar-servidor.bat` (deja la dirección
   del equipo en `frontend/public/conexion.local.json`).
2. Desde `frontend/`, `npm run ejecutables` (o `-- escritorio`, `-- web`, `-- android`). El de
   escritorio se publica además en el servidor; `-SinPublicar` lo evita.
3. Actualiza las tablas de arriba: fecha, commit de origen, tamaños y SHA-256
   (`Get-FileHash -Algorithm SHA256 <fichero>` en PowerShell).
4. Súbelos en una PR propia, sin mezclarlos con cambios de código: cada versión añade decenas de MB
   al historial, así que solo se suben cuando haya algo nuevo que enseñar. Lo que publica
   `vigilar-main.ps1` no se sube.
