//! Fase 38: files, `foto:fichero` and `anexos:vec:fichero` (ADR-0034).

use super::*;

// ── 38.2: the syntax and what it refuses ─────────────────────────────────────

#[test]
fn should_parse_a_file_as_an_optional_fichero() {
    let field = puerto_toml::parse_field_arg("foto:fichero").unwrap();

    assert_eq!(field.field_type, "Option<Fichero>");
    assert!(field.value_object.is_none());
    assert!(field.references.is_none());
}

#[test]
fn should_parse_a_list_of_files_as_a_vec_of_fichero() {
    let field = puerto_toml::parse_field_arg("anexos:vec:fichero").unwrap();

    assert_eq!(field.field_type, "Vec<Fichero>");
}

#[test]
fn should_say_a_file_is_already_optional_when_it_is_written_with_opt() {
    let error = puerto_toml::parse_field_arg("foto:opt:fichero").unwrap_err();

    assert!(error.contains("ya es opcional"), "{error}");
    assert!(error.contains("`foto:fichero`"), "{error}");
}

#[test]
fn should_refuse_a_unique_file_or_an_optional_list_of_files() {
    for arg in [
        "foto:fichero!",
        "anexos:vec:fichero!",
        "anexos:vec:opt:fichero",
    ] {
        assert!(puerto_toml::parse_field_arg(arg).is_err(), "{arg}");
    }
}

/// A manifest with a CRUD `Documento` holding `field` (and `extra` lines in its block) and a
/// simple `Saludo`.
fn validate_documento_with(
    name: &str,
    project_extra: &str,
    entity_extra: &str,
    field: &str,
) -> Result<(), String> {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        format!(
            r#"[proyecto]
nombre = "archivo"
{project_extra}
[[entidad]]
nombre = "Saludo"
casos_de_uso = ["obtener_saludo"]

[[entidad]]
nombre = "Documento"
casos_de_uso = ["crear_documento", "obtener_documento", "listar_documentos", "actualizar_documento", "borrar_documento"]
{entity_extra}

[[entidad.campos]]
nombre = "titulo"
tipo = "String"

[[entidad.campos]]
{field}
"#
        ),
    )
    .unwrap();
    let result = validate::run_validate(&dir).map_err(|e| e.to_string());
    cleanup(&dir);
    result
}

#[test]
fn should_validate_a_file_and_a_list_of_files_on_a_crud_entity() {
    for ty in ["Option<Fichero>", "Vec<Fichero>"] {
        let result = validate_documento_with(
            "files_validate_ok",
            "",
            "",
            &format!("nombre = \"portada\"\ntipo = \"{ty}\""),
        );

        // Only the drift check (no code on disk) may complain.
        if let Err(error) = &result {
            assert!(
                !error.contains("portada") || error.contains("no tiene código"),
                "{ty}: {error}"
            );
        }
    }
}

#[test]
fn should_refuse_a_file_with_an_option_that_does_not_fit_it() {
    for (option, auth) in [
        ("unico = true", ""),
        ("privado = true", "auth = \"oidc\""),
        ("por_defecto = \"x\"", ""),
        ("generado = true", ""),
        ("ejemplo = \"x\"", ""),
        ("textos = { A = \"a\" }", ""),
    ] {
        let result = validate_documento_with(
            "files_validate_option",
            auth,
            "",
            &format!("nombre = \"portada\"\ntipo = \"Option<Fichero>\"\n{option}"),
        );

        let error = result.expect_err(option);
        assert!(error.contains("portada"), "{option}: {error}");
        assert!(error.contains("fichero"), "{option}: {error}");
    }
}

#[test]
fn should_refuse_a_file_in_the_order_the_unique_set_or_as_the_owner() {
    for (entity_extra, auth) in [
        ("orden = [\"portada\"]", ""),
        ("unicos = [[\"titulo\", \"portada\"]]", ""),
        ("propietario = \"portada\"", "auth = \"oidc\""),
    ] {
        let result = validate_documento_with(
            "files_validate_entity_option",
            auth,
            entity_extra,
            "nombre = \"portada\"\ntipo = \"Option<Fichero>\"",
        );

        let error = result.expect_err(entity_extra);
        assert!(error.contains("portada"), "{entity_extra}: {error}");
    }
}

#[test]
fn should_refuse_a_file_wrapped_in_a_value_object() {
    let result = validate_documento_with(
        "files_validate_vo",
        "",
        "",
        "nombre = \"portada\"\ntipo = \"Option<Fichero>\"\nobjeto_valor = \"Portada\"",
    );

    let error = result.unwrap_err();
    assert!(error.contains("portada"), "{error}");
}

#[test]
fn should_refuse_a_file_on_an_entity_without_actualizar() {
    let dir = temp_dir("files_validate_no_crud");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "archivo"

[[entidad]]
nombre = "Documento"
casos_de_uso = ["obtener_documento"]

[[entidad.campos]]
nombre = "portada"
tipo = "Option<Fichero>"
"#,
    )
    .unwrap();

    let result = validate::run_validate(&dir).map_err(|e| e.to_string());

    cleanup(&dir);
    let error = result.unwrap_err();
    assert!(error.contains("portada"), "{error}");
    assert!(error.contains("actualizar_documento"), "{error}");
}

