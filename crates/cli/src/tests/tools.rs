// Fase 53.3 (ADR-0044): `puerto generar herramienta <nombre> --usa <caso>,… [--efecto …]` — the
// block, the tool's file and module, and its line in `bootstrap.rs` with the roles of its use cases.
// What it writes is in the `auth_local` snapshot.
use super::*;
use crate::commands::list;
use crate::commands::new::{NewOptions, new_project};
use crate::puerto_toml::Effect;

const BOOTSTRAP: &str = "presentacion/api/src/generado/bootstrap.rs";

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

fn project(name: &str, auth: Option<&str>) -> (PathBuf, PathBuf) {
    project_with(name, auth, false)
}

fn project_with(name: &str, auth: Option<&str>, web: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            db: true,
            no_web: !web,
            auth: auth.map(str::to_string),
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

/// `Tarea`, whose edit asks for `role`.
fn with_tarea(output: &Path, role: &str, policy: OverwritePolicy) {
    let fields = vec![puerto_toml::parse_field_arg("texto:String").unwrap()];
    let access =
        scaffold::ScaffoldAccess::from_args(&[], &[format!("actualizar_tarea={role}")]).unwrap();
    scaffold::run_scaffold_with_access("Tarea", output, &fields, policy, &access).unwrap();
}

fn tool(output: &Path, name: &str, uses: &[&str], effect: Option<Effect>) -> Result<(), String> {
    scaffold::run_generate_tool(name, &strings(uses), effect, output).map_err(|e| e.to_string())
}

#[test]
fn a_tool_takes_the_careful_effect_of_its_use_cases_unless_told() {
    let (dir, output) = project("herr_efecto", Some("local"));
    with_tarea(&output, "admin", OverwritePolicy::Ask);
    scaffold::run_use_case("Tarea", "completar_tarea", &output).unwrap();

    tool(
        &output,
        "leer_tareas",
        &["listar_tareas", "obtener_tarea"],
        None,
    )
    .unwrap();
    tool(&output, "apuntar", &["listar_tareas", "crear_tarea"], None).unwrap();
    tool(
        &output,
        "descartar",
        &["listar_tareas", "borrar_tarea"],
        None,
    )
    .unwrap();
    // Nobody knows what a use case of the project's does: it counts as a change, unless told.
    tool(&output, "completar", &["completar_tarea"], None).unwrap();
    tool(&output, "repasar", &["completar_tarea"], Some(Effect::Read)).unwrap();
    tool(
        &output,
        "cerrar",
        &["completar_tarea"],
        Some(Effect::Confirm),
    )
    .unwrap();

    let config = puerto_toml::read(&output).unwrap();
    let effects: Vec<(&str, Effect)> = config
        .tool
        .iter()
        .map(|t| (t.name.as_str(), t.effect))
        .collect();
    assert_eq!(
        effects,
        [
            ("leer_tareas", Effect::Read),
            ("apuntar", Effect::Change),
            ("descartar", Effect::Confirm),
            ("completar", Effect::Change),
            ("repasar", Effect::Read),
            ("cerrar", Effect::Confirm),
        ]
    );
    let migrations = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .ends_with("_herramientas.sql")
        })
        .count();
    assert_eq!(migrations, 1, "the first one writes it, and only that one");
    cleanup(&dir);
}

#[test]
fn a_tool_is_refused_before_writing_anything() {
    let (dir, output) = project("herr_rechazos", Some("local"));
    with_tarea(&output, "admin", OverwritePolicy::Ask);
    scaffold::run_use_case_with("Tarea", "purgar_tareas", true, &output).unwrap();
    scaffold::run_generate_transition("Tarea", "cerrar", None, &[], false, false, &output).unwrap();
    // The same use case in two entities: whose roles would it ask for?
    let fields = vec![puerto_toml::parse_field_arg("texto:String").unwrap()];
    scaffold::run_scaffold("Nota", &output, &fields, OverwritePolicy::Ask).unwrap();
    for entity in ["Tarea", "Nota"] {
        scaffold::run_use_case(entity, "ver_muro", &output).unwrap();
    }
    let before = puerto_toml::read(&output).unwrap();

    let cases: [(&str, &[&str], Option<Effect>, &str); 9] = [
        ("LeerTareas", &["listar_tareas"], None, "snake_case"),
        ("fn", &["listar_tareas"], None, "palabra clave"),
        ("argumentos", &["listar_tareas"], None, "`Argumentos`"),
        ("leer", &[], None, "--usa"),
        ("leer", &["listar_facturas"], None, "ningún [[entidad]]"),
        ("purgar", &["purgar_tareas"], None, "interno"),
        ("ver", &["ver_muro"], None, "más de una entidad"),
        (
            "leer",
            &["crear_tarea"],
            Some(Effect::Read),
            "'crear_tarea'",
        ),
        (
            "leer",
            &["cerrar_tarea"],
            Some(Effect::Read),
            "'cerrar_tarea'",
        ),
    ];
    for (name, uses, effect, expected) in cases {
        let error = tool(&output, name, uses, effect).unwrap_err();
        assert!(error.contains(expected), "{name} {uses:?}: {error}");
    }
    assert_eq!(puerto_toml::read(&output).unwrap().tool, before.tool);
    assert!(!output.join("presentacion/api/src/herramientas").exists());

    tool(&output, "leer", &["listar_tareas"], None).unwrap();
    let twice = tool(&output, "leer", &["obtener_tarea"], None).unwrap_err();
    assert!(twice.contains("ya está declarada"), "{twice}");
    cleanup(&dir);
}

