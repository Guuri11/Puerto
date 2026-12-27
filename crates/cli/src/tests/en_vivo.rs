// Fase 41.2 (ADR-0037): a project with events serves `GET /en-vivo`, and its screens reload when
// what they show changes.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A fresh project with `options` and a `Producto` with screens.
fn project_with_producto(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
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
    let fields = vec![puerto_toml::parse_field_arg("nombre:String").unwrap()];
    scaffold::run_scaffold("Producto", &output, &fields, OverwritePolicy::Ask).unwrap();
    (dir, output)
}

fn events() -> NewOptions {
    NewOptions {
        db: true,
        events: Some("db".into()),
        ..Default::default()
    }
}

const BOOTSTRAP: &str = "presentacion/api/src/generado/bootstrap.rs";
const FUENTE: &str = "web/src/api/en-vivo.ts";
const HOOK: &str = "web/src/compartido/en-vivo.ts";

#[test]
fn should_leave_live_screens_out_of_a_project_without_events() {
    let (dir, output) = project_with_producto(
        "en_vivo_none",
        NewOptions {
            db: true,
            ..Default::default()
        },
    );

    assert!(!read(&output, BOOTSTRAP).contains("en_vivo"));
    assert!(!output.join(FUENTE).exists());
    assert!(!output.join(HOOK).exists());
    assert!(!read(&output, "web/src/generado/dependencias.ts").contains("enVivo"));
    assert!(!read(&output, "web/src/generado/rutas.tsx").contains("Avisos"));
    assert!(!output.join("web/src/compartido/ui/avisos.tsx").exists());
    let lista = read(
        &output,
        "web/src/contextos/producto/contenedores/lista-producto.tsx",
    );
    assert!(!lista.contains("useEnVivo"), "{lista}");
    cleanup(&dir);
}

// ── 41.4: the notifications inbox ────────────────────────────────────────────

fn auth_events() -> NewOptions {
    NewOptions {
        auth: Some("oidc".into()),
        ..events()
    }
}

#[test]
fn should_refuse_the_inbox_without_auth_without_events_or_twice() {
    let error_of = |result: Result<(), Box<dyn std::error::Error>>| {
        result.err().map(|e| e.to_string()).unwrap_or_default()
    };
    let (dir, sin_auth) = project_with_producto("notificaciones_sin_auth", events());
    assert!(error_of(scaffold::run_generate_notifications(&sin_auth)).contains("auth"));
    cleanup(&dir);

    let (dir, sin_eventos) = project_with_producto(
        "notificaciones_sin_eventos",
        NewOptions {
            db: true,
            auth: Some("oidc".into()),
            ..Default::default()
        },
    );
    assert!(error_of(scaffold::run_generate_notifications(&sin_eventos)).contains("eventos"));
    cleanup(&dir);

    let (dir, output) = project_with_producto("notificaciones_dos_veces", auth_events());
    scaffold::run_generate_notifications(&output).unwrap();
    assert!(error_of(scaffold::run_generate_notifications(&output)).contains("ya tiene"));
    cleanup(&dir);
}

#[test]
fn should_flag_an_inbox_without_auth_on_validate() {
    let (dir, output) = project_with_producto("notificaciones_validar", events());
    let path = output.join("puerto.toml");
    let manifest = fs::read_to_string(&path).unwrap().replacen(
        "[proyecto]\n",
        "[proyecto]\nnotificaciones = true\n",
        1,
    );
    fs::write(&path, manifest).unwrap();

    let report = validate::report(&output).unwrap();

    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("proyecto.notificaciones necesita proyecto.auth")),
        "{:?}",
        report.errors
    );
    cleanup(&dir);
}

#[test]
fn should_write_the_live_files_a_project_from_before_lacks_when_its_wiring_is_regenerated() {
    let (dir, output) = project_with_producto("en_vivo_de_antes", events());
    for file in [FUENTE, HOOK, "web/src/compartido/ui/avisos.tsx"] {
        fs::remove_file(output.join(file)).unwrap();
    }

    crate::generators::bootstrap::regenerate_bootstrap(&output).unwrap();

    for file in [FUENTE, HOOK, "web/src/compartido/ui/avisos.tsx"] {
        assert!(output.join(file).exists(), "{file}");
    }
    cleanup(&dir);
}
