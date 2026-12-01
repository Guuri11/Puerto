//! Scheduled tasks (Fase 40, ADR-0036): when each one runs ([`Programacion`]) and the loop that runs
//! it in the worker, one replica per run.
//!
//! The loop works out the next run from now when it starts — runs missed while the worker was down
//! are not made up — and looks at the clock every [`SONDEO_PROGRAMADAS`], in memory. When a run is
//! due it claims it ([`EjecucionesProgramadas::reclamar`]): the replica that wins runs it and
//! records how it ended; a failure is not retried, the next run is on time. Runs that come due while
//! one is still running are skipped, so a task never overlaps itself in one replica.

use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use croner::Cron;
use croner::parser::{CronParser, Seconds, Year};
use puerto_nucleo::eventos::transporte::ErrorTransporte;
use puerto_nucleo::programadas::{EjecucionesProgramadas, TareaProgramada};
use tokio::time::Instant;

use crate::conductor::{Latido, Pasada, Progreso};

/// How often a scheduled task's loop looks at the clock. Only a due run touches the database.
pub const SONDEO_PROGRAMADAS: Duration = Duration::from_secs(1);

/// Why a cron or a zone cannot be used — read by the person starting the worker.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErrorProgramacion {
    #[error(
        "el cron `{cron}` no vale ({causa}): son 5 campos, minuto hora día mes día-de-la-semana, como `0 3 * * *`"
    )]
    CronInvalido { cron: String, causa: String },
    #[error("la zona `{0}` no existe: usa un nombre IANA, como `Europe/Madrid`")]
    ZonaDesconocida(String),
}

/// A 5-field cron (minute hour day month weekday; no seconds, no year) read in a time zone, UTC
/// by default. On a daylight-saving change, croner moves a run at a time that does not exist to the
/// first one after it, and runs one at a time that happens twice once.
#[derive(Debug, Clone)]
pub struct Programacion {
    cron: Cron,
    zona: Tz,
}

impl Programacion {
    pub fn new(cron: &str, zona: Option<&str>) -> Result<Self, ErrorProgramacion> {
        let zona = match zona {
            None => Tz::UTC,
            Some(name) => {
                Tz::from_str(name).map_err(|_| ErrorProgramacion::ZonaDesconocida(name.into()))?
            }
        };
        let parsed = CronParser::builder()
            .seconds(Seconds::Disallowed)
            .year(Year::Disallowed)
            .build()
            .parse(cron)
            .map_err(|causa| ErrorProgramacion::CronInvalido {
                cron: cron.into(),
                causa: causa.to_string(),
            })?;
        Ok(Self { cron: parsed, zona })
    }

    /// The first run strictly after `desde`, or `None` if there is none.
    pub fn siguiente(&self, desde: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.cron
            .find_next_occurrence(&desde.with_timezone(&self.zona), false)
            .ok()
            .map(|at| at.with_timezone(&Utc))
    }
}

type Reloj = Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// One scheduled task as a worker loop, built by `Bucles::tarea_programada`.
pub(crate) struct BucleProgramado {
    nombre: String,
    programacion: Programacion,
    tarea: Box<dyn TareaProgramada>,
    ejecuciones: Arc<dyn EjecucionesProgramadas>,
    reloj: Reloj,
    /// `None` until the first pass works it out from the clock.
    siguiente: Option<Option<DateTime<Utc>>>,
    latido: Option<Arc<Latido>>,
}

impl BucleProgramado {
    pub(crate) fn new(
        nombre: &str,
        programacion: Programacion,
        tarea: impl TareaProgramada + 'static,
        ejecuciones: Arc<dyn EjecucionesProgramadas>,
    ) -> Self {
        Self {
            nombre: nombre.into(),
            programacion,
            tarea: Box::new(tarea),
            ejecuciones,
            reloj: Arc::new(Utc::now),
            siguiente: None,
            latido: None,
        }
    }

    #[cfg(test)]
    fn con_reloj(mut self, reloj: Reloj) -> Self {
        self.reloj = reloj;
        self
    }

