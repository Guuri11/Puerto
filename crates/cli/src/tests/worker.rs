// Phase 13.4 (ADR-0018 § 5): the `worker/` crate of an `events` project and
// `puerto generar consumidor`; Phase 13.5: the same worker on the `kafka` transport.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A fresh `--db --events <transport>` project (no web: nothing here concerns the frontend).
fn events_project(name: &str, transport: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    scaffold::apply_db_to_new_project(&output).unwrap();
    scaffold::apply_events_to_new_project(&output, transport).unwrap();
    scaffold::apply_no_web(&output).unwrap();
    (dir, output)
}

/// An events project with a CRUD `Producto` that declares `producto_published`.
fn producto_project(name: &str) -> (PathBuf, PathBuf) {
    producto_project_on(name, "db")
}

fn producto_project_on(name: &str, transport: &str) -> (PathBuf, PathBuf) {
    let (dir, output) = events_project(name, transport);
    let fields: Vec<puerto_toml::Field> = ["name:Name:String", "price:i64"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold("Producto", &output, &fields, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_event("Producto", "producto_published", &output).unwrap();
    (dir, output)
}

fn on(events: &[&str]) -> Vec<String> {
    events.iter().map(|e| e.to_string()).collect()
}

fn error_of(result: Result<(), Box<dyn std::error::Error>>) -> String {
    result.err().map(|e| e.to_string()).unwrap_or_default()
}

// ── puerto generar consumidor ─────────────────────────────────────────────

#[test]
fn generate_consumer_refuses_an_undeclared_event_and_writes_nothing() {
    let (dir, output) = producto_project("consumer_unknown_event");

    let err = error_of(scaffold::run_generate_consumer(
        "notify_new_producto",
        &on(&["producto_creado", "producto_sold"]),
        &output,
    ));

    assert!(err.contains("producto_sold"), "{err}");
    assert!(
        err.contains("producto_published"),
        "names the declared ones: {err}"
    );
    assert!(puerto_toml::read(&output).unwrap().consumer.is_empty());
    assert!(
        !output
            .join("presentacion/worker/src/consumidores/notify_new_producto.rs")
            .exists()
    );
    cleanup(&dir);
}

#[test]
fn generate_consumer_refuses_an_existing_name() {
    let (dir, output) = producto_project("consumer_duplicate");
    scaffold::run_generate_consumer("audit", &on(&["producto_creado"]), &output).unwrap();

    let err = error_of(scaffold::run_generate_consumer(
        "audit",
        &on(&["producto_borrado"]),
        &output,
    ));

    assert!(err.contains("ya está declarad"), "{err}");
    assert_eq!(puerto_toml::read(&output).unwrap().consumer.len(), 1);
    cleanup(&dir);
}

#[test]
fn generate_consumer_never_overwrites_a_handler_on_disk() {
    let (dir, output) = producto_project("consumer_overwrite");
    let path = output.join("presentacion/worker/src/consumidores/audit.rs");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "// mine\n").unwrap();

    let err = error_of(scaffold::run_generate_consumer(
        "audit",
        &on(&["producto_creado"]),
        &output,
    ));

    assert!(err.contains("nunca se sobrescribe"), "{err}");
    assert_eq!(
        read(&output, "presentacion/worker/src/consumidores/audit.rs"),
        "// mine\n"
    );
    assert!(puerto_toml::read(&output).unwrap().consumer.is_empty());
    cleanup(&dir);
}

#[test]
fn generate_consumer_refuses_names_that_would_not_compile() {
    let (dir, output) = producto_project("consumer_bad_names");

    for (name, expected) in [
        ("NotifyNewProducto", "snake_case"),
        ("match", "palabra clave"),
        ("bucles", "ya usa"),
        ("evento_producto", "ya usa"),
        ("snapshot_producto", "ya usa"),
    ] {
        let err = error_of(scaffold::run_generate_consumer(
            name,
            &on(&["producto_creado"]),
            &output,
        ));
        assert!(err.contains(expected), "{name}: {err}");
    }
    assert!(puerto_toml::read(&output).unwrap().consumer.is_empty());
    cleanup(&dir);
}

#[test]
fn generate_consumer_is_refused_outside_an_events_project() {
    let dir = temp_dir("consumer_no_events");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("consumer-no-events", &dir).unwrap();
    scaffold::apply_db_to_new_project(&output).unwrap();

    let err = error_of(scaffold::run_generate_consumer(
        "audit",
        &on(&["saludo_creado"]),
        &output,
    ));

    assert!(err.contains("--eventos"), "{err}");
    cleanup(&dir);
}

#[test]
fn generate_bootstrap_does_not_bring_back_a_removed_worker() {
    let (dir, output) = producto_project("consumer_worker_removed");
    fs::remove_dir_all(output.join("presentacion/worker/src/generado")).unwrap();

    scaffold::run_bootstrap_command(&output, false).unwrap();

    assert!(!output.join("presentacion/worker/src/generado").exists());
    cleanup(&dir);
}

#[test]
fn generate_bootstrap_regenerates_the_registry() {
    let (dir, output) = producto_project("consumer_bootstrap");
    scaffold::run_generate_consumer("audit", &on(&["producto_creado"]), &output).unwrap();
    fs::write(
        output.join("presentacion/worker/src/generado/registro.rs"),
        "// stale\n",
    )
    .unwrap();

    scaffold::run_bootstrap_command(&output, false).unwrap();

    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert!(
        registry.contains(".enrutar(\"audit\", &[PRODUCTO_CREADO])"),
        "{registry}"
    );
    cleanup(&dir);
}

#[test]
fn generate_bootstrap_refuses_when_a_declared_consumer_has_no_handler() {
    let (dir, output) = producto_project("consumer_drift");
    scaffold::run_generate_consumer("audit", &on(&["producto_creado"]), &output).unwrap();
    fs::remove_file(output.join("presentacion/worker/src/consumidores/audit.rs")).unwrap();

    let err = error_of(scaffold::run_bootstrap_command(&output, false));

    assert!(
        err.contains("falta presentacion/worker/src/consumidores/audit.rs"),
        "{err}"
    );
    cleanup(&dir);
}

// ── puerto validar ─────────────────────────────────────────────────────

fn manifest_with_consumer(consumer: &str) -> String {
    format!(
        "[proyecto]\nnombre = \"shop\"\ndb = true\neventos = \"db\"\n\n[[entidad]]\nnombre = \"Producto\"\n\
         casos_de_uso = [\"crear_producto\", \"obtener_producto\", \"listar_productos\", \"actualizar_producto\", \
         \"borrar_producto\"]\ndb = true\neventos = [\"producto_published\"]\n\n{consumer}"
    )
}

fn validate_manifest(name: &str, manifest: &str) -> Result<(), String> {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("puerto.toml"), manifest).unwrap();
    let result = validate::run_validate(&dir).map_err(|e| e.to_string());
    cleanup(&dir);
    result
}

