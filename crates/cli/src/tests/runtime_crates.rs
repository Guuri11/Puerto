// Phase 12.0 (ADR-0017): what every project shares lives in `puerto-nucleo`, not in its template.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap()
}

/// The `major.minor` of the CLI under test: what a new project asks of `puerto-nucleo`.
fn cli_minor() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let mut parts = version.split('.');
    format!("{}.{}", parts.next().unwrap(), parts.next().unwrap())
}

fn new_project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    (dir, output)
}

#[test]
fn new_project_depends_on_puerto_nucleo_at_the_cli_minor() {
    let (dir, output) = new_project("runtime-deps");

    let root = read(&output, "Cargo.toml");
    assert!(root.contains("[workspace.dependencies]"));
    assert!(
        root.contains(&format!("puerto-nucleo = \"{}\"", cli_minor())),
        "{root}"
    );
    assert!(!root.contains(crate::runtime::VERSION_MARKER));
    for member in [
        "contextos/saludo/dominio",
        "contextos/saludo/infraestructura",
    ] {
        let manifest = read(&output, &format!("{member}/Cargo.toml"));
        assert!(
            manifest.contains("puerto-nucleo = { workspace = true }"),
            "{member}"
        );
    }

    cleanup(&dir);
}

#[test]
fn new_project_ships_no_copy_of_the_runtime_types() {
    let (dir, output) = new_project("runtime-no-shared");

    for path in [
        "contextos/shared",
        "nucleo/src/pagination.rs",
        "nucleo/src/repository_error.rs",
    ] {
        assert!(!output.join(path).exists(), "{path}");
    }
    assert!(!read(&output, "nucleo/src/lib.rs").contains("pub mod"));

    cleanup(&dir);
}

#[test]
fn no_demo_project_declares_no_shared_module() {
    let (dir, output) = new_project("runtime-no-demo");
    scaffold::apply_no_demo(&output).unwrap();

    assert!(!output.join("contextos/saludo").exists());
    assert!(!read(&output, "nucleo/src/lib.rs").contains("pub mod"));
    let root = read(&output, "Cargo.toml");
    assert!(!root.contains("_saludo"), "{root}");
    assert!(
        !root.contains("\"contextos/*/*\""),
        "cargo reads a glob that matches nothing as a path:\n{root}"
    );

    cleanup(&dir);
}

#[test]
fn saludo_takes_the_repository_error_from_puerto_nucleo() {
    let (dir, output) = new_project("runtime-saludo");

    for path in [
        "contextos/saludo/dominio/src/errores.rs",
        "contextos/saludo/dominio/src/repositorio.rs",
        "contextos/saludo/infraestructura/src/repositorio.rs",
    ] {
        let source = read(&output, path);
        assert!(
            source.contains("use puerto_nucleo::ErrorRepositorio;"),
            "{path}"
        );
        assert!(!source.contains("domain::shared"), "{path}");
    }

    cleanup(&dir);
}

#[test]
fn scaffold_imports_the_runtime_types_from_puerto_nucleo() {
    for (name, db) in [
        ("runtime_scaffold_mem", false),
        ("runtime_scaffold_pg", true),
    ] {
        let dir = temp_dir(name);
        cleanup(&dir);
        setup_puerto_stubs(&dir);
        if db {
            fs::create_dir_all(dir.join("migraciones")).unwrap();
        }
        scaffold::run("Producto", &dir, db, &[], &[]).unwrap();

        for (path, import) in [
            (
                "contextos/producto/dominio/src/errores.rs",
                "use puerto_nucleo::ErrorRepositorio;",
            ),
            (
                "contextos/producto/dominio/src/repositorio.rs",
                "use puerto_nucleo::{Pagina, PeticionPagina, ErrorRepositorio};",
            ),
            (
                "contextos/producto/aplicacion/src/listar_productos.rs",
                "use puerto_nucleo::{Pagina, PeticionPagina};",
            ),
            (
                "contextos/producto/infraestructura/src/repositorio.rs",
                "use puerto_nucleo::{Pagina, PeticionPagina, ErrorRepositorio};",
            ),
            (
                "contextos/producto/rest/src/rutas.rs",
                "use puerto_nucleo::PeticionPagina;",
            ),
            (
                "contextos/producto/rest/src/dto.rs",
                "use puerto_nucleo::Pagina;",
            ),
        ] {
            let source = read(&dir, path);
            assert!(source.contains(import), "{name}: {path}");
            assert!(!source.contains("shared::pagination"), "{name}: {path}");
            assert!(
                !source.contains("shared::repository_error"),
                "{name}: {path}"
            );
        }

        cleanup(&dir);
    }
}

