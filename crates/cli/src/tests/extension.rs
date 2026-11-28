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

// ── 33.3: `puerto generar campo` merges new fields into the user's files ──────

fn fields(args: &[&str]) -> Vec<puerto_toml::Field> {
    args.iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect()
}

const MODELO: &str = "contextos/producto/dominio/src/modelo.rs";
const REPOSITORIO: &str = "contextos/producto/infraestructura/src/repositorio.rs";
const RULE: &str = "// regla escrita a mano\nimpl Producto {\n    pub fn es_caro(&self) -> bool {\n        self.precio > 10_000\n    }\n}\n\n";

/// A formatted project (every command ends with `cargo fmt`) with `Producto { nombre, precio }`.
fn producto_project(name: &str, setup: fn(&Path), args: &[&str]) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project(name, &dir).unwrap();
    setup(&output);
    scaffold::apply_no_web(&output).unwrap();
    scaffold::run_scaffold("Producto", &output, &fields(args), OverwritePolicy::Ask).unwrap();
    crate::generators::format::format_project(&output).unwrap();
    (dir, output)
}

/// A business rule before the tests of `modelo.rs`, and a line at the end of the repository.
fn edit_by_hand(output: &Path) {
    let modelo = read(output, MODELO);
    let at = modelo.find("#[cfg(test)]").unwrap();
    fs::write(
        output.join(MODELO),
        format!("{}{RULE}{}", &modelo[..at], &modelo[at..]),
    )
    .unwrap();
    let repositorio = read(output, REPOSITORIO);
    fs::write(
        output.join(REPOSITORIO),
        format!("{repositorio}// consulta escrita a mano\n"),
    )
    .unwrap();
}

#[test]
fn should_add_the_fields_and_keep_what_was_written_by_hand() {
    // Arrange
    let (dir, output) =
        producto_project("campo_merge", in_memory, &["nombre:String", "precio:i64"]);
    edit_by_hand(&output);

    // Act
    crate::generators::add_field::run_add_fields(
        "Producto",
        &output,
        &fields(&["stock:i64", "nota:opt:String"]),
    )
    .unwrap();

    // Assert: the hand edits stay, and everything else is what a scaffold with the fields writes.
    let (expected_dir, expected) = producto_project(
        "campo_merge_expected",
        in_memory,
        &[
            "nombre:String",
            "precio:i64",
            "stock:i64",
            "nota:opt:String",
        ],
    );
    for file in crate::generators::conflict::entity_files("producto", false, false) {
        assert_eq!(
            output.join(&file).exists(),
            expected.join(&file).exists(),
            "{}",
            file.display()
        );
        if !expected.join(&file).exists() {
            continue;
        }
        let got = read(&output, &file.to_string_lossy())
            .replace(RULE, "")
            .replace("// consulta escrita a mano\n", "");
        assert_eq!(
            got,
            read(&expected, &file.to_string_lossy()),
            "{}",
            file.display()
        );
    }
    assert!(read(&output, MODELO).contains("pub fn es_caro"));
    assert!(read(&output, REPOSITORIO).contains("// consulta escrita a mano"));
    let config = puerto_toml::read(&output).unwrap();
    let producto = config.entity.iter().find(|e| e.name == "Producto").unwrap();
    let names: Vec<&str> = producto.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["nombre", "precio", "stock", "nota"]);

    cleanup(&dir);
    cleanup(&expected_dir);
}

#[test]
fn should_leave_conflict_markers_and_fail_when_a_field_lands_on_a_line_changed_by_hand() {
    // Arrange: the line the new field goes after, changed by hand.
    let (dir, output) = producto_project(
        "campo_conflict",
        in_memory,
        &["nombre:String", "precio:i64"],
    );
    let modelo =
        read(&output, MODELO).replace("pub precio: i64,", "pub precio: i64, // en céntimos");
    fs::write(output.join(MODELO), modelo).unwrap();

    // Act
    let err =
        crate::generators::add_field::run_add_fields("Producto", &output, &fields(&["stock:i64"]))
            .unwrap_err()
            .to_string();

    // Assert
    assert!(err.contains("conflictos"), "{err}");
    assert!(err.contains(MODELO), "{err}");
    let modelo = read(&output, MODELO);
    assert!(modelo.contains("<<<<<<<"), "{modelo}");
    assert!(
        modelo.contains("// en céntimos") && modelo.contains("pub stock: i64,"),
        "{modelo}"
    );

    cleanup(&dir);
}

#[test]
fn should_write_the_alter_table_migration_with_a_database() {
    // Arrange
    let (dir, output) = producto_project("campo_db", with_db, &["nombre:String", "precio:i64"]);

    // Act
    crate::generators::add_field::run_add_fields("Producto", &output, &fields(&["stock:i64"]))
        .unwrap();

    // Assert
    let migration = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.to_string_lossy()
                .ends_with("_anadir_stock_a_productos.sql")
        })
        .expect("the migration that adds the field");
    let sql = fs::read_to_string(migration).unwrap();
    assert!(
        sql.contains("ALTER TABLE productos ADD COLUMN stock BIGINT NOT NULL DEFAULT 0;"),
        "{sql}"
    );
    assert!(read(&output, REPOSITORIO).contains("nombre, precio, stock"));

    cleanup(&dir);
}

#[test]
fn should_refuse_a_field_the_entity_already_has_and_write_nothing() {
    // Arrange
    let (dir, output) = producto_project(
        "campo_repeated",
        in_memory,
        &["nombre:String", "precio:i64"],
    );
    let before = read(&output, MODELO);

    // Act
    let err =
        crate::generators::add_field::run_add_fields("Producto", &output, &fields(&["precio:i64"]))
            .unwrap_err()
            .to_string();

    // Assert
    assert!(err.contains("precio"), "{err}");
    assert_eq!(read(&output, MODELO), before);

    cleanup(&dir);
}

#[test]
fn should_refuse_an_entity_that_is_not_declared() {
    // Arrange
    let (dir, output) = producto_project("campo_undeclared", in_memory, &["nombre:String"]);

    // Act
    let err =
        crate::generators::add_field::run_add_fields("Cliente", &output, &fields(&["stock:i64"]))
            .unwrap_err()
            .to_string();

    // Assert
    assert!(err.contains("puerto generar scaffold Cliente"), "{err}");

    cleanup(&dir);
}

// ── 36.1: a project after `devenv shell` ─────────────────────────────────────

#[cfg(unix)]
#[test]
fn should_add_the_fields_in_a_project_with_a_devenv_profile() {
    // Arrange: what `devenv shell` leaves, links into the nix store (a directory and a file).
    let (dir, output) = producto_project("campo_devenv", in_memory, &["nombre:String"]);
    let store = dir.join("store");
    fs::create_dir_all(store.join("perfil")).unwrap();
    fs::write(store.join("fichero"), "x").unwrap();
    fs::create_dir_all(output.join(".devenv/gc")).unwrap();
    std::os::unix::fs::symlink(store.join("perfil"), output.join(".devenv/profile")).unwrap();
    std::os::unix::fs::symlink(store.join("fichero"), output.join(".devenv/gc/shell")).unwrap();
    std::os::unix::fs::symlink(store.join("perfil"), output.join("enlace")).unwrap();

    // Act
    let result =
        crate::generators::add_field::run_add_fields("Producto", &output, &fields(&["stock:i64"]));

    // Assert
    assert!(result.is_ok(), "{:?}", result.map_err(|e| e.to_string()));
    assert!(read(&output, MODELO).contains("pub stock: i64,"));

    cleanup(&dir);
}