#[test]
fn should_refuse_a_use_case_named_like_the_ones_a_file_brings() {
    let result = validate_documento_with(
        "files_validate_clash",
        "",
        "",
        "nombre = \"portada\"\ntipo = \"Option<Fichero>\"",
    );
    assert!(
        result
            .as_ref()
            .map_or_else(|e| !e.contains("choca"), |_| true),
        "{result:?}"
    );

    let dir = temp_dir("files_validate_clash_uc");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "archivo"

[[entidad]]
nombre = "Documento"
casos_de_uso = ["crear_documento", "obtener_documento", "listar_documentos", "actualizar_documento", "borrar_documento", "subir_portada_documento"]

[[entidad.campos]]
nombre = "portada"
tipo = "Option<Fichero>"
"#,
    )
    .unwrap();

    let result = validate::run_validate(&dir).map_err(|e| e.to_string());

    cleanup(&dir);
    let error = result.unwrap_err();
    assert!(error.contains("subir_portada_documento"), "{error}");
}

#[test]
fn should_name_the_three_use_cases_of_each_file_field() {
    use crate::generators::naming::file_use_cases;

    assert_eq!(
        file_use_cases("portada", "documento"),
        [
            "subir_portada_documento".to_string(),
            "descargar_portada_documento".to_string(),
            "quitar_portada_documento".to_string(),
        ]
    );
}

// ── 38.3–38.4: what a file brings to each layer ─────────────────────────────

use crate::commands::new::{NewOptions, new_project};

/// A project (`options`) with `Documento` scaffolded: `titulo`, `portada:fichero`,
/// `anexos:vec:fichero`.
fn documento_with_files(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    documento_project(
        name,
        &["titulo:String", "portada:fichero", "anexos:vec:fichero"],
        options,
    )
}

/// A project (`options`) with `Documento` scaffolded with `fields`.
fn documento_project(name: &str, fields: &[&str], options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            no_portada: true,
            ..options
        },
        Some(dir.clone()),
    )
    .unwrap();
    let fields: Vec<puerto_toml::Field> = fields
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold("Documento", &output, &fields, OverwritePolicy::Force).unwrap();
    (dir, output)
}

// ── 38.5: the files on the screens ───────────────────────────────────────────

#[test]
fn should_leave_the_shared_file_components_out_of_a_project_without_files() {
    let dir = temp_dir("files_web_none");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some("files-web-none".into()),
        NewOptions {
            no_db: true,
            no_portada: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    let fields = [puerto_toml::parse_field_arg("titulo:String").unwrap()];
    scaffold::run_scaffold("Documento", &output, &fields, OverwritePolicy::Force).unwrap();

    assert!(!output.join("web/src/compartido/ui/fichero.tsx").exists());
    assert!(
        !output
            .join("web/src/contextos/documento/contenedores/ficheros-documento.tsx")
            .exists()
    );
    cleanup(&dir);
}

#[test]
fn should_refuse_a_use_case_or_a_transition_named_like_a_file_use_case() {
    let (dir, output) = documento_with_files(
        "files_clash_commands",
        NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        },
    );
    // Gone, as after a hand edit: only the name is left to clash.
    let path = output.join("contextos/documento/aplicacion/src/subir_portada_documento.rs");
    fs::remove_file(&path).unwrap();

    let use_case = scaffold::run_use_case("Documento", "subir_portada_documento", &output);
    let transition = scaffold::run_generate_transition(
        "Documento",
        "subir_portada",
        None,
        &[],
        false,
        false,
        &output,
    );

    cleanup(&dir);
    assert!(use_case.unwrap_err().to_string().contains("ya existe"));
    assert!(transition.unwrap_err().to_string().contains("ya existe"));
}

// ── 50.1: a field more on an entity that has files ──────────────────────────

/// Since 0.34, `generar campo` rewrote the entity from its props alone: the file fields left
/// `puerto.toml`, the model and the repository, and nothing said so.
#[test]
fn generar_campo_keeps_the_files_the_entity_already_had() {
    for (name, fields, expected) in [
        (
            "files_keep",
            &["portada:fichero", "titulo:String", "anexos:vec:fichero"][..],
            &["portada", "titulo", "anexos", "paginas"][..],
        ),
        // Only files: the default `nombre` is a field too.
        (
            "files_keep_default",
            &["portada:fichero"][..],
            &["nombre", "portada", "paginas"][..],
        ),
    ] {
        // Arrange
        let (dir, output) = documento_project(
            name,
            fields,
            NewOptions {
                no_db: true,
                no_web: true,
                ..Default::default()
            },
        );
        crate::generators::format::format_project(&output).unwrap();

        // Act
        let paginas = puerto_toml::parse_field_arg("paginas:i64").unwrap();
        crate::generators::add_field::run_add_fields(
            "Documento",
            &output,
            &[paginas],
            &scaffold::EntityShape::default(),
        )
        .unwrap();

        // Assert
        let config = puerto_toml::read(&output).unwrap();
        let documento = config.entity.iter().find(|e| e.name == "Documento");
        let names: Vec<&str> = documento
            .unwrap()
            .fields
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(names, expected);
        let modelo =
            fs::read_to_string(output.join("contextos/documento/dominio/src/modelo.rs")).unwrap();
        assert!(modelo.contains("portada"), "{modelo}");
        assert!(validate::run_validate(&output).is_ok());

        cleanup(&dir);
    }
}
