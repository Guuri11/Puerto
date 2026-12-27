// Phase 18 (ADR-0022): an entity refers to another by holding its typed id.
use super::*;

// ── 18.2: the manifest ──────────────────────────────────────────────────────

#[test]
fn should_parse_a_reference_as_a_uuid_naming_its_target() {
    let field = puerto_toml::parse_field_arg("cliente_id:ref:Cliente").unwrap();

    assert_eq!(field.name, "cliente_id");
    assert_eq!(field.field_type, "Uuid");
    assert_eq!(field.references.as_deref(), Some("Cliente"));
    assert!(field.value_object.is_none());
    assert!(!field.unique);
}

#[test]
fn should_parse_an_optional_reference_as_an_optional_uuid() {
    let field = puerto_toml::parse_field_arg("reviewer_id:ref:opt:Cliente").unwrap();

    assert_eq!(field.field_type, "Option<Uuid>");
    assert_eq!(field.references.as_deref(), Some("Cliente"));
}

#[test]
fn should_parse_a_unique_reference_as_one_to_one() {
    let field = puerto_toml::parse_field_arg("cliente_id:ref:Cliente!").unwrap();

    assert!(field.unique);
    assert_eq!(field.references.as_deref(), Some("Cliente"));
}

#[test]
fn should_reject_a_unique_optional_reference() {
    let err = puerto_toml::parse_field_arg("reviewer_id:ref:opt:Cliente!").unwrap_err();

    assert!(err.contains("único"), "{err}");
}

#[test]
fn should_reject_a_reference_whose_target_is_not_pascal_case() {
    let err = puerto_toml::parse_field_arg("cliente_id:ref:cliente").unwrap_err();

    assert!(err.contains("cliente"), "{err}");
}

#[test]
fn should_keep_a_reference_through_puerto_toml() {
    // Arrange
    let dir = temp_dir("references_round_trip");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("puerto.toml"), "[proyecto]\nnombre = \"shop\"\n").unwrap();
    let field = puerto_toml::parse_field_arg("cliente_id:ref:Cliente").unwrap();

    // Act
    puerto_toml::add_entity(&dir, "Pedido", vec![], false, vec![field]).unwrap();

    // Assert
    let written = fs::read_to_string(dir.join("puerto.toml")).unwrap();
    assert!(written.contains("referencia = \"Cliente\""), "{written}");
    let config = puerto_toml::read(&dir).unwrap();
    assert_eq!(
        config.entity[0].fields[0].references.as_deref(),
        Some("Cliente")
    );

    cleanup(&dir);
}

/// A manifest with a CRUD `Cliente`, a simple `Saludo` and an `Pedido` holding `pedido_field`.
fn validate_pedido_with(name: &str, project_extra: &str, pedido_field: &str) -> Result<(), String> {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        format!(
            r#"[proyecto]
nombre = "shop"
{project_extra}
[[entidad]]
nombre = "Saludo"
casos_de_uso = ["obtener_saludo"]

[[entidad]]
nombre = "Cliente"
casos_de_uso = ["crear_cliente", "obtener_cliente", "listar_clientes", "actualizar_cliente", "borrar_cliente"]

[[entidad]]
nombre = "Pedido"
casos_de_uso = ["crear_pedido", "obtener_pedido", "listar_pedidos", "actualizar_pedido", "borrar_pedido"]

[[entidad.campos]]
{pedido_field}
"#
        ),
    )
    .unwrap();
    let result = validate::run_validate(&dir).map_err(|e| e.to_string());
    cleanup(&dir);
    result
}

