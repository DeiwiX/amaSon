-- Textos de la pantalla de acceso (RF-139, ADR-0012). Cada módulo siembra los de sus pantallas;
-- la tabla es del núcleo. Se editan desde la aplicación con ident.contenidos_gestionar (RF-140).
INSERT INTO nucleo_contenido_texto (clave, pantalla, valor, longitud_max, descripcion) VALUES
 ('acceso.titulo', 'acceso', 'Entrar en amaSón', 40, 'Título de la pantalla de acceso.'),
 ('acceso.campo_usuario', 'acceso', 'Correo corporativo', 40, 'Etiqueta del campo de usuario.'),
 ('acceso.campo_clave', 'acceso', 'Contraseña', 40, 'Etiqueta del campo de contraseña.'),
 ('acceso.boton_entrar', 'acceso', 'Entrar', 20, 'Botón para iniciar sesión.'),
 ('acceso.error_credenciales', 'acceso', 'El usuario o la contraseña no son correctos.', 120, 'Aviso cuando falla el acceso.');
