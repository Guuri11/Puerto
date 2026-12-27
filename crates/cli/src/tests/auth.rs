use super::*;
use crate::commands::new::{NewOptions, new_project};

// ── Phase 16.4: `puerto nuevo --auth oidc` ─────────────────────────────────────

fn new_auth_project(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            auth: Some("oidc".into()),
            ..options
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

fn new_auth_project_without_auth(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

fn read(output: &Path, file: &str) -> String {
    fs::read_to_string(output.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

#[test]
fn new_with_auth_records_the_mode_and_keeps_the_demo_public() {
    let (dir, output) = new_auth_project(
        "auth_new_manifest",
        NewOptions {
            no_db: true,
            ..Default::default()
        },
    );

    let config = puerto_toml::read(&output).unwrap();
    assert_eq!(config.project.auth.as_deref(), Some("oidc"));
    let saludo = config.entity.iter().find(|e| e.name == "Saludo").unwrap();
    assert_eq!(saludo.public, vec!["obtener_saludo"]);
    // What it wrote passes its own checks: the demo's handler takes no BearerAuth, and `user`
    // is not an orphan entity.
    assert!(validate::run_validate(&output).is_ok());
    cleanup(&dir);
}

#[test]
fn new_with_auth_without_the_demo_still_declares_the_user_and_me() {
    // Regression: the demo strip rewrote the three `lib.rs`/`api.rs` files after auth had
    // declared its modules in them, and the project did not compile (E0432, E0433).
    let (dir, output) = new_auth_project(
        "auth_new_no_demo",
        NewOptions {
            no_db: true,
            no_web: true,
            no_demo: true,
            ..Default::default()
        },
    );

    let root = read(&output, "Cargo.toml");
    assert!(
        root.contains("\"contextos/*/*\""),
        "the usuario context is a member:\n{root}"
    );
    assert!(root.contains("dominio_usuario = { path"), "{root}");
    assert!(!root.contains("saludo"), "{root}");
    let infrastructure = read(&output, "contextos/usuario/infraestructura/src/lib.rs");
    assert!(
        infrastructure.contains("pub mod aprovisionamiento;"),
        "{infrastructure}"
    );
    let api = read(&output, "presentacion/api/Cargo.toml");
    assert!(api.contains("rest_usuario = { workspace = true }"), "{api}");
    assert!(!api.contains("saludo"), "{api}");
    cleanup(&dir);
}

#[test]
fn new_without_auth_writes_none_of_it() {
    let (dir, output) = new_auth_project_without_auth("auth_none");

    assert!(!output.join("contextos/usuario").exists());
    assert!(!output.join("contextos/usuario/rest").exists());
    assert!(!read(&output, "AGENTS.md").contains("## Auth"));
    assert!(!read(&output, "Cargo.toml").contains("puerto-auth"));
    cleanup(&dir);
}

// ── Phase 16.4: `scaffold` in an auth project ────────────────────────────────

fn access(public: &[&str], roles: &[&str]) -> scaffold::ScaffoldAccess {
    let strings = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    scaffold::ScaffoldAccess::from_args(&strings(public), &strings(roles)).unwrap()
}

fn scaffold_producto(output: &Path, access: &scaffold::ScaffoldAccess) -> Result<(), String> {
    scaffold::run_scaffold_with_access(
        "Producto",
        output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Force,
        access,
    )
    .map_err(|e| e.to_string())
}

fn auth_project(name: &str) -> (PathBuf, PathBuf) {
    new_auth_project(
        name,
        NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        },
    )
}

#[test]
fn rescaffold_without_flags_keeps_what_the_manifest_says() {
    let (dir, output) = auth_project("auth_scaffold_keep");
    scaffold_producto(
        &output,
        &access(&["listar_productos"], &["crear_producto=admin"]),
    )
    .unwrap();

    scaffold_producto(&output, &scaffold::ScaffoldAccess::default()).unwrap();

    let producto = puerto_toml::read(&output)
        .unwrap()
        .entity
        .into_iter()
        .find(|e| e.name == "Producto")
        .unwrap();
    assert_eq!(producto.public, vec!["listar_productos"]);
    assert!(
        read(&output, "contextos/producto/rest/src/rutas.rs")
            .contains("#[requiere_rol(\"admin\")]")
    );
    cleanup(&dir);
}

#[test]
fn scaffold_refuses_access_naming_another_use_case_before_writing() {
    let (dir, output) = auth_project("auth_scaffold_refuse");

    let result = scaffold_producto(&output, &access(&["listar_producto"], &[]));

    assert!(
        result
            .unwrap_err()
            .contains("'listar_producto' no es uno de")
    );
    assert!(!output.join("contextos/producto").exists());
    cleanup(&dir);
}

#[test]
fn scaffold_refuses_a_role_on_a_public_route() {
    let (dir, output) = auth_project("auth_scaffold_both");

    let result = scaffold_producto(
        &output,
        &access(&["listar_productos"], &["listar_productos=admin"]),
    );

    assert!(
        result
            .unwrap_err()
            .contains("es público y a la vez exige un rol")
    );
    cleanup(&dir);
}

#[test]
fn scaffold_refuses_the_user_entity_in_an_auth_project() {
    let (dir, output) = auth_project("auth_scaffold_user");

    let result = scaffold::run_scaffold_with_access(
        "Usuario",
        &output,
        &[],
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
    );

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("un proyecto con auth ya usa")
    );
    cleanup(&dir);
}

/// It rewrote the domain crate of the accounts without asking.
#[test]
fn generate_domain_refuses_the_user_entity_in_an_auth_project() {
    let (dir, output) = auth_project("auth_domain_user");
    let before = crate::tree::snapshot(&output).unwrap();

    let error = scaffold::run_generate_domain("Usuario", &output, &[])
        .unwrap_err()
        .to_string();

    assert!(error.contains("un proyecto con auth ya usa"), "{error}");
    assert!(crate::tree::snapshot(&output).unwrap() == before);
    cleanup(&dir);
}

#[test]
fn scaffold_refuses_access_flags_outside_an_auth_project() {
    let (dir, output) = new_auth_project_without_auth("auth_scaffold_noauth");

    let result = scaffold_producto(&output, &access(&["listar_productos"], &[]));

    assert!(
        result
            .unwrap_err()
            .contains("necesitan un proyecto con auth")
    );
    cleanup(&dir);
}

#[test]
fn role_args_need_a_use_case_and_a_role() {
    let result = scaffold::ScaffoldAccess::from_args(&[], &["admin".into()]);
    assert!(
        result
            .unwrap_err()
            .contains("El formato es <caso_de_uso>=<rol>")
    );
}

// ── Phase 16.5: the frontend, OIDC ───────────────────────────────────────────

fn auth_web_project(name: &str) -> (PathBuf, PathBuf) {
    new_auth_project(
        name,
        NewOptions {
            no_db: true,
            ..Default::default()
        },
    )
}

#[test]
fn new_with_auth_and_no_web_writes_nothing_for_the_frontend() {
    let (dir, output) = auth_project("auth_no_web");

    assert!(!output.join("web").exists());
    assert!(!read(&output, "AGENTS.md").contains(crate::generators::auth::AGENTS_AUTH_WEB_SECTION));
    cleanup(&dir);
}

fn scaffold_web_producto(output: &Path, access: &scaffold::ScaffoldAccess) {
    scaffold::run_scaffold_with_access(
        "Producto",
        output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Force,
        access,
    )
    .unwrap();
}

#[test]
fn the_panel_asks_for_a_session_only_when_a_list_it_counts_does() {
    // The panel counts every list: a protected one answers 401, which signs in anyway.
    let (dir, output) = auth_web_project("auth_web_panel");
    let panel = "<Route path=\"/\">\n        <PaginaPanel entradas={entradas} />";
    let guarded_panel =
        "<Route path=\"/\">\n        <RequiereAuth>\n          <PaginaPanel entradas={entradas} />";

    scaffold_web_producto(&output, &access(&["listar_productos"], &[]));
    let routes = read(&output, "web/src/generado/rutas.tsx");
    assert!(routes.contains(panel), "{routes}");

    // A re-scaffold keeps the block's public use cases: a second entity, every list protected.
    scaffold::run_scaffold_with_access(
        "Categoria",
        &output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Force,
        &access(&[], &[]),
    )
    .unwrap();
    let routes = read(&output, "web/src/generado/rutas.tsx");
    assert!(routes.contains(guarded_panel), "{routes}");
    cleanup(&dir);
}

#[test]
fn bootstrap_drops_the_menu_tests_when_no_list_needs_a_role() {
    let (dir, output) = auth_web_project("auth_web_menu_roles");
    scaffold_web_producto(&output, &access(&[], &["listar_productos=admin"]));
    assert!(output.join("web/src/generado/rutas.test.tsx").exists());

    // The list's role taken out of puerto.toml.
    let manifest = read(&output, "puerto.toml");
    let without_roles: String = manifest
        .lines()
        .filter(|line| !line.starts_with("listar_productos = "))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(manifest, without_roles, "{manifest}");
    fs::write(output.join("puerto.toml"), without_roles).unwrap();
    scaffold::run_bootstrap_command(&output, false).unwrap();
    assert!(!output.join("web/src/generado/rutas.test.tsx").exists());
    cleanup(&dir);
}

#[test]
fn creating_without_the_role_to_see_it_nor_its_list_goes_to_the_panel() {
    // 27.8: in Aforo, a buyer without admin landed on `auth.prohibido` with the purchase saved.
    let (dir, output) = auth_web_project("auth_web_after_create");
    let form = "web/src/contextos/producto/contenedores/formulario-producto.tsx";
    let form_test = "web/src/contextos/producto/contenedores/formulario-producto.test.tsx";

    scaffold_web_producto(
        &output,
        &access(&[], &["obtener_producto=admin", "listar_productos=admin"]),
    );
    let container = read(&output, form);
    assert!(
        container.contains("navegar(\"/?guardado\");"),
        "{container}"
    );
    assert!(
        read(&output, form_test)
            .contains("debería ir al panel tras crear cuando no puede ver lo creado"),
        "the panel test"
    );
    let routes = read(&output, "web/src/generado/rutas.tsx");
    assert!(
        routes.contains("<div role=\"status\" className=\"alert alert-success mb-6\">"),
        "{routes}"
    );
    assert!(routes.contains("Guardado"), "{routes}");
    cleanup(&dir);
}

// ── Phase 16.6: `puerto nuevo --auth local` ────────────────────────────────────

fn new_local_project(name: &str, options: NewOptions) -> Result<(PathBuf, PathBuf), String> {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            auth: Some("local".into()),
            ..options
        },
        Some(dir.clone()),
    )
    .map(|output| (dir.clone(), output))
    .map_err(|e| {
        assert!(
            !dir.join(name.replace('_', "-")).exists(),
            "nothing is written when refused"
        );
        cleanup(&dir);
        e.to_string()
    })
}

