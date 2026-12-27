//! Local accounts against a real server — `make test/db`. Every test runs in a schema of its own,
//! with `migrations/users.sql` and `migrations/auth.sql` applied.

use std::time::Duration;

use puerto_nucleo::auth::{
    AlmacenCredenciales, AlmacenIntentos, AlmacenSesiones, AlmacenTokens, Autenticador, ErrorAuth,
    USO_RESTABLECER, USO_VERIFICAR,
};
use puerto_sqlx::auth::{
    CredencialesPostgres, IntentosPostgres, SesionesPostgres, TokensPostgres, hash_token,
};
use puerto_sqlx::{MIGRACION_AUTH, MIGRACION_USUARIOS};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use uuid::Uuid;

const SKIP: &str = "PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)";
const THIRTY_DAYS: Duration = Duration::from_secs(30 * 24 * 3600);
const ONE_HOUR: Duration = Duration::from_secs(3600);

async fn database() -> Option<PgPool> {
    let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
    let url = format!("{server}/postgres");
    let schema = format!("auth_{}", Uuid::now_v7().simple());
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
    for migration in [MIGRACION_USUARIOS, MIGRACION_AUTH] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    Some(pool)
}

/// A local user, as `register_user` writes one: issuer `local`, the email as subject.
async fn ada(pool: &PgPool, roles: &[&str]) -> Uuid {
    account(pool, "ada@example.com", roles).await
}