#[test]
fn should_validate_a_reference_to_a_declared_crud_entity() {
    let result = validate_pedido_with(
        "references_validate_ok",
        "",
        "nombre = \"cliente_id\"\ntipo = \"Uuid\"\nreferencia = \"Cliente\"",
    );

    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn should_refuse_a_reference_to_an_undeclared_entity() {
    let err = validate_pedido_with(
        "references_validate_undeclared",
        "",
        "nombre = \"proveedor_id\"\ntipo = \"Uuid\"\nreferencia = \"Proveedor\"",
    )
    .unwrap_err();

    assert!(
        err.contains("'proveedor_id'") && err.contains("Proveedor"),
        "{err}"
    );
}

#[test]
fn should_validate_an_optional_reference_to_the_entity_itself() {
    let result = validate_pedido_with(
        "references_validate_self",
        "",
        "nombre = \"padre_id\"\ntipo = \"Option<Uuid>\"\nreferencia = \"Pedido\"",
    );

    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn should_refuse_a_required_reference_to_the_entity_itself() {
    let err = validate_pedido_with(
        "references_validate_self_required",
        "",
        "nombre = \"padre_id\"\ntipo = \"Uuid\"\nreferencia = \"Pedido\"",
    )
    .unwrap_err();

    assert!(
        err.contains("'padre_id'") && err.contains("ref:opt:Pedido"),
        "{err}"
    );
}

#[test]
fn should_refuse_a_reference_to_an_entity_without_crud() {
    let err = validate_pedido_with(
        "references_validate_simple",
        "",
        "nombre = \"saludo_id\"\ntipo = \"Uuid\"\nreferencia = \"Saludo\"",
    )
    .unwrap_err();

    assert!(err.contains("'saludo_id'") && err.contains("CRUD"), "{err}");
}

#[test]
fn should_validate_a_reference_to_the_user_in_an_auth_project() {
    // Fase 30: `puerto nuevo --auth` wrote the `usuario` context; it is no `[[entidad]]`.
    let result = validate_pedido_with(
        "references_validate_user",
        "auth = \"oidc\"",
        "nombre = \"responsable_id\"\ntipo = \"Uuid\"\nreferencia = \"Usuario\"",
    );

    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn should_refuse_a_reference_to_me_in_an_auth_project() {
    let err = validate_pedido_with(
        "references_validate_me",
        "auth = \"oidc\"",
        "nombre = \"me_id\"\ntipo = \"Uuid\"\nreferencia = \"Me\"",
    )
    .unwrap_err();

    assert!(err.contains("'me_id'") && err.contains("Me"), "{err}");
}

#[test]
fn should_refuse_a_reference_that_is_not_a_uuid() {
    let err = validate_pedido_with(
        "references_validate_type",
        "",
        "nombre = \"cliente_id\"\ntipo = \"i64\"\nreferencia = \"Cliente\"",
    )
    .unwrap_err();

    assert!(
        err.contains("'cliente_id'") && err.contains("Uuid"),
        "{err}"
    );
}

#[test]
fn should_refuse_a_reference_that_is_also_a_value_object() {
    let err = validate_pedido_with(
        "references_validate_vo",
        "",
        "nombre = \"cliente_id\"\ntipo = \"Uuid\"\nreferencia = \"Cliente\"\nobjeto_valor = \"ClienteRef\"",
    )
    .unwrap_err();

    assert!(
        err.contains("'cliente_id'") && err.contains("objeto_valor"),
        "{err}"
    );
}

// ── 18.2: scaffold refuses before writing ───────────────────────────────────

fn pedido_fields() -> Vec<puerto_toml::Field> {
    vec![puerto_toml::parse_field_arg("cliente_id:ref:Cliente").unwrap()]
}

#[test]
fn should_refuse_to_scaffold_a_reference_to_an_undeclared_entity() {
    // Arrange
    let dir = temp_dir("references_scaffold_undeclared");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("shop".into()), false, &dir).unwrap();

    // Act
    let err = scaffold::run_scaffold("Pedido", &output, &pedido_fields(), OverwritePolicy::Ask)
        .unwrap_err()
        .to_string();

    // Assert
    assert!(err.contains("Cliente"), "{err}");
    assert!(!output.join("business/src/domain/pedido").exists());

    cleanup(&dir);
}

#[test]
fn should_refuse_to_scaffold_a_reference_to_a_target_without_code() {
    // Arrange: Cliente is declared, but nothing was generated for it.
    let dir = temp_dir("references_scaffold_no_code");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("shop".into()), true, &dir).unwrap();
    puerto_toml::add_entity(
        &output,
        "Cliente",
        crate::generators::naming::crud_use_cases("cliente"),
        true,
        vec![],
    )
    .unwrap();

    // Act
    let err = scaffold::run_scaffold("Pedido", &output, &pedido_fields(), OverwritePolicy::Ask)
        .unwrap_err()
        .to_string();

    // Assert
    assert!(err.contains("puerto generar scaffold Cliente"), "{err}");
    assert!(!output.join("business/src/domain/pedido").exists());

    cleanup(&dir);
}

#[test]
fn should_refuse_to_add_the_domain_of_a_reference_to_an_undeclared_entity() {
    // Arrange
    let dir = temp_dir("references_domain_undeclared");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("shop".into()), false, &dir).unwrap();

    // Act
    let err = scaffold::run_generate_domain("Pedido", &output, &pedido_fields())
        .unwrap_err()
        .to_string();

    // Assert
    assert!(err.contains("Cliente"), "{err}");
    assert!(!output.join("business/src/domain/pedido").exists());

    cleanup(&dir);
}

