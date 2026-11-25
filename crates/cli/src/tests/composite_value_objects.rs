// Fase 31: a composite value object — `Direccion { calle, ciudad, cp }` — shared, one column per
// field.
use super::*;

const DIRECCION: &[&str] = &[
    "calle:String",
    "ciudad:String",
    "cp:opt:String",
    "numero:i64",
];

fn direccion_args() -> Vec<String> {
    DIRECCION.iter().map(|a| a.to_string()).collect()
}

/// A project dir with only a `puerto.toml`.
fn manifest_dir(name: &str) -> PathBuf {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("puerto.toml"), "[proyecto]\nnombre = \"tienda\"\n").unwrap();
    dir
}

fn declare(dir: &Path, args: &[&str]) -> Result<(), String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    scaffold::run_composite_value_object("Direccion", &args, None, dir).map_err(|e| e.to_string())
}

// ── Declaring it ────────────────────────────────────────────────────────────

#[test]
fn should_declare_a_composite_value_object_with_one_table_per_field() {
    let dir = manifest_dir("composite_declare");

    scaffold::run_composite_value_object("Direccion", &direccion_args(), None, &dir).unwrap();

    let written = fs::read_to_string(dir.join("puerto.toml")).unwrap();
    assert!(written.contains("[[objeto_valor.campos]]"), "{written}");
    assert!(!written.contains("tipo = \"\""), "{written}");
    let vo = &puerto_toml::read(&dir).unwrap().value_object[0];
    assert!(vo.inner_type.is_empty());
    let fields: Vec<(&str, &str)> = vo
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.field_type.as_str()))
        .collect();
    assert_eq!(
        fields,
        [
            ("calle", "String"),
            ("ciudad", "String"),
            ("cp", "Option<String>"),
            ("numero", "i64")
        ]
    );
    cleanup(&dir);
}

#[test]
fn should_refuse_a_composite_value_object_with_a_repeated_field() {
    let dir = manifest_dir("composite_repeated");

    let err = declare(&dir, &["calle:String", "calle:String"]).unwrap_err();

    assert!(err.contains("repetido"), "{err}");
    cleanup(&dir);
}

#[test]
fn should_refuse_a_composite_value_object_whose_field_is_not_a_plain_primitive() {
    for (args, case) in [
        (&["calle:String!"][..], "único"),
        (&["etiquetas:vec:String"][..], "vec"),
        (&["email:Email:String"][..], "objeto valor"),
        (&["cliente_id:ref:Cliente"][..], "referencia"),
        (&["alta:DateTime"][..], "DateTime"),
    ] {
        let dir = manifest_dir("composite_part_kind");

        let err = declare(&dir, args).unwrap_err();

        assert!(err.contains("el campo"), "{case}: {err}");
        cleanup(&dir);
    }
}

#[test]
fn should_refuse_a_composite_value_object_with_an_example() {
    let dir = manifest_dir("composite_example");

    let err =
        scaffold::run_composite_value_object("Direccion", &direccion_args(), Some("Mayor 1"), &dir)
            .unwrap_err()
            .to_string();

    assert!(err.contains("ejemplo"), "{err}");
    cleanup(&dir);
}

#[test]
fn should_refuse_a_field_named_new_in_a_composite_value_object() {
    let dir = manifest_dir("composite_new");

    let err = declare(&dir, &["new:String"]).unwrap_err();

    assert!(err.contains("constructor"), "{err}");
    cleanup(&dir);
}

// ── Using it ────────────────────────────────────────────────────────────────

/// `puerto validar` on a manifest declaring `Direccion` and a `Cliente` holding `cliente_field`.
fn validate_cliente_with(name: &str, project_extra: &str, cliente_field: &str) -> String {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        format!(
            r#"[proyecto]
nombre = "tienda"
{project_extra}

[[objeto_valor]]
nombre = "Direccion"

[[objeto_valor.campos]]
nombre = "calle"
tipo = "String"

[[entidad]]
nombre = "Cliente"
casos_de_uso = ["crear_cliente"]

[[entidad.campos]]
{cliente_field}
"#
        ),
    )
    .unwrap();
    let result = validate::run_validate(&dir).map_err(|e| e.to_string());
    cleanup(&dir);
    result.err().unwrap_or_default()
}

