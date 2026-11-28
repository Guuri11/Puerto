//! The processed-events log (Fase 36.5): which events each worker consumer already processed. Its
//! table is [`crate::MIGRACION_EVENTOS_PROCESADOS`], which the first `puerto generar consumidor
//! --usa` writes into the project.

use async_trait::async_trait;
use puerto_nucleo::ErrorRepositorio;
use puerto_nucleo::eventos::EventosProcesados;
use sqlx::PgPool;
use uuid::Uuid;

use crate::mapear_error_sqlx;

/// `eventos_procesados`. Marking the same event for the same consumer twice keeps one row.
pub struct EventosProcesadosPostgres {
    pool: PgPool,
}

impl EventosProcesadosPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EventosProcesados for EventosProcesadosPostgres {
    async fn fue_procesado(
        &self,
        consumidor: &str,
        id_evento: Uuid,
    ) -> Result<bool, ErrorRepositorio> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM eventos_procesados WHERE consumidor = $1 AND id_evento = $2)",
        )
        .bind(consumidor)
        .bind(id_evento)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %id_evento, consumidor, "eventos_procesados: falló la lectura");
            mapear_error_sqlx(&err)
        })
    }

    async fn marcar_procesado(
        &self,
        consumidor: &str,
        id_evento: Uuid,
    ) -> Result<(), ErrorRepositorio> {
        sqlx::query(
            "INSERT INTO eventos_procesados (consumidor, id_evento) VALUES ($1, $2) \
             ON CONFLICT (consumidor, id_evento) DO NOTHING",
        )
        .bind(consumidor)
        .bind(id_evento)
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(|err| {
            tracing::error!(error = %err, %id_evento, consumidor, "eventos_procesados: falló el marcado");
            mapear_error_sqlx(&err)
        })
    }
}
