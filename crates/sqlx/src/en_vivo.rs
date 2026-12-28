//! En vivo (ADR-0037): the Postgres side. Every event recorded in the outbox is also a `NOTIFY` on
//! [`CANAL_EN_VIVO`] (`TransaccionPostgres::registrar_sobre`), which Postgres delivers on commit;
//! [`escuchar`] hands each one out to the browsers of this process. [`AvisosEnVivoPostgres`] is how
//! the worker tells someone something.

use std::time::Duration;

use async_trait::async_trait;
use puerto_nucleo::ErrorRepositorio;
use puerto_nucleo::en_vivo::{AvisoEnVivo, AvisosEnVivo, CANAL_EN_VIVO};
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use sqlx::types::Json;
use tokio::sync::broadcast;

use crate::mapear_error_sqlx;

/// [`AvisosEnVivo`] by `NOTIFY` on [`CANAL_EN_VIVO`]: every API replica hears it. Outside any
/// transaction, so it goes out at once; Postgres refuses one over 8000 bytes.
pub struct AvisosEnVivoPostgres {
    pool: PgPool,
}

impl AvisosEnVivoPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AvisosEnVivo for AvisosEnVivoPostgres {
    async fn avisar(&self, aviso: AvisoEnVivo) -> Result<(), ErrorRepositorio> {
        sqlx::query("SELECT pg_notify($1, $2::text)")
            .bind(CANAL_EN_VIVO)
            .bind(Json(&aviso))
            .execute(&self.pool)
            .await
            .map_err(|err| {
                tracing::error!(error = %err, tipo = %aviso.tipo, "en vivo: falló el aviso");
                mapear_error_sqlx(&err)
            })?;
        Ok(())
    }
}

/// Listens on [`CANAL_EN_VIVO`] with a connection of its own and sends every notice to `emisor`,
/// from a task that lives until the pool closes. A failed `LISTEN` is a startup error. When the
/// connection drops, `PgListener` reconnects on its own; what was notified meanwhile is lost.
pub async fn escuchar(
    pool: &PgPool,
    emisor: broadcast::Sender<AvisoEnVivo>,
) -> Result<(), sqlx::Error> {
    let mut escucha = PgListener::connect_with(pool).await?;
    escucha.listen(CANAL_EN_VIVO).await?;
    tokio::spawn(async move {
        loop {
            match escucha.recv().await {
                Ok(notificacion) => match serde_json::from_str(notificacion.payload()) {
                    // With no browser connected there is no one to send it to: not an error.
                    Ok(aviso) => drop(emisor.send(aviso)),
                    Err(err) => tracing::warn!(
                        error = %err,
                        payload = notificacion.payload(),
                        "en vivo: una notificación que no es un aviso"
                    ),
                },
                // Whoever closes the pool waits for this connection.
                Err(sqlx::Error::PoolClosed) => break,
                Err(err) => {
                    tracing::warn!(error = %err, "en vivo: falló el LISTEN; se reintenta en 1 s");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    });
    Ok(())
}