#[test]
fn should_validate_a_reference_to_an_entity_named_user_outside_an_auth_project() {
    // Arrange: without auth, `Usuario` is an ordinary entity.
    let dir = temp_dir("references_validate_plain_user");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "shop"

[[entidad]]
nombre = "Usuario"
casos_de_uso = ["crear_usuario", "obtener_usuario", "listar_usuarios", "actualizar_usuario", "borrar_usuario"]

[[entidad]]
nombre = "Pedido"
casos_de_uso = ["crear_pedido"]

[[entidad.campos]]
nombre = "owner_id"
tipo = "Uuid"
referencia = "Usuario"
"#,
    )
    .unwrap();

    // Act
    let result = validate::run_validate(&dir);

    // Assert
    assert!(result.is_ok(), "{result:?}");
    cleanup(&dir);
}

#[test]
fn should_scaffold_a_reference_to_a_target_with_code() {
    // Arrange
    let dir = temp_dir("references_scaffold_ok");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("shop".into()), false, &dir).unwrap();
    scaffold::run_scaffold("Cliente", &output, &[], OverwritePolicy::Ask).unwrap();

    // Act
    let result = scaffold::run_scaffold("Pedido", &output, &pedido_fields(), OverwritePolicy::Ask);

    // Assert
    assert!(result.is_ok(), "{result:?}");
    assert!(
        output
            .join("contextos/pedido/dominio/src/modelo.rs")
            .exists()
    );
    cleanup(&dir);
}

#[test]
fn should_refuse_to_scaffold_a_reference_to_a_target_whose_table_is_not_created() {
    // Arrange: the model is there, the migration that creates its table is not.
    let dir = temp_dir("references_scaffold_no_table");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("shop".into()), true, &dir).unwrap();
    scaffold::run_scaffold("Cliente", &output, &[], OverwritePolicy::Ask).unwrap();
    for entry in fs::read_dir(output.join("migraciones")).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with("_crear_tabla_cliente.sql") {
            fs::remove_file(path).unwrap();
        }
    }

    // Act
    let err = scaffold::run_scaffold("Pedido", &output, &pedido_fields(), OverwritePolicy::Ask)
        .unwrap_err()
        .to_string();

    // Assert
    assert!(err.contains("puerto generar scaffold Cliente"), "{err}");
    cleanup(&dir);
}

// ── 18.3: generated backend ─────────────────────────────────────────────────

