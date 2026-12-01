//! Scheduled tasks (Fase 40, ADR-0036): what a project's `presentacion/worker/src/tareas_programadas/`
//! implements, and the log the worker claims each run in, so that one replica runs it. The loop
//! is `puerto_eventos::Bucles::tarea_programada`; the Postgres log,
//! `puerto_sqlx::programadas::EjecucionesProgramadasPostgres`.

use std::error::Error;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::ErrorRepositorio;

/// What a scheduled task does at each run. `programada_para` is the time the run was due (not when
/// it started): two replicas agree on it.
#[async_trait]
pub trait TareaProgramada: Send + Sync {
    async fn ejecutar(
        &self,
        programada_para: DateTime<Utc>,
    ) -> Result<(), Box<dyn Error + Send + Sync>>;
}

/// One row per task and run, shared by every worker replica.
#[async_trait]
pub trait EjecucionesProgramadas: Send + Sync {
    /// `true` for whoever claims the run first; `false` for everyone after, for good.
    async fn reclamar(
        &self,
        tarea: &str,
        programada_para: DateTime<Utc>,
    ) -> Result<bool, ErrorRepositorio>;
    /// Records that the run ended, with its error if it failed.
    async fn terminar(
        &self,
        tarea: &str,
        programada_para: DateTime<Utc>,
        error: Option<&str>,
    ) -> Result<(), ErrorRepositorio>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// `(tarea, programada_para)` → `None` while running, `Some(error)` once ended.
    type Runs = HashMap<(String, DateTime<Utc>), Option<Option<String>>>;

    /// The runs in a `HashMap`, shared by its clones: two loops over clones of one are two
    /// replicas. [`Self::no_disponible`] stands for a database that is down.
    #[derive(Debug, Default, Clone)]
    pub struct EjecucionesProgramadasEnMemoria {
        runs: Arc<Mutex<Runs>>,
        down: Arc<Mutex<bool>>,
    }

    impl EjecucionesProgramadasEnMemoria {
        pub fn new() -> Self {
            Self::default()
        }

        /// Every call answers `ErrorRepositorio::NoDisponible` until [`Self::disponible`].
        pub fn no_disponible() -> Self {
            let log = Self::default();
            *log.down.lock().unwrap_or_else(|e| e.into_inner()) = true;
            log
        }

        /// The database is back.
        pub fn disponible(&self) {
            *self.down.lock().unwrap_or_else(|e| e.into_inner()) = false;
        }

        /// The runs claimed, in time order: `(tarea, programada_para)`.
        pub fn reclamadas(&self) -> Vec<(String, DateTime<Utc>)> {
            let mut runs: Vec<_> = self
                .runs
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .keys()
                .cloned()
                .collect();
            runs.sort_by_key(|(tarea, at)| (*at, tarea.clone()));
            runs
        }

        /// How a run ended: `None` if it has not, `Some(None)` if it went well, `Some(Some(error))`.
        pub fn final_de(
            &self,
            tarea: &str,
            programada_para: DateTime<Utc>,
        ) -> Option<Option<String>> {
            self.runs
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&(tarea.to_string(), programada_para))
                .cloned()
                .flatten()
        }

        fn check(&self) -> Result<(), ErrorRepositorio> {
            if *self.down.lock().unwrap_or_else(|e| e.into_inner()) {
                return Err(ErrorRepositorio::NoDisponible);
            }
            Ok(())
        }
    }

    #[async_trait]
    impl EjecucionesProgramadas for EjecucionesProgramadasEnMemoria {
        async fn reclamar(
            &self,
            tarea: &str,
            programada_para: DateTime<Utc>,
        ) -> Result<bool, ErrorRepositorio> {
            self.check()?;
            let mut runs = self.runs.lock().unwrap_or_else(|e| e.into_inner());
            let key = (tarea.to_string(), programada_para);
            if runs.contains_key(&key) {
                return Ok(false);
            }
            runs.insert(key, None);
            Ok(true)
        }

        async fn terminar(
            &self,
            tarea: &str,
            programada_para: DateTime<Utc>,
            error: Option<&str>,
        ) -> Result<(), ErrorRepositorio> {
            self.check()?;
            self.runs.lock().unwrap_or_else(|e| e.into_inner()).insert(
                (tarea.to_string(), programada_para),
                Some(error.map(str::to_string)),
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::dobles::EjecucionesProgramadasEnMemoria;
    use super::*;

    fn at(hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2027, 3, 1, hour, 0, 0).unwrap()
    }

    #[tokio::test]
    async fn should_let_only_the_first_claim_a_run() {
        // Arrange
        let replica_a = EjecucionesProgramadasEnMemoria::new();
        let replica_b = replica_a.clone();

        // Act
        let first = replica_a.reclamar("limpiar_registros", at(3)).await;
        let second = replica_b.reclamar("limpiar_registros", at(3)).await;

        // Assert
        assert_eq!(first, Ok(true));
        assert_eq!(second, Ok(false));
        assert_eq!(replica_a.reclamar("avisar", at(3)).await, Ok(true));
        assert_eq!(
            replica_a.reclamar("limpiar_registros", at(4)).await,
            Ok(true)
        );
        assert_eq!(
            replica_b.reclamadas(),
            [
                ("avisar".to_string(), at(3)),
                ("limpiar_registros".to_string(), at(3)),
                ("limpiar_registros".to_string(), at(4)),
            ]
        );
    }

    #[tokio::test]
    async fn should_record_how_a_run_ended() {
        let log = EjecucionesProgramadasEnMemoria::new();
        log.reclamar("avisar", at(3)).await.unwrap();
        assert_eq!(log.final_de("avisar", at(3)), None);

        log.terminar("avisar", at(3), Some("smtp caído"))
            .await
            .unwrap();

        assert_eq!(
            log.final_de("avisar", at(3)),
            Some(Some("smtp caído".to_string()))
        );
    }

    #[tokio::test]
    async fn should_fail_until_the_store_is_back() {
        let log = EjecucionesProgramadasEnMemoria::no_disponible();

        assert_eq!(
            log.reclamar("avisar", at(3)).await,
            Err(ErrorRepositorio::NoDisponible)
        );
        log.disponible();
        assert_eq!(log.reclamar("avisar", at(3)).await, Ok(true));
    }
}
