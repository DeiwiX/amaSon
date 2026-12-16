# ADR-0019 · La aplicación de escritorio se actualiza sola desde el servidor de la red local

**Estado:** Aceptado como **[PROVISIONAL]** (16 dic 2026), por PI-72 (plataformas). Amplía ADR-0014
y ADR-0016. Lo pidió el Product Owner el 16 dic 2026: «si detecta un cambio se actualiza el .exe»,
dejando fuera Android e iOS por lo que tardan en compilarse. Ese mismo día pidió quitar los
ejecutables de demostración: los conectados pasan a `ejecutables/`.

## Contexto

Cada cambio en main obligaba a recompilar a mano en el portátil del Product Owner (que hace de
servidor) y pasar el `.exe` a los compañeros, que se quedaban con versiones viejas: el 16 dic un
portátil con el ejecutable del día anterior no encontraba el servidor. El servidor está en la red
local, sin servicios en la nube (RNF-18), y la app lo busca recorriendo la red (ADR-0016): un equipo
de esa red podría hacerse pasar por el servidor.

## Decisión

1. **Actualizador oficial de Tauri 2** (`tauri-plugin-updater`) solo en el ejecutable de
   escritorio conectado (`--features conectado`). Android, iOS y la web no lo llevan.
2. **El propio servidor reparte la versión nueva**, sin nube: `GET /api/v1/app/escritorio`
   devuelve la última versión publicada en el formato del actualizador de Tauri (204 si no hay
   ninguna) y `GET /api/v1/app/escritorio/instalador`, el instalador. La dirección de descarga se
   arma con la cabecera `Host`, así vale aunque cambie la IP del servidor. Los ficheros están en
   `AMASON_ACTUALIZACIONES_DIRECTORIO` (`datos/actualizaciones`, fuera del repositorio). Sin sesión:
   la app pregunta antes de iniciarla y el instalador sirve para la primera instalación desde el
   navegador. No hay reglas de negocio.
3. **Firma obligatoria.** El instalador se firma con una clave que se crea la primera vez en el
   equipo que compila (`%USERPROFILE%\.amason\actualizador.key`, sin contraseña, nunca en el
   repositorio); la clave pública va dentro de la app, que no instala nada con otra firma. Así la
   descarga por HTTP de la red local (`dangerousInsecureTransportProtocol`) no permite colar otro
   programa. Probado: un instalador alterado o firmado con otra clave se rechaza.
4. **Instalador NSIS por usuario** en lugar del `.exe` suelto, porque el actualizador de Windows
   actualiza instalaciones: se instala en `%LOCALAPPDATA%\amaSon-conectado` sin pedir
   administrador, y al actualizar solo muestra una barra de progreso (`installMode: passive`).
5. **Versión que crece con main:** `0.1.<número de commits>`. El actualizador solo instala una
   versión mayor que la instalada.
6. **La app pregunta al arrancar, y solo entonces**, en cuanto encuentra el servidor. Si hay
   versión nueva, la instala en ese momento y se vuelve a abrir, como cualquier otro programa
   (actualizado el 16 dic, ver abajo).
7. **[SUSTITUIDA el 16 dic, ver abajo] Recompilado automático en el equipo del servidor**:
   `despliegue/vigilar-main.ps1`, que lanza `arrancar-conectado.ps1` en otra ventana, mira main cada
   10 minutos. Si hay commits nuevos, el clon está en `main` y no tiene cambios sin confirmar, hace
   `git pull --ff-only`. Si ha cambiado `frontend/` desde la versión publicada, recompila solo el
   instalador de escritorio y lo publica en el servidor. No hace commits ni toca `ejecutables/`. Si
   cambia `backend/`, avisa de que hay que reiniciar el servidor, sin reiniciarlo.
8. **Sin ejecutables de demostración.** `ejecutables/` guarda solo los que hablan con el servidor
   (escritorio, web y Android), generados con `npm run ejecutables`. Se quitan los de demostración
   de Windows, Android, macOS e iOS, sus scripts y el flujo «Ejecutables Apple». El modo demo del
   código (`build:demo-local`, `start:demo`) se queda.

## Alternativas descartadas

- **Compilar en GitHub Actions** en cada push: no carga el portátil, pero el compilado pasaría por
  un servicio externo (RNF-18) y la clave de firma tendría que estar en GitHub.
- **Recompilar con una orden a mano:** sigue dependiendo de acordarse.
- **Actualizador propio que reemplace el `.exe` suelto:** más código propio y la firma habría que
  hacerla igual.
- **Subir cada versión al repositorio:** unos 16 MB de historial por cambio.

## Consecuencias

- Cada compañero instala la app una vez (desde `ejecutables/escritorio/` o desde
  `http://<servidor>:8080/api/v1/app/escritorio/instalador`). Después se actualiza sola.
- Si se pierde la clave privada, las apps instaladas no aceptan versiones nuevas: hay que crear otra
  y reinstalar a mano.
- Recompilar carga el portátil del servidor unos minutos (RNF-03). Solo pasa cuando cambia
  `frontend/`. La primera compilación del instalador descarga NSIS (una vez).
- La app y el servidor pueden quedar desfasados si cambia el backend y no se reinicia el servidor.
- Dependencias nuevas, solo en el escritorio conectado: `tauri-plugin-updater` (trae su cliente
  HTTP y la comprobación de firmas minisign) y `serde`, que ya venía con Tauri. Unos 2 MB más de
  ejecutable, sin coste al usarla.

## Actualización (16 dic 2026, tarde)

A petición del Product Owner («no puedo depender de que el cliente sepa que tiene que usar el
.bat»):

- **Se quita `despliegue/vigilar-main.ps1`** y su arranque desde `arrancar-conectado.ps1`
  (decisión 7). Una versión nueva se publica en el servidor con `npm run ejecutables -- escritorio`
  (o `-SoloPublicar`) en el equipo del servidor, cuando quien desarrolla lo decide.
- **La app se actualiza al abrirse, como cualquier otro programa** (decisión 6): pregunta al
  servidor una sola vez por arranque; si hay versión nueva, la instala sin preguntar (sin cuenta
  atrás ni «Más tarde») y se vuelve a abrir. Mientras está abierta no vuelve a preguntar. Si la
  instalación falla, deja seguir con la versión instalada.
- La web (`ejecutable-web`) lleva sus pantallas dentro y no se actualiza sola; Android tampoco.
