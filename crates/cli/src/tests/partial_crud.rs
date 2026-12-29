//! `scaffold --sin <casos>` (Fase 46.2). What the generated files say is in the snapshots of
//! `REFERENCES_AUTH`, `EVERY_TYPE` and `EVENTS_ALL`; here, what is refused and what is kept.

use super::*;
use crate::generators::{application, presentation};
use crate::puerto_toml::Field;

fn scaffold_without(
    dir: &Path,
    name: &str,
    fields: &[Field],
    without: &[&str],
    overwrite: OverwritePolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let without: Vec<String> = without.iter().map(|w| w.to_string()).collect();
    scaffold::run_scaffold_with_options(
        name,
        dir,
        fields,
        overwrite,
        &scaffold::ScaffoldAccess::default(),
        &scaffold::EntityShape::default().with_left_out(&without),
    )
}

fn project(name: &str) -> PathBuf {
    let dir = temp_dir(name);
    cleanup(&dir);
    scaffolding::setup_puerto_stubs(&dir);
    dir
}

fn use_cases(dir: &Path, name: &str) -> Vec<String> {
    puerto_toml::read(dir)
        .unwrap()
        .entity
        .into_iter()
        .find(|e| e.name == name)
        .map(|e| e.use_cases)
        .unwrap_or_default()
}

const UPDATE: &str = "contextos/voto/aplicacion/src/actualizar_voto.rs";

/// The verb and the whole name are the same use case; without the block saying it, a later
/// scaffold would write it back.
#[test]
fn a_left_out_write_stays_out_of_the_block_and_of_a_forced_scaffold() {
    let dir = project("sin_queda_fuera");

    scaffold_without(
        &dir,
        "Voto",
        &[],
        &["actualizar", "borrar_voto"],
        OverwritePolicy::Ask,
    )
    .unwrap();
    let expected = ["crear_voto", "obtener_voto", "listar_votos"];
    assert_eq!(use_cases(&dir, "Voto"), expected);

    scaffold_without(&dir, "Voto", &[], &[], OverwritePolicy::Force).unwrap();
    assert_eq!(use_cases(&dir, "Voto"), expected);
    assert!(!dir.join(UPDATE).exists());

    cleanup(&dir);
}

/// The layers one by one read the block too: `aplicacion` wrote the five whatever it said.
#[test]
fn a_single_layer_writes_only_the_use_cases_of_the_block() {
    let dir = project("sin_por_capas");
    scaffold_without(&dir, "Voto", &[], &["actualizar"], OverwritePolicy::Ask).unwrap();

    application::run_generate_application("Voto", &dir, OverwritePolicy::Force).unwrap();
    presentation::run_generate_presentation("Voto", &dir, OverwritePolicy::Force).unwrap();

    assert!(!dir.join(UPDATE).exists());
    let routes = fs::read_to_string(dir.join("contextos/voto/rest/src/rutas.rs")).unwrap();
    assert!(!routes.contains("actualizar"), "{routes}");

    cleanup(&dir);
}

#[test]
fn generar_campo_does_not_bring_a_left_out_write_back() {
    let dir = temp_dir("sin_y_campo");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("sin-y-campo", &dir).unwrap();
    scaffold_without(&output, "Voto", &[], &["actualizar"], OverwritePolicy::Ask).unwrap();
    crate::generators::format::format_project(&output).unwrap();

    let field = puerto_toml::parse_field_arg("peso:i64").unwrap();
    crate::generators::add_field::run_add_fields(
        "Voto",
        &output,
        &[field],
        &scaffold::EntityShape::default(),
    )
    .unwrap();

    assert!(!output.join(UPDATE).exists());
    let detail = "web/src/contextos/voto/contenedores/detalle-voto.tsx";
    let detail = fs::read_to_string(output.join(detail)).unwrap();
    assert!(!detail.contains("Editar"), "{detail}");
    assert_eq!(
        use_cases(&output, "Voto"),
        ["crear_voto", "obtener_voto", "listar_votos", "borrar_voto"]
    );

    cleanup(&dir);
}

/// What an app that leaves CRUD behind does to `entity`: its `obtener` goes, by hand, from the
/// application, the wiring, the block and the web, with its screens. Not from `rutas.rs`.
pub(super) fn lose_obtener(output: &Path, entity: &str) {
    let snake = crate::generators::naming::pascal_to_snake(entity);
    let uc = format!("obtener_{snake}");
    let src = format!("contextos/{snake}/aplicacion/src");
    fs::remove_file(output.join(format!("{src}/{uc}.rs"))).unwrap();
    let lib = output.join(format!("{src}/lib.rs"));
    let modules = fs::read_to_string(&lib).unwrap();
    fs::write(&lib, modules.replace(&format!("pub mod {uc};\n"), "")).unwrap();
    let casos = output.join(format!("presentacion/cableado/src/{snake}/casos.rs"));
    let wiring = fs::read_to_string(&casos).unwrap();
    let start = wiring.find(&format!("pub fn {uc}(")).unwrap();
    let end = start + wiring[start..].find("\n}\n").unwrap() + "\n}\n".len();
    fs::write(&casos, format!("{}{}", &wiring[..start], &wiring[end..])).unwrap();
    let kebab = snake.replace('_', "-");
    fs::remove_dir_all(output.join(format!("web/src/contextos/{kebab}"))).unwrap();

    let mut config = puerto_toml::read(output).unwrap();
    for block in config.entity.iter_mut().filter(|e| e.name == entity) {
        block.use_cases.retain(|declared| *declared != uc);
    }
    puerto_toml::write(output, &config).unwrap();
    crate::generators::bootstrap::regenerate_bootstrap(output).unwrap();
}

