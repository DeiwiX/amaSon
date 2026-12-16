# ADR-0009 · Autenticación y sesiones

**Estado:** Aceptado (11 dic 2026; decisión C-12). Los detalles marcados como provisionales se
cerrarán con API y frontend antes de implementar las rutas.

## Contexto

RF-94 pide usar la cuenta corporativa como identidad. El correo se simula (PI-86), así que las
cuentas son propias del sistema. Las altas las hacen administración, jefatura o el
superadministrador (PI-68) y las contraseñas se recuperan desde administración (PI-69). Los
clientes sin cuenta acceden con un código enviado a su correo (PI-70, PI-71). Hay dos tipos de
cliente: web en navegador y aplicación Android con Tauri.

## Decisión

- **Cuentas propias.** El identificador de acceso es el correo corporativo. No hay autorregistro de
  usuarios internos.
- **Contraseñas** con Argon2id (parámetros por defecto de la biblioteca `argon2`, que siguen las
  recomendaciones vigentes) y sal aleatoria por contraseña. Nunca se guardan ni registran en claro.
  Política mínima: entre 10 y 128 caracteres, distinta del correo y sin espacios al principio ni
  al final (añadido el 16 dic 2026: suelen colarse al copiar y pegar; en medio sí se admiten). Sin
  reglas de composición obligatorias, que empujan a contraseñas previsibles. El correo se recorta y
  se pasa a minúsculas; la contraseña, en cambio, se compara siempre tal cual, sin recortarla.
- **Web:** sesión en servidor identificada por una cookie `HttpOnly`, `Secure` y `SameSite=Strict`,
  más protección CSRF en las peticiones que modifican datos. La sesión se guarda en BD para poder
  revocarla.
- **Aplicación Tauri:** token de acceso de corta duración y token de renovación rotatorio, guardado
  en el almacenamiento seguro del dispositivo. Ambos se pueden revocar en servidor.
- **Clientes sin cuenta:** código de un solo uso enviado al correo junto al número de pedido; da
  acceso limitado a ese pedido (consultar, cancelar, devolver) y caduca.
- **Protección:** bloqueo temporal tras intentos fallidos y límite de peticiones en inicio de sesión
  y en la solicitud de códigos. La respuesta no revela si el correo existe.
- **Permisos** comprobados en cada servicio de dominio, no solo en la ruta. El modelo es rol más
  departamento; la matriz inicial es provisional hasta cerrar PI-67 (ver `modulos/ident`).

Provisional, a concretar con API y frontend: duración de sesión y de tokens, número de intentos
antes del bloqueo y formato exacto del código de cliente.

## Alternativas

- **JWT sin estado para todo:** evita guardar sesiones, pero revocar es difícil y en web expone más.
- **Proveedor externo (OIDC, Keycloak):** aporta doble factor y SSO, pero es otro servicio que
  desplegar y mantener; se puede añadir después sin cambiar el modelo de permisos.

## Consecuencias

- Hace falta almacenar sesiones y tokens: la tabla `ident_sesion` guarda solo el hash del token
  (web y aplicación), con caducidad, revocación y detección de reutilización al rotarlo.
- El superadministrador es el rol de sistema `SUPERADMIN`, no una marca del usuario.
- El doble factor no entra en el MVP; el diseño no lo impide.
- DNI y firma no intervienen en la autenticación; su tratamiento depende de PI-112.