#[test]
fn should_validate_a_field_holding_a_composite_value_object() {
    let errors = validate_cliente_with(
        "composite_validate_ok",
        "",
        "nombre = \"direccion\"\ntipo = \"Direccion\"\nobjeto_valor = \"Direccion\"",
    );

    assert!(!errors.contains("direccion"), "{errors}");
}

#[test]
fn should_refuse_an_optional_or_unique_composite_value_object() {
    for (field, case) in [
        (
            "nombre = \"direccion\"\ntipo = \"Option<Direccion>\"\nobjeto_valor = \"Direccion\"",
            "obligatorio",
        ),
        (
            "nombre = \"direccion\"\ntipo = \"Direccion\"\nobjeto_valor = \"Direccion\"\nunico = true",
            "único",
        ),
    ] {
        let errors = validate_cliente_with("composite_validate_shape", "", field);

        assert!(errors.contains(case), "{case}: {errors}");
    }
}

#[test]
fn should_refuse_a_composite_column_that_takes_another_fields_name() {
    let errors = validate_cliente_with(
        "composite_validate_column",
        "",
        "nombre = \"direccion\"\ntipo = \"Direccion\"\nobjeto_valor = \"Direccion\"\n\n\
         [[entidad.campos]]\nnombre = \"direccion_calle\"\ntipo = \"String\"",
    );

    assert!(errors.contains("'direccion_calle'"), "{errors}");
}

// ── Scaffolding it ──────────────────────────────────────────────────────────

/// A project with `Direccion` declared and a CRUD `Cliente { nombre, direccion: Direccion }`.
fn cliente_project(name: &str, db: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("tienda".into()), db, &dir).unwrap();
    scaffold::run_composite_value_object("Direccion", &direccion_args(), None, &output).unwrap();
    let shared = puerto_toml::read(&output).unwrap().value_object;
    let fields = puerto_toml::apply_shared_vo_inference(
        vec![
            puerto_toml::parse_field_arg("nombre:String").unwrap(),
            puerto_toml::parse_field_arg("direccion:Direccion").unwrap(),
        ],
        &shared,
    );
    scaffold::run_scaffold("Cliente", &output, &fields, OverwritePolicy::Ask).unwrap();
    (dir, output)
}

