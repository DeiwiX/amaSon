-- Solicitud de alta como cliente del portal (PI-68, precisión del 17 dic 2026; RN-21).
-- El cliente no se registra él mismo: rellena un formulario público con sus datos y la contraseña
-- que quiere usar, y la petición entra en la cola de solicitudes. Al aceptarla, administración
-- crea en un solo paso su ficha de cliente y su cuenta, ya vinculadas.
-- La contraseña se guarda solo como hash Argon2id (ADR-0009) y se borra al resolver la solicitud.
ALTER TABLE terceros_solicitud
    ADD COLUMN cuenta_clave_hash VARCHAR(255) NULL
        COMMENT 'Hash Argon2id de la contraseña elegida al pedir el alta como cliente; se borra al resolver (PI-68).'
        AFTER datos;