#[test]
fn validate_accepts_a_consumer_of_declared_events() {
    let manifest = manifest_with_consumer(
        "[[consumidor]]\nnombre = \"notify_new_producto\"\neventos = [\"producto_creado\", \"producto_published\"]\n",
    );

    assert_eq!(validate_manifest("validate_consumer_ok", &manifest), Ok(()));
}

#[test]
fn validate_rejects_a_consumer_of_an_undeclared_event() {
    let manifest = manifest_with_consumer(
        "[[consumidor]]\nnombre = \"audit\"\neventos = [\"producto_sold\"]\n",
    );

    let err = validate_manifest("validate_consumer_event", &manifest).unwrap_err();

    assert!(
        err.contains("ninguna entidad declara el evento 'producto_sold'"),
        "{err}"
    );
}

#[test]
fn validate_rejects_bad_duplicate_and_empty_consumers() {
    let manifest = manifest_with_consumer(
        "[[consumidor]]\nnombre = \"Audit\"\neventos = [\"producto_creado\"]\n\n\
         [[consumidor]]\nnombre = \"notify\"\neventos = [\"producto_creado\"]\n\n\
         [[consumidor]]\nnombre = \"notify\"\neventos = []\n",
    );

    let err = validate_manifest("validate_consumer_names", &manifest).unwrap_err();

    assert!(
        err.contains("nombre de consumidor inválido 'Audit'"),
        "{err}"
    );
    assert!(
        err.contains("el consumidor 'notify' está repetido"),
        "{err}"
    );
    assert!(
        err.contains("consumidor 'notify': no se suscribe a ningún evento"),
        "{err}"
    );
}

#[test]
fn validate_rejects_consumers_in_a_project_without_events() {
    let manifest = "[proyecto]\nnombre = \"shop\"\ndb = true\n\n[[consumidor]]\nnombre = \"audit\"\neventos = [\"producto_creado\"]\n";

    let err = validate_manifest("validate_consumer_no_events", manifest).unwrap_err();

    assert!(err.contains("proyecto.eventos no está puesto"), "{err}");
}

#[test]
fn validate_rejects_a_declared_consumer_whose_handler_is_missing() {
    let (dir, output) = producto_project("validate_consumer_drift");
    scaffold::run_generate_consumer("audit", &on(&["producto_creado"]), &output).unwrap();
    fs::remove_file(output.join("presentacion/worker/src/consumidores/audit.rs")).unwrap();

    let err = validate::run_validate(&output)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();

    assert!(
        err.contains("falta presentacion/worker/src/consumidores/audit.rs"),
        "{err}"
    );
    cleanup(&dir);
}