#[test]
fn snippets_import_the_runtime_types_from_puerto_nucleo() {
    let snippets = format!(
        "{}{}",
        crate::snippets::SNIPPETS_JSON,
        crate::snippets::SQL_SNIPPETS_JSON
    );
    assert!(!snippets.contains("shared::pagination"));
    assert!(!snippets.contains("shared::repository_error"));
    assert!(snippets.contains("use puerto_nucleo::ErrorRepositorio;"));
    assert!(snippets.contains("use puerto_nucleo::{Pagina, PeticionPagina, ErrorRepositorio};"));
}

// ── The rendered requirement and the version check ────────────────────────

#[test]
fn should_require_the_cli_minor_when_rendering_the_runtime_version() {
    assert_eq!(crate::runtime::requirement("0.14.0"), "0.14");
    assert_eq!(crate::runtime::requirement("0.14.3"), "0.14");
    assert_eq!(crate::runtime::requirement("1.2.0"), "1.2");
}

#[test]
fn should_replace_the_marker_with_the_requirement_when_rendering_the_manifest() {
    let manifest = format!(
        "[workspace.dependencies]\npuerto-nucleo = \"{}\"\n",
        crate::runtime::VERSION_MARKER
    );
    assert_eq!(
        crate::runtime::render_manifest(&manifest, "0.14.2"),
        "[workspace.dependencies]\npuerto-nucleo = \"0.14\"\n"
    );
}

#[test]
fn should_warn_when_a_runtime_crate_is_on_another_minor() {
    let manifest = "[workspace.dependencies]\npuerto-nucleo = \"0.13\"\n";
    assert_eq!(
        crate::runtime::version_warnings(manifest, "0.14.0"),
        vec![
            "puerto-nucleo 0.13, pero puerto 0.14: mira la guía de migración del CHANGELOG"
                .to_string()
        ]
    );
}

#[test]
fn should_stay_silent_when_only_the_patch_differs() {
    let manifest = "[workspace.dependencies]\npuerto-nucleo = \"0.14.1\"\n";
    assert!(crate::runtime::version_warnings(manifest, "0.14.3").is_empty());
}

#[test]
fn should_read_the_version_from_a_table_and_from_member_dependencies() {
    let manifest = "[dependencies]\npuerto-nucleo = { version = \"0.12\" }\n";
    assert_eq!(
        crate::runtime::version_warnings(manifest, "0.14.0").len(),
        1
    );
}

#[test]
fn should_ignore_a_manifest_without_runtime_crates() {
    let manifest = "[workspace]\nmembers = [\"business\"]\n";
    assert!(crate::runtime::version_warnings(manifest, "0.14.0").is_empty());
}

#[test]
fn should_ignore_a_workspace_inherited_runtime_dependency() {
    let manifest = "[dependencies]\npuerto-nucleo = { workspace = true }\n";
    assert!(crate::runtime::version_warnings(manifest, "0.14.0").is_empty());
}

#[test]
fn validate_passes_on_a_new_project() {
    let (dir, output) = new_project("runtime-validate");

    assert!(validate::run_validate(&output).is_ok());

    cleanup(&dir);
}

// ── Phase 12.1: `puerto-web` ──────────────────────────────────────────────

#[test]
fn new_project_depends_on_puerto_web_from_presentation_only() {
    let (dir, output) = new_project("runtime-web-deps");

    let root = read(&output, "Cargo.toml");
    assert!(
        root.contains(&format!("puerto-web = \"{}\"", cli_minor())),
        "{root}"
    );
    let presentation = read(&output, "presentacion/api/Cargo.toml");
    assert!(presentation.contains("puerto-web = { workspace = true }"));
    // The server, `.env` and the subscriber are the runtime's now.
    assert!(!presentation.contains("dotenvy"), "{presentation}");
    assert!(
        !presentation.contains("tracing-subscriber"),
        "{presentation}"
    );
    for member in [
        "contextos/saludo/dominio",
        "contextos/saludo/aplicacion",
        "contextos/saludo/infraestructura",
    ] {
        assert!(!read(&output, &format!("{member}/Cargo.toml")).contains("puerto-web"));
    }

    cleanup(&dir);
}

