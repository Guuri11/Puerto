//! The Postgres adapter every Puerto project with a database shares (ADR-0017): the connection
//! pool, migrations at startup, the readiness ping and the one mapping from driver errors to
//! [`ErrorRepositorio`].
//!
//! The migrations are the project's own: `sqlx::migrate!` embeds a directory at compile time, so
//! the project declares its [`Migrator`] and hands it over. A generated project's `migrador`
//! crate is
//!
//! ```ignore
//! pub static MIGRADOR: sqlx::migrate::Migrator = sqlx::migrate!("../migraciones");
//! ```
//!
//! and its repositories call `puerto_sqlx::mapear_error_sqlx`.
//!
//! A project with domain events (ADR-0018) also uses [`uow::TransaccionPostgres`] in its generated units
//! of work, and its worker the outbox, the `db` transport and the dead-letter sink in [`eventos`].
//! Their tables are [`MIGRACION_OUTBOX`], which `puerto new --eventos` writes into the project; a
//! consumer that writes keeps what it processed in [`eventos::EventosProcesadosPostgres`], over
//! [`MIGRACION_EVENTOS_PROCESADOS`].
//!
//! A worker that sends mail (ADR-0020) keeps what it sent in [`correo::CorreosEnviadosPostgres`], over
//! [`MIGRACION_CORREOS_ENVIADOS`].
//!
//! A project with local accounts (ADR-0021 § 2) keeps their passwords and sessions in
//! [`auth::CredencialesPostgres`] and [`auth::SesionesPostgres`], and counts its login attempts in
//! [`auth::IntentosPostgres`], over [`MIGRACION_USUARIOS`] and [`MIGRACION_AUTH`].
//!
//! One with tools (ADR-0044) keeps its personal keys in [`claves::ClavesPersonalesPostgres`] and what
//! is done with them in [`claves::UsosHerramientasPostgres`], over [`MIGRACION_HERRAMIENTAS`].
//!
//! A worker with scheduled tasks (ADR-0036) claims each run in
//! [`programadas::EjecucionesProgramadasPostgres`], over [`MIGRACION_EJECUCIONES_PROGRAMADAS`].

pub mod auth;
pub mod claves;
pub mod correo;
pub mod en_vivo;
pub mod eventos;
pub mod notificaciones;
pub mod programadas;
pub mod uow;

pub use programadas::limpiar_registros;

use puerto_nucleo::ErrorRepositorio;
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgConnection, PgPoolOptions};
use sqlx::{Connection, PgPool};
use std::time::Duration;

/// The outbox, delivery and dead-letter tables (`migrations/outbox.sql`). Puerto's CLI ships a
/// byte-for-byte copy of it as a project migration.
pub const MIGRACION_OUTBOX: &str = include_str!("../migrations/outbox.sql");

/// The sent-mail log (`migrations/sent_mails.sql`). Puerto's CLI ships a byte-for-byte copy of it
/// as a project migration.
pub const MIGRACION_CORREOS_ENVIADOS: &str = include_str!("../migrations/sent_mails.sql");

/// What each worker consumer already processed (`migrations/processed_events.sql`, Fase 36.5), read
/// by [`eventos::EventosProcesadosPostgres`]. Puerto's CLI ships a byte-for-byte copy of it as a
/// project migration.
pub const MIGRACION_EVENTOS_PROCESADOS: &str = include_str!("../migrations/processed_events.sql");

/// The users every auth project has (`migrations/users.sql`): [`auth::SesionesPostgres`] reads it, so its
/// schema is part of this crate's contract. Puerto's CLI ships a byte-for-byte copy of it as a
/// project migration.
pub const MIGRACION_USUARIOS: &str = include_str!("../migrations/users.sql");

/// The credentials and sessions of local accounts (`migrations/auth.sql`), after
/// [`MIGRACION_USUARIOS`]. Puerto's CLI ships a byte-for-byte copy of it as a project migration.
pub const MIGRACION_AUTH: &str = include_str!("../migrations/auth.sql");

/// One row per scheduled task and run (`migrations/scheduled.sql`, ADR-0036), read by
/// [`programadas::EjecucionesProgramadasPostgres`]. Puerto's CLI ships a byte-for-byte copy of it as
/// a project migration.
pub const MIGRACION_EJECUCIONES_PROGRAMADAS: &str = include_str!("../migrations/scheduled.sql");

