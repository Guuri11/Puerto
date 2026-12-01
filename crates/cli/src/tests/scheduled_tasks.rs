// Fase 40.2 (ADR-0036): `puerto generar tarea-programada <nombre> --cron <expr> [--zona <IANA>]
// [--usa <caso>,…]` — the block, the task's file, its module and its line in the worker's registry,
// and the worker itself in a `--db` project without events.
use super::*;
use crate::commands::{list, validate};

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn error_of(result: Result<(), Box<dyn std::error::Error>>) -> String {
    result.err().map(|e| e.to_string()).unwrap_or_default()
}

/// A fresh `--db` project without web, with events on `transport` or without them.
fn project(name: &str, transport: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    scaffold::apply_db_to_new_project(&output).unwrap();
    if let Some(transport) = transport {
        scaffold::apply_events_to_new_project(&output, transport).unwrap();
    }
    scaffold::apply_no_web(&output).unwrap();
    (dir, output)
}

fn with_producto(output: &Path) {
    let fields = vec![puerto_toml::parse_field_arg("nombre:String").unwrap()];
    scaffold::run_scaffold("Producto", output, &fields, OverwritePolicy::Ask).unwrap();
}

fn uses(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

const TASK_FILE: &str = "presentacion/worker/src/tareas_programadas/recordar_pedidos.rs";

#[test]
fn scheduled_task_writes_its_block_file_module_and_registry_line() {
    let (dir, output) = project("prog_basic", Some("db"));

    scaffold::run_generate_scheduled_task(
        "recordar_pedidos",
        "0 9 * * 1-5",
        Some("Europe/Madrid"),
        &[],
        &output,
    )
    .unwrap();

    let config = puerto_toml::read(&output).unwrap();
    let task = config
        .scheduled
        .iter()
        .find(|t| t.name == "recordar_pedidos")
        .expect("the [[tarea_programada]] block");
    assert_eq!(task.cron, "0 9 * * 1-5");
    assert_eq!(task.zone.as_deref(), Some("Europe/Madrid"));
    let toml = read(&output, "puerto.toml");
    assert!(toml.contains("[[tarea_programada]]"), "{toml}");

    let file = read(&output, TASK_FILE);
    assert!(file.contains("pub struct RecordarPedidos;"), "{file}");
    assert!(
        file.contains("impl TareaProgramada for RecordarPedidos"),
        "{file}"
    );
    assert!(file.contains("`0 9 * * 1-5` (Europe/Madrid)"), "{file}");
    let modules = read(&output, "presentacion/worker/src/tareas_programadas.rs");
    assert!(modules.contains("pub mod recordar_pedidos;"), "{modules}");
    let main = read(&output, "presentacion/worker/src/main.rs");
    assert!(main.contains("mod tareas_programadas;"), "{main}");

    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert!(
        registry.contains("use crate::tareas_programadas::recordar_pedidos::RecordarPedidos;"),
        "{registry}"
    );
    assert!(
        registry.contains("Programacion::new(\"0 9 * * 1-5\", Some(\"Europe/Madrid\"))"),
        "{registry}"
    );
    assert!(
        registry.contains("RecordarPedidos::construir(&pool)"),
        "{registry}"
    );
    assert!(
        registry.contains("EjecucionesProgramadasPostgres::new(pool.clone())"),
        "{registry}"
    );
    // The relay still runs: this is an events project.
    assert!(registry.contains(".relay("), "{registry}");

    let manifest = read(&output, "presentacion/worker/Cargo.toml");
    assert!(
        manifest.contains("chrono = { workspace = true }"),
        "{manifest}"
    );
    let migrations: Vec<String> = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let migration = migrations
        .iter()
        .find(|m| m.ends_with("_ejecuciones_programadas.sql"))
        .unwrap_or_else(|| panic!("no migration in {migrations:?}"));
    let sql = read(&output, &format!("migraciones/{migration}"));
    assert!(
        sql.ends_with(include_str!("../templates/infrastructure/scheduled.sql")),
        "{sql}"
    );
    cleanup(&dir);
}

#[test]
fn scheduled_task_in_utc_keeps_no_zone() {
    let (dir, output) = project("prog_utc", Some("db"));

    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();

    let toml = read(&output, "puerto.toml");
    assert!(!toml.contains("zona"), "{toml}");
    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert!(
        registry.contains("Programacion::new(\"0 7 * * 1\", None)"),
        "{registry}"
    );
    let file = read(
        &output,
        "presentacion/worker/src/tareas_programadas/resumen.rs",
    );
    assert!(file.contains("`0 7 * * 1` (UTC)"), "{file}");
    cleanup(&dir);
}

#[test]
fn scheduled_task_holds_the_use_cases_it_uses_built_from_cableado() {
    let (dir, output) = project("prog_usa", Some("db"));
    with_producto(&output);

    scaffold::run_generate_scheduled_task(
        "recordar_pedidos",
        "0 9 * * *",
        None,
        &uses(&["listar_productos"]),
        &output,
    )
    .unwrap();

    let file = read(&output, TASK_FILE);
    assert!(
        file.contains("pub listar_productos: Arc<dyn ListarProductos>,"),
        "{file}"
    );
    assert!(
        file.contains("let producto = cableado::producto::construir(pool);"),
        "{file}"
    );
    assert!(file.contains("MockListarProductos"), "{file}");
    let manifest = read(&output, "presentacion/worker/Cargo.toml");
    assert!(
        manifest.contains("\ncableado = { workspace = true }"),
        "{manifest}"
    );
    assert!(
        manifest.contains("aplicacion_producto = { workspace = true }"),
        "{manifest}"
    );
    // `--usa` is not kept in the block.
    assert!(!read(&output, "puerto.toml").contains("usa ="));
    cleanup(&dir);
}

#[test]
fn scheduled_task_writes_the_worker_without_relay_in_a_project_without_events() {
    let (dir, output) = project("prog_sin_eventos", None);
    assert!(!output.join("presentacion/worker").exists());

    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();

    for path in [
        "presentacion/worker/Cargo.toml",
        "presentacion/worker/AGENTS.md",
        "presentacion/worker/src/main.rs",
        "presentacion/worker/src/generado.rs",
        "presentacion/worker/src/generado/registro.rs",
        "presentacion/worker/src/tareas_programadas.rs",
        "presentacion/worker/src/tareas_programadas/resumen.rs",
    ] {
        assert!(output.join(path).exists(), "{path} missing");
    }
    assert!(
        !output
            .join("presentacion/worker/src/consumidores.rs")
            .exists()
    );
    let main = read(&output, "presentacion/worker/src/main.rs");
    assert!(!main.contains("mod consumidores;"), "{main}");
    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert!(!registry.contains(".relay("), "{registry}");
    assert!(!registry.contains("puerto_sqlx::eventos"), "{registry}");
    assert!(registry.contains(".tarea_programada("), "{registry}");
    let agents = read(&output, "presentacion/worker/AGENTS.md");
    assert!(!agents.contains("consumidor"), "{agents}");
    assert!(agents.contains("tarea-programada"), "{agents}");

    let root = read(&output, "Cargo.toml");
    assert!(root.contains("puerto-eventos = \""), "{root}");
    let taskfile = read(&output, "Taskfile.yml");
    assert!(taskfile.contains("\n  worker:\n"), "{taskfile}");
    assert!(taskfile.contains("programadas:ejecuciones:"), "{taskfile}");
    assert!(!taskfile.contains("eventos:descartados"), "{taskfile}");
    assert!(read(&output, ".env").contains("WORKER_PORT=8081"));
    assert!(puerto_toml::read(&output).unwrap().project.events.is_none());
    cleanup(&dir);
}

#[test]
fn scheduled_task_is_wired_on_the_kafka_transport_too() {
    let (dir, output) = project("prog_kafka", Some("kafka"));

    scaffold::run_generate_scheduled_task(
        "resumen",
        "0 7 * * 1",
        Some("Europe/Madrid"),
        &[],
        &output,
    )
    .unwrap();

    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert!(registry.contains("PublicadorKafka"), "{registry}");
    assert!(
        registry.contains("Programacion::new(\"0 7 * * 1\", Some(\"Europe/Madrid\"))"),
        "{registry}"
    );
    assert!(registry.contains("Resumen::construir(&pool)"), "{registry}");
    cleanup(&dir);
}

#[test]
fn second_scheduled_task_shares_the_runs_log_and_the_migration() {
    let (dir, output) = project("prog_dos", Some("db"));

    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();
    scaffold::run_generate_scheduled_task("avisar", "*/5 * * * *", None, &[], &output).unwrap();

    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert_eq!(
        registry
            .matches("EjecucionesProgramadasPostgres::new")
            .count(),
        1,
        "{registry}"
    );
    assert!(registry.contains("ejecuciones.clone()"), "{registry}");
    let migrations = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .ends_with("_ejecuciones_programadas.sql")
        })
        .count();
    assert_eq!(migrations, 1);
    let modules = read(&output, "presentacion/worker/src/tareas_programadas.rs");
    assert!(
        modules.ends_with("pub mod avisar;\npub mod limpiar_registros;\npub mod resumen;\n"),
        "{modules}"
    );
    cleanup(&dir);
}

