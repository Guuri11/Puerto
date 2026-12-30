//! Personal keys and what is done with them, against a real server — `make test/db`. Every test runs
//! in a schema of its own.

use std::time::Duration;

use puerto_nucleo::PeticionPagina;
use puerto_nucleo::auth::{AlmacenSesiones, Autenticador, ErrorAuth};
use puerto_nucleo::claves::{
    ClavePersonal, ClavesPersonales, ResultadoUso, UsoHerramienta, UsoNuevo, UsosHerramientas,
};
use puerto_sqlx::auth::{SesionesPostgres, hash_token};
use puerto_sqlx::claves::{ClavesPersonalesPostgres, UsosHerramientasPostgres};
use puerto_sqlx::{MIGRACION_AUTH, MIGRACION_HERRAMIENTAS, MIGRACION_USUARIOS};
use serde_json::{Value, json};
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

// ── What is done with a key ──────────────────────────────────────────────

const TEN_MINUTES: Duration = Duration::from_secs(600);

fn use_of(owner: Uuid, key: &ClavePersonal, tool: &str, arguments: Value) -> UsoNuevo {
    UsoNuevo {
        usuario: owner,
        id_clave: key.id,
        nombre_clave: key.nombre.clone(),
        herramienta: tool.into(),
        argumentos: arguments,
    }
}

async fn listed(uses: &UsosHerramientasPostgres, owner: Uuid) -> Vec<UsoHerramienta> {
    let page = PeticionPagina::new(None, None);
    uses.listar(owner, page).await.unwrap().elementos
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_use_is_open_until_it_ends_and_outlives_its_key() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let ana = account(&pool, "ana@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());
    let uses = UsosHerramientasPostgres::new(pool);
    let (key, _) = keys
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let buy = use_of(
        ada,
        &key,
        "apuntar_tarea",
        json!({ "titulo": "Comprar pan" }),
    );

    let id = uses.apuntar(&buy, None).await.unwrap();
    let open = listed(&uses, ada).await;
    uses.terminar(id, ResultadoUso::Hecho).await.unwrap();
    keys.revocar(ada, key.id).await.unwrap();
    let done = listed(&uses, ada).await;

    assert_eq!((open[0].resultado, open[0].terminado_en), (None, None));
    assert_eq!(done[0].id, id);
    assert_eq!(done[0].nombre_clave, "Portátil");
    assert_eq!(done[0].herramienta, "apuntar_tarea");
    assert_eq!(done[0].argumentos, json!({ "titulo": "Comprar pan" }));
    assert_eq!(done[0].resultado, Some(ResultadoUso::Hecho));
    assert!(done[0].terminado_en.is_some());
    assert_eq!(listed(&uses, ana).await, vec![], "another person's");
}

/// A project with `--auth local` may have no worker, and so no `limpiar_registros`.
#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_recording_a_use_deletes_the_ones_past_their_retention_whosever_they_are() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let bob = account(&pool, "bob@example.com", &[]).await;
    let (key, _) = ClavesPersonalesPostgres::new(pool.clone())
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let uses = UsosHerramientasPostgres::new(pool.clone());
    for (owner, tool, days) in [
        (ada, "vieja", 31),
        (bob, "vieja", 31),
        (bob, "reciente", 29),
    ] {
        let id = uses
            .apuntar(&use_of(owner, &key, tool, json!({})), None)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE usos_herramientas SET empezado_en = now() - make_interval(days => $2) \
             WHERE id = $1",
        )
        .bind(id)
        .bind(days)
        .execute(&pool)
        .await
        .unwrap();
    }

    uses.apuntar(&use_of(ada, &key, "nueva", json!({})), None)
        .await
        .unwrap();

    let left: Vec<String> =
        sqlx::query_scalar("SELECT herramienta FROM usos_herramientas ORDER BY herramienta")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(left, ["nueva", "reciente"]);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_uses_are_paged_the_most_recent_first() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let (key, _) = ClavesPersonalesPostgres::new(pool.clone())
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let uses = UsosHerramientasPostgres::new(pool);
    for tool in ["primera", "segunda", "tercera"] {
        let refused = use_of(ada, &key, tool, json!({}));
        uses.apuntar(&refused, Some(ResultadoUso::Denegado))
            .await
            .unwrap();
    }

    let page = uses
        .listar(ada, PeticionPagina::new(Some(2), Some(1)))
        .await
        .unwrap();

    let tools: Vec<_> = page
        .elementos
        .iter()
        .map(|u| u.herramienta.as_str())
        .collect();
    assert_eq!(tools, ["segunda", "primera"]);
    assert_eq!(page.total, 3);
    assert_eq!(page.elementos[0].resultado, Some(ResultadoUso::Denegado));
    assert!(page.elementos[0].terminado_en.is_some(), "it ended there");
}