// ── 27.14: what a consumer needs ───────────────────────────────────────────

const CONTROL_STOCK: &str = "presentacion/worker/src/consumidores/control_stock.rs";

/// 43.1: it took the first entity that declares the name, whichever the user meant.
#[test]
fn generate_consumer_refuses_a_use_case_two_entities_declare() {
    let (dir, output) = producto_project("consumer_uses_ambiguous");
    scaffold::run_scaffold("Categoria", &output, &[], OverwritePolicy::Ask).unwrap();
    scaffold::run_use_case("Producto", "ver_muro", &output).unwrap();
    scaffold::run_use_case("Categoria", "ver_muro", &output).unwrap();

    let err = scaffold::run_generate_consumer_with(
        "control_stock",
        &on(&["producto_creado"]),
        &on(&["ver_muro"]),
        &output,
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("'ver_muro'"), "{err}");
    assert!(err.contains("cableado::producto::construir"), "{err}");
    assert!(err.contains("cableado::categoria::construir"), "{err}");
    assert!(!output.join(CONTROL_STOCK).exists());
    cleanup(&dir);
}

/// The migrations of `output` whose name ends with `suffix`.
fn migrations_named(output: &Path, suffix: &str) -> Vec<String> {
    fs::read_dir(output.join("migraciones"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(suffix))
        .collect()
}

#[test]
fn two_consumers_with_use_cases_share_the_processed_events_migration() {
    // The snapshots hide a migration's version: they would not see it twice.
    let (dir, output) = producto_project("consumer_once");
    scaffold::run_use_case_with("Producto", "agotar_producto", true, &output).unwrap();

    scaffold::run_generate_consumer_with(
        "control_stock",
        &on(&["producto_creado", "producto_published"]),
        &on(&["agotar_producto"]),
        &output,
    )
    .unwrap();

    scaffold::run_generate_consumer_with(
        "reponer",
        &on(&["producto_creado"]),
        &on(&["agotar_producto"]),
        &output,
    )
    .unwrap();

    assert_eq!(
        migrations_named(&output, "_eventos_procesados.sql").len(),
        1
    );
    cleanup(&dir);
}

#[test]
fn generate_consumer_refuses_a_use_case_no_entity_declares_and_writes_nothing() {
    let (dir, output) = producto_project("consumer_uses_unknown");
    let manifest = read(&output, "puerto.toml");

    let err = error_of(scaffold::run_generate_consumer_with(
        "control_stock",
        &on(&["producto_creado"]),
        &on(&["obtener_producto", "teletransportar_producto"]),
        &output,
    ));

    assert!(err.contains("teletransportar_producto"), "{err}");
    assert!(!output.join(CONTROL_STOCK).exists());
    assert_eq!(read(&output, "puerto.toml"), manifest);
    cleanup(&dir);
}

#[test]
fn a_consumer_refuses_the_list_of_an_owned_entity_the_system_owns_no_row_of() {
    // 36.2: `listar_<plural>` of an owned entity gives each caller their rows; the system has none.
    let (dir, output) = events_project("consumer_owned_list", "db");
    crate::generators::auth::apply_auth_to_new_project(&output, "oidc").unwrap();
    let fields: Vec<puerto_toml::Field> = ["titular:String", "comprador_id:Uuid"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    let shape = scaffold::EntityShape::default().with_owner(Some("comprador_id".into()));
    scaffold::run_scaffold_with_options(
        "Entrada",
        &output,
        &fields,
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
        &shape,
    )
    .unwrap();
    let manifest = read(&output, "puerto.toml");

    let err = error_of(scaffold::run_generate_consumer_with(
        "contar_entradas",
        &on(&["entrada_creado"]),
        &on(&["listar_entradas"]),
        &output,
    ));

    assert!(
        err.contains("listar_entradas") && err.contains("--interno"),
        "{err}"
    );
    assert_eq!(read(&output, "puerto.toml"), manifest);
    cleanup(&dir);
}

#[test]
fn the_worker_has_a_module_for_what_consumers_share_and_it_is_no_consumer() {
    let (dir, output) = producto_project("consumer_comun");
    let comun = read(&output, "presentacion/worker/src/consumidores/comun.rs");
    assert!(comun.starts_with("//!"), "{comun}");

    let err = error_of(scaffold::run_generate_consumer(
        "comun",
        &on(&["producto_creado"]),
        &output,
    ));
    assert!(err.contains("comun"), "{err}");

    scaffold::run_generate_consumer("notify_new_producto", &on(&["producto_creado"]), &output)
        .unwrap();
    let modules = read(&output, "presentacion/worker/src/consumidores.rs");
    assert!(
        modules.contains("pub mod comun;\npub mod notify_new_producto;\n"),
        "{modules}"
    );
    assert!(validate::run_validate(&output).is_ok());
    cleanup(&dir);
}