async fn account(pool: &PgPool, email: &str, roles: &[&str]) -> Uuid {
    let id = Uuid::now_v7();
    let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
    sqlx::query(
        "INSERT INTO usuarios (id, emisor, sujeto, email, nombre, roles, creado_en, actualizado_en) \
         VALUES ($1, 'local', $2, $2, 'Ada', $3, now(), now())",
    )
    .bind(id)
    .bind(email)
    .bind(roles)
    .execute(pool)
    .await
    .unwrap();
    id
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_session_authenticates_as_its_user_with_the_roles_column() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &["admin"]).await;
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);

    let session = sessions.abrir(user_id).await.unwrap();
    let principal = sessions.autenticar(&session.token).await.unwrap();

    assert_eq!(principal.id_usuario, user_id);
    assert_eq!(principal.sujeto, "ada@example.com");
    assert_eq!(principal.email.as_deref(), Some("ada@example.com"));
    assert_eq!(principal.nombre.as_deref(), Some("Ada"));
    assert_eq!(principal.roles, vec!["admin"]);
    let lifetime = session.expira_en - chrono::Utc::now();
    assert!(lifetime > chrono::TimeDelta::days(29), "{lifetime}");
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_session_keeps_only_the_hash_of_its_token() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let sessions = SesionesPostgres::new(pool.clone(), THIRTY_DAYS);

    let session = sessions.abrir(user_id).await.unwrap();

    let stored: Vec<u8> = sqlx::query_scalar("SELECT hash_token FROM sesiones")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored.len(), 32, "a SHA-256");
    assert_ne!(stored, session.token.as_bytes());
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_unknown_or_revoked_token_is_invalid() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);
    let session = sessions.abrir(user_id).await.unwrap();
    let other = sessions.abrir(user_id).await.unwrap();

    sessions.revocar(&session.token).await.unwrap();

    assert_eq!(
        sessions.autenticar(&session.token).await,
        Err(ErrorAuth::Invalido)
    );
    assert_eq!(
        sessions.autenticar("made-up").await,
        Err(ErrorAuth::Invalido)
    );
    // Revoking one session leaves the user's others open; revoking twice is fine.
    assert!(sessions.autenticar(&other.token).await.is_ok());
    assert_eq!(sessions.revocar(&session.token).await, Ok(()));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_session_past_its_expiry_is_expired() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let sessions = SesionesPostgres::new(pool, Duration::ZERO);

    let session = sessions.abrir(user_id).await.unwrap();

    assert_eq!(
        sessions.autenticar(&session.token).await,
        Err(ErrorAuth::Expirado)
    );
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_sessions_are_unavailable_when_their_table_is_missing() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    sqlx::raw_sql("DROP TABLE sesiones")
        .execute(&pool)
        .await
        .unwrap();
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);

    assert_eq!(
        sessions.autenticar("any").await,
        Err(ErrorAuth::NoDisponible)
    );
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_credentials_are_set_replaced_and_read_by_user() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let credentials = CredencialesPostgres::new(pool);

    assert_eq!(credentials.hash_contrasena(user_id).await, Ok(None));
    credentials
        .guardar_hash_contrasena(user_id, "first")
        .await
        .unwrap();
    credentials
        .guardar_hash_contrasena(user_id, "second")
        .await
        .unwrap();

    assert_eq!(
        credentials.hash_contrasena(user_id).await,
        Ok(Some("second".to_string()))
    );
    assert_eq!(credentials.hash_contrasena(Uuid::now_v7()).await, Ok(None));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_revoking_all_sessions_of_a_user_leaves_other_users_signed_in() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let ada = ada(&pool, &[]).await;
    let grace = account(&pool, "grace@example.com", &[]).await;
    let sessions = SesionesPostgres::new(pool, THIRTY_DAYS);
    let first = sessions.abrir(ada).await.unwrap();
    let second = sessions.abrir(ada).await.unwrap();
    let other = sessions.abrir(grace).await.unwrap();

    sessions.revocar_todas(ada).await.unwrap();

    assert_eq!(
        sessions.autenticar(&first.token).await,
        Err(ErrorAuth::Invalido)
    );
    assert_eq!(
        sessions.autenticar(&second.token).await,
        Err(ErrorAuth::Invalido)
    );
    assert!(sessions.autenticar(&other.token).await.is_ok());
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_session_says_whether_its_email_is_verified() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let sessions = SesionesPostgres::new(pool.clone(), THIRTY_DAYS);
    let credentials = CredencialesPostgres::new(pool.clone());
    credentials
        .guardar_hash_contrasena(user_id, "hash")
        .await
        .unwrap();
    let session = sessions.abrir(user_id).await.unwrap();
    let before = sessions.autenticar(&session.token).await.unwrap();

    credentials.marcar_email_verificado(user_id).await.unwrap();
    let after = sessions.autenticar(&session.token).await.unwrap();

    assert_eq!(before.email_verificado, Some(false));
    assert_eq!(after.email_verificado, Some(true));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_marking_the_email_verified_twice_keeps_the_first_date() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let credentials = CredencialesPostgres::new(pool.clone());
    credentials
        .guardar_hash_contrasena(user_id, "hash")
        .await
        .unwrap();
    let verified_at = || async {
        sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
            "SELECT email_verificado_en FROM credenciales",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };

    credentials.marcar_email_verificado(user_id).await.unwrap();
    let first = verified_at().await;
    credentials.marcar_email_verificado(user_id).await.unwrap();

    assert!(first.is_some());
    assert_eq!(verified_at().await, first);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_token_is_spent_once_by_its_user() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let tokens = TokensPostgres::new(pool);
    let token = tokens
        .emitir(user_id, USO_RESTABLECER, ONE_HOUR)
        .await
        .unwrap();

    assert_eq!(
        tokens.canjear(&token, USO_RESTABLECER).await,
        Ok(Some(user_id))
    );
    assert_eq!(tokens.canjear(&token, USO_RESTABLECER).await, Ok(None));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_token_is_worthless_when_unknown_expired_or_for_another_use() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let tokens = TokensPostgres::new(pool);
    let expired = tokens
        .emitir(user_id, USO_VERIFICAR, Duration::ZERO)
        .await
        .unwrap();
    let reset = tokens
        .emitir(user_id, USO_RESTABLECER, ONE_HOUR)
        .await
        .unwrap();

    assert_eq!(tokens.canjear("made-up", USO_RESTABLECER).await, Ok(None));
    assert_eq!(tokens.canjear(&expired, USO_VERIFICAR).await, Ok(None));
    assert_eq!(tokens.canjear(&reset, USO_VERIFICAR).await, Ok(None));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_new_token_replaces_the_previous_one_of_the_same_use_only() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let tokens = TokensPostgres::new(pool);
    let old = tokens
        .emitir(user_id, USO_RESTABLECER, ONE_HOUR)
        .await
        .unwrap();
    let verify = tokens
        .emitir(user_id, USO_VERIFICAR, ONE_HOUR)
        .await
        .unwrap();
    let new = tokens
        .emitir(user_id, USO_RESTABLECER, ONE_HOUR)
        .await
        .unwrap();

    assert_eq!(tokens.canjear(&old, USO_RESTABLECER).await, Ok(None));
    assert_eq!(
        tokens.canjear(&new, USO_RESTABLECER).await,
        Ok(Some(user_id))
    );
    assert_eq!(
        tokens.canjear(&verify, USO_VERIFICAR).await,
        Ok(Some(user_id))
    );
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_token_keeps_only_its_hash() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let user_id = ada(&pool, &[]).await;
    let tokens = TokensPostgres::new(pool.clone());

    let token = tokens
        .emitir(user_id, USO_RESTABLECER, ONE_HOUR)
        .await
        .unwrap();

    let stored: Vec<u8> = sqlx::query_scalar("SELECT hash_token FROM tokens")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, hash_token(&token));
    assert_eq!(token.len(), 43);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_attempts_are_counted_by_email_until_they_are_deleted() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let attempts = IntentosPostgres::new(pool.clone());

    for expected in 1..=3 {
        let count = attempts.registrar("ada@example.com", ONE_HOUR).await;
        assert_eq!(count, Ok(expected));
    }
    assert_eq!(
        attempts.registrar("nobody@example.com", ONE_HOUR).await,
        Ok(1)
    );
    attempts.borrar("ada@example.com").await.unwrap();

    assert_eq!(attempts.registrar("ada@example.com", ONE_HOUR).await, Ok(1));
    assert_eq!(
        attempts.registrar("nobody@example.com", ONE_HOUR).await,
        Ok(2)
    );
}

