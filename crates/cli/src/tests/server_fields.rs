// Fase 27.17: fields the server sets — `por_defecto` (a value on create) and `generado` (the
// domain makes it up). Neither is in what `crear` asks for.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn project(name: &str, web: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            no_db: true,
            no_web: !web,
            no_portada: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const FIELDS: [&str; 3] = [
    "titular:String",
    "estado:EstadoEntrada:enum:Pendiente/Confirmada/Anulada",
    "codigo:CodigoEntrada:String!",
];

fn shape(defaults: &[&str], generated: &[&str]) -> scaffold::EntityShape {
    let strings = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    scaffold::EntityShape::default().with_server_set(&strings(defaults), &strings(generated))
}

fn scaffold_entrada(output: &Path, shape: &scaffold::EntityShape) -> Result<(), String> {
    let fields: Vec<puerto_toml::Field> = FIELDS
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold_with_options(
        "Entrada",
        output,
        &fields,
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
        shape,
    )
    .map_err(|e| e.to_string())
}

fn field(output: &Path, name: &str) -> puerto_toml::Field {
    puerto_toml::read(output)
        .unwrap()
        .entity
        .into_iter()
        .find(|e| e.name == "Entrada")
        .unwrap()
        .fields
        .into_iter()
        .find(|f| f.name == name)
        .unwrap()
}

#[test]
fn scaffold_records_the_fields_the_server_sets_and_a_rescaffold_keeps_them() {
    let (dir, output) = project("server_fields_manifest", false);

    scaffold_entrada(&output, &shape(&["estado=Pendiente"], &["codigo"])).unwrap();

    assert_eq!(
        field(&output, "estado").default.as_deref(),
        Some("Pendiente")
    );
    assert!(field(&output, "codigo").generated);
    let manifest = read(&output, "puerto.toml");
    assert!(
        manifest.contains("por_defecto = \"Pendiente\""),
        "{manifest}"
    );
    assert!(manifest.contains("generado = true"), "{manifest}");

    scaffold_entrada(&output, &scaffold::EntityShape::default()).unwrap();
    assert_eq!(
        field(&output, "estado").default.as_deref(),
        Some("Pendiente")
    );
    assert!(field(&output, "codigo").generated);
    cleanup(&dir);
}

#[test]
fn scaffold_refuses_a_server_set_field_it_cannot_set_before_writing() {
    let (dir, output) = project("server_fields_refusals", false);
    let manifest = read(&output, "puerto.toml");

    for (defaults, generated, expected) in [
        (&["nada=1"][..], &[][..], "nada"),
        (&["estado=Borrado"][..], &[][..], "Borrado"),
        (&["titular="][..], &[][..], "titular"),
        (&[][..], &["titular"][..], "titular"),
        (&[][..], &["estado"][..], "estado"),
        // 50.3: every row with the same value of a unique field.
        (&["codigo=ABC"][..], &["codigo"][..], "codigo"),
    ] {
        let err = scaffold_entrada(&output, &shape(defaults, generated)).unwrap_err();
        assert!(err.contains(expected), "{defaults:?} {generated:?}: {err}");
        assert_eq!(read(&output, "puerto.toml"), manifest);
    }
    assert!(!output.join("contextos/entrada").exists());
    cleanup(&dir);
}

#[test]
fn validate_rejects_a_generated_field_that_is_not_a_unique_string() {
    let dir = temp_dir("server_fields_validate");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "my-app"

[[entidad]]
nombre = "Entrada"
casos_de_uso = []

[[entidad.campos]]
nombre = "plazas"
tipo = "i64"
generado = true

[[entidad.campos]]
nombre = "activa"
tipo = "bool"
por_defecto = "quizas"
"#,
    )
    .unwrap();

    let err = validate::run_validate(&dir).unwrap_err().to_string();

    assert!(err.contains("plazas"), "{err}");
    assert!(err.contains("activa"), "{err}");
    cleanup(&dir);
}

// ── 50.3: a field only the entity's methods change ──────────────────────────