/// The yes is for what was asked and no more: the assistant cannot change it afterwards.
#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_confirmation_is_worth_only_for_the_same_key_tool_and_arguments() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let keys = ClavesPersonalesPostgres::new(pool.clone());
    let uses = UsosHerramientasPostgres::new(pool.clone());
    let (key, _) = keys
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let (other_key, _) = keys.crear(ada, "Móvil", true, THIRTY_DAYS).await.unwrap();
    let bread = json!({ "titulo": "Comprar pan", "veces": 1 });
    let asked = use_of(ada, &key, "borrar_tarea", bread.clone());
    let id = uses
        .apuntar(&asked, Some(ResultadoUso::Pendiente))
        .await
        .unwrap();

    for other in [
        use_of(ada, &other_key, "borrar_tarea", bread.clone()),
        use_of(ada, &key, "borrar_proyecto", bread.clone()),
        use_of(
            ada,
            &key,
            "borrar_tarea",
            json!({ "titulo": "Todo", "veces": 1 }),
        ),
    ] {
        for accepted in [true, false] {
            assert_eq!(
                uses.responder(id, &other, accepted, TEN_MINUTES).await,
                Ok(false),
                "{other:?}"
            );
        }
    }
    assert_eq!(
        uses.responder(Uuid::now_v7(), &asked, true, TEN_MINUTES)
            .await,
        Ok(false)
    );
    // The order of the arguments is not a different question.
    let reordered = use_of(
        ada,
        &key,
        "borrar_tarea",
        serde_json::from_str(r#"{ "veces": 1, "titulo": "Comprar pan" }"#).unwrap(),
    );
    assert_eq!(
        uses.responder(id, &reordered, true, TEN_MINUTES).await,
        Ok(true)
    );
    assert_eq!(listed(&uses, ada).await[0].resultado, None, "it is running");
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_confirmation_is_spent_once_even_by_two_answers_at_the_same_time() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let (key, _) = ClavesPersonalesPostgres::new(pool.clone())
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let uses = UsosHerramientasPostgres::new(pool);
    let asked = use_of(
        ada,
        &key,
        "borrar_tarea",
        json!({ "titulo": "Comprar pan" }),
    );
    let id = uses
        .apuntar(&asked, Some(ResultadoUso::Pendiente))
        .await
        .unwrap();

    let (first, second) = tokio::join!(
        uses.responder(id, &asked, true, TEN_MINUTES),
        uses.responder(id, &asked, true, TEN_MINUTES)
    );
    let later = uses.responder(id, &asked, true, TEN_MINUTES).await;

    assert_ne!(first.unwrap(), second.unwrap());
    assert_eq!(later, Ok(false));
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_confirmation_is_worthless_when_refused_or_late() {
    let Some(pool) = with_tools().await else {
        return eprintln!("{SKIP}");
    };
    let ada = account(&pool, "ada@example.com", &[]).await;
    let (key, _) = ClavesPersonalesPostgres::new(pool.clone())
        .crear(ada, "Portátil", true, THIRTY_DAYS)
        .await
        .unwrap();
    let uses = UsosHerramientasPostgres::new(pool.clone());
    let asked = use_of(
        ada,
        &key,
        "borrar_tarea",
        json!({ "titulo": "Comprar pan" }),
    );
    let ask = || uses.apuntar(&asked, Some(ResultadoUso::Pendiente));

    let refused = ask().await.unwrap();
    assert_eq!(
        uses.responder(refused, &asked, false, TEN_MINUTES).await,
        Ok(true)
    );
    let refusal = &listed(&uses, ada).await[0];
    assert_eq!(refusal.resultado, Some(ResultadoUso::Rechazado));
    assert!(refusal.terminado_en.is_some());
    assert_eq!(
        uses.responder(refused, &asked, true, TEN_MINUTES).await,
        Ok(false)
    );

    let late = ask().await.unwrap();
    sqlx::query("UPDATE usos_herramientas SET empezado_en = now() - interval '11 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        uses.responder(late, &asked, true, TEN_MINUTES).await,
        Ok(false)
    );
}
