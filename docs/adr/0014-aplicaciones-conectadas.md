# ADR-0014 · Aplicaciones conectadas al servidor real

**Estado:** Aceptado como **[PROVISIONAL]** (15 dic 2026), por PI-72 (plataformas). Lo pidió el
Product Owner el 15 dic 2026 («quiero que se conecten realmente», con el servidor en su equipo y un
túnel de Cloudflare). Amplía ADR-0009 (sesiones) y ADR-0013 (HTTP/HTTPS). **El punto 3 (túnel de
Cloudflare y gist) queda sustituido por ADR-0016** (16 dic 2026): el servidor se usa solo en la red
local, sin servicios en la nube (RNF-18). Los puntos 1, 2 y 4 siguen vigentes.

## Contexto

Hasta ahora los ejecutables (escritorio, web, Android e iOS) llevaban dentro el backend simulado y
no se conectaban al servidor (CLAUDE.md §8). Para enseñar el correo real con el exterior hace falta
que hablen con el servidor de verdad.

Problemas que eso plantea:

- La aplicación Tauri no comparte origen con el servidor (`tauri://localhost`,
  `http://tauri.localhost`), así que la cookie de sesión (`SameSite=Strict`, `Path=/api`) no
  viaja, y el servidor no habilitaba CORS.
- El servidor corre en el equipo del Product Owner (gratis, sin alojamiento: no se quiere pagar). Se
  publica con un túnel rápido de Cloudflare, cuya dirección `https://….trycloudflare.com` **cambia
  cada vez que se arranca**, y se quiere que todo arranque «del tirón», sin escribir la dirección.

## Decisión

1. **Sesión por token en las aplicaciones.** Los ejecutables conectados (`environment.conectado.ts`,
   `npm run build:conectado`) piden una sesión de tipo `aplicacion` (ADR-0009, 30 días), guardan el
   token en el equipo y lo envían en `Authorization: Bearer`. La web normal sigue con la cookie.
2. **CORS solo para las aplicaciones y sin credenciales** (`crates/api/src/cors.rs`). Lista cerrada
   de orígenes en `AMASON_CORS_ORIGENES`; por defecto, los de Tauri y los del ejecutable web
   (`http://127.0.0.1:4300`–`4320`). `*` no se admite y `no` lo apaga. Como no se permiten
   credenciales, ninguna página de otro sitio puede usar la cookie de un usuario: la protección CSRF
   de ADR-0009 no cambia.
3. **Dirección publicada en un gist secreto de GitHub.** `despliegue/arrancar-conectado.ps1` arranca
   el servidor y el túnel, lee la dirección y la escribe en un gist secreto del Product Owner (con su
   token de GitHub, que nunca va al repositorio). La aplicación lleva dentro la dirección de ese gist
   (`frontend/public/conexion.local.json`, fuera del repositorio) y, al abrirse, prueba en orden:
   la escrita a mano en la pantalla «Servidor», la publicada, la última que funcionó y
   `127.0.0.1:8080`. Se queda con la primera que responde a `GET /api/v1/salud`.
4. **Los ejecutables de demostración no cambian.** Los conectados se compilan aparte
   (`npm run ejecutables:conectados`) y se guardan en `ejecutables/conectados/`. *(Desde ADR-0019,
   16 dic 2026, ya no hay ejecutables de demostración: los conectados están en `ejecutables/` y se
   generan con `npm run ejecutables`.)*

## Alternativas descartadas

- **Servidor en la red local (wifi).** Gratis y estable, pero solo funciona dentro de la misma red y
  en Android obliga a permitir HTTP sin cifrar. El código lo admite igualmente: basta escribir
  `http://IP:8080` en la pantalla «Servidor» y añadir el origen a `AMASON_CORS_ORIGENES` si hace falta.
- **Alojamiento en la nube.** Las opciones gratuitas piden tarjeta; descartado por coste.
- **Túnel con nombre fijo de Cloudflare.** Necesita un dominio propio (de pago).
- **Servicios de avisos sin cuenta (p. ej. ntfy.sh).** Cualquiera que conozca el tema podría publicar
  otra dirección y llevarse las contraseñas; en el gist solo escribe su dueño.

## Consecuencias

- Mientras el script esté abierto, el servidor es accesible desde Internet por la dirección del
  túnel. Lo protegen el inicio de sesión, los permisos (RNF-05) y el límite de intentos.
- **[PROVISIONAL]** Detrás del túnel todas las peticiones llegan desde `127.0.0.1`: el límite de
  intentos de inicio de sesión por IP pasa a ser global y la auditoría anota `127.0.0.1`. Si hace
  falta, se leerá la IP de `CF-Connecting-IP` solo cuando la petición venga del túnel.
- El token no se renueva solo (`/ident/sesion/renovar` queda para cuando haga falta): caduca a los
  30 días y entonces se vuelve a entrar.
- En Android los ejecutables conectados y los de demostración tienen el mismo identificador
  (`es.amason.demo`): instalar uno sustituye al otro.
- Cuando se cierre PI-72 con un alojamiento real, el gist y el túnel se sustituyen por la dirección
  fija del servidor.
