# ADR-0022 · Menos viajes a la base de datos y arranque más rápido de la app

**Estado:** Aceptado (16 dic 2026). Lo pidió el Product Owner («la app tiene un sistema de carga muy
lento»), que aprobó las cinco mejoras propuestas. Matiza el «efecto inmediato» de ADR-0011 (P-21) sin
cambiarlo.

## Contexto

El servidor está en un portátil de la red local, que ahora es el punto de acceso de un móvil, y la
MariaDB está fuera, en el servidor del instituto (RNF-18). Cada viaje a la BD cuesta decenas o
cientos de milisegundos. Antes de este cambio:

- **Cada petición con sesión** hacía entre 8 y 12 viajes antes de su propio trabajo: comprobar la
  conexión (ping de sqlx), `BEGIN`, sesión, usuario, último uso, roles, `COMMIT` y la matriz de
  permisos entera, que cada módulo vuelve a leer en cada operación.
- **El pool** no dejaba conexiones abiertas: tras un rato sin uso, cada una nueva pagaba TCP, TLS,
  usuario y los `SET` de la sesión.
- **Al abrir la app** se probaban las direcciones del servidor una a una, con 4 s de espera cada
  una, y `GET /salud` consultaba la BD remota. Tras cambiar de red, las direcciones guardadas no
  respondían y cada una costaba la espera entera, con la pantalla en blanco. La hoja de estilos de
  la fuente (Google Fonts) bloqueaba la primera pantalla.
- **Al entrar** se hacían dos peticiones seguidas: iniciar sesión y pedir los permisos.
- El servidor se arrancaba sin optimizar (`cargo run`); eso lo resolvió ADR-0021, que lo compila en
  modo release dentro de la app.

## Decisión

1. **Memoria de sesiones y permisos** (`ident::cache`), solo en el servidor (las pruebas trabajan
   sin ella). Una sesión comprobada y la matriz de concesiones se recuerdan **15 s como mucho**. Si
   no está en memoria, la sesión se comprueba con una consulta (sesión y usuario juntos), otra de
   roles y el apunte del último uso, sin transacción.
2. **Efecto inmediato (P-21, RNF-05) sin excepciones:**
   - Toda escritura de identidad que cambia quién puede qué (cuentas, roles, asignaciones,
     concesiones, contraseñas, cierre, renovación y revocación de sesiones) vacía la memoria en el
     repositorio, antes de confirmar, y otra vez justo después de confirmar.
   - Un contador de generación impide guardar lo que se leyó antes de un vaciado.
   - Solo se guarda lo leído con una conexión propia del pool, nunca dentro de una transacción: ni
     lo aún sin confirmar ni la foto antigua de una transacción larga de otro módulo entran en la
     memoria. Dentro de identidad se sigue leyendo siempre de la BD.
   - Hay un único servidor (ADR-0016, ADR-0021), así que la memoria del proceso basta. Si algún día
     hubiera varios, habría que revisarlo.
   - Un cambio hecho a mano en la BD (fuera de la aplicación) tarda hasta 15 s en notarse.
3. **Pool:** 2 conexiones siempre abiertas, cierre de las demás a los 5 minutos sin uso y sin ping
   antes de cada consulta; solo se comprueba la conexión que lleva más de 30 s parada.
4. **`GET /salud?bd=no`** responde sin consultar la BD. Las apps la usan para encontrar el servidor,
   y prueban todas las direcciones a la vez (gana la de más prioridad que responde, con 300 ms de
   gracia) y recorren la subred en tandas de 64 que acaban en cuanto una responde. Mientras tanto se
   ve «Conectando…» (`index.html`) y la fuente se carga sin bloquear.
5. **`POST /ident/sesion` devuelve `sesion`** con lo mismo que `GET /ident/sesion` (roles y
   permisos). Al arrancar, la app pide `/modulos` y la sesión a la vez.

## Consecuencias

- Una pantalla con sesión ya comprobada no hace ningún viaje a la BD antes de su propio trabajo, y
  la comprobación de permisos de los módulos tampoco.
- Un cliente antiguo sigue funcionando: `bd=no` y `sesion` son opcionales.
- Pendiente de medir en la red real. Siguientes pasos posibles si hace falta: no repetir las
  migraciones de todos los módulos en cada arranque y agrupar las consultas de cada pantalla.
