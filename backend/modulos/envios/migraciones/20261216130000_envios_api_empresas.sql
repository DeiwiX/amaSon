-- Credenciales de la API de Logística para empresas (RL2 §3, §6.5) [PROPUESTA · RL2].
--
-- [PROVISIONAL · PI-121, PI-123] Una empresa cliente con cuenta del portal recibe credenciales
-- solo después de que Logística apruebe su expediente a mano; se revocan, no se borran (RNF-08).
-- De la clave solo se guarda su SHA-256: quien lea la tabla no puede usarla. La API escucha solo
-- en la red local, como el resto del servidor (RNF-18): no hay pasarela pública.
-- Tabla nueva: no está en docs/bd/modelo.

CREATE TABLE IF NOT EXISTS envios_credencial_api (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Empresa cliente (terceros_cliente).',
    nombre                       VARCHAR(100) NOT NULL COMMENT 'Para qué la usa: «ERP de la tienda», «pruebas»...',
    prefijo                      CHAR(8) NOT NULL COMMENT 'Primeros caracteres de la clave, para reconocerla.',
    clave_hash                   CHAR(64) NOT NULL COMMENT 'SHA-256 de la clave, en hexadecimal.',
    estado                       ENUM('activa','revocada') NOT NULL DEFAULT 'activa',
    ultimo_uso_en                DATETIME(3) NULL COMMENT 'Último uso (UTC).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Emisión (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Quien la emitió (sin FK: lo audita nucleo_auditoria).',
    revocada_en                  DATETIME(3) NULL,
    revocada_por                 BIGINT UNSIGNED NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uq_envios_credencial_api_1 (clave_hash),
    KEY ix_envios_credencial_api_1 (cliente_id, estado),
    CONSTRAINT fk_envios_credencial_api_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Credenciales de la API de Logística para empresas. [PROPUESTA · RL2]';

INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('envios.credenciales_api_gestionar', 'envios', 'Emitir y revocar credenciales de la API de Logística para empresas (RL2 §3, PI-123)', TRUE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'todos' AS ambito
    UNION ALL SELECT 'JEFE_DEPTO', 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = 'envios.credenciales_api_gestionar';
