// Phase 13.3 (ADR-0018): `puerto nuevo --db --eventos db` — units of work, `events.rs`, the outbox.
use super::*;

use crate::generators::naming::{crud_events, event_variant, is_crud_entity};
use crate::validation::{validate_event_name, validate_events_transport};

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A fresh `--db --events db` project (no web: nothing here concerns the frontend).
fn events_project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    scaffold::apply_db_to_new_project(&output).unwrap();
    scaffold::apply_events_to_new_project(&output, "db").unwrap();
    scaffold::apply_no_web(&output).unwrap();
    (dir, output)
}

fn scaffold_producto(output: &Path) {
    let fields: Vec<puerto_toml::Field> = ["name:Name:String", "sku:String!", "price:i64"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold("Producto", output, &fields, OverwritePolicy::Ask).unwrap();
}

fn write_manifest(name: &str, manifest: &str) -> PathBuf {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("puerto.toml"), manifest).unwrap();
    dir
}

// ── puerto nuevo ───────────────────────────────────────────────────────────

#[test]
fn new_with_events_but_no_database_is_refused_naming_db() {
    let dir = temp_dir("events_no_db");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    let result = crate::commands::new::new_project(
        Some("no-db-events".into()),
        crate::commands::new::NewOptions {
            events: Some("db".into()),
            ..Default::default()
        },
        Some(dir.clone()),
    );

    let err = result.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("--db"), "{err}");
    assert!(!dir.join("no-db-events").exists(), "nothing is generated");
    cleanup(&dir);
}

#[test]
fn new_with_an_unknown_events_transport_is_refused() {
    let result = crate::commands::new::new_project(
        Some("nats-events".into()),
        crate::commands::new::NewOptions {
            db: true,
            events: Some("nats".into()),
            ..Default::default()
        },
        Some(temp_dir("events_nats")),
    );

    let err = result.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("db, kafka"), "{err}");
}

#[test]
fn events_need_a_database_project() {
    let dir = temp_dir("events_apply_no_db");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("apply-no-db", &dir).unwrap();

    let result = scaffold::apply_events_to_new_project(&output, "db");

    assert!(result.is_err());
    cleanup(&dir);
}

// ── scaffold ─────────────────────────────────────────────────────────────

/// `Producto` without its CRUD writes in puerto.toml: what an entity only its own use cases write is.
fn without_crud_writes(output: &Path) {
    let mut config = puerto_toml::read(output).unwrap();
    let producto = config.entity.iter_mut().find(|e| e.name == "Producto");
    producto.unwrap().use_cases.retain(|uc| {
        !["crear_producto", "actualizar_producto", "borrar_producto"].contains(&uc.as_str())
    });
    puerto_toml::write(output, &config).unwrap();
}

/// 43.2: `generar bootstrap` took the unit of work away from the use case that saved with it, and
/// the project stopped compiling with a valid manifest.
#[test]
fn an_entity_without_crud_writes_keeps_its_unit_of_work_and_its_events() {
    let (dir, output) = events_project("events_no_crud_writes");
    scaffold_producto(&output);
    without_crud_writes(&output);

    scaffold::run_use_case("Producto", "importar_producto", &output).unwrap();
    crate::generators::bootstrap::run_bootstrap_command(&output, false).unwrap();

    let import = read(
        &output,
        "contextos/producto/aplicacion/src/importar_producto.rs",
    );
    assert!(
        import.contains("pub uow_factory: Arc<dyn UnitOfWorkFactoryProducto>,"),
        "{import}"
    );
    let wiring = wiring(&output);
    assert!(
        wiring.contains("pub uow_factory: Arc<dyn UnitOfWorkFactoryProducto>,"),
        "{wiring}"
    );
    assert!(
        wiring.contains(
            "uow_factory: Arc::new(UnitOfWorkFactoryProductoPostgres::new(pool.clone())),"
        ),
        "{wiring}"
    );

    scaffold::run_generate_event("Producto", "producto_importado", &output).unwrap();
    let events = read(&output, "contextos/producto/dominio/src/eventos.rs");
    assert!(events.contains("PRODUCTO_IMPORTADO"), "{events}");
    let declared = crate::generators::worker::declared_events(&puerto_toml::read(&output).unwrap());
    assert!(
        declared
            .iter()
            .any(|e| e.event_type == "producto_importado")
    );
    cleanup(&dir);
}

