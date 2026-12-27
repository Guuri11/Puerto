use super::*;

// ── puerto generar scaffold ──────────────────────────────────────────────

#[test]
fn scaffold_normalizes_lowercase_input() {
    let dir = temp_dir("scaffold_lowercase");
    cleanup(&dir);
    setup_puerto_stubs(&dir);
    scaffold::run("producto", &dir, false, &[], &[]).unwrap();

    assert!(
        dir.join("contextos/producto/dominio/src/modelo.rs")
            .exists()
    );
    assert!(
        dir.join("contextos/producto/aplicacion/src/crear_producto.rs")
            .exists()
    );

    cleanup(&dir);
}

/// The workspace skeleton the generators patch: the root `Cargo.toml` (members and
/// `[workspace.dependencies]`), `nucleo/`, the `api` binary's manifest — and a `puerto.toml` with
/// `project`.
pub(super) fn setup_workspace_stubs(base: &Path, project: &str) {
    fs::create_dir_all(base.join("nucleo/src")).unwrap();
    fs::write(
        base.join("Cargo.toml"),
        "[workspace]\nmembers = [\"nucleo\", \"contextos/*/*\", \"presentacion/*\"]\nresolver = \"3\"\n\n[workspace.dependencies]\npuerto-nucleo = \"0.20\"\nnucleo = { path = \"nucleo\" }\n",
    )
    .unwrap();
    fs::create_dir_all(base.join("presentacion/api")).unwrap();
    fs::write(
        base.join("presentacion/api/Cargo.toml"),
        "[package]\nname = \"api\"\n\n[dependencies]\ncableado = { workspace = true }\n",
    )
    .unwrap();
    fs::write(base.join("puerto.toml"), project).unwrap();
}

pub(super) fn setup_puerto_stubs(base: &Path) {
    setup_workspace_stubs(
        base,
        "[proyecto]\nnombre = \"test-app\"\n\n[[entidad]]\nnombre = \"Saludo\"\ncasos_de_uso = [\"obtener_saludo\"]\n",
    );
}

pub(super) fn setup_puerto_stubs_with_project_db(base: &Path) {
    setup_workspace_stubs(
        base,
        "[proyecto]\nnombre = \"test-app\"\ndb = true\n\n[[entidad]]\nnombre = \"Saludo\"\ncasos_de_uso = [\"obtener_saludo\"]\n",
    );
}

#[test]
fn scaffold_7_4_non_db_project_does_not_create_migrations_dir() {
    let dir = temp_dir("scaffold_74_no_migration");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    setup_puerto_stubs(&dir);
    scaffold::run_scaffold("Equipo", &dir, &[], OverwritePolicy::Ask).unwrap();

    assert!(
        !dir.join("migraciones").exists(),
        "run_migration should NOT be called when project.db = false"
    );

    cleanup(&dir);
}

// ── T-04: scaffold does not silently overwrite ────────────────────────────

pub(super) fn scaffold_test_field(name: &str, ty: &str) -> puerto_toml::Field {
    puerto_toml::Field {
        name: name.to_string(),
        field_type: ty.to_string(),
        ..Default::default()
    }
}

#[test]
fn rescaffold_refuses_to_overwrite_and_writes_nothing() {
    let dir = temp_dir("rescaffold_refuses");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("rescaffold-refuses", &dir).unwrap();

    scaffold::run_scaffold(
        "Producto",
        &output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Ask,
    )
    .unwrap();

    let model_path = output.join("contextos/producto/dominio/src/modelo.rs");
    let hand_written = format!(
        "{}\n// hand-written business rule\n",
        fs::read_to_string(&model_path).unwrap()
    );
    fs::write(&model_path, &hand_written).unwrap();

    // Non-interactive re-scaffold must fail rather than silently discard the edit.
    let result = scaffold::run_scaffold(
        "Producto",
        &output,
        &[scaffold_test_field("other", "i64")],
        OverwritePolicy::Ask,
    );

    assert!(result.is_err(), "re-scaffold should refuse without --force");
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("--forzar"),
        "error should point at --force: {err}"
    );
    assert_eq!(
        fs::read_to_string(&model_path).unwrap(),
        hand_written,
        "no file may be touched when the command is refused"
    );

    cleanup(&dir);
}

#[test]
fn rescaffold_with_force_overwrites_and_syncs_puerto_toml() {
    let dir = temp_dir("rescaffold_force");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("rescaffold-force", &dir).unwrap();

    scaffold::run_scaffold(
        "Producto",
        &output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Ask,
    )
    .unwrap();

    scaffold::run_scaffold(
        "Producto",
        &output,
        &[scaffold_test_field("headline", "String")],
        OverwritePolicy::Force,
    )
    .unwrap();

    let model =
        fs::read_to_string(output.join("contextos/producto/dominio/src/modelo.rs")).unwrap();
    assert!(model.contains("pub headline: String"));
    assert!(!model.contains("pub title: String"));

    // The manifest must describe the code that is actually on disk.
    let config = puerto_toml::read(&output).unwrap();
    let producto = config
        .entity
        .iter()
        .find(|e| e.name == "Producto")
        .expect("Producto in puerto.toml");
    let field_names: Vec<&str> = producto.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(field_names, vec!["headline"]);

    cleanup(&dir);
}

