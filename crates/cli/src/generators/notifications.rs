//! `puerto generar notificaciones` (Fase 41.4, ADR-0037): the runtime's inbox in a project — its
//! flag in `puerto.toml`, its migration, its routes in `bootstrap.rs` and, with `web/`, the bell in
//! the frame's header and the `/notificaciones` page.

use std::path::Path;

use crate::generators::layout;
use crate::generators::naming::write_file;
use crate::generators::render::render;

/// Written once, never overwritten: the user's from then on.
const WEB_FILES: [(&str, &str); 5] = [
    (
        "web/src/notificaciones/campana.tsx",
        "web/notificaciones/campana.tsx",
    ),
    (
        "web/src/notificaciones/campana.test.tsx",
        "web/notificaciones/campana.test.tsx",
    ),
    (
        "web/src/notificaciones/pagina-notificaciones.tsx",
        "web/notificaciones/pagina-notificaciones.tsx",
    ),
    (
        "web/src/notificaciones/pagina-notificaciones.test.tsx",
        "web/notificaciones/pagina-notificaciones.test.tsx",
    ),
    (
        "web/src/pruebas/api-notificaciones.ts",
        "web/notificaciones/api-notificaciones.ts",
    ),
];

/// Refuses a project without auth (an inbox is someone's) or events (the worker writes them and they
/// arrive live), and one that already has it.
pub fn run_generate_notifications(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = crate::puerto_toml::read(base)?;
    if !config.project.has_auth() {
        return Err(
            "la bandeja de notificaciones es de cada usuario: necesita un proyecto con auth \
             (`puerto nuevo --auth oidc|local`)"
                .into(),
        );
    }
    if !config.project.has_events() {
        return Err(
            "las notificaciones las escribe el worker y llegan en vivo: necesitan un proyecto \
             con eventos (`puerto nuevo --db --eventos db|kafka`)"
                .into(),
        );
    }
    if config.project.notificaciones {
        return Err(
            "este proyecto ya tiene la bandeja de notificaciones (`[proyecto] notificaciones` en \
             puerto.toml)"
                .into(),
        );
    }
    config.project.notificaciones = true;
    crate::puerto_toml::write(base, &config)?;

    let sql = render("infrastructure/notifications.sql", &tera::Context::new())?;
    crate::generators::migration::run_migration("crear_notificaciones", base, Some(&sql))?;
    // The spec export test of `bootstrap.rs` builds the inbox over its double.
    crate::generators::bootstrap::add_crate_dependency(
        base,
        layout::API_MANIFEST,
        "dev-dependencies",
        "puerto-nucleo",
        "{ workspace = true, features = [\"pruebas\"] }",
    )?;
    crate::generators::bootstrap::regenerate_bootstrap(base)?;
    if config.project.web {
        for (path, template) in WEB_FILES {
            let path = base.join(path);
            if !path.exists() {
                write_file(&path, &render(template, &tera::Context::new())?)?;
            }
        }
        crate::generators::web::regenerate_web(base, &config)?;
    }

    println!("✓ La bandeja de notificaciones: /api/notificaciones, para cada usuario con sesión");
    println!(
        "  Un consumidor del worker notifica con \
         `puerto_sqlx::notificaciones::NotificacionesPostgres` (presentacion/worker/AGENTS.md)."
    );
    if config.project.web {
        println!(
            "  web/src/notificaciones/ es tuyo: la campana de la cabecera y la página \
             /notificaciones. Siguiente: task web:sync"
        );
    }
    println!("  Aplica la migración: task sqlx:migrate");
    Ok(())
}