fn local_project(name: &str) -> (PathBuf, PathBuf) {
    new_local_project(
        name,
        NewOptions {
            db: true,
            no_web: true,
            ..Default::default()
        },
    )
    .unwrap()
}

/// The file name of the migration that ends with `suffix`.
fn migration_ending(output: &Path, suffix: &str) -> String {
    let dir = output.join("migraciones");
    fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .find(|m| m.ends_with(suffix))
        .unwrap_or_else(|| panic!("no *{suffix} in {}", dir.display()))
}

#[test]
fn the_users_migration_runs_before_the_one_that_references_it() {
    // The snapshots hide a migration's version, so they cannot see the order.
    let (dir, output) = local_project("auth_local_files");

    let users = migration_ending(&output, "_crear_tabla_usuarios.sql");
    let auth = migration_ending(&output, "_crear_tablas_auth.sql");
    assert!(users < auth, "{users} runs before {auth}");
    cleanup(&dir);
}

#[test]
fn new_refuses_local_auth_without_a_database() {
    let err = new_local_project(
        "auth_local_no_db",
        NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        },
    )
    .unwrap_err();

    assert!(err.contains("--db"), "{err}");
}

// ── Fase 39: el ciclo de la cuenta local ───────────────────────────────────────

/// The use cases Fase 39 adds to a local project.
const ACCOUNT_CYCLE: [&str; 6] = [
    "solicitar_restablecimiento",
    "restablecer_contrasena",
    "cambiar_contrasena",
    "enviar_verificacion",
    "verificar_email",
    "actualizar_perfil",
];