/// A personal key belongs to an account of the app: with a provider, or without auth, there is none.
#[test]
fn a_tool_needs_local_accounts() {
    for auth in [None, Some("oidc")] {
        let (dir, output) = project(&format!("herr_{}", auth.unwrap_or("sin")), auth);
        let error = tool(&output, "saludar", &["obtener_saludo"], None).unwrap_err();
        assert!(error.contains("--auth local"), "{auth:?}: {error}");
        cleanup(&dir);
    }
}

/// A tool calls the use case without going through its route, where the role is.
#[test]
fn a_tool_asks_for_the_roles_its_routes_ask_for_now() {
    let (dir, output) = project("herr_roles", Some("local"));
    with_tarea(&output, "admin", OverwritePolicy::Ask);
    tool(
        &output,
        "completar",
        &["listar_tareas", "actualizar_tarea"],
        None,
    )
    .unwrap();
    let line = |role: &str| format!("puerto_mcp::Efecto::Cambiar, &[\"{role}\"]");
    let flat = |src: String| src.split_whitespace().collect::<Vec<_>>().join(" ");
    let bootstrap = flat(read(&output, BOOTSTRAP));
    assert!(bootstrap.contains(&line("admin")), "{bootstrap}");

    with_tarea(&output, "editor", OverwritePolicy::Force);

    let bootstrap = flat(read(&output, BOOTSTRAP));
    assert!(bootstrap.contains(&line("editor")), "{bootstrap}");
    cleanup(&dir);
}

#[test]
fn validate_flags_a_tool_whose_use_case_or_file_is_gone_and_it_is_not_served() {
    let (dir, output) = project("herr_validar", Some("local"));
    with_tarea(&output, "admin", OverwritePolicy::Ask);
    scaffold::run_use_case("Tarea", "completar_tarea", &output).unwrap();
    tool(&output, "completar", &["completar_tarea"], None).unwrap();
    tool(&output, "leer", &["listar_tareas"], None).unwrap();
    crate::generators::format::format_project(&output).unwrap();
    let errors = || validate::report(&output).unwrap().errors.join("\n");
    assert_eq!(errors(), "");

    // It turned internal: it no longer looks at who calls.
    let mut config = puerto_toml::read(&output).unwrap();
    let tarea = config
        .entity
        .iter_mut()
        .find(|e| e.name == "Tarea")
        .unwrap();
    tarea.internal.push("completar_tarea".into());
    puerto_toml::write(&output, &config).unwrap();
    let found = errors();
    assert!(found.contains("herramienta 'completar'"), "{found}");
    assert!(found.contains("interno"), "{found}");

    // It is gone from the manifest, and its role with it: the tool is not served without it.
    let tarea = config
        .entity
        .iter_mut()
        .find(|e| e.name == "Tarea")
        .unwrap();
    tarea.internal.clear();
    tarea.use_cases.retain(|uc| uc != "completar_tarea");
    puerto_toml::write(&output, &config).unwrap();
    let found = errors();
    assert!(found.contains("'completar_tarea'"), "{found}");
    let refused = scaffold::run_bootstrap_command(&output, false).unwrap_err();
    assert!(refused.to_string().contains("'completar'"), "{refused}");
    scaffold::run_bootstrap_command(&output, true).unwrap();
    let bootstrap = read(&output, BOOTSTRAP);
    assert!(!bootstrap.contains("\"completar\""), "{bootstrap}");
    assert!(bootstrap.contains("\"leer\""), "{bootstrap}");

    fs::remove_file(output.join("presentacion/api/src/herramientas/leer.rs")).unwrap();
    let found = errors();
    assert!(found.contains("herramientas/leer.rs"), "{found}");
    cleanup(&dir);
}

#[test]
fn list_shows_the_tools() {
    let (dir, output) = project("herr_listar", Some("local"));
    with_tarea(&output, "admin", OverwritePolicy::Ask);
    tool(
        &output,
        "completar",
        &["listar_tareas", "actualizar_tarea"],
        None,
    )
    .unwrap();

    let report = list::list_report(&puerto_toml::read(&output).unwrap());

    assert!(
        report
            .contains("\nHerramientas:\n  completar (cambiar) ← listar_tareas, actualizar_tarea\n"),
        "{report}"
    );
    cleanup(&dir);
}

/// 53.4: `/perfil/claves` imports the typed client, which a project has from its first screens on: a
/// tool from before must not leave `rutas.tsx` importing what does not compile.
#[test]
fn the_keys_page_comes_with_the_typed_client_and_is_written_once() {
    let (dir, output) = project_with("herr_web", Some("local"), true);
    let page = "web/src/claves/pagina-claves.tsx";
    let routed = || read(&output, "web/src/generado/rutas.tsx").contains("/perfil/claves");

    tool(&output, "saludar", &["obtener_saludo"], None).unwrap();
    assert!(!routed() && !output.join(page).exists());

    with_tarea(&output, "admin", OverwritePolicy::Ask);
    assert!(routed() && read(&output, page).contains("--transport http herr-web "));

    fs::write(output.join(page), "// mía").unwrap();
    tool(&output, "leer", &["listar_tareas"], None).unwrap();
    assert_eq!(read(&output, page), "// mía");
    cleanup(&dir);
}
