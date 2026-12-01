-- La bandeja de notificaciones (ADR-0037): lo escribe puerto. Un consumidor notifica con
-- `NotificacionesPostgres`; la API la sirve en `/notificaciones`.

CREATE TABLE notificaciones (
    id         UUID        PRIMARY KEY,
    usuario_id UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
    tipo       TEXT        NOT NULL,
    mensaje    TEXT        NOT NULL,
    enlace     TEXT,
    creada_en  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX notificaciones_de_usuario ON notificaciones (usuario_id, creada_en DESC);

-- Hasta dónde ha visto cada uno su bandeja: lo posterior es nuevo.
CREATE TABLE bandejas (
    usuario_id  UUID        PRIMARY KEY REFERENCES usuarios (id) ON DELETE CASCADE,
    visto_hasta TIMESTAMPTZ NOT NULL
);