/// The structs a request is read into, and what the use cases take.
fn asked_for(output: &Path) -> String {
    let dto = read(output, "contextos/entrada/rest/src/dto.rs");
    ["PeticionCrearEntrada", "PeticionActualizarEntrada"]
        .iter()
        .map(|name| {
            let (_, body) = dto.split_once(&format!("pub struct {name} {{")).unwrap();
            body.split_once("\n}").unwrap().0
        })
        .collect()
}

#[test]
fn a_generated_field_with_a_default_is_in_no_request_and_a_rescaffold_keeps_it() {
    let (dir, output) = project("server_fields_state", false);

    scaffold_entrada(&output, &shape(&["estado=Pendiente"], &["estado"])).unwrap();
    scaffold_entrada(&output, &scaffold::EntityShape::default()).unwrap();

    let estado = field(&output, "estado");
    assert!(estado.generated);
    assert_eq!(estado.default.as_deref(), Some("Pendiente"));
    assert!(!asked_for(&output).contains("estado"));
    assert!(asked_for(&output).contains("titular"));
    // Its value is in puerto.toml: there is nothing to make up.
    assert!(
        !output
            .join("contextos/entrada/dominio/src/generados.rs")
            .exists()
    );
    validate::run_validate(&output).unwrap();
    cleanup(&dir);
}

#[test]
fn generar_campo_takes_a_field_out_of_the_requests_and_keeps_what_was_written_by_hand() {
    let (dir, output) = project("server_fields_campo", false);
    // `titular` already has a default of its own: naming `estado` does not take it away.
    scaffold_entrada(&output, &shape(&["titular=Ana"], &[])).unwrap();
    crate::generators::format::format_project(&output).unwrap();
    let model = output.join("contextos/entrada/dominio/src/modelo.rs");
    let by_hand = format!(
        "{}// una regla escrita a mano\n",
        fs::read_to_string(&model).unwrap()
    );
    fs::write(&model, &by_hand).unwrap();

    crate::generators::add_field::run_add_fields(
        "Entrada",
        &output,
        &[],
        &shape(&["estado=Pendiente"], &["estado"]),
    )
    .unwrap();

    assert!(field(&output, "estado").generated);
    assert_eq!(field(&output, "titular").default.as_deref(), Some("Ana"));
    assert!(!asked_for(&output).contains("estado"));
    assert_eq!(fs::read_to_string(&model).unwrap(), by_hand);
    assert!(!output.join("migraciones").exists());
    validate::run_validate(&output).unwrap();
    cleanup(&dir);
}

#[test]
fn generar_campo_refuses_a_server_set_field_it_cannot_set_before_writing() {
    let (dir, output) = project("server_fields_campo_no", false);
    scaffold_entrada(&output, &scaffold::EntityShape::default()).unwrap();
    let manifest = read(&output, "puerto.toml");

    for (defaults, generated, expected) in [
        (&[][..], &[][..], "faltan los campos"),
        (&[][..], &["nada"][..], "'nada' no es un campo de Entrada"),
        (&[][..], &["estado"][..], "estado"),
        (&["estado=Borrada"][..], &["estado"][..], "Borrada"),
    ] {
        let err = crate::generators::add_field::run_add_fields(
            "Entrada",
            &output,
            &[],
            &shape(defaults, generated),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains(expected), "{defaults:?} {generated:?}: {err}");
        assert_eq!(read(&output, "puerto.toml"), manifest);
    }
    cleanup(&dir);
}

#[test]
fn a_transition_says_what_the_put_still_changes_past_its_rule() {
    let (dir, output) = project("server_fields_transition", false);
    let note = |output: &Path| {
        let entity = puerto_toml::read(output).unwrap().entity;
        let entrada = entity.iter().find(|e| e.name == "Entrada").unwrap();
        crate::generators::transition::state_the_put_changes(entrada, "confirmar")
    };

    scaffold_entrada(&output, &scaffold::EntityShape::default()).unwrap();
    let said = note(&output).unwrap();
    assert!(
        said.contains(
            "puerto generar campo Entrada --generado estado --por-defecto estado=Pendiente"
        ),
        "{said}"
    );

    scaffold_entrada(&output, &shape(&["estado=Pendiente"], &["estado"])).unwrap();
    assert_eq!(note(&output), None);
    cleanup(&dir);
}
