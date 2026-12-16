# ADR-0021 · El servidor va dentro de la app de escritorio y lo arranca el equipo marcado como servidor

- **Estado:** Aceptado, provisional (PI-72)
- **Fecha:** 2026-12-16
- **Requisitos:** RNF-18, RNF-08, RNF-05, RNF-03, RNF-01; ADR-0014, ADR-0016 y ADR-0019
- **Sustituye:** el arranque con `despliegue/arrancar-servidor.bat` y `arrancar-conectado.ps1`
  (ADR-0016, decisión 1)

## Contexto

Hasta ahora el servidor se arrancaba con un `.bat` que lanzaba `cargo run` (necesita Rust y compila
en modo depuración), ajustaba el `.env`, abría el cortafuegos y escribía la dirección del equipo
para las apps. El Product Owner no quiere depender de que el cliente sepa que tiene que usar el
`.bat`: «desde el .exe también debe arrancar el servidor, todo lo necesario para que funcione el
programa».

Si cada `.exe` arrancara su propio servidor, cada equipo tendría sus documentos, sus buzones y su
SFTP, y lo que sube uno no lo vería otro (RNF-08). Por eso el servidor sigue siendo uno solo en la
red local.

## Decisión

Opción elegida por el Product Owner: **un equipo marcado como servidor, con el mismo instalador**.

1. **El instalador de escritorio lleva el servidor** (`amason-servidor.exe`, compilado en release
   junto a la app por `npm run ejecutables -- escritorio`, con `bundle.externalBin` de Tauri). Se
   actualiza con la app (ADR-0019). Android y la web no lo llevan.
2. **Se marca una vez** en la pantalla «Servidor» del equipo que hace de servidor: «Este equipo es
   el servidor», con la carpeta que tiene su `.env` (base de datos, correo) y sus `datos/`
   (documentos, buzones, actualizaciones). La marca es `servidor.json` en la carpeta de
   configuración de la app. Esa carpeta no se mueve ni se copia (RNF-08).
3. **Al marcarlo**, la app abre el cortafuegos de Windows solo a la red local: los puertos del
   servidor y el propio programa, para que Windows no lo pregunte ni lo bloquee. Pide permiso de
   administrador una vez.
4. **Cada vez que se abre la app en ese equipo**, antes de buscar el servidor, lo arranca si no
   responde ya: sin ventana, en esa carpeta, con su registro en `datos/servidor.log`. Lo que en el
   `.env` escucha solo en 127.0.0.1 (API, SFTP, POP3, IMAP y SMTP) lo pasa a 0.0.0.0 por variables
   de entorno, que mandan sobre el `.env`, sin cambiar el fichero. Si falta, pone el certificado
   propio del correo.
5. **El servidor sigue en marcha al cerrar la app**, porque los demás equipos lo usan. Solo se
   cierra para instalar una versión nueva (el instalador tiene que cambiar su fichero) o al pulsar
   «Dejar de ser el servidor»; la app nueva lo vuelve a arrancar al abrirse.
6. **La dirección del equipo** (`public/conexion.local.json`, fuera del repositorio) la escribe
   ahora `npm run ejecutables`, que se ejecuta en el equipo del servidor. Si no responde, la app la
   busca en su red (ADR-0016).
7. Se quitan `despliegue/arrancar-servidor.bat` y `despliegue/arrancar-conectado.ps1`.

## Alternativas descartadas

- **Instalador aparte para el servidor:** dos instaladores y dos actualizaciones.
- **Cada `.exe` arranca su servidor:** datos repartidos entre equipos (RNF-08).
- **Servicio de Windows:** arrancaría sin abrir la app, pero instalarlo pide administrador en cada
  versión y es más difícil de ver y de parar. Se puede revisar si hace falta que el servidor
  arranque solo al encender el equipo.

## Consecuencias

- El cliente solo instala la app y abre el `.exe`. En el equipo del servidor, además, lo marca
  una vez. El equipo del servidor tiene que estar encendido, y la app abierta al menos una vez
  desde que se encendió, mientras se use la aplicación.
- El instalador crece con el servidor, también en los equipos que no lo usan (RNF-03).
- El servidor corre en release: más rápido que con `cargo run` en depuración.
- Al instalar una versión nueva en el equipo del servidor, el servidor se para unos segundos y los
  demás equipos pierden la conexión hasta que vuelve. Un cierre a mitad de una escritura podría
  dejar una operación a medias [PROVISIONAL]: se revisará con el apagado ordenado del servidor.
- Ya no se ordenan las redes wifi (`AMASON_REDES_WIFI`): Windows recuerda el orden que dejó el
  script anterior y la app encuentra el servidor en la red en la que esté.
- Si cambia el `backend/` en main, hay que publicar una versión nueva para que el servidor la lleve.