#[test]
fn the_perfil_block_keeps_the_account_settings_of_a_local_project() {
    let (dir, output) = new_local_project(
        "auth_local_perfil_banda",
        NewOptions {
            db: true,
            ..Default::default()
        },
    )
    .unwrap();

    crate::generators::blocks::run_install("perfil/banda", &output, OverwritePolicy::Force)
        .unwrap();

    let perfil = read(&output, "web/src/paginas/perfil.tsx");
    assert!(perfil.contains("<AjustesCuenta />"), "{perfil}");
    cleanup(&dir);
}

#[test]
fn bootstrap_wires_the_account_cycle_only_when_the_project_has_it() {
    let (dir, output) = local_project("auth_local_before_cycle");
    // A local project of 0.33 has none of the account cycle's use cases.
    for use_case in ACCOUNT_CYCLE {
        fs::remove_file(output.join(format!("contextos/usuario/aplicacion/src/{use_case}.rs")))
            .unwrap();
    }

    crate::generators::bootstrap::regenerate_bootstrap(&output).unwrap();

    let bootstrap = read(&output, "presentacion/api/src/generado/bootstrap.rs");
    for absent in [
        "SolicitarRestablecimientoImpl",
        "ActualizarPerfilImpl",
        "TokensPostgres",
        "APP_URL",
        "puerto_correo",
        "verificacion",
    ] {
        assert!(!bootstrap.contains(absent), "{absent}: {bootstrap}");
    }
    assert!(bootstrap.contains("RegistrarUsuarioImpl"), "{bootstrap}");
    cleanup(&dir);
}

