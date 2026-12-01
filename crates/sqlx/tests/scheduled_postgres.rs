//! The scheduled-runs log against a real server — `make test/db`. Every test runs in a schema of
//! its own, with `migrations/scheduled.sql` applied.

use chrono::{DateTime, TimeZone, Utc};
use puerto_nucleo::programadas::EjecucionesProgramadas;
use puerto_sqlx::MIGRACION_EJECUCIONES_PROGRAMADAS;
use puerto_sqlx::programadas::EjecucionesProgramadasPostgres;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use uuid::Uuid;

const SKIP: &str = "PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)";

async fn database() -> Option<PgPool> {
    let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
    let url = format!("{server}/postgres");
    let schema = format!("programadas_{}", Uuid::now_v7().simple());
    let admin = PgPool::connect(&url).await.unwrap();
    sqlx::raw_sql(&format!("CREATE SCHEMA {schema}"))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;

    let options: PgConnectOptions = url.parse().unwrap();
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options.options([("search_path", schema.as_str())]))
        .await
        .unwrap();
    sqlx::raw_sql(MIGRACION_EJECUCIONES_PROGRAMADAS)
        .execute(&pool)
        .await
        .unwrap();
    Some(pool)
}

fn three_am() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 3, 1, 3, 0, 0).unwrap()
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_scheduled_run_is_claimed_by_one_replica_only() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let replica_a = EjecucionesProgramadasPostgres::new(pool.clone());
    let replica_b = EjecucionesProgramadasPostgres::new(pool);

    assert_eq!(
        replica_a.reclamar("limpiar_registros", three_am()).await,
        Ok(true)
    );
    assert_eq!(
        replica_b.reclamar("limpiar_registros", three_am()).await,
        Ok(false)
    );
    assert_eq!(replica_b.reclamar("avisar", three_am()).await, Ok(true));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_scheduled_run_keeps_its_error_once_ended() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let log = EjecucionesProgramadasPostgres::new(pool.clone());
    log.reclamar("avisar", three_am()).await.unwrap();

    log.terminar("avisar", three_am(), Some("smtp caído"))
        .await
        .unwrap();

    let (ended, error): (bool, Option<String>) = sqlx::query_as(
        "SELECT terminada_en IS NOT NULL, error FROM ejecuciones_programadas WHERE tarea = 'avisar'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(ended);
    assert_eq!(error.as_deref(), Some("smtp caído"));
}