/// The notifications inbox (`migrations/notifications.sql`, ADR-0037), read by
/// [`notificaciones::NotificacionesPostgres`]. Puerto's CLI ships a byte-for-byte copy of it as a
/// project migration.
pub const MIGRACION_NOTIFICACIONES: &str = include_str!("../migrations/notifications.sql");

/// The personal keys and what was done with them (`migrations/tools.sql`, ADR-0044), after
/// [`MIGRACION_AUTH`], read by [`claves::ClavesPersonalesPostgres`] and
/// [`claves::UsosHerramientasPostgres`]. Puerto's CLI ships a
/// byte-for-byte copy of it as a project migration.
pub const MIGRACION_HERRAMIENTAS: &str = include_str!("../migrations/tools.sql");

/// Why the database could not be used at startup — read by the person starting the process, so
/// it says where and why, never the password.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ErrorBaseDatos {
    /// `destino` is the URL's `host[:port]/database`: no user, no password.
    #[error("no se puede conectar con la base de datos en {destino}: {causa}")]
    ErrorConexion { destino: String, causa: String },
    #[error("no se pueden aplicar las migraciones de la base de datos: {causa}")]
    ErrorMigracion { causa: String },
}

pub async fn crear_pool_postgres(database_url: &str) -> Result<PgPool, ErrorBaseDatos> {
    let failed = |e: sqlx::Error| ErrorBaseDatos::ErrorConexion {
        destino: describe_url(database_url),
        causa: e.to_string(),
    };
    let options: PgConnectOptions = database_url.parse().map_err(failed)?;
    // One connection first, on its own: the pool retries a refused connection until its acquire
    // timeout and then reports only that it timed out, not why.
    let probe = PgConnection::connect_with(&options).await.map_err(failed)?;
    let _ = probe.close().await;
    Ok(PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(30))
        .connect_lazy_with(options))
}

/// A connection URL as it can be shown: `host[:port]/database`, without the scheme, the
/// credentials and the query. A string that is not a URL comes back as it is.
fn describe_url(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, rest)| rest);
    rest.split('?').next().unwrap_or(rest).to_string()
}

/// Applies the project's pending migrations — `migrator` is its `sqlx::migrate!("./migrations")`.
pub async fn ejecutar_migraciones(
    pool: &PgPool,
    migrator: &Migrator,
) -> Result<(), ErrorBaseDatos> {
    migrator
        .run(pool)
        .await
        .map_err(|e| ErrorBaseDatos::ErrorMigracion {
            causa: e.to_string(),
        })
}

/// Whether the database answers a trivial query — what `/health/ready` reports.
///
/// Bounded by the pool's acquire timeout, so a database that is down makes the probe slow to
/// answer rather than hang forever.
pub async fn ping(pool: &PgPool) -> bool {
    sqlx::query("SELECT 1").execute(pool).await.is_ok()
}

/// The one place that knows Postgres error codes: a driver error, as the repository port speaks it.
/// The caller logs it first, with its own context. An entity with references converts with
/// [`mapear_error_sqlx_con`] instead.
pub fn mapear_error_sqlx(err: &sqlx::Error) -> ErrorRepositorio {
    mapear_error_sqlx_con(err, &[])
}

/// A foreign key a repository writes through: the constraint's name in the migration and the field
/// it checks (ADR-0022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaveForanea {
    pub restriccion: &'static str,
    pub campo: &'static str,
}