/// 46.1: upgrading the CLI must not break the wiring of a project whose `login.rs` is from before.
#[test]
fn bootstrap_wires_the_login_attempts_only_when_the_login_counts_them() {
    let (dir, output) = local_project("auth_local_before_attempts");
    let login = output.join("contextos/usuario/aplicacion/src/login.rs");
    let bootstrap = "presentacion/api/src/generado/bootstrap.rs";
    assert!(read(&output, bootstrap).contains("intentos: "));
    let before = fs::read_to_string(&login)
        .unwrap()
        .replace("AlmacenIntentos", "");
    fs::write(&login, before).unwrap();

    crate::generators::bootstrap::regenerate_bootstrap(&output).unwrap();

    let wired = read(&output, bootstrap);
    assert!(!wired.to_lowercase().contains("intentos"), "{wired}");
    cleanup(&dir);
}

/// 46.1: the migration the 0.35 guide and `ciclo-cuenta` give an older project creates the table a
/// new one is born with.
#[test]
fn the_login_attempts_migration_creates_the_table_of_a_new_project() {
    let older = include_str!("../templates/auth/local/intentos_login.sql");
    let table = &older[older.find("CREATE TABLE").unwrap()..];

    assert!(include_str!("../templates/auth/local/auth.sql").ends_with(table));
}

// ── Phase 44.5: an entity whose table is already Puerto's ──────────────────────

#[test]
fn an_entity_named_after_a_table_of_puerto_is_refused_before_writing() {
    let (dir, output) = local_project("own_table_refused");
    let before = crate::tree::snapshot(&output).unwrap();

    let scaffolded = scaffold::run_scaffold("Sesion", &output, &[], OverwritePolicy::Force);
    let domain = scaffold::run_generate_domain("Sesion", &output, &[]);

    for result in [scaffolded, domain] {
        let error = result.unwrap_err().to_string();
        assert!(error.contains("'sesiones'"), "{error}");
        assert!(error.contains("la auth local"), "{error}");
    }
    assert!(crate::tree::snapshot(&output).unwrap() == before);
    cleanup(&dir);
}

/// A project from before the rule that never uses the inbox works: upgrading must not break it.
#[test]
fn an_entity_already_named_after_a_table_of_puerto_is_only_warned_about() {
    let (dir, output) = local_project("own_table_kept");
    puerto_toml::add_entity(&output, "Notificacion", vec![], true, vec![]).unwrap();

    scaffold::run_scaffold("Notificacion", &output, &[], OverwritePolicy::Force).unwrap();
    let report = crate::commands::validate::report(&output).unwrap();

    assert!(report.valid, "{:?}", report.errors);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("'notificaciones'")),
        "{:?}",
        report.warnings
    );
    cleanup(&dir);
}
