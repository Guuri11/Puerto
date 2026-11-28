//! Fase 37.6: each `puerto generar …` that changes something leaves its record in `.puerto/`, and
//! `puerto deshacer` reverts the last one — without commits, keeping what the user changed after.
use super::*;
use crate::history;
use crate::tree;

fn project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(&name.replace('_', "-"), &dir).unwrap();
    (dir, output)
}

fn scaffold_producto(output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    history::record(output, "puerto generar scaffold Producto", || {
        scaffold::run_scaffold("Producto", output, &[], OverwritePolicy::Ask)
    })
}

fn records(output: &Path) -> usize {
    fs::read_dir(output.join(".puerto/historial"))
        .map(|dir| dir.count())
        .unwrap_or(0)
}

#[test]
fn undoing_a_scaffold_leaves_the_project_as_it_was() {
    let (dir, output) = project("history_scaffold");
    let before = tree::snapshot(&output).unwrap();

    scaffold_producto(&output).unwrap();
    assert_eq!(records(&output), 1);
    assert_eq!(
        fs::read_to_string(output.join(".puerto/.gitignore")).unwrap(),
        "*\n"
    );
    let record = fs::read_to_string(output.join(".puerto/historial/0001/operacion.toml")).unwrap();
    assert!(
        record.contains("comando = \"puerto generar scaffold Producto\""),
        "{record}"
    );
    assert!(
        output
            .join(".puerto/historial/0001/despues/contextos/producto/dominio/src/modelo.rs")
            .is_file()
    );

    let report = history::undo(&output, false).unwrap();

    assert!(
        report.contains("puerto generar scaffold Producto"),
        "{report}"
    );
    assert!(tree::snapshot(&output).unwrap() == before, "{report}");
    assert!(
        !output.join("contextos/producto").exists(),
        "empty dirs stay"
    );
    assert_eq!(records(&output), 0);
    cleanup(&dir);
}

#[test]
fn an_edit_made_after_the_command_in_a_file_it_changed_stays() {
    let (dir, output) = project("history_keeps_edit");
    let cargo = fs::read_to_string(output.join("Cargo.toml")).unwrap();
    scaffold_producto(&output).unwrap();
    let edited = format!(
        "# mi comentario\n{}",
        fs::read_to_string(output.join("Cargo.toml")).unwrap()
    );
    fs::write(output.join("Cargo.toml"), edited).unwrap();

    history::undo(&output, false).unwrap();

    assert_eq!(
        fs::read_to_string(output.join("Cargo.toml")).unwrap(),
        format!("# mi comentario\n{cargo}")
    );
    cleanup(&dir);
}

#[test]
fn an_edit_in_a_file_the_command_created_stops_the_undo_unless_forced() {
    let (dir, output) = project("history_created_edit");
    scaffold_producto(&output).unwrap();
    let modelo = output.join("contextos/producto/dominio/src/modelo.rs");
    let edited = format!("{}\n// mi regla\n", fs::read_to_string(&modelo).unwrap());
    fs::write(&modelo, &edited).unwrap();
    let after_edit = tree::snapshot(&output).unwrap();

    let err = history::undo(&output, false).unwrap_err().to_string();

    assert!(
        err.contains("contextos/producto/dominio/src/modelo.rs"),
        "{err}"
    );
    assert!(err.contains("lo creó y lo cambiaste después"), "{err}");
    assert!(err.contains("--forzar"), "{err}");
    assert!(
        tree::snapshot(&output).unwrap() == after_edit,
        "nothing written"
    );
    assert_eq!(records(&output), 1);

    let report = history::undo(&output, true).unwrap();

    assert_eq!(fs::read_to_string(&modelo).unwrap(), edited);
    assert!(
        !output
            .join("contextos/producto/dominio/src/errores.rs")
            .exists()
    );
    assert!(report.contains("modelo.rs"), "{report}");
    assert_eq!(records(&output), 0);
    cleanup(&dir);
}

#[test]
fn two_undos_revert_two_commands_last_first() {
    let (dir, output) = project("history_two");
    let before = tree::snapshot(&output).unwrap();
    scaffold_producto(&output).unwrap();
    history::record(
        &output,
        "puerto generar caso-de-uso Producto publicar_producto",
        || scaffold::run_use_case_with("Producto", "publicar_producto", false, &output),
    )
    .unwrap();
    assert_eq!(records(&output), 2);

    let first = history::undo(&output, false).unwrap();
    assert!(first.contains("caso-de-uso"), "{first}");
    assert!(output.join("contextos/producto").exists());
    history::undo(&output, false).unwrap();

    assert!(tree::snapshot(&output).unwrap() == before);
    cleanup(&dir);
}

#[test]
fn a_command_that_changes_nothing_leaves_no_record_and_one_that_fails_half_way_does() {
    let (dir, output) = project("history_nothing");

    history::record(&output, "puerto generar bootstrap", || Ok(())).unwrap();
    assert_eq!(records(&output), 0);
    assert!(
        history::undo(&output, false)
            .unwrap_err()
            .to_string()
            .contains("no hay nada que deshacer")
    );

    let failed = history::record(&output, "puerto generar campo Saludo -- x:i64", || {
        fs::write(output.join("a_medias.txt"), "x").unwrap();
        Err("el generador falla".into())
    });
    assert!(failed.is_err());
    assert_eq!(records(&output), 1);
    history::undo(&output, false).unwrap();
    assert!(!output.join("a_medias.txt").exists());
    cleanup(&dir);
}

#[test]
fn undoing_a_migration_warns_that_the_database_is_not_touched() {
    let (dir, output) = project("history_migration");
    scaffold::apply_db_to_new_project(&output).unwrap();
    scaffold_producto(&output).unwrap();

    let report = history::undo(&output, false).unwrap();

    assert!(report.contains("migraciones/"), "{report}");
    assert!(report.contains("la base de datos no se toca"), "{report}");
    cleanup(&dir);
}

#[test]
fn an_edit_on_the_lines_the_command_wrote_is_a_conflict_marked_only_when_forced() {
    let (dir, output) = project("history_conflict");
    scaffold_producto(&output).unwrap();
    let toml = fs::read_to_string(output.join("puerto.toml")).unwrap();
    let edited = toml.replacen("nombre = \"Producto\"", "nombre = \"Producto\" # mía", 1);
    assert_ne!(toml, edited);
    fs::write(output.join("puerto.toml"), &edited).unwrap();

    let err = history::undo(&output, false).unwrap_err().to_string();
    assert!(
        err.contains("puerto.toml: lo cambiaste después, en las mismas líneas"),
        "{err}"
    );
    assert_eq!(
        fs::read_to_string(output.join("puerto.toml")).unwrap(),
        edited
    );

    let forced = history::undo(&output, true).unwrap_err().to_string();
    assert!(forced.contains("quedan marcas de conflicto"), "{forced}");
    assert!(
        fs::read_to_string(output.join("puerto.toml"))
            .unwrap()
            .contains("<<<<<<<")
    );
    assert_eq!(records(&output), 0);
    cleanup(&dir);
}
