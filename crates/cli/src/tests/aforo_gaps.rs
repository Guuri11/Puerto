// Fase 28: what Aforo (rebuilt with Puerto 0.28) found missing.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn project(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(Some(name.replace('_', "-")), options, Some(dir.clone())).unwrap();
    (dir, output)
}

fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn no_portada(options: NewOptions) -> NewOptions {
    NewOptions {
        no_portada: true,
        ..options
    }
}

// ── 28.1: fixes without design ──────────────────────────────────────────────

#[test]
fn a_rejected_request_is_logged_once_by_its_use_case_not_again_by_its_route() {
    let (dir, output) = project(
        "aforo_one_log_line",
        no_portada(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    scaffold::run_scaffold(
        "Concierto",
        &output,
        &[scaffold_test_field("titulo", "String")],
        OverwritePolicy::Force,
    )
    .unwrap();
    scaffold::run_generate_transition("Concierto", "cancelar", None, &[], false, &output).unwrap();

    for path in [
        "contextos/concierto/rest/src/rutas.rs",
        "contextos/concierto/rest/src/cancelar_concierto.rs",
        "contextos/saludo/rest/src/rutas.rs",
        "presentacion/AGENTS.md",
    ] {
        let content = read(&output, path);
        assert!(
            !content.contains("falló\")"),
            "{path} logs the rejection again:\n{content}"
        );
    }
    // The use case still logs it, once.
    let caso = read(
        &output,
        "contextos/concierto/aplicacion/src/cancelar_concierto.rs",
    );
    assert!(caso.contains("err(level = \"warn\")"), "{caso}");
    cleanup(&dir);
}

#[test]
fn the_makefile_help_names_the_port_variables_not_fixed_ports() {
    let (dir, output) = project(
        "aforo_makefile_ports",
        no_portada(NewOptions {
            db: true,
            events: Some("db".into()),
            no_web: true,
            ..Default::default()
        }),
    );
    let makefile = read(&output, "Makefile");
    for target in ["run:", "worker:"] {
        let line = makefile
            .lines()
            .find(|l| l.starts_with(target))
            .unwrap_or_else(|| panic!("no {target} in:\n{makefile}"));
        assert!(!line.contains(":808"), "{line}");
    }
    let run = makefile.lines().find(|l| l.starts_with("run:")).unwrap();
    assert!(run.contains("SERVICE_PORT"), "{run}");
    let worker = makefile.lines().find(|l| l.starts_with("worker:")).unwrap();
    assert!(worker.contains("WORKER_PORT"), "{worker}");
    cleanup(&dir);
}

#[test]
fn sembrar_shows_the_output_of_conceder_only_when_it_fails() {
    let (dir, output) = project(
        "aforo_sembrar_quiet",
        no_portada(NewOptions {
            db: true,
            auth: Some("local".into()),
            no_web: true,
            ..Default::default()
        }),
    );
    let script = read(&output, "scripts/sembrar.sh");
    let conceder = &script[script.find("conceder() {").unwrap()..];
    let conceder = &conceder[..conceder.find("\n}").unwrap()];
    // docker compose writes its progress to stderr: kept, and shown only on a failure.
    assert!(conceder.contains("2>&1"), "{conceder}");
    assert!(conceder.contains(">&2"), "{conceder}");
    assert!(conceder.contains("exit 1"), "{conceder}");
    cleanup(&dir);
}

#[test]
fn portada_producto_replaces_the_untouched_bienvenida_without_forzar() {
    let (dir, output) = project(
        "aforo_portada_producto",
        NewOptions {
            no_db: true,
            portada: true,
            ..Default::default()
        },
    );
    let installed =
        crate::generators::blocks::run_install("portada/producto", &output, OverwritePolicy::Ask)
            .unwrap();
    assert!(
        installed
            .written
            .iter()
            .any(|p| p.ends_with("src/paginas/portada.tsx")),
        "{installed:?}"
    );
    cleanup(&dir);
}

#[test]
fn portada_producto_still_protects_a_bienvenida_changed_by_hand() {
    let (dir, output) = project(
        "aforo_portada_changed",
        NewOptions {
            no_db: true,
            portada: true,
            ..Default::default()
        },
    );
    let page = output.join("web/src/paginas/portada.tsx");
    let changed = read(&output, "web/src/paginas/portada.tsx").replace("Entrar", "Pasa");
    fs::write(&page, &changed).unwrap();
    let refused =
        crate::generators::blocks::run_install("portada/producto", &output, OverwritePolicy::Ask);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(fs::read_to_string(&page).unwrap(), changed);
    cleanup(&dir);
}
