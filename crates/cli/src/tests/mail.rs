// Phase 14.3 (ADR-0020): `puerto generar correo <name> [-- field:Type …]` in every project — the
// domain port, the template implementation, the templates, and the mail setup on the first one.
use super::*;
use crate::commands::{list, validate};

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A fresh project without a database (no web: nothing here concerns the frontend).
fn project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    scaffold::apply_no_web(&output).unwrap();
    (dir, output)
}

fn db_project(name: &str) -> (PathBuf, PathBuf) {
    let (dir, output) = project(name);
    scaffold::apply_db_to_new_project(&output).unwrap();
    (dir, output)
}

fn args(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|f| f.to_string()).collect()
}

fn error_of(result: Result<(), Box<dyn std::error::Error>>) -> String {
    result.err().map(|e| e.to_string()).unwrap_or_default()
}

fn welcome(output: &Path) {
    scaffold::run_generate_mail(
        "welcome",
        &args(&["name:String", "plan:opt:String", "seats:i64"]),
        output,
    )
    .unwrap();
}

// ── The first mail sets the project up ───────────────────────────────────

#[test]
fn second_mail_does_not_repeat_the_setup() {
    let (dir, output) = db_project("mail_setup_once");
    welcome(&output);
    let files = [
        "Cargo.toml",
        "contextos/correo/infraestructura/Cargo.toml",
        "docker-compose.yml",
        ".env",
        ".env.example",
        "Taskfile.yml",
        "contextos/correo/AGENTS.md",
    ];
    let before: Vec<String> = files.iter().map(|f| read(&output, f)).collect();

    scaffold::run_generate_mail("receipt", &[], &output).unwrap();

    let after: Vec<String> = files.iter().map(|f| read(&output, f)).collect();
    assert_eq!(before, after);
    cleanup(&dir);
}

// ── Refusals ─────────────────────────────────────────────────────────────

#[test]
fn generate_mail_refuses_a_mail_already_declared() {
    let (dir, output) = project("mail_duplicate");
    welcome(&output);

    let err = error_of(scaffold::run_generate_mail("welcome", &[], &output));

    assert!(err.contains("ya está declarado"), "{err}");
    cleanup(&dir);
}

#[test]
fn generate_mail_refuses_a_name_that_is_not_snake_case_or_is_a_keyword() {
    let (dir, output) = project("mail_bad_name");

    for name in ["Welcome", "welcome-mail", "1welcome", "match"] {
        let err = error_of(scaffold::run_generate_mail(name, &[], &output));
        assert!(err.contains(name), "{name}: {err}");
    }
    assert!(!output.join("contextos/correo").exists());
    cleanup(&dir);
}

#[test]
fn generate_mail_refuses_fields_a_mail_cannot_carry() {
    let (dir, output) = project("mail_bad_fields");

    for (field, reason) in [
        ("para:String", "para"),
        ("name:Name:String", "objeto valor"),
        ("sku:String!", "único"),
        ("tags:vec:String", "Vec<String>"),
        ("meta:map", "HashMap<String, String>"),
        ("price:u32", "u32"),
    ] {
        let err = error_of(scaffold::run_generate_mail(
            "welcome",
            &args(&[field]),
            &output,
        ));
        assert!(err.contains(reason), "{field}: {err}");
    }
    let err = error_of(scaffold::run_generate_mail(
        "welcome",
        &args(&["name:String", "name:i64"]),
        &output,
    ));
    assert!(err.contains("repetido"), "{err}");
    assert!(!read(&output, "puerto.toml").contains("[[correo]]"));
    cleanup(&dir);
}

#[test]
fn an_entity_named_correo_is_refused_because_mails_own_the_context() {
    let err = crate::validation::validate_entity_name("Correo").unwrap_err();

    assert!(err.contains("correo"), "{err}");
}

// ── validate / list ──────────────────────────────────────────────────────

#[test]
fn validate_reports_a_mail_whose_files_are_missing() {
    let (dir, output) = project("mail_validate_drift");
    welcome(&output);
    fs::remove_file(output.join("contextos/correo/infraestructura/plantillas/welcome/cuerpo.html"))
        .unwrap();
    fs::remove_file(output.join("contextos/correo/dominio/src/welcome.rs")).unwrap();

    let err = error_of(validate::run_validate(&output));

    assert!(
        err.contains("contextos/correo/infraestructura/plantillas/welcome/cuerpo.html"),
        "{err}"
    );
    assert!(
        err.contains("contextos/correo/dominio/src/welcome.rs"),
        "{err}"
    );
    cleanup(&dir);
}