fn read(output: &Path, path: &str) -> String {
    fs::read_to_string(output.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn should_write_the_composite_struct_and_its_error_in_nucleo() {
    let (dir, output) = cliente_project("composite_nucleo", false);

    let values = read(&output, "nucleo/src/valores.rs");
    assert!(values.contains("pub struct Direccion {"), "{values}");
    assert!(values.contains("    calle: String,"), "{values}");
    assert!(values.contains("    cp: Option<String>,"), "{values}");
    assert!(
        values.contains("return Err(ErrorDireccion::Vacio(\"calle\"));"),
        "{values}"
    );
    assert!(
        values.contains("pub fn cp(&self) -> Option<&str> {"),
        "{values}"
    );
    assert!(
        values.contains("fn deberia_rechazar_direccion_cuando_ciudad_esta_vacio()"),
        "{values}"
    );
    let errors = read(&output, "nucleo/src/errores.rs");
    assert!(
        errors.contains("#[error(\"nucleo.direccion.{0}_vacio\")]\n    Vacio(&'static str),"),
        "{errors}"
    );
    cleanup(&dir);
}

#[test]
fn should_reject_a_composite_through_validation_with_no_variant_of_its_own() {
    let (dir, output) = cliente_project("composite_domain", false);

    let domain_errors = read(&output, "contextos/cliente/dominio/src/errores.rs");
    assert!(
        !domain_errors.contains("DireccionInvalido"),
        "{domain_errors}"
    );
    let rest_errors = read(&output, "contextos/cliente/rest/src/errores.rs");
    assert!(!rest_errors.contains("DireccionInvalido"), "{rest_errors}");
    for uc in ["crear_cliente", "actualizar_cliente"] {
        let src = read(
            &output,
            &format!("contextos/cliente/aplicacion/src/{uc}.rs"),
        );
        assert!(
            src.contains("ErrorCliente::Validacion(format!(\"direccion_{campo}_vacio\"))"),
            "{uc}: {src}"
        );
        assert!(src.contains("pub direccion_calle: String,"), "{uc}: {src}");
        assert!(
            src.contains("pub direccion_cp: Option<String>,"),
            "{uc}: {src}"
        );
        assert!(!src.contains("pub direccion: "), "{uc}: {src}");
    }
    cleanup(&dir);
}

#[test]
fn should_store_a_composite_in_one_column_per_field() {
    let (dir, output) = cliente_project("composite_postgres", true);

    let row = read(&output, "contextos/cliente/infraestructura/src/fila.rs");
    assert!(row.contains("pub direccion_calle: String,"), "{row}");
    assert!(row.contains("pub direccion_cp: Option<String>,"), "{row}");
    assert!(
        row.contains("direccion_calle: entidad.direccion.calle().to_string(),"),
        "{row}"
    );
    let migration = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().ends_with("_crear_tabla_cliente.sql"))
        .map(|p| fs::read_to_string(p).unwrap())
        .unwrap();
    assert!(
        migration.contains("    direccion_calle TEXT NOT NULL,\n"),
        "{migration}"
    );
    assert!(
        migration.contains("    direccion_cp TEXT,\n"),
        "{migration}"
    );
    assert!(
        migration.contains("    direccion_numero BIGINT NOT NULL,\n"),
        "{migration}"
    );
    let repo = read(
        &output,
        "contextos/cliente/infraestructura/src/repositorio.rs",
    );
    assert!(repo.contains("direccion_calle, direccion_ciudad"), "{repo}");
    cleanup(&dir);
}

#[test]
fn should_nest_a_composite_in_the_api_as_its_own_dto() {
    let (dir, output) = cliente_project("composite_api", false);

    let dto = read(&output, "contextos/cliente/rest/src/dto.rs");
    assert!(dto.contains("pub struct DtoDireccionCliente {"), "{dto}");
    assert!(dto.contains("pub direccion: DtoDireccionCliente,"), "{dto}");
    assert!(
        dto.contains("calle: entidad.direccion.calle().to_string(),"),
        "{dto}"
    );
    let routes = read(&output, "contextos/cliente/rest/src/rutas.rs");
    assert!(
        routes.contains("direccion_calle: cuerpo.direccion.calle.clone(),"),
        "{routes}"
    );
    assert!(
        routes.contains("direccion_numero: cuerpo.direccion.numero,"),
        "{routes}"
    );
    cleanup(&dir);
}

#[test]
fn should_edit_a_composite_in_a_fieldset_with_one_input_per_field() {
    let (dir, output) = cliente_project("composite_web", false);

    let form = read(
        &output,
        "web/src/contextos/cliente/vistas/formulario-cliente.tsx",
    );
    assert!(
        form.contains("<legend className=\"fieldset-legend\">Dirección</legend>"),
        "{form}"
    );
    assert!(form.contains("  direccionCalle: string;"), "{form}");
    assert!(
        form.contains("<ErrorCampo problema={problema} campo=\"direccionCalle\" />"),
        "{form}"
    );
    assert!(
        form.contains("    direccion: {\n      calle: valores.direccionCalle,"),
        "{form}"
    );
    let messages = read(&output, "web/src/contextos/cliente/mensajes.ts");
    assert!(
        messages.contains("\"cliente.validacion.direccion_calle_vacio\": \"direccionCalle\""),
        "{messages}"
    );
    assert!(!messages.contains("direccion_invalido"), "{messages}");
    let detail = read(
        &output,
        "web/src/contextos/cliente/vistas/detalle-cliente.tsx",
    );
    assert!(
        detail.contains("<dd>{unirCampos(cliente.direccion)}</dd>"),
        "{detail}"
    );
    cleanup(&dir);
}
