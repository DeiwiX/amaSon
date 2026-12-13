-- Auditoría por departamento (requisitos §8.1, regla 11; P-11): administración consulta toda la
-- auditoría y cada jefe, la de su departamento. Para eso el apunte guarda el departamento del
-- dato afectado. Copia fiel del modelo de datos de referencia (docs/bd/modelo/sql/01_nucleo.sql).

ALTER TABLE nucleo_auditoria
    ADD COLUMN departamento_id BIGINT UNSIGNED NULL COMMENT 'Departamento del dato afectado, si lo tiene; lo rellena el módulo que registra. Sin FK, como usuario_id (P-11).' AFTER entidad_id,
    ADD KEY ix_nucleo_auditoria_4 (departamento_id, momento);
