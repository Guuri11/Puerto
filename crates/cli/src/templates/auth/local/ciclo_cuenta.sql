-- El ciclo de la cuenta local (ADR-0035) en un proyecto de antes de la 0.34: lo escribe
-- `puerto generar ciclo-cuenta`. Lo mismo que ya trae `crear_tablas_auth` en un proyecto nuevo: el
-- email verificado de cada cuenta y los tokens de un solo uso de los enlaces de los correos (solo su
-- SHA-256). Las cuentas que ya existen quedan sin verificar.

ALTER TABLE credenciales ADD COLUMN email_verificado_en TIMESTAMPTZ;

CREATE TABLE tokens (
    hash_token BYTEA       PRIMARY KEY,
    id_usuario UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
    uso        TEXT        NOT NULL,
    creado_en  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expira_en  TIMESTAMPTZ NOT NULL
);

CREATE INDEX tokens_id_usuario_uso_idx ON tokens (id_usuario, uso);
