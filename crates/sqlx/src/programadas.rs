//! The scheduled-runs log (ADR-0036): one row per task and run, so that one worker replica runs
//! each. Its table is [`crate::MIGRACION_EJECUCIONES_PROGRAMADAS`], which the first worker writes
//! into the project.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use puerto_nucleo::ErrorRepositorio;
use puerto_nucleo::programadas::EjecucionesProgramadas;
use sqlx::PgPool;

use crate::mapear_error_sqlx;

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
