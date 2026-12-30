-- Las claves personales y lo que se hizo con ellas (ADR-0044): lo escribe puerto con la primera
-- herramienta. Una clave guarda el SHA-256 de su token, nunca el token, y solo abre `/api/mcp`.
-- Un uso se borra a los 30 días, al apuntar otro o con `limpiar_registros`, que quita además las claves
-- caducadas.

CREATE TABLE claves_personales (
    id            UUID        PRIMARY KEY,
    id_usuario    UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
    nombre        TEXT        NOT NULL,
    hash_token    BYTEA       NOT NULL UNIQUE,
    puede_cambiar BOOLEAN     NOT NULL DEFAULT false,
    creada_en     TIMESTAMPTZ NOT NULL DEFAULT now(),
    expira_en     TIMESTAMPTZ NOT NULL,
    usada_en      TIMESTAMPTZ
);
CREATE INDEX claves_personales_de_usuario ON claves_personales (id_usuario, creada_en DESC);

-- Un uso por cada llamada que cambia algo, apuntado antes de hacerlo. Se queda cuando su clave se va.
CREATE TABLE usos_herramientas (
    id           UUID        PRIMARY KEY,
    id_usuario   UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
    id_clave     UUID        REFERENCES claves_personales (id) ON DELETE SET NULL,
    nombre_clave TEXT        NOT NULL,
    herramienta  TEXT        NOT NULL,
    argumentos   JSONB       NOT NULL,
    empezado_en  TIMESTAMPTZ NOT NULL DEFAULT now(),
    terminado_en TIMESTAMPTZ,
    resultado    TEXT        -- pendiente | hecho | error | denegado | rechazado; sin él, se cortó a medias
);
CREATE INDEX usos_herramientas_de_usuario ON usos_herramientas (id_usuario, empezado_en DESC);
CREATE INDEX usos_herramientas_por_fecha ON usos_herramientas (empezado_en);
