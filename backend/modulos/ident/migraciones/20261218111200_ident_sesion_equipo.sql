-- Equipo desde el que se abrió cada sesión (RF-151, RF-152; 18 dic 2026).
-- La aplicación guarda en el equipo un identificador al azar y lo manda al entrar; aquí solo se
-- guarda su huella SHA-256. Así, si una sesión se quedó abierta (se cerró la app sin «Mantener la
-- sesión iniciada», se recargó o se colgó), quien vuelve a entrar desde el MISMO equipo la sustituye
-- en vez de quedarse fuera por la regla de una sola sesión por cuenta.

ALTER TABLE ident_sesion
    ADD COLUMN equipo_hash CHAR(64) NULL COMMENT 'SHA-256 del identificador del equipo; nunca en claro.' AFTER agente;
