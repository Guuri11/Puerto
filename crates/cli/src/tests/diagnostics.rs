//! Fase 37.3: an error of what was typed is told the way rustc tells it — what is wrong, where
//! (the argument, `^^^` under the bad part), an `ayuda:` with the fix and a `nota:` with what is
//! valid.
use super::*;
use crate::diagnostics;

fn fields_error(dir: &Path, raw: &[&str]) -> String {
    let raw: Vec<String> = raw.iter().map(|s| s.to_string()).collect();
    crate::parse_cli_fields(dir, &raw)
        .expect_err("the fields are wrong")
        .to_string()
}

fn no_project() -> PathBuf {
    let dir = temp_dir("diagnostics_no_project");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn project_with(toml: &str, name: &str) -> PathBuf {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("puerto.toml"), toml).unwrap();
    dir
}

#[test]
fn an_unknown_type_is_told_in_the_syntax_of_the_cli_with_the_similar_one() {
    let err = fields_error(&no_project(), &["precio:opt:i46"]);

    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines[0], "tipo desconocido `i46` en el campo `precio`",
        "{err}"
    );
    assert_eq!(lines[1], "  --> precio:opt:i46", "{err}");
    assert_eq!(lines[2], "                 ^^^", "{err}");
    assert_eq!(lines[3], "  = ayuda: ¿querías decir `i64`?", "{err}");
    assert!(
        lines[4].starts_with("  = nota: los tipos: String, i64, bool, f64, Uuid, DateTime, map"),
        "{err}"
    );
    assert!(!err.contains("Option<"), "{err}");
}

#[test]
fn a_type_with_nothing_similar_has_the_note_and_no_help() {
    let err = fields_error(&no_project(), &["precio:zzzz"]);

    assert!(err.starts_with("tipo desconocido `zzzz`"), "{err}");
    assert!(!err.contains("= ayuda:"), "{err}");
    assert!(err.contains("= nota: los tipos:"), "{err}");
}

#[test]
fn a_known_type_the_modifier_does_not_take_says_what_it_takes() {
    let err = fields_error(&no_project(), &["etiquetas:vec:bool"]);

    assert!(
        err.starts_with("tipo no admitido `vec:bool` en el campo `etiquetas`"),
        "{err}"
    );
    assert!(err.contains("= nota: con vec:, String o i64"), "{err}");
    assert!(!err.contains("querías decir"), "{err}");
}

#[test]
fn a_misspelt_shared_value_object_suggests_the_declared_one() {
    let dir = project_with(
        "[proyecto]\nnombre = \"tienda\"\n\n[[objeto_valor]]\nnombre = \"Email\"\ntipo = \"String\"\n",
        "diagnostics_shared_vo",
    );

    let err = fields_error(&dir, &["email:Emial"]);
    assert!(err.contains("= ayuda: ¿querías decir `Email`?"), "{err}");

    let err = fields_error(&dir, &["pais:Pais"]);
    assert!(
        err.contains("= ayuda: si `Pais` es un objeto valor compartido, se declara antes: `puerto generar objeto-valor Pais <tipo>`"),
        "{err}"
    );
    cleanup(&dir);
}

#[test]
fn a_misspelt_modifier_points_at_it_and_suggests_the_word() {
    let err = puerto_toml::parse_field_arg("nota:otp:String").unwrap_err();

    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines[1], "  --> nota:otp:String", "{err}");
    assert_eq!(lines[2], "           ^^^", "{err}");
    assert!(err.contains("= ayuda: ¿querías decir `opt`?"), "{err}");
}

#[test]
fn a_field_without_a_type_shows_where_it_goes() {
    for arg in ["precio", "precio:"] {
        let err = puerto_toml::parse_field_arg(arg).unwrap_err();
        assert!(
            err.starts_with("falta el tipo del campo `precio`"),
            "{arg}: {err}"
        );
        assert!(
            err.contains("= ayuda: un campo es nombre:tipo, p. ej. `precio:String`"),
            "{arg}: {err}"
        );
    }
}

