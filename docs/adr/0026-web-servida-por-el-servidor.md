# ADR-0026 · El servidor sirve la web y la publica junto al instalador de escritorio

- **Estado:** Aceptado, provisional (PI-72)
- **Fecha:** 2026-12-17
- **Requisitos:** RNF-18, RNF-03, RNF-01, RNF-05; ADR-0014, ADR-0016, ADR-0019 y ADR-0021

## Contexto

La versión web de la aplicación era un ejecutable aparte (`ejecutables/web/amaSon-web.exe`) que
servía la web en `127.0.0.1:4300` del equipo que lo abría. No se actualiza solo (ADR-0019): había
que recompilarlo a mano y copiarlo a cada equipo, y se quedaba atrás respecto a `main` (el 17 dic
seguía en el commit del 16 dic, 35 cambios de frontend por detrás). La app de escritorio, en
cambio, se actualiza sola desde el servidor de la red local.

El Product Owner eligió el 17 dic 2026 «las dos cosas»: recompilar el `.exe` web en ese momento
(PR 152) y que, además, el servidor sirva la web para que no vuelva a quedarse atrás.

## Decisión

1. **El servidor sirve la web** en `http://<servidor>:8080/` (fuera de `/api`) desde la carpeta
   `web/` del directorio de actualizaciones (`AMASON_ACTUALIZACIONES_DIRECTORIO`, por defecto
   `datos/actualizaciones`). Sin variables nuevas.
2. **Se publica a la vez que el instalador de escritorio.** `npm run ejecutables -- escritorio`
   (y `-- web`) copia la web conectada (`dist/conectado/browser`, la misma que lleva dentro el
   instalador) a esa carpeta; `-SinPublicar` lo evita. Se copia aparte y se cambia de nombre al
   final, para no servir nunca una web a medias.
3. **Rutas:** solo `GET` y `HEAD`. Lo que no es un fichero publicado devuelve `index.html`, porque
   las rutas de la web las resuelve Angular. `/api/...` sigue dando el 404 de la API. Las rutas con
   `..`, `\`, `:` o `%` no salen de la carpeta. Si no hay web publicada, todo lo de fuera de `/api`
   es 404, como hasta ahora.
4. **Caché:** los ficheros con huella en el nombre (`main-ABCD1234.js`) se guardan en el
   navegador; `index.html` y `conexion.local.json` se piden cada vez, para que una versión nueva se
   vea al recargar.
5. **La web habla con el mismo servidor que la sirve:** al arrancar, antes que la dirección escrita
   a mano, prueba el origen de la página (`core/api/servidor-conectado.ts`). Al ser el mismo
   origen, no necesita CORS.
6. **El `.exe` web se mantiene** en `ejecutables/` (por si hace falta abrir la web sin servidor
   cerca), pero ya no es la forma recomendada de abrir la web.
7. Sin dependencias nuevas: se sirve con Axum y Tokio, que ya estaban (RNF-03).

## Alternativas descartadas

- **Solo recompilar el `.exe` web a mano:** se vuelve a quedar atrás en cuanto cambia `main`.
- **`ServeDir` de `tower-http`:** pide activar la característica `fs` y sus dependencias para
  servir unos pocos ficheros; el manejador propio cabe en un fichero.
- **Compilar la web dentro del binario del servidor:** obliga a recompilar el servidor para cada
  cambio de frontend y lo hace más pesado.

## Consecuencias

- Desde cualquier equipo de la red local basta con abrir `http://<servidor>:8080` en el navegador,
  sin instalar nada. La web está al día con la última versión publicada en el servidor.
- La web va por HTTP en la red local, igual que la API (ADR-0016, [PROVISIONAL] frente a RNF-05).
- La web servida no se puede usar para marcar el equipo como servidor ni para recorrer la red:
  eso sigue siendo de las apps de escritorio y Android.
- Sigue sin decidirse qué plataformas se entregan (PI-72).
