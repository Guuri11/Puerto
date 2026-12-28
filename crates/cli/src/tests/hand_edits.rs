//! Fase 48.1: `puerto validar` sees a generated file changed by hand. That each scenario of the
//! matrix validates as generated is asserted with its snapshot (`generated_output.rs`).
use super::*;
use compile_matrix::{EVENTS_DB, apply_scenario};

/// A project with the five kinds of generated files, and one edit in each of `files`.
fn edited_project(name: &str, files: &[&str]) -> PathBuf {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("hand-edits", &dir).unwrap();
    apply_scenario(&EVENTS_DB, &output);
    for file in files {
        let path = output.join(file);
        let content = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{content}// a mano\n")).unwrap();
    }
    output
}

const GENERATED: [(&str, &str); 6] = [
    ("presentacion/cableado/src/lib.rs", "casos.rs"),
    (
        "presentacion/api/src/generado/bootstrap.rs",
        "presentacion/api/src/app.rs",
    ),
    (
        "presentacion/worker/src/generado/registro.rs",
        "presentacion/worker/src/consumidores/",
    ),
    ("contextos/producto/dominio/src/eventos.rs", "puerto.toml"),
    ("web/src/generado/rutas.tsx", "web/src/rutas.tsx"),
    ("web/src/generado/dependencias.ts", "puerto.toml"),
];

#[test]
fn a_generated_file_changed_by_hand_is_an_error_that_says_where_the_change_goes() {
    let files = GENERATED.map(|(file, _)| file);
    let output = edited_project("hand_edits_error", &files);

    let report = validate::report(&output).unwrap();

    assert!(!report.valid);
    assert_eq!(report.errors.len(), GENERATED.len(), "{:?}", report.errors);
    for (file, goes) in GENERATED {
        let error = report.errors.iter().find(|e| e.starts_with(file));
        let error = error.unwrap_or_else(|| panic!("{file}: {:?}", report.errors));
        assert!(error.contains(goes), "{error}");
        assert!(error.contains("puerto generar bootstrap"), "{error}");
    }
    cleanup(output.parent().unwrap());
}

/// The template may have changed between the two minors: nobody edited anything.
#[test]
fn a_generated_file_of_another_minor_is_a_single_warning() {
    let files = GENERATED.map(|(file, _)| file);
    let output = edited_project("hand_edits_minor", &files);
    let manifest = output.join("Cargo.toml");
    let minor = crate::runtime::requirement(env!("CARGO_PKG_VERSION"));
    let content = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        content.replace(&format!("\"{minor}\""), "\"0.1\""),
    )
    .unwrap();

    let report = validate::report(&output).unwrap();

    assert!(report.valid, "{:?}", report.errors);
    let about: Vec<&String> = report
        .warnings
        .iter()
        .filter(|w| w.contains(files[0]))
        .collect();
    assert_eq!(about.len(), 1, "{:?}", report.warnings);
    for file in files {
        assert!(about[0].contains(file), "{}", about[0]);
    }
    cleanup(output.parent().unwrap());
}

/// Without a working `rustfmt` the Rust files cannot be compared; the web ones can.
#[test]
fn without_rustfmt_the_rust_files_are_a_warning_and_the_web_ones_still_an_error() {
    let output = edited_project("hand_edits_rustfmt", &GENERATED.map(|(file, _)| file));
    fs::write(output.join("rustfmt.toml"), "max_width = \"no\"\n").unwrap();

    let report = validate::report(&output).unwrap();

    assert_eq!(report.errors.len(), 2, "{:?}", report.errors);
    assert!(report.errors.iter().all(|e| e.starts_with("web/")));
    let about = report.warnings.iter().filter(|w| w.contains("rustfmt"));
    assert_eq!(about.count(), 1, "{:?}", report.warnings);
    cleanup(output.parent().unwrap());
}