/// 43.2: who took the unit of work out by hand keeps a project that compiles.
#[test]
fn an_entity_without_crud_writes_nor_unit_of_work_is_wired_without_one() {
    let (dir, output) = events_project("events_no_uow_file");
    scaffold_producto(&output);
    without_crud_writes(&output);
    for path in [
        "contextos/producto/dominio/src/unit_of_work.rs",
        "contextos/producto/infraestructura/src/unit_of_work.rs",
    ] {
        fs::remove_file(output.join(path)).unwrap();
    }

    scaffold::run_use_case("Producto", "importar_producto", &output).unwrap();

    let wiring = wiring(&output);
    assert!(!wiring.contains("UnitOfWorkFactoryProducto"), "{wiring}");
    cleanup(&dir);
}

// ── generate use-case / generate event ──────────────────────────────────

#[test]
fn custom_events_survive_a_forced_rescaffold_and_a_bootstrap() {
    let (dir, output) = events_project("events_survive");
    scaffold_producto(&output);
    scaffold::run_generate_event("Producto", "producto_published", &output).unwrap();

    let fields: Vec<puerto_toml::Field> = ["name:Name:String", "sku:String!", "price:i64"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold("Producto", &output, &fields, OverwritePolicy::Force).unwrap();
    scaffold::run_bootstrap_command(&output, false).unwrap();

    let events = read(&output, "contextos/producto/dominio/src/eventos.rs");
    assert!(events.contains("    Published(SnapshotProducto),"));
    cleanup(&dir);
}

#[test]
fn generate_event_refuses_a_crud_event_a_duplicate_and_a_bad_name() {
    let (dir, output) = events_project("events_refuse");
    scaffold_producto(&output);
    scaffold::run_generate_event("Producto", "producto_published", &output).unwrap();

    for (event, expected) in [
        ("producto_creado", "choca"),
        ("borrado", "choca"),
        ("producto_published", "ya está declarado"),
        ("published", "ya está declarado"),
        ("ProductoPublished", "snake_case"),
    ] {
        let err = scaffold::run_generate_event("Producto", event, &output)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(err.contains(expected), "{event}: {err}");
    }
    let config = puerto_toml::read(&output).unwrap();
    assert_eq!(
        config
            .entity
            .iter()
            .find(|e| e.name == "Producto")
            .unwrap()
            .events
            .len(),
        1
    );
    cleanup(&dir);
}

#[test]
fn generate_event_is_refused_outside_an_events_project() {
    let dir = temp_dir("events_refused_project");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("plain-project", &dir).unwrap();
    scaffold_producto(&output);

    let err = scaffold::run_generate_event("Producto", "producto_published", &output)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();

    assert!(err.contains("--eventos"), "{err}");
    cleanup(&dir);
}

#[test]
fn generate_event_is_refused_for_an_entity_that_is_not_crud() {
    let (dir, output) = events_project("events_refused_simple");

    let err = scaffold::run_generate_event("Saludo", "saludo_waved", &output)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();

    assert!(err.contains("no es una entidad CRUD"), "{err}");
    cleanup(&dir);
}

// ── puerto validar ─────────────────────────────────────────────────────

#[test]
fn validate_rejects_events_without_a_database() {
    let dir = write_manifest(
        "validate_events_no_db",
        "[proyecto]\nnombre = \"shop\"\neventos = \"db\"\n",
    );

    assert!(validate::run_validate(&dir).is_err());
    cleanup(&dir);
}

#[test]
fn validate_rejects_an_unknown_transport() {
    let dir = write_manifest(
        "validate_events_transport",
        "[proyecto]\nnombre = \"shop\"\ndb = true\neventos = \"rabbit\"\n",
    );

    assert!(validate::run_validate(&dir).is_err());
    cleanup(&dir);
}

#[test]
fn validate_accepts_a_database_project_with_events_and_custom_events() {
    let dir = write_manifest(
        "validate_events_ok",
        "[proyecto]\nnombre = \"shop\"\ndb = true\neventos = \"kafka\"\n\n[[entidad]]\nnombre = \"Producto\"\ncasos_de_uso = [\"crear_producto\"]\neventos = [\"producto_published\"]\n",
    );

    assert!(validate::run_validate(&dir).is_ok());
    cleanup(&dir);
}

#[test]
fn validate_rejects_custom_events_that_clash_or_repeat() {
    for (name, events) in [
        ("validate_events_crud", "[\"producto_creado\"]"),
        (
            "validate_events_dup",
            "[\"producto_published\", \"published\"]",
        ),
    ] {
        let dir = write_manifest(
            name,
            &format!(
                "[proyecto]\nnombre = \"shop\"\ndb = true\neventos = \"db\"\n\n[[entidad]]\nnombre = \"Producto\"\ncasos_de_uso = [\"crear_producto\"]\neventos = {events}\n"
            ),
        );
        assert!(validate::run_validate(&dir).is_err(), "{events}");
        cleanup(&dir);
    }
}

#[test]
fn validate_rejects_entity_events_in_a_project_without_events() {
    let dir = write_manifest(
        "validate_events_undeclared",
        "[proyecto]\nnombre = \"shop\"\ndb = true\n\n[[entidad]]\nnombre = \"Producto\"\ncasos_de_uso = [\"crear_producto\"]\neventos = [\"producto_published\"]\n",
    );

    assert!(validate::run_validate(&dir).is_err());
    cleanup(&dir);
}

// ── Pure rules ──────────────────────────────────────────────────────────

#[test]
fn event_variants_drop_the_entity_prefix() {
    assert_eq!(event_variant("producto", "producto_published"), "Published");
    assert_eq!(event_variant("producto", "price_changed"), "PriceChanged");
    assert_eq!(
        event_variant("linea_pedido", "linea_pedido_shipped"),
        "Shipped"
    );
    // A prefix that is the whole name, or a longer word, is not stripped.
    assert_eq!(event_variant("producto", "producto"), "Producto");
    assert_eq!(
        event_variant("producto", "productos_merged"),
        "ProductosMerged"
    );
    assert_eq!(event_variant("producto", "producto_"), "Producto");
}

#[test]
fn crud_events_are_past_tense_and_named_after_the_entity() {
    assert_eq!(
        crud_events("linea_pedido"),
        [
            ("Creado".to_string(), "linea_pedido_creado".to_string()),
            (
                "Actualizado".to_string(),
                "linea_pedido_actualizado".to_string()
            ),
            ("Borrado".to_string(), "linea_pedido_borrado".to_string()),
        ]
    );
}

#[test]
fn an_entity_is_crud_with_its_reads_whatever_writes_it_lacks() {
    let crud: Vec<String> = crate::generators::naming::crud_use_cases("producto");
    assert!(is_crud_entity("producto", &crud));
    // crear, obtener, listar (46.2); crear, obtener.
    assert!(is_crud_entity("producto", &crud[..3]));
    assert!(!is_crud_entity("producto", &crud[..2]));
    assert!(!is_crud_entity("producto", &["obtener_saludo".to_string()]));
}

#[test]
fn event_names_are_checked_against_crud_and_declared_ones() {
    let declared = ["producto_published".to_string()];
    assert_eq!(
        validate_event_name("producto", "producto_archived", &declared),
        Ok(())
    );
    assert_eq!(
        validate_event_name("producto", "price_changed", &[]),
        Ok(())
    );
    for bad in [
        "producto_creado",
        "producto_actualizado",
        "producto_borrado",
        "creado",
        "producto_published",
        "published",
        "Published",
        "1_published",
        "self",
    ] {
        assert!(
            validate_event_name("producto", bad, &declared).is_err(),
            "{bad} should be refused"
        );
    }
}

#[test]
fn only_db_and_kafka_are_transports() {
    assert_eq!(validate_events_transport("db"), Ok(()));
    assert_eq!(validate_events_transport("kafka"), Ok(()));
    assert!(validate_events_transport("nats").is_err());
    assert!(validate_events_transport("").is_err());
}

/// `puerto nuevo --db --eventos db`, demo and web kept: nothing after the events rewrote the
/// template's `bootstrap.rs`, which serves no `/en-vivo` and opens no pool.
#[test]
fn a_new_events_project_is_wired_as_generar_bootstrap_leaves_it() {
    let dir = temp_dir("events_new_wired");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("my-app".into()), true, &dir).unwrap();
    // 48.5: with no events either, whose `recorridos.rs` calls `construir_app_con_pool`.
    for events in [None, Some("db")] {
        if let Some(transport) = events {
            scaffold::apply_events_to_new_project(&output, transport).unwrap();
        }
        let created = wiring(&output);

        crate::generators::bootstrap::regenerate_bootstrap(&output).unwrap();

        assert_eq!(created, wiring(&output), "{events:?}");
    }
    cleanup(&dir);
}
