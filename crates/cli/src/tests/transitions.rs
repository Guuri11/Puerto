// Fase 27.12: `puerto generar transicion <Entidad> <verbo>` — a state change from end to end.
use super::*;
use crate::commands::new::{NewOptions, new_project};
use crate::generators::consistency::auth_drift;
use crate::validation::validate_transition_verb;

fn project(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            no_portada: true,
            ..options
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

/// No database, no web: the plain in-memory backend.
fn plain() -> NewOptions {
    NewOptions {
        no_db: true,
        no_web: true,
        ..Default::default()
    }
}

fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn scaffold_producto(output: &Path) {
    scaffold::run_scaffold(
        "Producto",
        output,
        &[scaffold_test_field("title", "String")],
        OverwritePolicy::Force,
    )
    .unwrap();
}

fn transicion(
    output: &Path,
    verb: &str,
    event: Option<&str>,
    roles: &[&str],
) -> Result<(), String> {
    let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
    scaffold::run_generate_transition("Producto", verb, event, &roles, false, false, output)
        .map_err(|e| e.to_string())
}

fn producto(output: &Path) -> puerto_toml::Entity {
    puerto_toml::read(output)
        .unwrap()
        .entity
        .into_iter()
        .find(|e| e.name == "Producto")
        .unwrap()
}

// ── The layers ─────────────────────────────────────────────────────────────

#[test]
fn the_auth_drift_check_reads_the_file_of_a_transition() {
    let (dir, output) = project(
        "transition_auth",
        NewOptions {
            auth: Some("oidc".into()),
            ..plain()
        },
    );
    scaffold_producto(&output);

    transicion(&output, "cancelar", None, &["admin"]).unwrap();

    let route = read(&output, "contextos/producto/rest/src/cancelar_producto.rs");
    let config = puerto_toml::read(&output).unwrap();
    assert!(
        auth_drift(&output, &config).is_empty(),
        "{:?}",
        auth_drift(&output, &config)
    );

    let path = output.join("contextos/producto/rest/src/cancelar_producto.rs");
    fs::write(&path, route.replace("    #[requiere_rol(\"admin\")]\n", "")).unwrap();
    let drift = auth_drift(&output, &config);
    assert!(
        drift
            .iter()
            .any(|l| l.contains("cancelar_producto") && l.contains("admin")),
        "{drift:?}"
    );
    cleanup(&dir);
}

// ── What it refuses ────────────────────────────────────────────────────────

#[test]
fn transition_refuses_what_it_cannot_write_before_writing_anything() {
    let (dir, output) = project("transition_refusals", plain());
    scaffold_producto(&output);
    scaffold::run_use_case("Producto", "publicar_producto", &output).unwrap();
    let manifest = read(&output, "puerto.toml");

    for (verb, event, roles, expected) in [
        ("crear", None, &[][..], "crear"),
        ("Cancelar", None, &[][..], "snake_case"),
        ("modelo", None, &[][..], "modelo"),
        ("match", None, &[][..], "palabra clave"),
        ("publicar", None, &[][..], "ya existe"),
        ("cancelar", Some("producto_cancelado"), &[][..], "eventos"),
        ("cancelar", None, &["admin"][..], "auth"),
    ] {
        let err = transicion(&output, verb, event, roles).unwrap_err();
        assert!(err.contains(expected), "{verb}: {err}");
        assert_eq!(
            read(&output, "puerto.toml"),
            manifest,
            "{verb}: puerto.toml untouched"
        );
    }
    let saludo =
        scaffold::run_generate_transition("Saludo", "archivar", None, &[], false, false, &output);
    assert!(saludo.unwrap_err().to_string().contains("CRUD"));
    let undeclared =
        scaffold::run_generate_transition("Nada", "archivar", None, &[], false, false, &output);
    assert!(undeclared.unwrap_err().to_string().contains("puerto.toml"));
    assert!(
        !output
            .join("contextos/producto/dominio/src/cancelar.rs")
            .exists()
    );

    transicion(&output, "archivar", None, &[]).unwrap();
    let again = transicion(&output, "archivar", None, &[]).unwrap_err();
    assert!(again.contains("ya existe"), "{again}");
    cleanup(&dir);
}

#[test]
fn transition_verbs_are_snake_case_and_never_a_crud_verb_a_method_or_a_domain_module() {
    for verb in ["cancelar", "agotar", "poner_a_la_venta"] {
        assert!(validate_transition_verb(verb).is_ok(), "{verb}");
    }
    for verb in [
        "crear",
        "obtener",
        "listar",
        "actualizar",
        "borrar",
        "validar",
        "new",
        "modelo",
        "errores",
        "repositorio",
        "valores",
        "eventos",
        "unit_of_work",
        "pruebas",
        "match",
        "Cancelar",
        "1cancelar",
    ] {
        assert!(validate_transition_verb(verb).is_err(), "{verb}");
    }
}

// ── The manifest ───────────────────────────────────────────────────────────

#[test]
fn rescaffold_with_force_keeps_the_transition() {
    let (dir, output) = project("transition_rescaffold", plain());
    scaffold_producto(&output);
    transicion(&output, "archivar", None, &[]).unwrap();
    let route = read(&output, "contextos/producto/rest/src/archivar_producto.rs");

    scaffold_producto(&output);

    assert!(read(&output, "contextos/producto/dominio/src/lib.rs").contains("pub mod archivar;"));
    assert!(
        read(&output, "contextos/producto/rest/src/lib.rs").contains("pub mod archivar_producto;")
    );
    assert_eq!(
        read(&output, "contextos/producto/rest/src/archivar_producto.rs"),
        route
    );
    assert!(!read(&output, "contextos/producto/rest/src/rutas.rs").contains("archivar_producto"));
    assert!(wiring(&output).contains("ApiArchivarProducto {"));
    assert_eq!(producto(&output).transitions, ["archivar"]);
    assert!(validate::run_validate(&output).is_ok());
    cleanup(&dir);
}

#[test]
fn validate_reports_a_transition_without_its_use_case_or_its_files() {
    let (dir, output) = project("transition_validate", plain());
    scaffold_producto(&output);
    transicion(&output, "archivar", None, &[]).unwrap();
    assert!(validate::run_validate(&output).is_ok());

    fs::remove_file(output.join("contextos/producto/dominio/src/archivar.rs")).unwrap();
    let err = validate::run_validate(&output).unwrap_err().to_string();
    assert!(
        err.contains("contextos/producto/dominio/src/archivar.rs"),
        "{err}"
    );

    let manifest = read(&output, "puerto.toml");
    fs::write(
        output.join("puerto.toml"),
        manifest
            .replace("    \"archivar_producto\",\n", "")
            .replace(
                "transiciones = [\"archivar\"]",
                "transiciones = [\"archivar\", \"crear\"]",
            ),
    )
    .unwrap();
    let err = validate::run_validate(&output).unwrap_err().to_string();
    assert!(err.contains("archivar_producto"), "its use case: {err}");
    assert!(err.contains("'crear'"), "a CRUD verb: {err}");
    cleanup(&dir);
}

// ── The web ────────────────────────────────────────────────────────────────

const BUTTON: &str = "web/src/contextos/producto/contenedores/archivar-producto.tsx";
const BUTTON_TEST: &str = "web/src/contextos/producto/contenedores/archivar-producto.test.tsx";
const DETAIL: &str = "web/src/contextos/producto/contenedores/detalle-producto.tsx";
const MESSAGES: &str = "web/src/contextos/producto/mensajes.ts";

#[test]
fn a_forced_web_writes_the_same_as_the_transition_that_patched_it() {
    let (dir, output) = project(
        "transition_web",
        NewOptions {
            no_db: true,
            ..Default::default()
        },
    );
    scaffold_producto(&output);

    transicion(&output, "archivar", None, &[]).unwrap();

    let detail = read(&output, DETAIL);
    assert!(
        detail.contains("import { BotonArchivarProducto } from \"./archivar-producto\";"),
        "{detail}"
    );
    let dialog = read(&output, "web/src/compartido/ui/dialogo-confirmar.tsx");
    assert!(dialog.contains("textoCancelar = \"Cancelar\""), "{dialog}");

    // What the command patched is what `generar web --forzar` renders from the manifest.
    let files = [BUTTON, BUTTON_TEST, DETAIL, MESSAGES].map(|f| read(&output, f));
    crate::generators::web::run_generate_web("Producto", &output, OverwritePolicy::Force).unwrap();
    for (path, before) in [BUTTON, BUTTON_TEST, DETAIL, MESSAGES].iter().zip(files) {
        assert_eq!(read(&output, path), before, "{path}");
    }
    cleanup(&dir);
}

#[test]
fn a_transition_button_without_roles_hides_from_who_has_no_session() {
    let (dir, output) = project(
        "transition_web_auth",
        NewOptions {
            no_db: true,
            auth: Some("oidc".into()),
            ..Default::default()
        },
    );
    scaffold_producto(&output);

    transicion(&output, "archivar", None, &[]).unwrap();

    let button = read(&output, BUTTON);
    assert!(
        button.contains("if (usuario === null) return null;"),
        "{button}"
    );
    cleanup(&dir);
}

#[test]
fn transition_on_an_entity_without_screens_writes_no_web() {
    let (dir, output) = project("transition_no_web", plain());
    scaffold_producto(&output);

    transicion(&output, "archivar", None, &[]).unwrap();

    assert!(!output.join(BUTTON).exists());
    cleanup(&dir);
}

// ── 27.13: internal use cases ──────────────────────────────────────────────

#[test]
fn a_forced_rescaffold_keeps_an_internal_use_case_out_of_the_api() {
    let (dir, output) = project(
        "internal_use_case",
        NewOptions {
            auth: Some("oidc".into()),
            ..plain()
        },
    );
    scaffold_producto(&output);

    scaffold::run_use_case_with("Producto", "agotar_producto", true, &output).unwrap();

    // It patches rutas.rs from the manifest.
    scaffold_producto(&output);
    assert!(!read(&output, "contextos/producto/rest/src/rutas.rs").contains("agotar_producto"));
    assert!(validate::run_validate(&output).is_ok());
    cleanup(&dir);
}

#[test]
fn an_internal_transition_takes_no_role_and_a_forced_web_gives_it_no_button() {
    let (dir, output) = project(
        "internal_transition",
        NewOptions {
            no_db: true,
            auth: Some("oidc".into()),
            ..Default::default()
        },
    );
    scaffold_producto(&output);

    scaffold::run_generate_transition("Producto", "agotar", None, &[], true, false, &output)
        .unwrap();

    let button = "web/src/contextos/producto/contenedores/agotar-producto.tsx";
    crate::generators::web::run_generate_web("Producto", &output, OverwritePolicy::Force).unwrap();
    assert!(!output.join(button).exists());
    assert!(!read(&output, DETAIL).contains("BotonAgotarProducto"));

    let roles = ["admin".to_string()];
    let err =
        scaffold::run_generate_transition("Producto", "cerrar", None, &roles, true, false, &output)
            .unwrap_err()
            .to_string();
    assert!(err.contains("--interno"), "{err}");
    cleanup(&dir);
}

#[test]
fn an_internal_use_case_is_one_of_the_entity_not_crud_and_has_no_route_to_open_or_guard() {
    let mut use_cases = crate::generators::naming::crud_use_cases("producto");
    use_cases.push("agotar_producto".into());
    let entity = puerto_toml::Entity {
        name: "Producto".into(),
        use_cases,
        internal: vec![
            "agotar_producto".into(),
            "crear_producto".into(),
            "nada".into(),
        ],
        public: vec!["agotar_producto".into()],
        ..Default::default()
    };

    let errors = crate::validation::validate_entity_access(&entity).join("\n");

    assert!(errors.contains("internos: 'nada'"), "{errors}");
    assert!(errors.contains("internos: 'crear_producto'"), "{errors}");
    assert!(errors.contains("'agotar_producto' es interno"), "{errors}");
}