#[test]
fn validate_rejects_invalid_and_duplicate_mail_names() {
    let (dir, output) = project("mail_validate_names");
    let toml = read(&output, "puerto.toml");
    fs::write(
        output.join("puerto.toml"),
        format!("{toml}\n[[correo]]\nnombre = \"Welcome\"\n\n[[correo]]\nnombre = \"Welcome\"\n"),
    )
    .unwrap();

    let err = error_of(validate::run_validate(&output));

    assert!(err.contains("nombre de correo inválido 'Welcome'"), "{err}");
    assert!(err.contains("el correo 'Welcome' está repetido"), "{err}");
    cleanup(&dir);
}

#[test]
fn validate_rejects_a_mail_sent_on_events_in_a_project_without_events() {
    let (dir, output) = project("mail_validate_on");
    welcome(&output);
    let toml = read(&output, "puerto.toml");
    fs::write(
        output.join("puerto.toml"),
        toml.replace(
            "nombre = \"welcome\"\n",
            "nombre = \"welcome\"\ntras = [\"saludo_creado\"]\n",
        ),
    )
    .unwrap();

    let err = error_of(validate::run_validate(&output));

    assert!(err.contains("correo 'welcome'"), "{err}");
    assert!(err.contains("proyecto.eventos no está puesto"), "{err}");
    cleanup(&dir);
}

#[test]
fn validate_rejects_a_consumer_named_like_the_consumer_of_a_mail() {
    let (dir, output) = project("mail_validate_consumer_clash");
    welcome(&output);
    let toml = read(&output, "puerto.toml");
    fs::write(
        output.join("puerto.toml"),
        format!(
            "{}\n[[consumidor]]\nnombre = \"correo_welcome\"\neventos = [\"saludo_creado\"]\n",
            // Only a mail sent on events has a worker consumer.
            toml.replace(
                "nombre = \"welcome\"\n",
                "nombre = \"welcome\"\ntras = [\"saludo_creado\"]\n"
            )
        ),
    )
    .unwrap();

    let err = error_of(validate::run_validate(&output));

    assert!(
        err.contains("el worker lo ejecuta como el consumidor 'correo_welcome'"),
        "{err}"
    );
    cleanup(&dir);
}

#[test]
fn list_shows_the_mails() {
    let (dir, output) = project("mail_list");
    welcome(&output);
    scaffold::run_generate_mail("receipt", &[], &output).unwrap();

    let report = list::list_report(&puerto_toml::read(&output).unwrap());

    assert!(
        report.contains("\nCorreos:\n  welcome\n  receipt\n"),
        "{report}"
    );
    cleanup(&dir);
}

#[test]
fn validate_does_not_take_the_mail_directory_for_an_orphan_entity() {
    let (dir, output) = project("mail_not_orphan");
    welcome(&output);

    let orphans = crate::generators::consistency::orphan_entity_dirs(
        &output,
        &puerto_toml::read(&output).unwrap(),
    );

    assert!(orphans.is_empty(), "{orphans:?}");
    cleanup(&dir);
}

// ── Phase 14.4: `--on <event_type> --to <field>`, sent from the worker ────

/// An `events` project with a CRUD `Cliente` (no web).
fn cliente_project(name: &str, transport: &str) -> (PathBuf, PathBuf) {
    let (dir, output) = db_project(name);
    scaffold::apply_events_to_new_project(&output, transport).unwrap();
    let fields: Vec<puerto_toml::Field> = [
        "name:Name:String",
        "email:String",
        "seats:i64",
        "tags:vec:String",
    ]
    .iter()
    .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
    .collect();
    scaffold::run_scaffold("Cliente", &output, &fields, OverwritePolicy::Ask).unwrap();
    (dir, output)
}

fn on(events: &[&str]) -> Vec<String> {
    events.iter().map(|e| e.to_string()).collect()
}

fn welcome_on_created(output: &Path) {
    scaffold::run_generate_mail_on(
        "welcome",
        &[],
        &on(&["cliente_creado"]),
        Some("email"),
        output,
    )
    .unwrap();
}

