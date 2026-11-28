//! The processed-events log against a real server — `make test/db`. Every test runs in a schema
//! of its own, with `migrations/processed_events.sql` applied.

use puerto_nucleo::eventos::EventosProcesados;
use puerto_sqlx::MIGRACION_EVENTOS_PROCESADOS;
use puerto_sqlx::eventos::EventosProcesadosPostgres;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use uuid::Uuid;

const SKIP: &str = "PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)";

async fn database() -> Option<PgPool> {
    let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
    let url = format!("{server}/postgres");
    let schema = format!("procesados_{}", Uuid::now_v7().simple());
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
    sqlx::raw_sql(MIGRACION_EVENTOS_PROCESADOS)
        .execute(&pool)
        .await
        .unwrap();
    Some(pool)
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_event_is_processed_only_for_the_consumer_that_marked_it() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let log = EventosProcesadosPostgres::new(pool);
    let id_evento = Uuid::now_v7();

    assert_eq!(
        log.fue_procesado("descontar_stock", id_evento).await,
        Ok(false)
    );
    log.marcar_procesado("descontar_stock", id_evento)
        .await
        .unwrap();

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
#[ignore = "needs Postgres: make test/db"]
async fn postgres_marking_an_event_twice_keeps_one_row() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let log = EventosProcesadosPostgres::new(pool.clone());
    let id_evento = Uuid::now_v7();

    log.marcar_procesado("descontar_stock", id_evento)
        .await
        .unwrap();
    let second = log.marcar_procesado("descontar_stock", id_evento).await;

    assert_eq!(second, Ok(()));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM eventos_procesados")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_processed_log_is_unavailable_when_its_table_is_missing() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    sqlx::raw_sql("DROP TABLE eventos_procesados")
        .execute(&pool)
        .await
        .unwrap();
    let log = EventosProcesadosPostgres::new(pool);

    let read = log.fue_procesado("descontar_stock", Uuid::now_v7()).await;
    let mark = log
        .marcar_procesado("descontar_stock", Uuid::now_v7())
        .await;

    assert_eq!(read, Err(puerto_nucleo::ErrorRepositorio::NoDisponible));
    assert_eq!(mark, Err(puerto_nucleo::ErrorRepositorio::NoDisponible));
}
