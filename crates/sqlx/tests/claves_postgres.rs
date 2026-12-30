//! Personal keys against a real server — `make test/db`. Every test runs in a schema of its own.

use std::time::Duration;

use puerto_nucleo::auth::{AlmacenSesiones, Autenticador, ErrorAuth};
use puerto_nucleo::claves::ClavesPersonales;
use puerto_sqlx::auth::{SesionesPostgres, hash_token};
use puerto_sqlx::claves::ClavesPersonalesPostgres;
use puerto_sqlx::{MIGRACION_AUTH, MIGRACION_HERRAMIENTAS, MIGRACION_USUARIOS};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use uuid::Uuid;

const SKIP: &str = "PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)";
const THIRTY_DAYS: Duration = Duration::from_secs(30 * 24 * 3600);

async fn database(migrations: &[&str]) -> Option<PgPool> {
    let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
    let url = format!("{server}/postgres");
    let schema = format!("claves_{}", Uuid::now_v7().simple());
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

/// The tables of a project with tools.
async fn with_tools() -> Option<PgPool> {
    database(&[MIGRACION_USUARIOS, MIGRACION_AUTH, MIGRACION_HERRAMIENTAS]).await
}

async fn account(pool: &PgPool, email: &str, roles: &[&str]) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO usuarios (id, emisor, sujeto, email, nombre, roles, creado_en, actualizado_en) \
         VALUES ($1, 'local', $2, $2, 'Ada', $3, now(), now())",
    )
    .bind(id)
    .bind(email)
    .bind(roles.iter().map(|r| r.to_string()).collect::<Vec<_>>())
    .execute(pool)
    .await
    .unwrap();
    id
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_key_authenticates_as_its_owner_with_the_roles_they_hold_now() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &["admin"]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());

    let (key, token) = keys
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let (principal, used) = keys.autenticar(&token).await.unwrap();

    assert_eq!(principal.id_usuario, ada);
    assert_eq!(principal.email.as_deref(), Some("ada@example.com"));
    assert_eq!(principal.nombre.as_deref(), Some("Ada"));
    assert_eq!(principal.roles, vec!["admin"]);
    assert_eq!(
        (used.id, used.nombre.as_str(), used.puede_cambiar),
        (key.id, "Portátil", true)
    );
    let lifetime = key.expira_en - chrono::Utc::now();
    assert!(lifetime > chrono::TimeDelta::days(29), "{lifetime}");

    // A role taken from the person is taken from the key.
    sqlx::query("UPDATE usuarios SET roles = '{}' WHERE id = $1")
        .bind(ada)
        .execute(&pool)
        .await
        .unwrap();
    let (principal, _) = keys.autenticar(&token).await.unwrap();
    assert!(principal.roles.is_empty());
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_unknown_revoked_or_expired_key_is_refused() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool);
    let (_, expired) = keys
        .crear(ada, "Vieja", false, Duration::ZERO)
        .await
        .unwrap();
    let (key, revoked) = keys.crear(ada, "Otra", false, THIRTY_DAYS).await.unwrap();

    assert_eq!(keys.revocar(ada, key.id).await, Ok(true));

    let refused = |token: String| {
        let keys = &keys;
        async move { keys.autenticar(&token).await.unwrap_err() }
    };
    assert_eq!(refused(expired).await, ErrorAuth::Expirado);
    assert_eq!(refused(revoked).await, ErrorAuth::Invalido);
    assert_eq!(refused("inventada".into()).await, ErrorAuth::Invalido);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_revoking_someone_elses_key_does_nothing() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let eve = account(&pool, "eve@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool);
    let (key, token) = keys
        .crear(ada, "Portátil", false, THIRTY_DAYS)
        .await
        .unwrap();

    assert_eq!(keys.revocar(eve, key.id).await, Ok(false));

    assert!(keys.autenticar(&token).await.is_ok());
    assert_eq!(keys.listar(eve).await, Ok(vec![]));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_key_list_is_the_owners_newest_first_and_says_when_each_was_used() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());
    keys.crear(ada, "Primera", false, THIRTY_DAYS)
        .await
        .unwrap();
    let (_, token) = keys.crear(ada, "Segunda", true, THIRTY_DAYS).await.unwrap();
    keys.autenticar(&token).await.unwrap();

    let listed = keys.listar(ada).await.unwrap();

    let names: Vec<_> = listed.iter().map(|k| k.nombre.as_str()).collect();
    assert_eq!(names, ["Segunda", "Primera"]);
    assert!(listed[0].usada_en.is_some());
    assert_eq!(listed[1].usada_en, None);

    // `usada_en` is written at most once a minute: a burst of calls is not a burst of writes.
    keys.autenticar(&token).await.unwrap();
    assert_eq!(
        keys.listar(ada).await.unwrap()[0].usada_en,
        listed[0].usada_en
    );
    sqlx::query("UPDATE claves_personales SET usada_en = now() - interval '2 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    keys.autenticar(&token).await.unwrap();
    let again = keys.listar(ada).await.unwrap()[0].usada_en;
    assert!(again >= listed[0].usada_en, "{again:?}");
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_key_row_keeps_only_the_hash_of_its_token() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());
    let (_, token) = keys
        .crear(ada, "Portátil", false, THIRTY_DAYS)
        .await
        .unwrap();

    let stored: Vec<u8> = sqlx::query_scalar("SELECT hash_token FROM claves_personales")
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(stored, hash_token(&token));
}

/// A key that opened the REST API would skip what each tool declares it does.
#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_key_is_not_a_session_nor_a_session_a_key() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);
    let (_, key_token) = keys
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let session = sessions.abrir(ada).await.unwrap();

    assert_eq!(
        sessions.autenticar(&key_token).await,
        Err(ErrorAuth::Invalido)
    );
    assert_eq!(
        keys.autenticar(&session.token).await,
        Err(ErrorAuth::Invalido)
    );
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_revoking_every_session_takes_the_persons_keys_too() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let ana = account(&pool, "ana@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);
    let session = sessions.abrir(ada).await.unwrap();
    let (_, ada_token) = keys
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let (_, ana_token) = keys
        .crear(ana, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();

    sessions.revocar_todas(ada).await.unwrap();

    assert!(sessions.autenticar(&session.token).await.is_err());
    assert_eq!(
        keys.autenticar(&ada_token).await.unwrap_err(),
        ErrorAuth::Invalido
    );
    assert!(keys.autenticar(&ana_token).await.is_ok());
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_revoking_every_session_works_in_a_project_without_tools() {
    let Some(pool) = database(&[MIGRACION_USUARIOS, MIGRACION_AUTH]).await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);
    let session = sessions.abrir(ada).await.unwrap();

    sessions.revocar_todas(ada).await.unwrap();

    assert_eq!(
        sessions.autenticar(&session.token).await,
        Err(ErrorAuth::Invalido)
    );
}