#[test]
fn a_name_in_the_wrong_case_suggests_it_in_the_right_one() {
    let field = puerto_toml::parse_field_arg("Precio:i64").unwrap_err();
    assert!(field.contains("  --> Precio:i64\n      ^^^^^^"), "{field}");
    assert!(
        field.contains("= ayuda: en snake_case: `precio`"),
        "{field}"
    );

    let vo = puerto_toml::parse_field_arg("nombre:nombre:opt:String").unwrap_err();
    assert!(vo.contains("= ayuda: en PascalCase: `Nombre`"), "{vo}");

    let variant = puerto_toml::parse_field_arg("estado:Estado:enum:Activo/inactivo").unwrap_err();
    assert!(
        variant.contains("= ayuda: en PascalCase: `Inactivo`"),
        "{variant}"
    );

    let entity = crate::validation::validate_entity_name("linea_pedido").unwrap_err();
    assert!(
        entity.contains("= ayuda: en PascalCase: `LineaPedido`"),
        "{entity}"
    );

    let action = crate::validation::validate_use_case_name("PublicarProducto").unwrap_err();
    assert!(
        action.contains("= ayuda: en snake_case: `publicar_producto`"),
        "{action}"
    );
}

#[test]
fn an_unknown_entity_suggests_the_similar_one_or_how_to_make_it() {
    let dir = project_with(
        "[proyecto]\nnombre = \"tienda\"\n\n[[entidad]]\nnombre = \"Saludo\"\ncasos_de_uso = []\n\n[[entidad]]\nnombre = \"Producto\"\ncasos_de_uso = []\n",
        "diagnostics_entity",
    );

    let close = crate::commands::list::require_entity(&dir, "Salud", "scaffold")
        .unwrap_err()
        .to_string();
    assert!(
        close.starts_with("la entidad `Salud` no está en puerto.toml"),
        "{close}"
    );
    assert!(
        close.contains("= ayuda: ¿querías decir `Saludo`?"),
        "{close}"
    );
    assert!(
        close.contains("= nota: las entidades: Saludo, Producto"),
        "{close}"
    );

    let far = crate::commands::list::require_entity(&dir, "Zapato", "dominio")
        .unwrap_err()
        .to_string();
    assert!(!far.contains("querías decir"), "{far}");
    assert!(
        far.contains("= ayuda: una entidad nueva se empieza con `puerto generar dominio Zapato`"),
        "{far}"
    );

    assert!(crate::commands::list::require_entity(&dir, "Producto", "scaffold").is_ok());
    // What the generators take too: they PascalCase it.
    assert!(crate::commands::list::require_entity(&dir, "producto", "scaffold").is_ok());
    cleanup(&dir);
}

#[test]
fn an_unknown_type_in_puerto_toml_suggests_the_similar_one_of_the_registry() {
    let err = crate::generators::types::resolve_type("Option<i46>").unwrap_err();
    assert!(
        err.contains("= ayuda: ¿querías decir `Option<i64>`?"),
        "{err}"
    );
}

#[test]
fn validar_says_each_error_once_and_ends_with_how_many() {
    let dir = temp_dir("diagnostics_validar");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("diag-validar", &dir).unwrap();
    let toml = fs::read_to_string(output.join("puerto.toml")).unwrap().replace(
        "casos_de_uso = [\"obtener_saludo\"]",
        "casos_de_uso = [\"obtener_saludo\"]\n\n[[entidad.campos]]\nnombre = \"precio\"\ntipo = \"Option<i46>\"",
    );
    fs::write(output.join("puerto.toml"), toml).unwrap();

    let err = validate::run_validate(&output).unwrap_err().to_string();

    assert_eq!(err.matches("'Option<i46>'").count(), 1, "{err}");
    assert!(
        err.contains("= ayuda: ¿querías decir `Option<i64>`?"),
        "{err}"
    );
    assert!(
        err.lines()
            .last()
            .unwrap()
            .starts_with("error: la validación falló:"),
        "{err}"
    );
    cleanup(&dir);
}

#[test]
fn the_colours_are_only_for_a_terminal() {
    let text = "algo falla\n  --> precio:i46\n             ^^^\n  = ayuda: ¿querías decir `i64`?";

    assert_eq!(
        diagnostics::paint("error", text, false),
        format!("error: {text}")
    );
    let painted = diagnostics::paint("error", text, true);
    assert!(painted.contains("\x1b["), "{painted}");
    assert!(painted.contains("querías decir"), "{painted}");
}