#[test]
fn new_project_main_hands_the_server_to_puerto_web() {
    let (dir, output) = new_project("runtime-web-main");

    let main = read(&output, "presentacion/api/src/main.rs");
    assert!(main.contains("puerto_web::Config::from_env()?"), "{main}");
    assert!(main.contains("puerto_web::App::new(config)"), "{main}");
    assert!(
        main.contains(".intentar_servir(api::generado::bootstrap::construir_app)"),
        "{main}"
    );
    let lib = read(&output, "presentacion/api/src/lib.rs");
    assert!(lib.contains("mod app;"), "{lib}");
    for gone in [
        "run_with_graceful_shutdown",
        "tracing_subscriber",
        "SERVICE_PORT",
        "mod health;",
    ] {
        assert!(!main.contains(gone), "{gone}: {main}");
    }

    cleanup(&dir);
}

#[test]
fn new_project_ships_no_copy_of_the_http_shell() {
    let (dir, output) = new_project("runtime-web-no-copy");

    assert!(!output.join("presentacion/api/src/health.rs").exists());
    // A REST crate maps its context's errors with a free function: neither `puerto-web`'s body nor
    // the domain's error is its own, so it cannot implement a trait of theirs (ADR-0023 § 8).
    let saludo = format!(
        "{}{}",
        read(&output, "contextos/saludo/rest/src/errores.rs"),
        read(&output, "contextos/saludo/rest/src/respuestas.rs")
    );
    assert!(!saludo.contains("error::RespuestaError"), "{saludo}");
    assert!(saludo.contains("pub fn a_respuesta_error(err: ErrorSaludo)"));
    assert!(!saludo.contains("struct RespuestaError"), "{saludo}");
    assert!(saludo.contains("use puerto_web::RespuestaError;"));

    cleanup(&dir);
}

#[test]
fn bootstrap_builds_the_routes_with_puerto_web_and_hands_them_to_the_app_hook() {
    let (dir, output) = new_project("runtime-web-bootstrap");

    let bootstrap = wiring(&output);
    assert!(
        bootstrap.contains(
            "pub async fn construir_app(config: puerto_web::Config) -> Result<impl Endpoint, String>"
        ),
        "{bootstrap}"
    );
    assert!(
        bootstrap.contains("Ok(crate::app::configurar(puerto_web::rutas("),
        "{bootstrap}"
    );
    assert!(bootstrap.contains("puerto_web::health::siempre_disponible()"));
    for gone in ["Cors", "std::env::var(\"SERVICE_PORT\")", "crate::health"] {
        assert!(!bootstrap.contains(gone), "{gone}: {bootstrap}");
    }

    cleanup(&dir);
}

#[test]
fn db_bootstrap_probes_the_database_through_puerto_web() {
    let dir = temp_dir("runtime_web_db_bootstrap");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("runtime-web-db".into()), true, &dir).unwrap();
    // The readiness check pings the database once an entity is stored in it.
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();

    let bootstrap = wiring(&output);
    assert!(
        bootstrap.contains("puerto_web::health::sondear(move ||"),
        "{bootstrap}"
    );
    assert!(
        bootstrap.contains("puerto_sqlx::ping(&pool)"),
        "{bootstrap}"
    );
    assert!(!bootstrap.contains("always_ready"), "{bootstrap}");

    cleanup(&dir);
}

#[test]
fn new_project_has_a_hand_written_app_hook() {
    let (dir, output) = new_project("runtime-web-app-hook");

    let app = read(&output, "presentacion/api/src/app.rs");
    assert!(
        app.contains("pub fn configurar(rutas: Route) -> impl Endpoint"),
        "{app}"
    );
    assert!(!app.contains("AUTO-GENERATED"), "{app}");

    cleanup(&dir);
}

#[test]
fn app_hook_survives_scaffold_force_and_bootstrap_byte_for_byte() {
    let (dir, output) = new_project("runtime-web-app-survives");
    let hook = output.join("presentacion/api/src/app.rs");
    let custom = "use poem::{Endpoint, EndpointExt, Route, middleware::SetHeader};\n\npub fn configure(routes: Route) -> impl Endpoint {\n    routes.with(SetHeader::new().overriding(\"x-team\", \"pedidos\"))\n}\n";
    fs::write(&hook, custom).unwrap();

    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Force).unwrap();
    crate::generators::bootstrap::run_bootstrap_command(&output, false).unwrap();

    assert_eq!(fs::read_to_string(&hook).unwrap(), custom);

    cleanup(&dir);
}

