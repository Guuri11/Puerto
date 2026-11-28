//! Which events a worker consumer already processed (Fase 36.5): what `puerto_eventos::procesar_una_vez`
//! reads before the work and marks after it, so a redelivered event does not write twice. Its
//! Postgres adapter is `puerto_sqlx::eventos::EventosProcesadosPostgres`.

use async_trait::async_trait;
use uuid::Uuid;

use crate::ErrorRepositorio;

/// One mark per consumer and event: the same event may be processed by several consumers.
#[async_trait]
pub trait EventosProcesados: Send + Sync {
    async fn fue_procesado(
        &self,
        consumidor: &str,
        id_evento: Uuid,
    ) -> Result<bool, ErrorRepositorio>;
    /// Marking an event already marked is not an error.
    async fn marcar_procesado(
        &self,
        consumidor: &str,
        id_evento: Uuid,
    ) -> Result<(), ErrorRepositorio>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use std::collections::HashSet;
    use std::sync::Mutex;

    use super::*;

    /// The marks in a `HashSet`; [`Self::no_disponible`] and [`Self::fallando_al_marcar`] stand
    /// for a database that is down.
    #[derive(Debug, Default)]
    pub struct EventosProcesadosEnMemoria {
        marked: Mutex<HashSet<(String, Uuid)>>,
        read_failure: Option<ErrorRepositorio>,
        mark_failure: Option<ErrorRepositorio>,
    }

    impl EventosProcesadosEnMemoria {
        pub fn new() -> Self {
            Self::default()
        }

        /// Neither read nor written: every call answers `ErrorRepositorio::NoDisponible`.
        pub fn no_disponible() -> Self {
            Self {
                read_failure: Some(ErrorRepositorio::NoDisponible),
                mark_failure: Some(ErrorRepositorio::NoDisponible),
                ..Self::default()
            }
        }

        /// Reads, but `marcar_procesado` answers `error`.
        pub fn fallando_al_marcar(error: ErrorRepositorio) -> Self {
            Self {
                mark_failure: Some(error),
                ..Self::default()
            }
        }
    }

    #[async_trait]
    impl EventosProcesados for EventosProcesadosEnMemoria {
        async fn fue_procesado(
            &self,
            consumidor: &str,
            id_evento: Uuid,
        ) -> Result<bool, ErrorRepositorio> {
            if let Some(error) = &self.read_failure {
                return Err(*error);
            }
            let marked = self.marked.lock().unwrap_or_else(|e| e.into_inner());
            Ok(marked.contains(&(consumidor.to_string(), id_evento)))
        }

        async fn marcar_procesado(
            &self,
            consumidor: &str,
            id_evento: Uuid,
        ) -> Result<(), ErrorRepositorio> {
            if let Some(error) = &self.mark_failure {
                return Err(*error);
            }
            self.marked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert((consumidor.to_string(), id_evento));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dobles::EventosProcesadosEnMemoria;
    use super::*;

    #[tokio::test]
    async fn should_report_an_event_processed_only_for_the_consumer_that_marked_it() {
        // Arrange
        let log = EventosProcesadosEnMemoria::new();
        let id_evento = Uuid::now_v7();

        // Act
        log.marcar_procesado("descontar_stock", id_evento)
            .await
            .unwrap();
        log.marcar_procesado("descontar_stock", id_evento)
            .await
            .unwrap();

        // Assert
        assert_eq!(
            log.fue_procesado("descontar_stock", id_evento).await,
            Ok(true)
        );
        assert_eq!(log.fue_procesado("avisar", id_evento).await, Ok(false));
        assert_eq!(
            log.fue_procesado("descontar_stock", Uuid::now_v7()).await,
            Ok(false)
        );
    }

    #[tokio::test]
    async fn should_fail_as_built_when_the_store_is_down() {
        let down = EventosProcesadosEnMemoria::no_disponible();
        let id_evento = Uuid::now_v7();

        assert_eq!(
            down.fue_procesado("c", id_evento).await,
            Err(ErrorRepositorio::NoDisponible)
        );
        assert_eq!(
            EventosProcesadosEnMemoria::fallando_al_marcar(ErrorRepositorio::NoDisponible)
                .marcar_procesado("c", id_evento)
                .await,
            Err(ErrorRepositorio::NoDisponible)
        );
    }
}
