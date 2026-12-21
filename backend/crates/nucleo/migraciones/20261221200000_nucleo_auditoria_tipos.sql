-- Hoja del cliente, bloque 4 (21 dic 2026; RF-106): la auditoría apunta también los cierres de
-- sesión y los correos enviados y recibidos con éxito, además de lo que ya apuntaba. Solo se
-- añaden valores al final del ENUM: los apuntes que ya hay no cambian.
ALTER TABLE nucleo_auditoria
    MODIFY COLUMN accion ENUM('acceso','consulta','alta','modificacion','baja','eliminacion','descarga',
                              'permiso','inicio_sesion','fallo_sesion','cierre_sesion','envio','recepcion')
        NOT NULL COMMENT 'Qué se hizo.',
    ADD KEY ix_nucleo_auditoria_accion (accion, momento),
    ADD KEY ix_nucleo_auditoria_modulo (modulo, momento);