    fn schedule_after(&mut self, after: DateTime<Utc>) {
        let next = self.programacion.siguiente(after);
        if next.is_none() {
            tracing::warn!(
                tarea = self.nombre,
                "tarea programada: su cron no vuelve a cumplirse"
            );
        }
        self.siguiente = Some(next);
    }

    /// Runs the task, beating the loop's heartbeat meanwhile: a long run is not a stuck loop.
    async fn run(&self, due: DateTime<Utc>) -> Result<(), String> {
        let run = self.tarea.ejecutar(due);
        tokio::pin!(run);
        loop {
            tokio::select! {
                result = &mut run => return result.map_err(|error| error.to_string()),
                _ = tokio::time::sleep(SONDEO_PROGRAMADAS) => {
                    if let Some(latido) = &self.latido {
                        latido.beat_at(Instant::now());
                    }
                }
            }
        }
    }
}

#[async_trait]
impl Pasada for BucleProgramado {
    fn name(&self) -> String {
        format!("programada {}", self.nombre)
    }

    fn con_latido(&mut self, latido: Arc<Latido>) {
        self.latido = Some(latido);
    }

    async fn pass(&mut self) -> Result<Progreso, ErrorTransporte> {
        let now = (self.reloj)();
        let Some(next) = self.siguiente else {
            self.schedule_after(now);
            return Ok(Progreso::Idle);
        };
        let Some(due) = next.filter(|due| *due <= now) else {
            return Ok(Progreso::Idle);
        };
        let tarea = self.nombre.as_str();
        // Not claimed: the next pass tries the same run again.
        let claimed = self.ejecuciones.reclamar(tarea, due).await.map_err(|error| {
            tracing::warn!(tarea, %error, programada_para = %due, "tarea programada: no se puede reclamar");
            ErrorTransporte::NoDisponible
        })?;
        if claimed {
            let started = Instant::now();
            let result = self.run(due).await;
            match &result {
                Ok(()) => tracing::info!(
                    tarea,
                    programada_para = %due,
                    duracion_ms = started.elapsed().as_millis() as u64,
                    "tarea programada: hecha"
                ),
                Err(error) => {
                    tracing::warn!(tarea, programada_para = %due, %error, "tarea programada: falló")
                }
            }
            if let Err(error) = self
                .ejecuciones
                .terminar(tarea, due, result.err().as_deref())
                .await
            {
                tracing::warn!(tarea, %error, programada_para = %due, "tarea programada: no se puede registrar cómo terminó");
            }
        } else {
            tracing::debug!(tarea, programada_para = %due, "tarea programada: la ejecuta otra réplica");
        }

        let after = (self.reloj)();
        if let Some(skipped) = self.programacion.siguiente(due).filter(|at| *at <= after) {
            tracing::warn!(
                tarea = self.nombre,
                saltado = %skipped,
                "tarea programada: se salta un disparo, la ejecución anterior seguía en curso"
            );
        }
        self.schedule_after(after);
        Ok(Progreso::Idle)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::Mutex;

    use chrono::TimeZone;
    use puerto_nucleo::programadas::dobles::EjecucionesProgramadasEnMemoria;

    use super::*;

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }

    fn next(cron: &str, zona: Option<&str>, desde: DateTime<Utc>) -> DateTime<Utc> {
        Programacion::new(cron, zona)
            .unwrap()
            .siguiente(desde)
            .unwrap()
    }

    #[test]
    fn should_run_next_at_the_cron_time_strictly_after_the_given_one() {
        assert_eq!(
            next("0 3 * * *", None, utc(2027, 3, 1, 2, 59)),
            utc(2027, 3, 1, 3, 0)
        );
        assert_eq!(
            next("0 3 * * *", None, utc(2027, 3, 1, 3, 0)),
            utc(2027, 3, 2, 3, 0)
        );
        assert_eq!(
            next("*/5 * * * 1-5", None, utc(2027, 3, 5, 23, 58)),
            utc(2027, 3, 8, 0, 0),
            "a Friday night's next weekday run is on Monday"
        );
    }