/// A project with a CRUD `Cliente` and an `Pedido` holding `cliente_id:ref:Cliente` and
/// `reviewer_id:ref:opt:Cliente`. `db`: `--db`; `events`: also `[proyecto] eventos = "db"`.
fn pedido_project(name: &str, db: bool, events: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("shop".into()), db, &dir).unwrap();
    if events {
        let manifest = output.join("puerto.toml");
        let toml = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            toml.replace("db = true", "db = true\neventos = \"db\""),
        )
        .unwrap();
    }
    scaffold::run_scaffold("Cliente", &output, &[], OverwritePolicy::Ask).unwrap();
    let fields = vec![
        puerto_toml::parse_field_arg("cliente_id:ref:Cliente").unwrap(),
        puerto_toml::parse_field_arg("reviewer_id:ref:opt:Cliente").unwrap(),
    ];
    scaffold::run_scaffold("Pedido", &output, &fields, OverwritePolicy::Ask).unwrap();
    (dir, output)
}

fn read(output: &Path, path: &str) -> String {
    fs::read_to_string(output.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// ── 18.3: end to end (`make test/db`) ──────────────────────────────────────

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_references_project_answers_422_on_the_field_of_a_missing_reference() {
    use super::compile_matrix::REFERENCES_DB;
    use super::worker_e2e::{build_scenario_project, free_port, http, wait_until};

    const PROJECT: &str = "e2e-references";
    let Some(project) = build_scenario_project(
        &REFERENCES_DB,
        PROJECT,
        "puerto_matrix_references_e2e",
        &[],
        |_| {},
    ) else {
        eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)");
        return;
    };
    let port = free_port();
    let api = project.spawn(
        PROJECT,
        &project.dir.join("api.log"),
        &[("SERVICE_PORT", port.to_string())],
    );
    wait_until("the API to be ready", || {
        http(port, "GET", "/health/ready", "").is_some_and(|(s, _)| s == 200)
    });
    let pedido_con = |cliente: &str, reviewer: &str, etiquetas: &str| {
        format!(
            r#"{{"clienteId":"{cliente}","reviewerId":{reviewer},"total":42,"etiquetas":{etiquetas},"relacionados":[]}}"#
        )
    };
    let pedido = |cliente: &str, reviewer: &str| pedido_con(cliente, reviewer, "[]");
    let missing = "00000000-0000-4000-8000-000000000000";

    // A cliente nobody created: the foreign key refuses it, on its field.
    let (status, body) = http(port, "POST", "/api/pedidos", &pedido(missing, "null")).unwrap();
    assert_eq!(status, 422, "{body}");
    assert!(
        body.contains("\"codigo\":\"pedido.validacion.cliente_id_no_encontrado\""),
        "{body}"
    );

    // An existing one: created; an unknown reviewer is refused on its own field.
    let (status, body) = http(
        port,
        "POST",
        "/api/clientes",
        r#"{"name":"Ada","email":"ada@example.com"}"#,
    )
    .unwrap();
    assert_eq!(status, 201, "{body}");
    let cliente: serde_json::Value = serde_json::from_str(&body).unwrap();
    let cliente = cliente["id"].as_str().unwrap().to_string();
    let (status, body) = http(port, "POST", "/api/pedidos", &pedido(&cliente, "null")).unwrap();
    assert_eq!(status, 201, "{body}");
    let reviewer = format!("\"{missing}\"");
    let (status, body) = http(port, "POST", "/api/pedidos", &pedido(&cliente, &reviewer)).unwrap();
    assert_eq!(status, 422, "{body}");
    assert!(
        body.contains("\"codigo\":\"pedido.validacion.reviewer_id_no_encontrado\""),
        "{body}"
    );

    // The list filters by cliente (18.4): another cliente's pedido is left out, page and total.
    let (status, body) = http(
        port,
        "POST",
        "/api/clientes",
        r#"{"name":"Grace","email":"grace@example.com"}"#,
    )
    .unwrap();
    assert_eq!(status, 201, "{body}");
    let other: serde_json::Value = serde_json::from_str(&body).unwrap();
    let other = other["id"].as_str().unwrap().to_string();
    let (status, body) = http(port, "POST", "/api/pedidos", &pedido(&other, "null")).unwrap();
    assert_eq!(status, 201, "{body}");
    let (status, body) = http(
        port,
        "GET",
        &format!("/api/pedidos?clienteId={cliente}"),
        "",
    )
    .unwrap();
    assert_eq!(status, 200, "{body}");
    let page: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(page["total"], 1, "{body}");
    assert_eq!(
        page["elementos"][0]["clienteId"],
        cliente.as_str(),
        "{body}"
    );

    // Fase 32: a set's unknown id is refused by its join table's foreign key, on its field; a
    // repeated one by the entity; a known one is kept and filters the list.
    let unknown = format!(r#"["{missing}"]"#);
    let (status, body) = http(
        port,
        "POST",
        "/api/pedidos",
        &pedido_con(&cliente, "null", &unknown),
    )
    .unwrap();
    assert_eq!(status, 422, "{body}");
    assert!(
        body.contains("\"codigo\":\"pedido.validacion.etiquetas_no_encontrado\""),
        "{body}"
    );
    let (status, body) = http(port, "POST", "/api/etiquetas", r#"{"nombre":"Urgente"}"#).unwrap();
    assert_eq!(status, 201, "{body}");
    let etiqueta: serde_json::Value = serde_json::from_str(&body).unwrap();
    let etiqueta = etiqueta["id"].as_str().unwrap().to_string();
    let twice = format!(r#"["{etiqueta}","{etiqueta}"]"#);
    let (status, body) = http(
        port,
        "POST",
        "/api/pedidos",
        &pedido_con(&cliente, "null", &twice),
    )
    .unwrap();
    assert_eq!(status, 422, "{body}");
    assert!(
        body.contains("\"codigo\":\"pedido.validacion.etiquetas_repetido\""),
        "{body}"
    );
    let once = format!(r#"["{etiqueta}"]"#);
    let (status, body) = http(
        port,
        "POST",
        "/api/pedidos",
        &pedido_con(&other, "null", &once),
    )
    .unwrap();
    assert_eq!(status, 201, "{body}");
    let (status, body) = http(
        port,
        "GET",
        &format!("/api/pedidos?etiquetas={etiqueta}"),
        "",
    )
    .unwrap();
    assert_eq!(status, 200, "{body}");
    let page: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(page["total"], 1, "{body}");
    assert_eq!(
        page["elementos"][0]["etiquetas"][0],
        etiqueta.as_str(),
        "{body}"
    );

    drop(api);
    cleanup(&project.dir);
}

// ── 18.5: the frontend ──────────────────────────────────────────────────────

// ── 19.6 (ADR-0023 § 3): each crate names only what its layer may depend on ──────────

/// The project crates the `[dependencies]` of `manifest` name (dev-dependencies left out: the
/// test helpers of another crate are fine there).
fn project_dependencies(manifest: &str) -> Vec<String> {
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap_or("")
        .split("\n[")
        .next()
        .unwrap_or("");
    deps.lines()
        .filter_map(|l| l.split_once(" = ").map(|(name, _)| name.trim().to_string()))
        .filter(|name| {
            [
                "dominio_",
                "aplicacion_",
                "infra_",
                "rest_",
                "nucleo",
                "cableado",
            ]
            .iter()
            .any(|p| name.starts_with(p))
        })
        .collect()
}

#[test]
fn should_let_each_crate_depend_only_on_what_its_layer_may_use() {
    let (dir, output) = pedido_project("references_dependency_rule", true, true);

    let deps = |c: &str, layer: &str| {
        project_dependencies(&read(&output, &format!("contextos/{c}/{layer}/Cargo.toml")))
    };
    assert_eq!(deps("pedido", "dominio"), ["dominio_cliente"]);
    assert_eq!(
        deps("pedido", "aplicacion"),
        ["dominio_pedido", "dominio_cliente"]
    );
    // `infra_cliente` is optional, for the seeds of the Postgres tests (`pruebas`).
    assert_eq!(
        deps("pedido", "infraestructura"),
        ["dominio_pedido", "dominio_cliente", "infra_cliente"]
    );
    assert!(
        read(&output, "contextos/pedido/infraestructura/Cargo.toml")
            .contains("infra_cliente = { workspace = true, optional = true }")
    );
    assert_eq!(
        deps("pedido", "rest"),
        ["aplicacion_pedido", "dominio_pedido", "dominio_cliente"]
    );
    assert!(deps("cliente", "dominio").is_empty());
    // Only the composition root knows the adapters; it knows no HTTP.
    let cableado = read(&output, "presentacion/cableado/Cargo.toml");
    assert!(
        cableado.contains("infra_pedido = { workspace = true }"),
        "{cableado}"
    );
    assert!(
        !cableado.contains("rest_") && !cableado.contains("poem"),
        "{cableado}"
    );

    cleanup(&dir);
}

#[test]
fn should_refuse_a_reference_that_closes_a_cycle_naming_it() {
    // Arrange: Pedido → Cliente already.
    let (dir, output) = pedido_project("references_cycle", false, false);
    let field = puerto_toml::parse_field_arg("last_pedido_id:ref:opt:Pedido").unwrap();

    // Act
    let err = scaffold::run_scaffold("Cliente", &output, &[field], OverwritePolicy::Force)
        .unwrap_err()
        .to_string();

    // Assert
    assert!(err.contains("Cliente → Pedido → Cliente"), "{err}");
    assert!(
        !read(&output, "contextos/cliente/dominio/src/modelo.rs").contains("last_pedido_id"),
        "nothing is rewritten"
    );
    cleanup(&dir);
}

// ── Fase 32: many to many, `etiquetas:vec:ref:Etiqueta` ─────────────────────

#[test]
fn should_parse_a_set_of_references_as_a_vec_of_uuids() {
    let field = puerto_toml::parse_field_arg("etiquetas:vec:ref:Cliente").unwrap();

    assert_eq!(field.field_type, "Vec<Uuid>");
    assert_eq!(field.references.as_deref(), Some("Cliente"));
}

#[test]
fn should_reject_an_optional_or_unique_set_of_references() {
    for arg in [
        "etiquetas:vec:ref:opt:Cliente",
        "etiquetas:vec:ref:Cliente!",
    ] {
        assert!(puerto_toml::parse_field_arg(arg).is_err(), "{arg}");
    }
}

#[test]
fn should_refuse_a_plain_vec_of_uuids() {
    let result = validate_pedido_with(
        "references_set_plain",
        "",
        "nombre = \"ids\"\ntipo = \"Vec<Uuid>\"",
    );

    assert!(result.unwrap_err().contains("vec:ref"));
}

#[test]
fn should_validate_a_set_of_another_entity_of_itself_and_of_the_user() {
    for (target, extra) in [
        ("Cliente", ""),
        ("Pedido", ""),
        ("Usuario", "auth = \"oidc\""),
    ] {
        let result = validate_pedido_with(
            "references_set_ok",
            extra,
            &format!("nombre = \"etiquetas\"\ntipo = \"Vec<Uuid>\"\nreferencia = \"{target}\""),
        );

        assert!(result.is_ok(), "{target}: {result:?}");
    }
}

#[test]
fn should_refuse_a_set_whose_join_table_name_is_too_long_for_postgres() {
    let long = "un_nombre_de_campo_muy_largo_para_una_tabla_intermedia_de_pedidos";
    let result = validate_pedido_with(
        "references_set_long",
        "db = true",
        &format!("nombre = \"{long}\"\ntipo = \"Vec<Uuid>\"\nreferencia = \"Cliente\""),
    );

    assert!(result.unwrap_err().contains("63 bytes"));
}

#[test]
fn should_refuse_a_private_set() {
    // `propietario` is the entity's, and a plain `Uuid` (27.18): `validate_owner` refuses a set.
    let result = validate_pedido_with(
        "references_set_private",
        "auth = \"oidc\"",
        "nombre = \"etiquetas\"\ntipo = \"Vec<Uuid>\"\nreferencia = \"Cliente\"\nprivado = true",
    );

    assert!(result.unwrap_err().contains("vec:ref"));
}
