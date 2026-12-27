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