#[test]
fn scaffold_takes_the_error_body_from_puerto_web() {
    for name in ["runtime_web_crud"] {
        let dir = temp_dir(name);
        cleanup(&dir);
        setup_puerto_stubs(&dir);
        scaffold::run("Producto", &dir, false, &[], &[]).unwrap();

        for (path, import) in [
            (
                "contextos/producto/rest/src/errores.rs",
                "use puerto_web::RespuestaError;",
            ),
            (
                "contextos/producto/rest/src/respuestas.rs",
                "use puerto_web::RespuestaError;",
            ),
        ] {
            let source = read(&dir, path);
            assert!(source.contains(import), "{name}: {path}\n{source}");
            assert!(!source.contains("error::RespuestaError"), "{name}: {path}");
        }

        cleanup(&dir);
    }
}

#[test]
fn snippets_take_the_error_body_from_puerto_web() {
    let snippets = crate::snippets::SNIPPETS_JSON;
    assert!(!snippets.contains("error::RespuestaError"));
    assert!(!snippets.contains("error::{RespuestaError"));
    assert!(snippets.contains("use puerto_web::RespuestaError;"));
}

#[test]
fn every_runtime_crate_is_patched_in_the_compile_matrix() {
    assert_eq!(
        crate::runtime::RUNTIME_CRATES,
        [
            "puerto-nucleo",
            "puerto-web",
            "puerto-sqlx",
            "puerto-eventos",
            "puerto-kafka",
            "puerto-correo",
            "puerto-auth",
            "puerto-ficheros"
        ]
    );
}

// ── Phase 12.2: `puerto-sqlx` ─────────────────────────────────────────────

fn new_db_project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some(name.into()), true, &dir).unwrap();
    (dir, output)
}

#[test]
fn db_project_depends_on_puerto_sqlx_from_infrastructure_only() {
    let (dir, output) = new_db_project("runtime-sqlx-deps");

    let root = read(&output, "Cargo.toml");
    assert!(
        root.contains(&format!("puerto-sqlx = \"{}\"", cli_minor())),
        "{root}"
    );
    // The binary opens the pool and runs the migrations; each context's infrastructure crate
    // names it when it is scaffolded.
    let api = read(&output, "presentacion/api/Cargo.toml");
    assert!(api.contains("puerto-sqlx = { workspace = true }"), "{api}");
    assert!(api.contains("migrador = { workspace = true }"), "{api}");
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    let infrastructure = read(&output, "contextos/producto/infraestructura/Cargo.toml");
    assert!(
        infrastructure.contains("puerto-sqlx = { workspace = true }"),
        "{infrastructure}"
    );
    for member in ["dominio", "aplicacion", "rest"] {
        assert!(
            !read(&output, &format!("contextos/producto/{member}/Cargo.toml"))
                .contains("puerto-sqlx"),
            "{member}"
        );
    }

    cleanup(&dir);
}

#[test]
fn project_without_db_does_not_depend_on_puerto_sqlx() {
    let (dir, output) = new_project("runtime-sqlx-no-db");

    for path in [
        "Cargo.toml",
        "contextos/saludo/infraestructura/Cargo.toml",
        "presentacion/api/Cargo.toml",
    ] {
        assert!(!read(&output, path).contains("puerto-sqlx"), "{path}");
    }

    cleanup(&dir);
}

#[test]
fn migrador_keeps_only_the_project_migrations() {
    let (dir, output) = new_db_project("runtime-sqlx-db-rs");

    let db = read(&output, "migrador/src/lib.rs");
    assert!(
        db.contains(
            "pub static MIGRADOR: sqlx::migrate::Migrator = sqlx::migrate!(\"../migraciones\");"
        ),
        "{db}"
    );
    // `migrate!` does not see a new migration until a `.rs` file changes, without it.
    let build = read(&output, "migrador/build.rs");
    assert!(
        build.contains("cargo:rerun-if-changed=../migraciones"),
        "{build}"
    );
    // The pool, the probe and the error mapping are the runtime's — no code of their own here.
    for gone in ["fn ", "23505", "PgPoolOptions", "ErrorBaseDatos"] {
        assert!(!db.contains(gone), "{gone}: {db}");
    }

    cleanup(&dir);
}

