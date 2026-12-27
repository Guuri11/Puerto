-- El límite de intentos del login (ADR-0038) en un proyecto local de antes de la 0.35. Lo mismo que ya
-- trae `crear_tablas_auth` en un proyecto nuevo.

-- Los intentos de login de cada email (ADR-0038), tenga cuenta o no. Se guarda el SHA-256 del email:
-- quien se equivoca de campo escribe ahí su contraseña. `limpiar_registros` los poda.
CREATE TABLE intentos_login (
    hash_email  BYTEA       PRIMARY KEY,
    intentos    INT         NOT NULL DEFAULT 1,
    empezado_en TIMESTAMPTZ NOT NULL DEFAULT now()
);