/// 52.2: what the entity lacks does not come back with the field, in any layer. A link to its form
/// reached the screens of the entity it refers to, and its route is gone.
#[test]
fn generar_campo_works_on_an_entity_without_obtener_and_brings_nothing_else() {
    // Arrange
    let dir = temp_dir("campo_sin_obtener");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("campo-sin-obtener", &dir).unwrap();
    scaffold_without(&output, "Cliente", &[], &[], OverwritePolicy::Ask).unwrap();
    let fields = [puerto_toml::parse_field_arg("texto:String").unwrap()];
    scaffold_without(
        &output,
        "Voto",
        &fields,
        &["actualizar", "borrar"],
        OverwritePolicy::Ask,
    )
    .unwrap();
    crate::generators::format::format_project(&output).unwrap();
    lose_obtener(&output, "Voto");
    let before = crate::tree::snapshot(&output).unwrap();

    // Act
    let fields = [
        "estado:Estado:enum:Abierto/Cerrado",
        "cliente_id:ref:Cliente",
    ]
    .map(|arg| puerto_toml::parse_field_arg(arg).unwrap());
    crate::generators::add_field::run_add_fields(
        "Voto",
        &output,
        &fields,
        &scaffold::EntityShape::default(),
    )
    .unwrap();

    // Assert
    assert_eq!(use_cases(&output, "Voto"), ["crear_voto", "listar_votos"]);
    let after = crate::tree::snapshot(&output).unwrap();
    let changed: Vec<String> = crate::tree::changes(&before, &after)
        .into_iter()
        .map(|(path, _)| path.display().to_string())
        .collect();
    let elsewhere: Vec<&String> = changed
        .iter()
        .filter(|path| !path.starts_with("contextos/voto/"))
        .collect();
    assert_eq!(elsewhere, ["puerto.toml", "web/src/pruebas/voto.ts"]);
    assert!(changed.contains(&"contextos/voto/rest/src/dto.rs".to_string()));
    assert!(!changed.iter().any(|path| path.contains("obtener")));
    let report = crate::commands::validate::report(&output).unwrap();
    assert!(report.valid, "{:?}", report.errors);

    cleanup(&dir);
}

/// 52.2: a file is uploaded with the permissions of `actualizar` and downloaded with those of
/// `obtener`: without them, its routes would not compile.
#[test]
fn generar_campo_refuses_a_file_on_an_entity_without_actualizar() {
    let dir = project("campo_fichero_sin_actualizar");
    scaffold_without(&dir, "Voto", &[], &["actualizar"], OverwritePolicy::Ask).unwrap();
    let before = fs::read_to_string(dir.join("puerto.toml")).unwrap();

    let err = crate::generators::add_field::run_add_fields(
        "Voto",
        &dir,
        &[puerto_toml::parse_field_arg("foto:fichero").unwrap()],
        &scaffold::EntityShape::default(),
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("es un fichero"), "{err}");
    assert_eq!(before, fs::read_to_string(dir.join("puerto.toml")).unwrap());
    cleanup(&dir);
}

/// Refused before the first byte: `puerto.toml` is as it was.
#[test]
fn a_wrong_sin_is_refused_and_leaves_nothing_behind() {
    let dir = project("sin_rechazos");
    let before = fs::read_to_string(dir.join("puerto.toml")).unwrap();
    let file = [puerto_toml::parse_field_arg("foto:fichero").unwrap()];

    for (without, fields, says) in [
        ("obtener", &[][..], "'obtener' se genera siempre"),
        ("listar_votos", &[][..], "'listar_votos' se genera siempre"),
        ("publicar", &[][..], "'publicar' no es"),
        ("actualizar", &file[..], "es un fichero"),
    ] {
        let err = scaffold_without(&dir, "Voto", fields, &[without], OverwritePolicy::Ask)
            .unwrap_err()
            .to_string();
        assert!(err.contains(says), "{without}: {err}");
        assert_eq!(
            fs::read_to_string(dir.join("puerto.toml")).unwrap(),
            before,
            "{without}"
        );
        assert!(!dir.join("contextos/voto").exists(), "{without}");
    }

    cleanup(&dir);
}

/// Its files may hold hand-written code, and `--forzar` rewrites files, it does not delete them.
#[test]
fn leaving_out_a_use_case_the_entity_has_is_refused() {
    let dir = project("sin_ya_esta");
    scaffold_without(&dir, "Voto", &[], &[], OverwritePolicy::Ask).unwrap();

    let err = scaffold_without(&dir, "Voto", &[], &["actualizar"], OverwritePolicy::Force)
        .unwrap_err()
        .to_string();

    assert!(err.contains("Voto ya tiene actualizar_voto"), "{err}");
    assert!(dir.join(UPDATE).exists());

    cleanup(&dir);
}

/// A stub named like it would pass for the CRUD one: the routes and the form would come to expect it.
#[test]
fn a_custom_use_case_cannot_take_the_name_of_a_left_out_one() {
    let dir = project("sin_y_caso");
    scaffold_without(&dir, "Voto", &[], &["actualizar"], OverwritePolicy::Ask).unwrap();

    let err = scaffold::run_use_case("Voto", "actualizar_voto", &dir)
        .unwrap_err()
        .to_string();

    assert!(err.contains("scaffold Voto --forzar"), "{err}");
    assert!(!dir.join(UPDATE).exists());

    cleanup(&dir);
}
