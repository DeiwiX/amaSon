-- Una sola persona por cuenta (petición del Product Owner, 18 dic 2026; RNF-05, RF-11).
-- Si la cuenta ya tiene una sesión en uso en otro equipo, el segundo inicio de sesión se rechaza
-- con un mensaje claro. Una sesión que lleva más de `ident.sesion_minutos_inactividad` minutos sin
-- usarse (equipo apagado, ventana cerrada sin salir) se da por abandonada: el nuevo inicio de
-- sesión la cierra y entra. La aplicación abierta avisa al servidor cada minuto.
-- [PROPUESTA] Los valores iniciales los puede cambiar el superadministrador desde los parámetros.

INSERT IGNORE INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('ident.sesion_unica', 'true', 'booleano', 'Una cuenta solo puede estar abierta en un equipo a la vez (true/false).'),
 ('ident.sesion_minutos_inactividad', '5', 'entero', 'Minutos sin uso tras los que una sesión se da por abandonada y deja entrar desde otro equipo.');