#[test]
fn mail_on_an_event_takes_only_fields_its_snapshot_has() {
    let (dir, output) = cliente_project("mail_on_named_fields", "db");

    scaffold::run_generate_mail_on(
        "welcome",
        &args(&["name:String"]),
        &on(&["cliente_creado"]),
        Some("email"),
        &output,
    )
    .unwrap();
    let domain = read(&output, "contextos/correo/dominio/src/welcome.rs");
    assert!(!domain.contains("pub seats:"), "{domain}");

    for (field, reason) in [("nickname:String", "nickname"), ("seats:String", "seats")] {
        let err = error_of(scaffold::run_generate_mail_on(
            "receipt",
            &args(&[field]),
            &on(&["cliente_creado"]),
            Some("email"),
            &output,
        ));
        assert!(err.contains(reason), "{field}: {err}");
        assert!(err.contains("cliente_creado"), "{field}: {err}");
    }
    cleanup(&dir);
}

#[test]
fn two_mails_on_events_share_the_migration_of_the_sent_log() {
    let (dir, output) = cliente_project("mail_on_setup", "db");

    welcome_on_created(&output);
    scaffold::run_generate_mail_on(
        "farewell",
        &[],
        &on(&["cliente_borrado"]),
        Some("email"),
        &output,
    )
    .unwrap();

    let migrations: Vec<String> = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|m| m.ends_with("_correos_enviados.sql"))
        .collect();
    assert_eq!(migrations.len(), 1, "{migrations:?}");
    cleanup(&dir);
}

#[test]
fn mail_on_an_event_is_refused_without_what_it_needs() {
    let (dir, output) = cliente_project("mail_on_refusals", "db");
    let try_mail = |on_events: &[&str], to: Option<&str>| {
        error_of(scaffold::run_generate_mail_on(
            "welcome",
            &[],
            &on(on_events),
            to,
            &output,
        ))
    };

    assert!(try_mail(&["cliente_creado"], None).contains("--para"));
    assert!(try_mail(&[], Some("email")).contains("--tras"));
    assert!(try_mail(&["cliente_archived"], Some("email")).contains("cliente_archived"));
    let not_string = try_mail(&["cliente_creado"], Some("seats"));
    assert!(not_string.contains("seats"), "{not_string}");
    assert!(not_string.contains("String"), "{not_string}");
    assert!(try_mail(&["cliente_creado"], Some("phone")).contains("phone"));
    assert!(!read(&output, "puerto.toml").contains("[[correo]]"));
    cleanup(&dir);
}

#[test]
fn mail_on_an_event_is_refused_in_a_project_without_events() {
    let (dir, output) = project("mail_on_no_events");

    let err = error_of(scaffold::run_generate_mail_on(
        "welcome",
        &[],
        &on(&["saludo_creado"]),
        Some("name"),
        &output,
    ));

    assert!(err.contains("--eventos"), "{err}");
    cleanup(&dir);
}

#[test]
fn mail_and_consumer_names_never_share_a_consumer() {
    let (dir, output) = cliente_project("mail_on_consumer_clash", "db");
    scaffold::run_generate_consumer("correo_welcome", &on(&["cliente_creado"]), &output).unwrap();

    let err = error_of(scaffold::run_generate_mail_on(
        "welcome",
        &[],
        &on(&["cliente_creado"]),
        Some("email"),
        &output,
    ));
    assert!(err.contains("correo_welcome"), "{err}");

    scaffold::run_generate_mail_on(
        "receipt",
        &[],
        &on(&["cliente_creado"]),
        Some("email"),
        &output,
    )
    .unwrap();
    let err = error_of(scaffold::run_generate_consumer(
        "correo_receipt",
        &on(&["cliente_creado"]),
        &output,
    ));
    assert!(err.contains("correo 'receipt'"), "{err}");
    cleanup(&dir);
}

#[test]
fn a_missing_mail_consumer_is_drift_for_validate_and_bootstrap() {
    let (dir, output) = cliente_project("mail_on_drift", "db");
    welcome_on_created(&output);
    fs::remove_file(output.join("presentacion/worker/src/consumidores/correo_welcome.rs")).unwrap();

    let validate = error_of(validate::run_validate(&output));
    let bootstrap = error_of(scaffold::run_bootstrap_command(&output, false));

    assert!(
        validate.contains("presentacion/worker/src/consumidores/correo_welcome.rs"),
        "{validate}"
    );
    assert!(
        bootstrap.contains("presentacion/worker/src/consumidores/correo_welcome.rs"),
        "{bootstrap}"
    );
    cleanup(&dir);
}