#[test]
fn should_drop_the_value_objects_module_when_a_forced_rescaffold_has_no_local_value_object() {
    // Arrange: `Cliente` first had a local `Email` VO — `value_objects.rs` names
    // `ClienteError::InvalidEmail`. Re-scaffolded without it, `errors.rs` loses the variant: a
    // `value_objects.rs` left behind (and still declared in lib.rs) no longer compiled.
    let dir = temp_dir("rescaffold_drops_vos");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("rescaffold-drops-vos", &dir).unwrap();
    let email = puerto_toml::parse_field_arg("email:Email:String").unwrap();
    scaffold::run_scaffold("Cliente", &output, &[email], OverwritePolicy::Ask).unwrap();
    let value_objects = output.join("contextos/cliente/dominio/src/valores.rs");
    assert!(value_objects.exists());

    // Act
    scaffold::run_scaffold(
        "Cliente",
        &output,
        &[scaffold_test_field("full_name", "String")],
        OverwritePolicy::Force,
    )
    .unwrap();

    // Assert
    assert!(
        !value_objects.exists(),
        "stale value_objects.rs left behind"
    );
    let lib = fs::read_to_string(output.join("contextos/cliente/dominio/src/lib.rs")).unwrap();
    assert!(
        !lib.contains("pub mod valores;"),
        "lib.rs still declares the module:\n{lib}"
    );

    cleanup(&dir);
}

#[test]
fn rescaffold_preserves_use_cases_added_by_generate_use_case() {
    let dir = temp_dir("rescaffold_keeps_uc");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("rescaffold-keeps-uc", &dir).unwrap();

    scaffold::run_scaffold(
        "Producto",
        &output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Ask,
    )
    .unwrap();
    scaffold::run_use_case("Producto", "archive_producto", &output).unwrap();

    scaffold::run_scaffold(
        "Producto",
        &output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Force,
    )
    .unwrap();

    let config = puerto_toml::read(&output).unwrap();
    let producto = config
        .entity
        .iter()
        .find(|e| e.name == "Producto")
        .expect("Producto in puerto.toml");
    assert!(
        producto.use_cases.contains(&"archive_producto".to_string()),
        "a custom use case must survive a re-scaffold: {:?}",
        producto.use_cases
    );

    cleanup(&dir);
}

// ── T-11: generation failures surface, never a silent `✓ Done` ────────────

#[test]
fn should_fail_naming_the_file_when_the_project_is_read_only() {
    use std::os::unix::fs::PermissionsExt;

    // Arrange
    let dir = temp_dir("t11_read_only");
    cleanup(&dir);
    setup_puerto_stubs(&dir);
    let src = dir.join("contextos");
    fs::create_dir_all(&src).unwrap();
    fs::set_permissions(&src, fs::Permissions::from_mode(0o555)).unwrap();

    // Act
    let result = scaffold::run_scaffold("Artilugio", &dir, &[], OverwritePolicy::Force);

    // Assert
    fs::set_permissions(&src, fs::Permissions::from_mode(0o755)).unwrap();
    let err = result
        .expect_err("a read-only project cannot be scaffolded")
        .to_string();
    assert!(
        err.contains("contextos/artilugio/dominio"),
        "error names the path: {err}"
    );
    cleanup(&dir);
}

#[test]
fn should_fail_naming_the_manifest_when_it_cannot_be_patched() {
    // `try_patch_libs` used to return a bool nobody read: a missing lib.rs still ended in
    // "✓ Done. Zero manual wiring." and a project whose new modules were never declared. The
    // manifests are what a scaffold patches now.

    // Arrange
    let dir = temp_dir("t11_missing_lib");
    cleanup(&dir);
    setup_puerto_stubs(&dir);
    fs::remove_file(dir.join("presentacion/api/Cargo.toml")).unwrap();

    // Act
    let result = scaffold::run_scaffold("Artilugio", &dir, &[], OverwritePolicy::Force);

    // Assert
    let err = result
        .expect_err("an unpatchable manifest is an error")
        .to_string();
    assert!(
        err.contains("presentacion/api/Cargo.toml"),
        "error names the file: {err}"
    );
    cleanup(&dir);
}

#[test]
fn should_name_the_template_and_the_cause_when_a_render_fails() {
    // Arrange — model.tera needs `pascal`, which an empty context lacks.
    let ctx = tera::Context::new();

    // Act
    let err = crate::generators::render::render("domain/model.tera", &ctx)
        .expect_err("missing variables fail the render")
        .to_string();

    // Assert
    assert!(
        err.contains("domain/model.tera"),
        "names the template: {err}"
    );
    assert!(
        err.contains("not found in context"),
        "carries tera's cause: {err}"
    );
}
