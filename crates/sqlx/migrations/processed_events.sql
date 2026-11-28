-- Eventos (Fase 36.5): lo escribe puerto. Una fila por evento que un consumidor del worker ya
-- procesó (`puerto_eventos::procesar_una_vez`), para que un evento reentregado no escriba otra vez.
-- Crece una fila por evento y consumidor: borrar las antiguas es cosa tuya.

CREATE TABLE eventos_procesados (
    consumidor   TEXT        NOT NULL,
    id_evento    UUID        NOT NULL,
    procesado_en TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (consumidor, id_evento)
);
