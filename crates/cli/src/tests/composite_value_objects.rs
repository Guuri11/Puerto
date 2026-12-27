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