/// The window starts with the first attempt: insisting does not make it longer.
#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_attempts_start_over_once_the_window_of_the_first_one_is_past() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let attempts = IntentosPostgres::new(pool.clone());
    attempts
        .registrar("ada@example.com", ONE_HOUR)
        .await
        .unwrap();
    let started = |minutes: i32| {
        sqlx::query("UPDATE intentos_login SET empezado_en = now() - make_interval(mins => $1)")
            .bind(minutes)
            .execute(&pool)
    };

    started(59).await.unwrap();
    assert_eq!(attempts.registrar("ada@example.com", ONE_HOUR).await, Ok(2));
    let kept: bool = sqlx::query_scalar(
        "SELECT empezado_en < now() - interval '58 minutes' FROM intentos_login",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(kept);

    started(61).await.unwrap();
    assert_eq!(attempts.registrar("ada@example.com", ONE_HOUR).await, Ok(1));
    assert_eq!(attempts.registrar("ada@example.com", ONE_HOUR).await, Ok(2));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_attempts_at_the_same_time_are_all_counted() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let attempts = std::sync::Arc::new(IntentosPostgres::new(pool));

    let running: Vec<_> = (0..20)
        .map(|_| {
            let attempts = attempts.clone();
            tokio::spawn(async move { attempts.registrar("ada@example.com", ONE_HOUR).await })
        })
        .collect();
    let mut counts = vec![];
    for attempt in running {
        counts.push(attempt.await.unwrap().unwrap());
    }

    counts.sort_unstable();
    assert_eq!(counts, (1..=20).collect::<Vec<u32>>());
}

/// Whoever types the password in the email field leaves it here.
#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_attempts_keep_only_the_hash_of_the_email() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };

    IntentosPostgres::new(pool.clone())
        .registrar("ada@example.com", ONE_HOUR)
        .await
        .unwrap();

    let stored: Vec<u8> = sqlx::query_scalar("SELECT hash_email FROM intentos_login")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, hash_token("ada@example.com"));
}