    #[test]
    fn should_read_the_cron_in_its_zone_when_one_is_given() {
        assert_eq!(
            next("0 9 * * *", Some("Europe/Madrid"), utc(2027, 7, 1, 0, 0)),
            utc(2027, 7, 1, 7, 0),
            "summer: UTC+2"
        );
        assert_eq!(
            next("0 9 * * *", Some("Europe/Madrid"), utc(2027, 1, 15, 0, 0)),
            utc(2027, 1, 15, 8, 0),
            "winter: UTC+1"
        );
    }

    #[test]
    fn should_move_a_missing_time_forward_and_run_a_repeated_one_once_on_a_daylight_saving_change()
    {
        // Madrid, 2027-03-28: 02:00 → 03:00, so 02:30 does not exist.
        assert_eq!(
            next("30 2 * * *", Some("Europe/Madrid"), utc(2027, 3, 27, 12, 0)),
            utc(2027, 3, 28, 1, 0),
            "03:00 CEST, the first time after the gap"
        );
        // Madrid, 2027-10-31: 03:00 → 02:00, so 02:30 happens twice.
        let first = next(
            "30 2 * * *",
            Some("Europe/Madrid"),
            utc(2027, 10, 30, 12, 0),
        );
        assert_eq!(first, utc(2027, 10, 31, 0, 30), "02:30 CEST");
        assert_eq!(
            next("30 2 * * *", Some("Europe/Madrid"), first),
            utc(2027, 11, 1, 1, 30),
            "not 02:30 CET again: the next day"
        );
    }

    #[test]
    fn should_reject_seconds_a_broken_cron_and_an_unknown_zone() {
        for cron in ["0 0 3 * * *", "cada día a las 3", "61 * * * *", ""] {
            assert!(
                matches!(
                    Programacion::new(cron, None),
                    Err(ErrorProgramacion::CronInvalido { .. })
                ),
                "{cron}"
            );
        }
        assert_eq!(
            Programacion::new("0 3 * * *", Some("Europa/Madrid")).unwrap_err(),
            ErrorProgramacion::ZonaDesconocida("Europa/Madrid".into())
        );
    }

    /// A clock the test moves by hand.
    #[derive(Clone)]
    struct Clock(Arc<Mutex<DateTime<Utc>>>);

    impl Clock {
        fn at(at: DateTime<Utc>) -> Self {
            Self(Arc::new(Mutex::new(at)))
        }
        fn set(&self, at: DateTime<Utc>) {
            *self.0.lock().unwrap() = at;
        }
        fn reloj(&self) -> Reloj {
            let clock = self.clone();
            Arc::new(move || *clock.0.lock().unwrap())
        }
    }

    /// Where the clock is left when the run ends, once.
    type EndsAt = Arc<Mutex<Option<(Clock, DateTime<Utc>)>>>;

    /// Records each run; fails the first `failures`, and may move the clock while it runs.
    #[derive(Clone, Default)]
    struct Fake {
        runs: Arc<Mutex<Vec<DateTime<Utc>>>>,
        failures: Arc<Mutex<usize>>,
        ends_at: EndsAt,
    }

