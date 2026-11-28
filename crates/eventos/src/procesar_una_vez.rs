//! A consumer that writes, once per event (Fase 36.5): the same trade-off as
//! `puerto_correo::enviar_una_vez` — check, do, mark, without a transaction shared with the write.

use std::future::Future;

use puerto_nucleo::eventos::{EventosProcesados, ResultadoManejo};
use uuid::Uuid;

/// Runs `trabajo` for the event `id_evento` unless `procesados` says `consumidor` already did,
/// then marks it.
///
/// | | Outcome |
/// |---|---|
/// | already processed | `Ack`, without running it |
/// | the log cannot be read | `Reintentar`, without running it |
/// | `trabajo` answers `Ack` | `Ack`, marked (also when the mark fails: retrying would write again) |
/// | `trabajo` answers `Reintentar` or `Descartar` | that, unmarked |
///
/// If the worker stops between the work and the mark, a redelivery runs it again: closing that
/// window would take the mark inside the work's own transaction.
///
/// `trabajo` is not polled unless it is due, so it can be the `async { … }` block itself.
pub async fn procesar_una_vez(
    procesados: &dyn EventosProcesados,
    consumidor: &str,
    id_evento: Uuid,
    trabajo: impl Future<Output = ResultadoManejo>,
) -> ResultadoManejo {
    match procesados.fue_procesado(consumidor, id_evento).await {
        Ok(true) => {
            tracing::info!(%id_evento, consumidor, "evento ya procesado: se omite");
            return ResultadoManejo::Ack;
        }
        Ok(false) => {}
        Err(error) => {
            tracing::warn!(%id_evento, consumidor, %error, "no se puede leer el registro de procesados, se reintenta");
            return ResultadoManejo::Reintentar;
        }
    }
    let resultado = trabajo.await;
    if resultado == ResultadoManejo::Ack
        && let Err(error) = procesados.marcar_procesado(consumidor, id_evento).await
    {
        tracing::error!(
            %id_evento, consumidor, %error,
            "evento procesado pero no registrado; si se reentrega se procesaría otra vez"
        );
    }
    resultado
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use puerto_nucleo::ErrorRepositorio;
    use puerto_nucleo::eventos::MOTIVO_PAYLOAD_INVALIDO;
    use puerto_nucleo::eventos::procesados::dobles::EventosProcesadosEnMemoria;

    use super::*;

    const CONSUMIDOR: &str = "descontar_stock";

    /// Work that counts how often it ran and answers `outcome`.
    async fn counted(calls: &AtomicUsize, outcome: ResultadoManejo) -> ResultadoManejo {
        calls.fetch_add(1, Ordering::SeqCst);
        outcome
    }

    #[tokio::test]
    async fn should_run_and_mark_the_work_when_the_event_was_not_processed_yet() {
        // Arrange
        let log = EventosProcesadosEnMemoria::new();
        let id_evento = Uuid::now_v7();
        let calls = AtomicUsize::new(0);

        // Act
        let outcome = procesar_una_vez(
            &log,
            CONSUMIDOR,
            id_evento,
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;

        // Assert
        assert_eq!(outcome, ResultadoManejo::Ack);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(log.fue_procesado(CONSUMIDOR, id_evento).await, Ok(true));
    }

    #[tokio::test]
    async fn should_not_run_the_work_again_when_the_same_event_is_delivered_twice() {
        // Arrange
        let log = EventosProcesadosEnMemoria::new();
        let id_evento = Uuid::now_v7();
        let calls = AtomicUsize::new(0);

        // Act
        let first = procesar_una_vez(
            &log,
            CONSUMIDOR,
            id_evento,
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;
        let second = procesar_una_vez(
            &log,
            CONSUMIDOR,
            id_evento,
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;

        // Assert
        assert_eq!(
            (first, second),
            (ResultadoManejo::Ack, ResultadoManejo::Ack)
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn should_run_the_work_of_each_consumer_of_one_event() {
        let log = EventosProcesadosEnMemoria::new();
        let id_evento = Uuid::now_v7();
        let calls = AtomicUsize::new(0);

        procesar_una_vez(
            &log,
            "descontar_stock",
            id_evento,
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;
        procesar_una_vez(
            &log,
            "avisar",
            id_evento,
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;

        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn should_leave_the_event_unmarked_when_the_work_asks_for_a_retry_or_dead_letters_it() {
        for outcome in [
            ResultadoManejo::Reintentar,
            ResultadoManejo::descartar(MOTIVO_PAYLOAD_INVALIDO, "sin piezas"),
        ] {
            // Arrange
            let log = EventosProcesadosEnMemoria::new();
            let id_evento = Uuid::now_v7();
            let calls = AtomicUsize::new(0);

            // Act
            let got = procesar_una_vez(
                &log,
                CONSUMIDOR,
                id_evento,
                counted(&calls, outcome.clone()),
            )
            .await;

            // Assert
            assert_eq!(got, outcome);
            assert_eq!(log.fue_procesado(CONSUMIDOR, id_evento).await, Ok(false));
        }
    }

    #[tokio::test]
    async fn should_retry_without_running_the_work_when_the_log_cannot_be_read() {
        // Arrange
        let log = EventosProcesadosEnMemoria::no_disponible();
        let calls = AtomicUsize::new(0);

        // Act
        let outcome = procesar_una_vez(
            &log,
            CONSUMIDOR,
            Uuid::now_v7(),
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;

        // Assert
        assert_eq!(outcome, ResultadoManejo::Reintentar);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn should_ack_when_the_work_was_done_but_could_not_be_marked() {
        // Arrange: retrying would write again.
        let log = EventosProcesadosEnMemoria::fallando_al_marcar(ErrorRepositorio::NoDisponible);
        let calls = AtomicUsize::new(0);

        // Act
        let outcome = procesar_una_vez(
            &log,
            CONSUMIDOR,
            Uuid::now_v7(),
            counted(&calls, ResultadoManejo::Ack),
        )
        .await;

        // Assert
        assert_eq!(outcome, ResultadoManejo::Ack);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