#[test]
fn scheduled_task_is_refused_without_a_database() {
    let dir = temp_dir("prog_sin_db");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("prog_sin_db", &dir).unwrap();

    let error = error_of(scaffold::run_generate_scheduled_task(
        "resumen",
        "0 7 * * 1",
        None,
        &[],
        &output,
    ));

    assert!(error.contains("--db"), "{error}");
    assert!(!output.join("presentacion/worker").exists());
    cleanup(&dir);
}

/// `(name, --cron, --zona, --usa, what the error says)`.
type Refusal<'a> = (&'a str, &'a str, Option<&'a str>, &'a [&'a str], &'a str);

#[test]
fn scheduled_task_refuses_a_bad_name_cron_zone_or_use_case() {
    let (dir, output) = project("prog_rechazos", Some("db"));
    let cases: [Refusal; 6] = [
        ("Resumen", "0 7 * * 1", None, &[], "snake_case"),
        ("resumen", "0 0 7 * * 1", None, &[], "5 campos"),
        ("resumen", "cada lunes", None, &[], "5 campos"),
        ("resumen", "0 7 * * 1", Some("Europa/Madrid"), &[], "IANA"),
        (
            "resumen",
            "0 7 * * 1",
            None,
            &["listar_facturas"],
            "listar_facturas",
        ),
        ("fn", "0 7 * * 1", None, &[], "palabra clave"),
    ];
    for (name, cron, zone, used, expected) in cases {
        let error = error_of(scaffold::run_generate_scheduled_task(
            name,
            cron,
            zone,
            &uses(used),
            &output,
        ));
        assert!(error.contains(expected), "{name} {cron}: {error}");
    }
    let config = puerto_toml::read(&output).unwrap();
    assert!(!config.scheduled.iter().any(|t| t.name == "resumen"));
    assert!(
        !output
            .join("presentacion/worker/src/tareas_programadas/resumen.rs")
            .exists()
    );

    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();
    let twice = error_of(scaffold::run_generate_scheduled_task(
        "resumen",
        "0 8 * * 1",
        None,
        &[],
        &output,
    ));
    assert!(twice.contains("ya está declarada"), "{twice}");
    cleanup(&dir);
}