#[test]
fn db_bootstrap_runs_the_project_migrations_through_puerto_sqlx() {
    let (dir, output) = new_db_project("runtime-sqlx-bootstrap");
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();

    let bootstrap = wiring(&output);
    assert!(
        bootstrap.contains("puerto_sqlx::ejecutar_migraciones(&pool, &migrador::MIGRADOR)"),
        "{bootstrap}"
    );
    assert!(
        bootstrap.contains("puerto_sqlx::crear_pool_postgres(&database_url)"),
        "{bootstrap}"
    );

    cleanup(&dir);
}

#[test]
fn compile_matrix_patches_only_the_runtime_crates_a_project_names() {
    let (dir, output) = new_project("runtime-sqlx-patch");
    super::project_checks::patch_runtime_crates(&output);

    let root = read(&output, "Cargo.toml");
    let patch = &root[root.find("[patch.crates-io]").unwrap()..];
    assert!(patch.contains("puerto-nucleo = { path"), "{patch}");
    assert!(patch.contains("puerto-web = { path"), "{patch}");
    // An unused `[patch]` entry is a cargo warning in every build of a project without a database.
    assert!(!patch.contains("puerto-sqlx"), "{patch}");

    cleanup(&dir);
}

// Phase 13.2 (ADR-0018): the outbox tables `puerto nuevo --eventos` writes are the ones
// `puerto-sqlx`'s own tests run against (`MIGRACION_OUTBOX` embeds that file).
#[test]
fn outbox_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/infrastructure/outbox.sql");
    let runtime = include_str!("../../../sqlx/migrations/outbox.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/outbox.sql")"#));
}

// Phase 14.2 (ADR-0020): the sent-mail log the first `generate mail --on` writes is the table
// `puerto-sqlx`'s own tests run against (`MIGRACION_CORREOS_ENVIADOS` embeds that file).
#[test]
fn sent_mails_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/infrastructure/sent_mails.sql");
    let runtime = include_str!("../../../sqlx/migrations/sent_mails.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/sent_mails.sql")"#));
}

// Fase 36.5: the processed-events log the first `generar consumidor --usa` writes is the table
// `puerto-sqlx`'s own tests run against (`MIGRACION_EVENTOS_PROCESADOS` embeds that file).
#[test]
fn processed_events_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/infrastructure/processed_events.sql");
    let runtime = include_str!("../../../sqlx/migrations/processed_events.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/processed_events.sql")"#));
}

// Fase 40 (ADR-0036): the scheduled-runs log the first worker writes is the table `puerto-sqlx`'s
// own tests run against (`MIGRACION_EJECUCIONES_PROGRAMADAS` embeds that file).
#[test]
fn scheduled_runs_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/infrastructure/scheduled.sql");
    let runtime = include_str!("../../../sqlx/migrations/scheduled.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/scheduled.sql")"#));
}

// Phase 16.6 (ADR-0021): `puerto-sqlx`'s `SesionesPostgres` joins the `users` table `puerto nuevo --auth`
// writes, so the two must be one schema (`MIGRACION_USUARIOS` embeds that file).
#[test]
fn users_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/auth/users.sql");
    let runtime = include_str!("../../../sqlx/migrations/users.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/users.sql")"#));
}

// Phase 16.6 (ADR-0021): the credentials and sessions `puerto nuevo --auth local` writes are the
// tables `puerto-sqlx`'s own tests run against (`MIGRACION_AUTH` embeds that file).
#[test]
fn auth_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/auth/local/auth.sql");
    let runtime = include_str!("../../../sqlx/migrations/auth.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/auth.sql")"#));
}

