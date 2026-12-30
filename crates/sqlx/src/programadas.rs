//! The scheduled-runs log (ADR-0036): one row per task and run, so that one worker replica runs
//! each. Its table is [`crate::MIGRACION_EJECUCIONES_PROGRAMADAS`], which the first worker writes
//! into the project. And [`limpiar_registros`], what the `limpiar_registros` task every worker is
//! born with runs.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use puerto_nucleo::ErrorRepositorio;
use puerto_nucleo::programadas::EjecucionesProgramadas;
use sqlx::PgPool;

use crate::mapear_error_sqlx;

/// What [`limpiar_registros`] deletes, table by table, in order: a table the project does not have
/// is skipped. `$1` is `antes_de`.
const LIMPIEZAS: &[(&str, &str)] = &[
    // Expired: they no longer authenticate anyone, whatever their age.
    ("sesiones", "DELETE FROM sesiones WHERE expira_en < now()"),
    ("tokens", "DELETE FROM tokens WHERE expira_en < now()"),
    (
        "claves_personales",
        "DELETE FROM claves_personales WHERE expira_en < now()",
    ),
    (
        "usos_herramientas",
        "DELETE FROM usos_herramientas WHERE empezado_en < $1",
    ),
    (
        "intentos_login",
        "DELETE FROM intentos_login WHERE empezado_en < $1",
    ),
    (
        "ejecuciones_programadas",
        "DELETE FROM ejecuciones_programadas WHERE empezada_en < $1",
    ),
    (
        "eventos_procesados",
        "DELETE FROM eventos_procesados WHERE procesado_en < $1",
    ),
    (
        "correos_enviados",
        "DELETE FROM correos_enviados WHERE enviado_en < $1",
    ),
    // The deliveries of an event published before `antes_de` none of whose deliveries is pending,
    // then every such event left without deliveries (on the `kafka` transport there are none).
    (
        "entregas_eventos",
        "DELETE FROM entregas_eventos e USING outbox o \
         WHERE e.id_evento = o.id AND o.publicado_en < $1 \
         AND NOT EXISTS (SELECT 1 FROM entregas_eventos p WHERE p.id_evento = o.id AND p.estado = 'pendiente')",
    ),
    (
        "outbox",
        "DELETE FROM outbox o WHERE o.publicado_en < $1 \
         AND NOT EXISTS (SELECT 1 FROM entregas_eventos e WHERE e.id_evento = o.id)",
    ),
];

/// The `outbox` of the `kafka` transport, which has no `entregas_eventos`: the broker holds the
/// deliveries.
const LIMPIEZA_OUTBOX_KAFKA: &str = "DELETE FROM outbox WHERE publicado_en < $1";

pub(crate) async fn existe(pool: &PgPool, tabla: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(tabla)
        .fetch_one(pool)
        .await
}

/// Deletes what no longer serves from the tables Puerto fills on its own: the expired `sesiones`,
/// `tokens` and `claves_personales`, and from before `antes_de` the `usos_herramientas`, the
/// `intentos_login`, the `ejecuciones_programadas`, the `eventos_procesados`, the `correos_enviados` and the delivered `outbox`. `descartados` stays: it is for people. Each
/// table in a statement of its own, one `info` each; the ones the project does not have are
/// skipped. Returns how many rows it deleted.
pub async fn limpiar_registros(pool: &PgPool, antes_de: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let mut total = 0;
    for (tabla, sql) in LIMPIEZAS {
        if !existe(pool, tabla).await? {
            continue;
        }
        let sql = if *tabla == "outbox" && !existe(pool, "entregas_eventos").await? {
            LIMPIEZA_OUTBOX_KAFKA
        } else {
            sql
        };
        let borradas = sqlx::query(sql)
            .bind(antes_de)
            .execute(pool)
            .await?
            .rows_affected();
        tracing::info!(tabla, borradas, "limpiar_registros");
        total += borradas;
    }
    Ok(total)
}

/// `ejecuciones_programadas`. Claiming is an insert that only the first replica wins, as Solid
/// Queue's `recurring_executions`.
pub struct EjecucionesProgramadasPostgres {
    pool: PgPool,
}

impl EjecucionesProgramadasPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EjecucionesProgramadas for EjecucionesProgramadasPostgres {
    async fn reclamar(
        &self,
        tarea: &str,
        programada_para: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio> {
        sqlx::query(
            "INSERT INTO ejecuciones_programadas (tarea, programada_para) VALUES ($1, $2) \
             ON CONFLICT (tarea, programada_para) DO NOTHING",
        )
        .bind(tarea)
        .bind(programada_para)
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected() == 1)
        .map_err(|err| {
            tracing::error!(error = %err, tarea, %programada_para, "ejecuciones_programadas: falló el reclamo");
            mapear_error_sqlx(&err)
        })
    }

    async fn terminar(
        &self,
        tarea: &str,
        programada_para: DateTime<Utc>,
        error: Option<&str>,
    ) -> Result<(), ErrorRepositorio> {
        sqlx::query(
            "UPDATE ejecuciones_programadas SET terminada_en = now(), error = $3 \
             WHERE tarea = $1 AND programada_para = $2",
        )
        .bind(tarea)
        .bind(programada_para)
        .bind(error)
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(|err| {
            tracing::error!(error = %err, tarea, %programada_para, "ejecuciones_programadas: falló el cierre");
            mapear_error_sqlx(&err)
        })
    }
}