#[test]
fn scheduled_task_and_consumer_cannot_share_a_name() {
    let (dir, output) = project("prog_choque", Some("db"));
    with_producto(&output);
    scaffold::run_generate_consumer_with("avisar", &["producto_creado".to_string()], &[], &output)
        .unwrap();
    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();

    let task = error_of(scaffold::run_generate_scheduled_task(
        "avisar",
        "0 7 * * 1",
        None,
        &[],
        &output,
    ));
    let consumer = error_of(scaffold::run_generate_consumer_with(
        "resumen",
        &["producto_creado".to_string()],
        &[],
        &output,
    ));

    assert!(task.contains("consumidor"), "{task}");
    assert!(consumer.contains("tarea programada"), "{consumer}");
    cleanup(&dir);
}

#[test]
fn validate_flags_a_broken_cron_an_unknown_zone_and_a_missing_file() {
    let (dir, output) = project("prog_validar", Some("db"));
    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();
    assert!(validate::report(&output).unwrap().valid);

    let toml = read(&output, "puerto.toml").replace(
        "cron = \"0 7 * * 1\"",
        "cron = \"0 7 * * 1 *\"\nzona = \"Marte/Olimpo\"",
    );
    fs::write(output.join("puerto.toml"), toml).unwrap();
    fs::remove_file(output.join("presentacion/worker/src/tareas_programadas/resumen.rs")).unwrap();
    let report = validate::report(&output).unwrap();

    let errors = report.errors.join("\n");
    assert!(!report.valid);
    assert!(errors.contains("tarea programada 'resumen'"), "{errors}");
    assert!(errors.contains("5 campos"), "{errors}");
    assert!(errors.contains("Marte/Olimpo"), "{errors}");
    assert!(errors.contains("tareas_programadas/resumen.rs"), "{errors}");
    cleanup(&dir);
}