    impl Fake {
        fn failing_once() -> Self {
            let fake = Self::default();
            *fake.failures.lock().unwrap() = 1;
            fake
        }
        fn ending_at(clock: &Clock, at: DateTime<Utc>) -> Self {
            let fake = Self::default();
            *fake.ends_at.lock().unwrap() = Some((clock.clone(), at));
            fake
        }
        fn runs(&self) -> Vec<DateTime<Utc>> {
            self.runs.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl TareaProgramada for Fake {
        async fn ejecutar(
            &self,
            programada_para: DateTime<Utc>,
        ) -> Result<(), Box<dyn Error + Send + Sync>> {
            self.runs.lock().unwrap().push(programada_para);
            if let Some((clock, at)) = self.ends_at.lock().unwrap().take() {
                clock.set(at);
            }
            let mut failures = self.failures.lock().unwrap();
            if *failures > 0 {
                *failures -= 1;
                return Err("smtp caído".into());
            }
            Ok(())
        }
    }

    fn bucle(
        cron: &str,
        tarea: &Fake,
        ejecuciones: &EjecucionesProgramadasEnMemoria,
        clock: &Clock,
    ) -> BucleProgramado {
        BucleProgramado::new(
            "limpiar_registros",
            Programacion::new(cron, None).unwrap(),
            tarea.clone(),
            Arc::new(ejecuciones.clone()),
        )
        .con_reloj(clock.reloj())
    }

    #[tokio::test]
    async fn should_run_a_due_run_once_and_record_that_it_ended() {
        // Arrange
        let clock = Clock::at(utc(2027, 3, 1, 2, 59));
        let tarea = Fake::default();
        let ejecuciones = EjecucionesProgramadasEnMemoria::new();
        let mut bucle = bucle("0 3 * * *", &tarea, &ejecuciones, &clock);

        // Act
        bucle.pass().await.unwrap();
        let before = tarea.runs();
        clock.set(utc(2027, 3, 1, 3, 0));
        bucle.pass().await.unwrap();
        bucle.pass().await.unwrap();

        // Assert
        assert!(before.is_empty());
        assert_eq!(tarea.runs(), [utc(2027, 3, 1, 3, 0)]);
        assert_eq!(
            ejecuciones.final_de("limpiar_registros", utc(2027, 3, 1, 3, 0)),
            Some(None)
        );
    }

    #[tokio::test]
    async fn should_run_each_run_in_one_replica_only() {
        // Arrange
        let clock = Clock::at(utc(2027, 3, 1, 2, 59));
        let tarea = Fake::default();
        let ejecuciones = EjecucionesProgramadasEnMemoria::new();
        let mut replica_a = bucle("0 3 * * *", &tarea, &ejecuciones, &clock);
        let mut replica_b = bucle("0 3 * * *", &tarea, &ejecuciones, &clock);
        replica_a.pass().await.unwrap();
        replica_b.pass().await.unwrap();

        // Act
        clock.set(utc(2027, 3, 1, 3, 0));
        replica_a.pass().await.unwrap();
        replica_b.pass().await.unwrap();

        // Assert
        assert_eq!(tarea.runs(), [utc(2027, 3, 1, 3, 0)]);
    }

    #[tokio::test]
    async fn should_record_a_failure_and_run_again_at_the_next_run_when_the_task_fails() {
        // Arrange
        let clock = Clock::at(utc(2027, 3, 1, 2, 59));
        let tarea = Fake::failing_once();
        let ejecuciones = EjecucionesProgramadasEnMemoria::new();
        let mut bucle = bucle("0 3 * * *", &tarea, &ejecuciones, &clock);
        bucle.pass().await.unwrap();

        // Act
        clock.set(utc(2027, 3, 1, 3, 0));
        let failed = bucle.pass().await;
        clock.set(utc(2027, 3, 2, 3, 0));
        bucle.pass().await.unwrap();

        // Assert: the pass itself went well, the failure is the task's.
        assert_eq!(failed, Ok(Progreso::Idle));
        assert_eq!(
            ejecuciones.final_de("limpiar_registros", utc(2027, 3, 1, 3, 0)),
            Some(Some("smtp caído".into()))
        );
        assert_eq!(tarea.runs(), [utc(2027, 3, 1, 3, 0), utc(2027, 3, 2, 3, 0)]);
    }

    #[tokio::test]
    async fn should_not_run_and_try_the_same_run_again_when_it_cannot_be_claimed() {
        // Arrange
        let clock = Clock::at(utc(2027, 3, 1, 2, 59));
        let tarea = Fake::default();
        let ejecuciones = EjecucionesProgramadasEnMemoria::no_disponible();
        let mut bucle = bucle("0 3 * * *", &tarea, &ejecuciones, &clock);
        bucle.pass().await.unwrap();
        clock.set(utc(2027, 3, 1, 3, 0));

        // Act
        let down = bucle.pass().await;
        ejecuciones.disponible();
        clock.set(Utc.with_ymd_and_hms(2027, 3, 1, 3, 0, 5).unwrap());
        bucle.pass().await.unwrap();

        // Assert
        assert_eq!(down, Err(ErrorTransporte::NoDisponible));
        assert_eq!(tarea.runs(), [utc(2027, 3, 1, 3, 0)]);
    }

    #[tokio::test]
    async fn should_not_make_up_the_runs_before_it_started() {
        // Arrange
        let clock = Clock::at(utc(2027, 3, 1, 3, 2));
        let tarea = Fake::default();
        let ejecuciones = EjecucionesProgramadasEnMemoria::new();
        let mut bucle = bucle("*/5 * * * *", &tarea, &ejecuciones, &clock);

        // Act
        bucle.pass().await.unwrap();
        bucle.pass().await.unwrap();
        clock.set(utc(2027, 3, 1, 3, 5));
        bucle.pass().await.unwrap();

        // Assert
        assert_eq!(tarea.runs(), [utc(2027, 3, 1, 3, 5)]);
    }

    #[tokio::test]
    async fn should_skip_the_runs_that_come_due_while_one_is_running() {
        // Arrange
        let clock = Clock::at(Utc.with_ymd_and_hms(2027, 3, 1, 2, 59, 30).unwrap());
        let tarea = Fake::ending_at(&clock, Utc.with_ymd_and_hms(2027, 3, 1, 3, 2, 30).unwrap());
        let ejecuciones = EjecucionesProgramadasEnMemoria::new();
        let mut bucle = bucle("* * * * *", &tarea, &ejecuciones, &clock);
        bucle.pass().await.unwrap();

        // Act — the 03:00 run lasts until 03:02:30
        clock.set(utc(2027, 3, 1, 3, 0));
        bucle.pass().await.unwrap();
        bucle.pass().await.unwrap();
        clock.set(utc(2027, 3, 1, 3, 3));
        bucle.pass().await.unwrap();

        // Assert
        assert_eq!(tarea.runs(), [utc(2027, 3, 1, 3, 0), utc(2027, 3, 1, 3, 3)]);
        assert_eq!(
            ejecuciones.reclamadas(),
            [
                ("limpiar_registros".to_string(), utc(2027, 3, 1, 3, 0)),
                ("limpiar_registros".to_string(), utc(2027, 3, 1, 3, 3)),
            ]
        );
    }

    /// Sleeps for `lasts` and says whether `latido` was fresh at the end.
    struct Long {
        lasts: Duration,
        latido: Arc<Latido>,
        fresh_at_the_end: Arc<Mutex<Option<bool>>>,
    }

    #[async_trait]
    impl TareaProgramada for Long {
        async fn ejecutar(&self, _: DateTime<Utc>) -> Result<(), Box<dyn Error + Send + Sync>> {
            tokio::time::sleep(self.lasts).await;
            *self.fresh_at_the_end.lock().unwrap() = Some(self.latido.esta_fresco(Instant::now()));
            Ok(())
        }
    }

    #[tokio::test(start_paused = true)]
    async fn should_keep_the_loop_fresh_while_a_long_run_lasts() {
        // Arrange
        let clock = Clock::at(utc(2027, 3, 1, 2, 59));
        let latido = Arc::new(Latido::new(
            "programada limpiar_registros".into(),
            SONDEO_PROGRAMADAS,
        ));
        let fresh = Arc::new(Mutex::new(None));
        let tarea = Long {
            lasts: Duration::from_secs(120),
            latido: Arc::clone(&latido),
            fresh_at_the_end: Arc::clone(&fresh),
        };
        let mut bucle = BucleProgramado::new(
            "limpiar_registros",
            Programacion::new("0 3 * * *", None).unwrap(),
            tarea,
            Arc::new(EjecucionesProgramadasEnMemoria::new()),
        )
        .con_reloj(clock.reloj());
        bucle.con_latido(Arc::clone(&latido));
        bucle.pass().await.unwrap();

        // Act
        clock.set(utc(2027, 3, 1, 3, 0));
        bucle.pass().await.unwrap();

        // Assert
        assert_eq!(*fresh.lock().unwrap(), Some(true));
    }
}
