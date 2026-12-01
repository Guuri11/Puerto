//! The notifications inbox against a real server — `make test/db`. Every test runs in a schema of
//! its own, with `migrations/users.sql` and `migrations/notifications.sql` applied.

use std::time::Duration;

use puerto_nucleo::PeticionPagina;
use puerto_nucleo::notificaciones::{NotificacionNueva, Notificaciones};
use puerto_sqlx::notificaciones::NotificacionesPostgres;
use puerto_sqlx::{MIGRACION_NOTIFICACIONES, MIGRACION_USUARIOS};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use tokio::sync::broadcast;
use uuid::Uuid;

const SKIP: &str = "PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)";

async fn database() -> Option<PgPool> {
    let server = std::env::var("PUERTO_TEST_DATABASE_URL").ok()?;
    let url = format!("{server}/postgres");
    let schema = format!("notificaciones_{}", Uuid::now_v7().simple());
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
    for migration in [MIGRACION_USUARIOS, MIGRACION_NOTIFICACIONES] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    Some(pool)
}

async fn usuario(pool: &PgPool, email: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO usuarios (id, emisor, sujeto, email, nombre, roles, creado_en, actualizado_en) \
         VALUES ($1, 'local', $2, $2, 'Ada', '{}', now(), now())",
    )
    .bind(id)
    .bind(email)
    .execute(pool)
    .await
    .unwrap();
    id
}

/// Notifies `usuario` once per message, oldest first.
async fn notificar(bandeja: &NotificacionesPostgres, usuario: Uuid, mensajes: &[&str]) {
    for mensaje in mensajes {
        bandeja
            .notificar(NotificacionNueva::new(usuario, "pedido_enviado", *mensaje))
            .await
            .unwrap();
    }
}

fn primera_pagina() -> PeticionPagina {
    PeticionPagina::new(None, None)
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_notification_is_kept_and_told_live() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let ana = usuario(&pool, "ana@example.com").await;
    let emisor = broadcast::channel(16).0;
    let mut avisos = emisor.subscribe();
    puerto_sqlx::en_vivo::escuchar(&pool, emisor).await.unwrap();
    let bandeja = NotificacionesPostgres::new(pool.clone());

    let id = bandeja
        .notificar(
            NotificacionNueva::new(ana, "pedido_enviado", "Tu pedido va de camino")
                .con_enlace("/pedidos/1"),
        )
        .await
        .unwrap();

    let pagina = bandeja.listar(ana, primera_pagina()).await.unwrap();
    assert_eq!(pagina.total, 1);
    let notificacion = &pagina.elementos[0];
    assert_eq!(notificacion.id, id);
    assert_eq!(notificacion.tipo, "pedido_enviado");
    assert_eq!(notificacion.mensaje, "Tu pedido va de camino");
    assert_eq!(notificacion.enlace.as_deref(), Some("/pedidos/1"));
    assert!(notificacion.nueva);
    loop {
        let aviso = tokio::time::timeout(Duration::from_secs(5), avisos.recv())
            .await
            .expect("no notice within 5 s")
            .unwrap();
        if aviso.para == Some(ana) {
            assert_eq!(aviso.tipo, "notificacion");
            assert_eq!(aviso.agregado.as_deref(), Some("notificacion"));
            assert_eq!(aviso.mensaje.as_deref(), Some("Tu pedido va de camino"));
            break;
        }
    }
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_inbox_lists_the_most_recent_first_new_after_what_was_seen() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let ana = usuario(&pool, "ana@example.com").await;
    let bandeja = NotificacionesPostgres::new(pool.clone());
    notificar(&bandeja, ana, &["primera", "segunda", "tercera"]).await;
    let antes = bandeja.listar(ana, primera_pagina()).await.unwrap();

    bandeja
        .marcar_vistas(ana, antes.elementos[1].creada_en)
        .await
        .unwrap();

    let pagina = bandeja.listar(ana, primera_pagina()).await.unwrap();
    let leidas: Vec<(&str, bool)> = pagina
        .elementos
        .iter()
        .map(|n| (n.mensaje.as_str(), n.nueva))
        .collect();
    assert_eq!(
        leidas,
        [("tercera", true), ("segunda", false), ("primera", false)]
    );
    assert_eq!(bandeja.contar_nuevas(ana).await.unwrap(), 1);
    let segunda_pagina = bandeja
        .listar(ana, PeticionPagina::new(Some(2), Some(2)))
        .await
        .unwrap();
    assert_eq!(segunda_pagina.total, 3);
    assert_eq!(segunda_pagina.elementos.len(), 1);
    assert_eq!(segunda_pagina.elementos[0].mensaje, "primera");
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_inbox_never_marks_seen_backwards() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let ana = usuario(&pool, "ana@example.com").await;
    let bandeja = NotificacionesPostgres::new(pool.clone());
    notificar(&bandeja, ana, &["primera", "segunda"]).await;
    let pagina = bandeja.listar(ana, primera_pagina()).await.unwrap();

    bandeja
        .marcar_vistas(ana, pagina.elementos[0].creada_en)
        .await
        .unwrap();
    bandeja
        .marcar_vistas(ana, pagina.elementos[1].creada_en)
        .await
        .unwrap();

    assert_eq!(bandeja.contar_nuevas(ana).await.unwrap(), 0);
}

#[tokio::test]
#[ignore = "needs Postgres: make test/db"]
async fn postgres_inbox_deletes_only_its_own_notifications() {
    let Some(pool) = database().await else {
        return eprintln!("{SKIP}");
    };
    let ana = usuario(&pool, "ana@example.com").await;
    let luis = usuario(&pool, "luis@example.com").await;
    let bandeja = NotificacionesPostgres::new(pool.clone());
    notificar(&bandeja, ana, &["de Ana", "otra de Ana"]).await;
    notificar(&bandeja, luis, &["de Luis"]).await;
    let de_ana = bandeja.listar(ana, primera_pagina()).await.unwrap();
    let una_de_ana = de_ana.elementos[0].id;

    assert!(!bandeja.borrar(luis, una_de_ana).await.unwrap());
    assert!(bandeja.borrar(ana, una_de_ana).await.unwrap());
    assert_eq!(
        bandeja.listar(ana, primera_pagina()).await.unwrap().total,
        1
    );

    bandeja.borrar_todas(ana).await.unwrap();
    assert_eq!(
        bandeja.listar(ana, primera_pagina()).await.unwrap().total,
        0
    );
    assert_eq!(
        bandeja.listar(luis, primera_pagina()).await.unwrap().total,
        1
    );
}