#[test]
fn list_shows_the_scheduled_tasks() {
    let (dir, output) = project("prog_listar", Some("db"));
    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();
    scaffold::run_generate_scheduled_task(
        "avisar",
        "0 9 * * *",
        Some("Europe/Madrid"),
        &[],
        &output,
    )
    .unwrap();

    let report = list::list_report(&puerto_toml::read(&output).unwrap());

    assert!(
        report.contains(
            "\nTareas programadas:\n  limpiar_registros  0 3 * * * (UTC)\n  resumen  0 7 * * 1 (UTC)\n  avisar  0 9 * * * (Europe/Madrid)\n"
        ),
        "{report}"
    );
    cleanup(&dir);
}

// ── 40.3: `limpiar_registros`, the task every worker is born with ─────────────

const CLEANUP_FILE: &str = "presentacion/worker/src/tareas_programadas/limpiar_registros.rs";

#[test]
fn new_with_events_is_born_with_limpiar_registros() {
    let (dir, output) = project("prog_limpiar_nuevo", Some("db"));

    let config = puerto_toml::read(&output).unwrap();
    let limpiar = config
        .scheduled
        .iter()
        .find(|t| t.name == "limpiar_registros")
        .expect("the [[tarea_programada]] limpiar_registros");
    assert_eq!(limpiar.cron, "0 3 * * *");
    assert_eq!(limpiar.zone, None);
    let file = read(&output, CLEANUP_FILE);
    assert!(
        file.contains("puerto_sqlx::limpiar_registros(&self.pool, programada_para - RETENCION)"),
        "{file}"
    );
    assert!(file.contains("TimeDelta::days(30)"), "{file}");
    assert!(
        file.contains("#[sqlx::test(migrator = \"migrador::MIGRADOR\")]"),
        "{file}"
    );
    let registry = read(&output, "presentacion/worker/src/generado/registro.rs");
    assert!(
        registry.contains("LimpiarRegistros::construir(&pool)"),
        "{registry}"
    );
    assert!(
        read(&output, "Taskfile.yml").contains("programadas:ejecuciones:"),
        "the runs log is there from the start"
    );
    cleanup(&dir);
}

#[test]
fn first_scheduled_task_without_events_brings_limpiar_registros_too() {
    let (dir, output) = project("prog_limpiar_primera", None);

    scaffold::run_generate_scheduled_task("resumen", "0 7 * * 1", None, &[], &output).unwrap();
    scaffold::run_generate_scheduled_task("avisar", "0 8 * * 1", None, &[], &output).unwrap();

    let names: Vec<String> = puerto_toml::read(&output)
        .unwrap()
        .scheduled
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["resumen", "limpiar_registros", "avisar"]);
    assert!(output.join(CLEANUP_FILE).exists());
    cleanup(&dir);
}

#[test]
fn generating_limpiar_registros_writes_its_cleanup_at_the_given_time() {
    // How a project from before Fase 40, or a `--auth local` one without a worker, gets it.
    let (dir, output) = project("prog_limpiar_a_mano", None);

    let with_uses = error_of(scaffold::run_generate_scheduled_task(
        "limpiar_registros",
        "0 4 * * *",
        None,
        &uses(&["listar_productos"]),
        &output,
    ));
    scaffold::run_generate_scheduled_task("limpiar_registros", "0 4 * * *", None, &[], &output)
        .unwrap();

    assert!(with_uses.contains("--usa"), "{with_uses}");
    let config = puerto_toml::read(&output).unwrap();
    assert_eq!(config.scheduled.len(), 1);
    assert_eq!(config.scheduled[0].cron, "0 4 * * *");
    let file = read(&output, CLEANUP_FILE);
    assert!(file.contains("puerto_sqlx::limpiar_registros"), "{file}");
    assert!(file.contains("`0 4 * * *` (UTC)"), "{file}");
    cleanup(&dir);
}
