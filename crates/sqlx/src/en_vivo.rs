//! En vivo (ADR-0037): the Postgres side. Every event recorded in the outbox is also a `NOTIFY` on
//! [`CANAL_EN_VIVO`] (`TransaccionPostgres::registrar_sobre`), which Postgres delivers on commit;
//! [`escuchar`] hands each one out to the browsers of this process.

use std::time::Duration;

use puerto_nucleo::en_vivo::{AvisoEnVivo, CANAL_EN_VIVO};
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use tokio::sync::broadcast;

/// Listens on [`CANAL_EN_VIVO`] with a connection of its own and sends every notice to `emisor`,
/// from a task that lives as long as the process. A failed `LISTEN` is a startup error. When the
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
                Err(err) => {
                    tracing::warn!(error = %err, "en vivo: falló el LISTEN; se reintenta en 1 s");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    });
    Ok(())
}
