-- Cuentas locales (ADR-0021 § 2, ADR-0035): lo escribe puerto, después de `usuarios`. El hash de
-- la contraseña vive aparte del usuario, así que `usuarios` no guarda ningún secreto. Una sesión, y
-- un token de un solo uso (el de un enlace de un correo), guardan el SHA-256 de su token, nunca el
-- token: una copia de estas tablas no abre ninguna sesión ni restablece ninguna contraseña. Las tres
-- se van con su usuario. Las sesiones y los tokens caducados se rechazan, no se borran: limpiarlos
-- (`DELETE FROM sesiones WHERE expira_en < now()`, lo mismo en `tokens`) es cosa tuya.

CREATE TABLE credenciales (
    id_usuario          UUID        PRIMARY KEY REFERENCES usuarios (id) ON DELETE CASCADE,
    hash_contrasena     TEXT        NOT NULL,
    email_verificado_en TIMESTAMPTZ,
    actualizado_en      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE sesiones (
    hash_token BYTEA       PRIMARY KEY,
    id_usuario UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
    creado_en  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expira_en  TIMESTAMPTZ NOT NULL
);

CREATE INDEX sesiones_id_usuario_idx ON sesiones (id_usuario);

CREATE TABLE tokens (
    hash_token BYTEA       PRIMARY KEY,
    id_usuario UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
    uso        TEXT        NOT NULL,
    creado_en  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expira_en  TIMESTAMPTZ NOT NULL
);

CREATE INDEX tokens_id_usuario_uso_idx ON tokens (id_usuario, uso);