/// [`mapear_error_sqlx`], knowing the entity's foreign keys: a violation of one of them is
/// [`ErrorRepositorio::ReferenciaInexistente`] with its field. One the list does not name is
/// `Unavailable` — nothing can tell the caller which input was wrong.
pub fn mapear_error_sqlx_con(err: &sqlx::Error, references: &[ClaveForanea]) -> ErrorRepositorio {
    let Some(db_err) = err.as_database_error() else {
        return ErrorRepositorio::NoDisponible;
    };
    match db_err.code().as_deref() {
        // unique_violation: a `unique` column already taken.
        Some("23505") => ErrorRepositorio::Duplicado,
        // foreign_key_violation: a reference to a row that does not exist.
        Some("23503") => db_err
            .constraint()
            .and_then(|name| references.iter().find(|fk| fk.restriccion == name))
            .map_or(ErrorRepositorio::NoDisponible, |fk| {
                ErrorRepositorio::ReferenciaInexistente(fk.campo)
            }),
        _ => ErrorRepositorio::NoDisponible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pool that never reaches a server: nothing listens on port 1.
    fn unreachable_pool() -> PgPool {
        PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(200))
            .connect_lazy("postgres://puerto@127.0.0.1:1/puerto")
            .unwrap()
    }

    /// A driver error carrying a Postgres SQLSTATE (and the constraint it broke), without a server.
    #[derive(Debug)]
    struct FakeDbError {
        code: &'static str,
        restriccion: Option<&'static str>,
    }

    impl std::fmt::Display for FakeDbError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "SQLSTATE {}", self.code)
        }
    }

    impl std::error::Error for FakeDbError {}

    impl sqlx::error::DatabaseError for FakeDbError {
        fn message(&self) -> &str {
            self.code
        }
        fn code(&self) -> Option<std::borrow::Cow<'_, str>> {
            Some(self.code.into())
        }
        fn constraint(&self) -> Option<&str> {
            self.restriccion
        }
        fn as_error(&self) -> &(dyn std::error::Error + Send + Sync + 'static) {
            self
        }
        fn as_error_mut(&mut self) -> &mut (dyn std::error::Error + Send + Sync + 'static) {
            self
        }
        fn into_error(self: Box<Self>) -> Box<dyn std::error::Error + Send + Sync + 'static> {
            self
        }
        fn kind(&self) -> sqlx::error::ErrorKind {
            sqlx::error::ErrorKind::Other
        }
    }

    fn database_error(code: &'static str) -> sqlx::Error {
        sqlx::Error::Database(Box::new(FakeDbError {
            code,
            restriccion: None,
        }))
    }

    fn constraint_error(code: &'static str, restriccion: &'static str) -> sqlx::Error {
        sqlx::Error::Database(Box::new(FakeDbError {
            code,
            restriccion: Some(restriccion),
        }))
    }

    const ORDER_REFERENCES: &[ClaveForanea] = &[
        ClaveForanea {
            restriccion: "orders_customer_id_fkey",
            campo: "customer_id",
        },
        ClaveForanea {
            restriccion: "orders_reviewer_id_fkey",
            campo: "reviewer_id",
        },
    ];

    #[test]
    fn should_map_a_foreign_key_violation_to_the_missing_field() {
        assert_eq!(
            mapear_error_sqlx_con(
                &constraint_error("23503", "orders_reviewer_id_fkey"),
                ORDER_REFERENCES
            ),
            ErrorRepositorio::ReferenciaInexistente("reviewer_id")
        );
    }

    #[test]
    fn should_map_a_foreign_key_violation_on_an_unlisted_constraint_to_unavailable() {
        assert_eq!(
            mapear_error_sqlx_con(
                &constraint_error("23503", "orders_warehouse_id_fkey"),
                ORDER_REFERENCES
            ),
            ErrorRepositorio::NoDisponible
        );
    }

    #[test]
    fn should_map_a_unique_violation_to_duplicate_whatever_the_references() {
        assert_eq!(
            mapear_error_sqlx_con(
                &constraint_error("23505", "orders_customer_id_fkey"),
                ORDER_REFERENCES
            ),
            ErrorRepositorio::Duplicado
        );
    }

    #[test]
    fn should_map_a_non_database_error_to_unavailable_whatever_the_references() {
        assert_eq!(
            mapear_error_sqlx_con(&sqlx::Error::PoolTimedOut, ORDER_REFERENCES),
            ErrorRepositorio::NoDisponible
        );
    }

    #[test]
    fn should_map_a_unique_violation_to_duplicate() {
        assert_eq!(
            mapear_error_sqlx(&database_error("23505")),
            ErrorRepositorio::Duplicado
        );
    }

    #[test]
    fn should_map_another_database_error_to_unavailable() {
        // 23503 = foreign_key_violation: a constraint, but not a taken unique value.
        assert_eq!(
            mapear_error_sqlx(&database_error("23503")),
            ErrorRepositorio::NoDisponible
        );
    }

    #[test]
    fn should_map_a_non_database_error_to_unavailable() {
        assert_eq!(
            mapear_error_sqlx(&sqlx::Error::PoolTimedOut),
            ErrorRepositorio::NoDisponible
        );
    }

    #[tokio::test]
    async fn should_report_not_ready_when_the_database_is_unreachable() {
        assert!(!ping(&unreachable_pool()).await);
    }

    #[tokio::test]
    async fn should_reject_a_database_url_that_is_not_one() {
        let result = crear_pool_postgres("not a database url").await;

        assert!(matches!(result, Err(ErrorBaseDatos::ErrorConexion { .. })));
    }

    #[tokio::test]
    async fn should_say_where_and_why_the_connection_failed_without_the_password() {
        // Arrange: nothing listens on port 1.
        let url = "postgres://devuser:s3cret@127.0.0.1:1/shop";

        // Act
        let started = std::time::Instant::now();
        let message = crear_pool_postgres(url).await.unwrap_err().to_string();

        // Assert
        assert!(message.contains("127.0.0.1:1/shop"), "{message}");
        assert!(message.to_lowercase().contains("refused"), "{message}");
        assert!(!message.contains("s3cret"), "{message}");
        assert!(!message.contains("devuser"), "{message}");
        // A database that is down is reported at once, not after the pool's acquire timeout.
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn should_describe_a_database_url_by_its_host_and_database_only() {
        assert_eq!(
            describe_url("postgres://u:p@db.internal:5432/shop?sslmode=require"),
            "db.internal:5432/shop"
        );
        assert_eq!(describe_url("postgres://localhost/shop"), "localhost/shop");
        assert_eq!(describe_url("not a database url"), "not a database url");
    }

    // ── Against a real server: `make test/db` ─────────────────────────────

    async fn test_database() -> Option<PgPool> {
        let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
        Some(
            crear_pool_postgres(&format!("{server}/postgres"))
                .await
                .unwrap(),
        )
    }

    #[tokio::test]
    #[ignore = "needs Postgres: make test/db"]
    async fn postgres_unique_violation_maps_to_duplicate() {
        let Some(pool) = test_database().await else {
            eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)");
            return;
        };
        let mut conn = pool.acquire().await.unwrap();
        // A temporary table lives and dies with this connection: nothing to clean up.
        sqlx::query("CREATE TEMPORARY TABLE skus (sku TEXT UNIQUE)")
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query("INSERT INTO skus VALUES ('A-1')")
            .execute(&mut *conn)
            .await
            .unwrap();

        let err = sqlx::query("INSERT INTO skus VALUES ('A-1')")
            .execute(&mut *conn)
            .await
            .unwrap_err();

        assert_eq!(mapear_error_sqlx(&err), ErrorRepositorio::Duplicado);
    }

    #[tokio::test]
    #[ignore = "needs Postgres: make test/db"]
    async fn postgres_foreign_key_violation_maps_to_the_missing_field() {
        let Some(pool) = test_database().await else {
            eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)");
            return;
        };
        let mut conn = pool.acquire().await.unwrap();
        sqlx::query("CREATE TEMPORARY TABLE customers (id UUID PRIMARY KEY)")
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query(
            "CREATE TEMPORARY TABLE orders (customer_id UUID NOT NULL \
             CONSTRAINT orders_customer_id_fkey REFERENCES customers (id))",
        )
        .execute(&mut *conn)
        .await
        .unwrap();

        let err = sqlx::query("INSERT INTO orders VALUES (gen_random_uuid())")
            .execute(&mut *conn)
            .await
            .unwrap_err();

        assert_eq!(
            mapear_error_sqlx_con(&err, ORDER_REFERENCES),
            ErrorRepositorio::ReferenciaInexistente("customer_id")
        );
    }

    #[tokio::test]
    #[ignore = "needs Postgres: make test/db"]
    async fn postgres_ping_reports_ready() {
        let Some(pool) = test_database().await else {
            eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)");
            return;
        };

        assert!(ping(&pool).await);
    }
}
