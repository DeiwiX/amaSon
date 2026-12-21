-- Quién inició cada ruta (ADR-0023, PR 6 del plan de reparto): si la inició el repartidor desde
-- la aplicación, el simulador no registra sus resultados (los pone él). Mismo cambio en
-- docs/bd/modelo (15_reparto.sql). Las rutas ya iniciadas quedan con NULL: el simulador no las
-- toca porque no las creó él.

ALTER TABLE reparto_ruta
    ADD COLUMN IF NOT EXISTS iniciada_desde ENUM('panel','app_repartidor','sistema') NULL
        COMMENT 'Quién la inició: si fue el repartidor desde la app, el simulador no registra sus resultados (ADR-0023).'
        AFTER inicio_real;