// Fase 41.4 (ADR-0037): the inbox migration `generar notificaciones` writes is the table
// `puerto-sqlx`'s own tests run against (`MIGRACION_NOTIFICACIONES` embeds that file).
#[test]
fn notifications_migration_template_is_exactly_the_one_puerto_sqlx_is_tested_with() {
    let template = include_str!("../templates/infrastructure/notifications.sql");
    let runtime = include_str!("../../../sqlx/migrations/notifications.sql");
    let runtime_lib = include_str!("../../../sqlx/src/lib.rs");

    assert_eq!(template, runtime);
    assert!(runtime_lib.contains(r#"include_str!("../migrations/notifications.sql")"#));
}

/// Fase 44.8: every `generar` rewrote the wiring's manifest whole, so what the user's `casos.rs`
/// needs was gone and `cableado` no longer compiled.
#[test]
fn generators_keep_what_the_user_wrote_in_the_wiring_manifest() {
    let manifest = "presentacion/cableado/Cargo.toml";
    let (dir, output) = new_project("wiring-user-manifest");
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    let mine = "# El almacén de las fotos, para `producto/casos.rs`.\n\
                puerto-ficheros = { workspace = true, features = [\"s3\"] }\n\
                puerto-nucleo.workspace = true\n\
                \n\
                [dev-dependencies]\n\
                tokio = { workspace = true }\n";
    let edited = format!("{}{mine}", read(&output, manifest));
    fs::write(output.join(manifest), &edited).unwrap();

    scaffold::run_use_case("Producto", "publicar_producto", &output).unwrap();
    crate::generators::bootstrap::run_bootstrap_command(&output, false).unwrap();
    assert_eq!(read(&output, manifest), edited);

    // A context with a file also names `puerto-nucleo`, which is there in another form.
    let photo = [puerto_toml::parse_field_arg("foto:fichero").unwrap()];
    scaffold::run_scaffold("Cliente", &output, &photo, OverwritePolicy::Ask).unwrap();
    let after = read(&output, manifest);
    let parsed: toml::Table = after.parse().unwrap();
    assert!(
        parsed["dependencies"].get("infra_cliente").is_some(),
        "{after}"
    );
    for line in mine.lines() {
        assert!(after.contains(line), "{line} is gone:\n{after}");
    }

    cleanup(&dir);
}

/// Fase 44.8: Cargo does not load a workspace where a member names a crate that is not there.
#[test]
fn the_wiring_manifest_drops_only_the_crates_of_a_deleted_context() {
    let manifest = "presentacion/cableado/Cargo.toml";
    let (dir, output) = new_project("wiring-deleted-context");
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    // The mails' context is no entity: a `casos.rs` that sends one names it by hand.
    let mails = output.join("contextos/correo/infraestructura");
    fs::create_dir_all(&mails).unwrap();
    fs::write(mails.join("Cargo.toml"), "[package]\n").unwrap();
    let edited = format!(
        "{}infra_correo = {{ workspace = true }}\n",
        read(&output, manifest)
    );
    fs::write(output.join(manifest), edited).unwrap();

    fs::remove_dir_all(output.join("contextos/producto")).unwrap();
    let mut config = puerto_toml::read(&output).unwrap();
    config.entity.retain(|e| e.name != "Producto");
    puerto_toml::write(&output, &config).unwrap();
    crate::generators::bootstrap::regenerate_bootstrap(&output).unwrap();

    let after = read(&output, manifest);
    assert!(!after.contains("_producto"), "{after}");
    assert!(after.contains("infra_saludo = "), "{after}");
    assert!(after.contains("infra_correo = "), "{after}");

    cleanup(&dir);
}

/// Fase 44.1: every `generar` put the line of Puerto back over the user's and dropped its comment.
#[test]
fn generators_keep_what_the_user_wrote_in_the_root_manifest() {
    let (dir, output) = new_project("runtime-user-manifest");
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    let theirs = "tokio = { version = \"1\", features = [\"rt-multi-thread\", \"macros\"] }\n";
    let mine = "# process: abrimos programas del sistema.\n\
                tokio = { version = \"1.40\", features = [\"full\"] }\n";
    let root = read(&output, "Cargo.toml");
    assert!(root.contains(theirs), "{root}");
    let root = root.replace(theirs, mine);
    fs::write(output.join("Cargo.toml"), &root).unwrap();

    scaffold::run_use_case("Producto", "publicar_producto", &output).unwrap();
    crate::generators::bootstrap::run_bootstrap_command(&output, false).unwrap();
    assert_eq!(read(&output, "Cargo.toml"), root);

    scaffold::run_scaffold("Cliente", &output, &[], OverwritePolicy::Ask).unwrap();
    let after = read(&output, "Cargo.toml");
    assert!(after.contains(mine), "{after}");
    assert!(after.contains("dominio_cliente = "), "{after}");

    cleanup(&dir);
}
