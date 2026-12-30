//! `limpiar_registros` against a real server — `make test/db`. Every test runs in a schema of its
//! own, with the migrations it names applied.

use chrono::{DateTime, Duration, Utc};
use puerto_sqlx::{
    MIGRACION_AUTH, MIGRACION_CORREOS_ENVIADOS, MIGRACION_EJECUCIONES_PROGRAMADAS,
    MIGRACION_EVENTOS_PROCESADOS, MIGRACION_HERRAMIENTAS, MIGRACION_OUTBOX, MIGRACION_USUARIOS,
    limpiar_registros,
};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use uuid::Uuid;

const SKIP: &str = "PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)";

async fn database(migrations: &[&str]) -> Option<PgPool> {
    let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
    let url = format!("{server}/postgres");
    let schema = format!("limpiar_{}", Uuid::now_v7().simple());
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
    for migration in migrations {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    Some(pool)
}

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

fn days_ago(days: i64) -> DateTime<Utc> {
    Utc::now() - Duration::days(days)
}

async fn user(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO usuarios (id, emisor, sujeto, creado_en, actualizado_en) \
         VALUES ($1, 'local', $2, now(), now())",
    )
    .bind(id)
    .bind(id.to_string())
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn session(pool: &PgPool, table: &str, id_usuario: Uuid, expira_en: DateTime<Utc>) {
    let extra = if table == "tokens" { ", uso" } else { "" };
    let value = if table == "tokens" {
        ", 'verificar_email'"
    } else {
        ""
    };
    sqlx::query(&format!(
        "INSERT INTO {table} (hash_token, id_usuario, expira_en{extra}) VALUES ($1, $2, $3{value})"
    ))
    .bind(Uuid::now_v7().as_bytes().to_vec())
    .bind(id_usuario)
    .bind(expira_en)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_deletes_expired_sessions_and_tokens_and_keeps_live_ones() {
    let Some(pool) = database(&[MIGRACION_USUARIOS, MIGRACION_AUTH]).await else {
        return eprintln!("{SKIP}");
    };
    let ana = user(&pool).await;
    for table in ["sesiones", "tokens"] {
        session(&pool, table, ana, days_ago(1)).await;
        session(&pool, table, ana, Utc::now() + Duration::days(1)).await;
    }

    limpiar_registros(&pool, days_ago(30)).await.unwrap();

    for table in ["sesiones", "tokens"] {
        let live = count(
            &pool,
            &format!("SELECT count(*) FROM {table} WHERE expira_en > now()"),
        )
        .await;
        let all = count(&pool, &format!("SELECT count(*) FROM {table}")).await;
        assert_eq!((live, all), (1, 1), "{table}");
    }
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_deletes_old_login_attempts_and_keeps_recent_ones() {
    let Some(pool) = database(&[MIGRACION_USUARIOS, MIGRACION_AUTH]).await else {
        return eprintln!("{SKIP}");
    };
    for (email, started) in [("ada", days_ago(31)), ("ana", days_ago(29))] {
        sqlx::query("INSERT INTO intentos_login (hash_email, empezado_en) VALUES ($1, $2)")
            .bind(email.as_bytes())
            .bind(started)
            .execute(&pool)
            .await
            .unwrap();
    }

    limpiar_registros(&pool, days_ago(30)).await.unwrap();

    let left: Vec<Vec<u8>> = sqlx::query_scalar("SELECT hash_email FROM intentos_login")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, [b"ana"]);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_deletes_expired_keys_and_old_tool_uses_and_keeps_the_rest() {
    let Some(pool) = database(&[MIGRACION_USUARIOS, MIGRACION_HERRAMIENTAS]).await else {
        return eprintln!("{SKIP}");
    };
    let ana = user(&pool).await;
    for (nombre, expira_en) in [
        ("caducada", days_ago(1)),
        ("viva", Utc::now() + Duration::days(1)),
    ] {
        sqlx::query(
            "INSERT INTO claves_personales (id, id_usuario, nombre, hash_token, expira_en) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(ana)
        .bind(nombre)
        .bind(nombre.as_bytes())
        .bind(expira_en)
        .execute(&pool)
        .await
        .unwrap();
    }
    for (herramienta, empezado_en) in [("vieja", days_ago(31)), ("reciente", days_ago(29))] {
        sqlx::query(
            "INSERT INTO usos_herramientas \
             (id, id_usuario, id_clave, nombre_clave, herramienta, argumentos, empezado_en) \
             SELECT $1, $2, id, nombre, $3, '{}', $4 FROM claves_personales WHERE nombre = 'caducada'",
        )
        .bind(Uuid::now_v7())
        .bind(ana)
        .bind(herramienta)
        .bind(empezado_en)
        .execute(&pool)
        .await
        .unwrap();
    }

    limpiar_registros(&pool, days_ago(30)).await.unwrap();

    let keys: Vec<String> = sqlx::query_scalar("SELECT nombre FROM claves_personales")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(keys, ["viva"]);
    // A use outlives its key: it still says which one did it.
    let uses: Vec<(String, String, Option<Uuid>)> =
        sqlx::query_as("SELECT herramienta, nombre_clave, id_clave FROM usos_herramientas")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(uses, [("reciente".into(), "caducada".into(), None)]);
}

async fn event(pool: &PgPool, published: Option<DateTime<Utc>>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO outbox (id, tipo_agregado, id_agregado, tipo_evento, version_esquema, payload, \
         ocurrido_en, publicado_en) VALUES ($1, 'producto', $2, 'producto_creado', 1, '{}', $3, $3)",
    )
    .bind(id)
    .bind(Uuid::now_v7())
    .bind(published.unwrap_or_else(Utc::now))
    .execute(pool)
    .await
    .unwrap();
    if published.is_none() {
        sqlx::query("UPDATE outbox SET publicado_en = NULL WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
    }
    id
}

async fn delivery(pool: &PgPool, id_evento: Uuid, consumidor: &str, estado: &str) {
    sqlx::query("INSERT INTO entregas_eventos (id_evento, consumidor, estado) VALUES ($1, $2, $3)")
        .bind(id_evento)
        .bind(consumidor)
        .bind(estado)
        .execute(pool)
        .await
        .unwrap();
}

async fn outbox_has(pool: &PgPool, id: Uuid) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM outbox WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_deletes_old_delivered_events_and_keeps_pending_recent_and_unpublished() {
    let Some(pool) = database(&[MIGRACION_OUTBOX]).await else {
        return eprintln!("{SKIP}");
    };
    let delivered = event(&pool, Some(days_ago(40))).await;
    delivery(&pool, delivered, "avisar", "hecho").await;
    delivery(&pool, delivered, "contar", "descartado").await;
    let pending = event(&pool, Some(days_ago(40))).await;
    delivery(&pool, pending, "avisar", "hecho").await;
    delivery(&pool, pending, "contar", "pendiente").await;
    let nobody_listens = event(&pool, Some(days_ago(40))).await;
    let recent = event(&pool, Some(days_ago(2))).await;
    delivery(&pool, recent, "avisar", "hecho").await;
    let unpublished = event(&pool, None).await;

    limpiar_registros(&pool, days_ago(30)).await.unwrap();

    assert!(!outbox_has(&pool, delivered).await);
    assert!(!outbox_has(&pool, nobody_listens).await);
    assert!(outbox_has(&pool, pending).await);
    assert!(outbox_has(&pool, recent).await);
    assert!(outbox_has(&pool, unpublished).await);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM entregas_eventos").await,
        3,
        "the pending event keeps both its deliveries, the recent one its own"
    );
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_deletes_old_published_events_on_the_kafka_outbox() {
    // The `kafka` transport's outbox has no `entregas_eventos`: the broker holds the deliveries.
    let kafka_outbox = MIGRACION_OUTBOX
        .split("CREATE TABLE entregas_eventos")
        .next()
        .unwrap()
        .to_string();
    let Some(pool) = database(&[&kafka_outbox]).await else {
        return eprintln!("{SKIP}");
    };
    let old = event(&pool, Some(days_ago(40))).await;
    let recent = event(&pool, Some(days_ago(2))).await;

    limpiar_registros(&pool, days_ago(30)).await.unwrap();

    assert!(!outbox_has(&pool, old).await);
    assert!(outbox_has(&pool, recent).await);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_deletes_old_logs_and_counts_what_it_deleted() {
    let Some(pool) = database(&[
        MIGRACION_EJECUCIONES_PROGRAMADAS,
        MIGRACION_EVENTOS_PROCESADOS,
        MIGRACION_CORREOS_ENVIADOS,
    ])
    .await
    else {
        return eprintln!("{SKIP}");
    };
    for at in [days_ago(40), days_ago(2)] {
        sqlx::query(
            "INSERT INTO ejecuciones_programadas (tarea, programada_para, empezada_en) VALUES ('avisar', $1, $1)",
        )
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO eventos_procesados (consumidor, id_evento, procesado_en) VALUES ('avisar', $1, $2)",
        )
        .bind(Uuid::now_v7())
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO correos_enviados (id_evento, correo, enviado_en) VALUES ($1, 'bienvenida', $2)",
        )
        .bind(Uuid::now_v7())
        .bind(at)
        .execute(&pool)
        .await
        .unwrap();
    }

    let deleted = limpiar_registros(&pool, days_ago(30)).await.unwrap();

    assert_eq!(deleted, 3);
    for table in [
        "ejecuciones_programadas",
        "eventos_procesados",
        "correos_enviados",
    ] {
        assert_eq!(
            count(&pool, &format!("SELECT count(*) FROM {table}")).await,
            1,
            "{table}"
        );
    }
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_cleanup_skips_the_tables_a_project_does_not_have() {
    let Some(pool) = database(&[MIGRACION_EJECUCIONES_PROGRAMADAS]).await else {
        return eprintln!("{SKIP}");
    };

    let deleted = limpiar_registros(&pool, days_ago(30)).await;

    assert_eq!(deleted.unwrap(), 0);
}
