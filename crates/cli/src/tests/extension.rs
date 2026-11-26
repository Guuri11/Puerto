// Fase 33 (ADR-0029): extending what Puerto generated without losing it.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const CASOS: &str = "presentacion/cableado/src/producto/casos.rs";
const CABLEADO: &str = "presentacion/cableado/src/lib.rs";

fn scaffolded(name: &str, setup: fn(&Path)) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    setup(&output);
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    (dir, output)
}

fn in_memory(_: &Path) {}

fn with_db(output: &Path) {
    scaffold::apply_db_to_new_project(output).unwrap();
}

fn with_events(output: &Path) {
    scaffold::apply_db_to_new_project(output).unwrap();
    scaffold::apply_events_to_new_project(output, "db").unwrap();
}

// ── 33.2: how each use case is built is the user's ──────────────────────────

#[test]
fn should_build_each_use_case_in_a_function_of_casos_rs_when_scaffolding() {
    // Arrange / Act
    let (dir, output) = scaffolded("casos_scaffold", in_memory);

    // Assert
    let casos = read(&output, CASOS);
    for uc in [
        "crear_producto",
        "obtener_producto",
        "listar_productos",
        "actualizar_producto",
        "borrar_producto",
    ] {
        assert!(
            casos.contains(&format!("pub fn {uc}(dependencias: &Dependencias)")),
            "{uc}:\n{casos}"
        );
    }
    assert!(casos.contains("repositorio: Arc::clone(&dependencias.repositorio)"));
    let cableado = read(&output, CABLEADO);
    assert!(cableado.contains("pub mod casos;"), "{cableado}");
    assert!(cableado.contains("pub struct Dependencias"), "{cableado}");
    assert!(
        cableado.contains("crear_producto: casos::crear_producto(&dependencias)"),
        "{cableado}"
    );
    // The generated file no longer builds a use case itself: that is what made it closed.
    assert!(!cableado.contains("ProductoImpl {"), "{cableado}");

    cleanup(&dir);
}

#[test]
fn should_give_the_dependencias_the_pool_with_a_database() {
    // Arrange / Act
    let (dir, output) = scaffolded("casos_db", with_db);

    // Assert
    let cableado = read(&output, CABLEADO);
    assert!(cableado.contains("pub pool: sqlx::PgPool"), "{cableado}");

    cleanup(&dir);
}

#[test]
fn should_build_create_with_the_unit_of_work_alone_in_an_events_project() {
    // Arrange / Act
    let (dir, output) = scaffolded("casos_events", with_events);

    // Assert
    let casos = read(&output, CASOS);
    let crear = casos
        .split("pub fn ")
        .find(|f| f.starts_with("crear_producto("))
        .unwrap();
    assert!(
        crear.contains("uow_factory: Arc::clone(&dependencias.uow_factory)"),
        "{crear}"
    );
    assert!(!crear.contains("repositorio"), "{crear}");
    let cableado = read(&output, CABLEADO);
    assert!(cableado.contains("pub uow_factory:"), "{cableado}");

    cleanup(&dir);
}

#[test]
fn should_append_the_function_of_a_new_use_case_and_keep_the_rest_of_casos_rs() {
    // Arrange
    let (dir, output) = scaffolded("casos_new_use_case", in_memory);
    let edited = read(&output, CASOS).replace(
        "repositorio: Arc::clone(&dependencias.repositorio),",
        "repositorio: Arc::clone(&dependencias.repositorio), // a mano",
    );
    fs::write(output.join(CASOS), &edited).unwrap();

    // Act
    scaffold::run_use_case("Producto", "rebajar_producto", &output).unwrap();

    // Assert
    let casos = read(&output, CASOS);
    assert!(casos.starts_with(&edited), "{casos}");
    assert!(
        casos.contains("pub fn rebajar_producto(dependencias: &Dependencias)"),
        "{casos}"
    );
    assert!(
        read(&output, CABLEADO)
            .contains("rebajar_producto: casos::rebajar_producto(&dependencias)")
    );

    cleanup(&dir);
}

#[test]
fn should_keep_casos_rs_as_it_is_on_a_forced_scaffold() {
    // Arrange
    let (dir, output) = scaffolded("casos_forced_scaffold", in_memory);
    let edited = format!("{}\n// a mano\n", read(&output, CASOS));
    fs::write(output.join(CASOS), &edited).unwrap();

    // Act
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Force).unwrap();

    // Assert
    assert_eq!(read(&output, CASOS), edited);

    cleanup(&dir);
}

#[test]
fn should_write_no_casos_rs_without_the_demo() {
    // Arrange
    let dir = temp_dir("casos_no_demo");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("casos-no-demo", &dir).unwrap();

    // Act
    scaffold::apply_no_demo(&output).unwrap();

    // Assert
    assert!(!output.join("presentacion/cableado/src/saludo").exists());
    assert!(!read(&output, CABLEADO).contains("pub mod casos;"));

    cleanup(&dir);
}
