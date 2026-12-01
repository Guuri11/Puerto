-- Tareas programadas (ADR-0036): lo escribe puerto. Una fila por tarea y disparo: la réplica del
-- worker que la inserta lo ejecuta, y las demás no. `limpiar_registros` borra las de más de 30 días.

CREATE TABLE ejecuciones_programadas (
    tarea           TEXT        NOT NULL,
    programada_para TIMESTAMPTZ NOT NULL,
    empezada_en     TIMESTAMPTZ NOT NULL DEFAULT now(),
    terminada_en    TIMESTAMPTZ,                   -- vacía mientras corre, o si el apagado la cortó
    error           TEXT,
    PRIMARY KEY (tarea, programada_para)
);
