use super::*;

// ── T-03: bootstrap with a use-case-less entity ───────────────────────────

#[test]
fn bootstrap_with_entity_without_use_cases_is_syntactically_valid() {
    // An entity can reach puerto.toml with no use cases (hand-edited manifest; `puerto validar`
    // only warns). Joining an empty use-case list used to emit `EntityApi { , … }`.
    let entities = vec![puerto_toml::Entity {
        name: "Factura".to_string(),
        use_cases: vec![],
        db: false,
        fields: vec![],
        ..Default::default()
    }];

    let content =
        crate::generators::bootstrap::generate_bootstrap_content(&entities, false).unwrap();

    assert!(!content.contains("{ ,"));
    assert!(content.contains("let api_factura = ApiFactura {};"));
}

#[test]
fn bootstrap_with_use_cases_lists_them_in_the_api_initializer() {
    let entities = vec![puerto_toml::Entity {
        name: "Producto".to_string(),
        use_cases: vec!["crear_producto".into(), "obtener_producto".into()],
        db: false,
        fields: vec![],
        ..Default::default()
    }];

    let content =
        crate::generators::bootstrap::generate_bootstrap_content(&entities, false).unwrap();

    assert!(
        content.contains(
            "let api_producto = ApiProducto { crear_producto: casos_producto.crear_producto, \
             obtener_producto: casos_producto.obtener_producto };"
        ),
        "{content}"
    );
}

// ── Phase 9.1: the OpenAPI spec export ────────────────────────────────────

fn producto_with_crud() -> Vec<puerto_toml::Entity> {
    vec![puerto_toml::Entity {
        name: "Producto".to_string(),
        use_cases: vec!["crear_producto".into(), "listar_productos".into()],
        db: false,
        fields: vec![],
        ..Default::default()
    }]
}

#[test]
fn web_bootstrap_exports_the_spec_from_mocked_use_cases() {
    let content =
        crate::generators::bootstrap::generate_bootstrap_content(&producto_with_crud(), true)
            .unwrap();

    assert!(content.contains("fn la_spec_openapi_coincide_con_docs_api_openapi_json()"));
    assert!(
        content.contains("use aplicacion_producto::listar_productos::dobles::MockListarProductos;")
    );
    assert!(content.contains("listar_productos: Arc::new(MockListarProductos::new())"));
    assert!(content.contains("UPDATE_OPENAPI"));
    assert!(content.contains("docs/api/openapi.json"));
}

/// 43.1: two contexts can name a use case the same, `usuario` included; imported, their doubles
/// were one name twice (E0252).
#[test]
fn spec_test_imports_each_double_where_it_is_used_so_two_contexts_can_name_a_use_case_the_same() {
    let entity = |name: &str, use_cases: &[&str]| puerto_toml::Entity {
        name: name.to_string(),
        use_cases: use_cases.iter().map(|uc| uc.to_string()).collect(),
        db: true,
        ..Default::default()
    };
    let project = puerto_toml::Project {
        web: true,
        db: true,
        auth: Some("local".into()),
        ..Default::default()
    };

    let content = crate::generators::bootstrap::generate_bootstrap_for(
        &[
            entity("Perfil", &["actualizar_perfil", "ver_muro"]),
            entity("Muro", &["ver_muro"]),
        ],
        &project,
    )
    .unwrap();

    let (_, tests) = content.split_once("mod tests {").unwrap();
    let (module, test) = tests.split_once("#[test]").unwrap();
    assert!(!module.contains("use aplicacion_"), "{module}");
    // Each API imports its own, in its block.
    let block = |api: &str| {
        let (_, rest) = test.split_once(&format!("let {api} = {{")).unwrap();
        rest.split_once("};").unwrap().0
    };
    for (api, double) in [
        (
            "api_perfil",
            "aplicacion_perfil::actualizar_perfil::dobles::MockActualizarPerfil",
        ),
        (
            "api_auth",
            "aplicacion_usuario::actualizar_perfil::dobles::MockActualizarPerfil",
        ),
        (
            "api_perfil",
            "aplicacion_perfil::ver_muro::dobles::MockVerMuro",
        ),
        ("api_muro", "aplicacion_muro::ver_muro::dobles::MockVerMuro"),
    ] {
        assert!(
            block(api).contains(&format!("use {double};")),
            "{api}: {test}"
        );
        assert_eq!(test.matches(&format!("use {double};")).count(), 1, "{test}");
    }
}

#[test]
fn server_and_spec_test_build_the_openapi_service_the_same_way() {
    // Two `OpenApiService::new` calls could disagree (title, version, API order) and the exported
    // spec would describe an API the server does not serve.
    let content =
        crate::generators::bootstrap::generate_bootstrap_content(&producto_with_crud(), true)
            .unwrap();

    assert_eq!(
        content.matches("OpenApiService::new(").count(),
        1,
        "{content}"
    );
    assert_eq!(
        content.matches("servicio_openapi(api_producto)").count(),
        2,
        "{content}"
    );
}

/// 44.2: a client that is not `web/` (a phone app) needs the contract as much.
#[test]
fn bootstrap_without_web_exports_the_spec_and_names_no_frontend() {
    let content =
        crate::generators::bootstrap::generate_bootstrap_content(&producto_with_crud(), false)
            .unwrap();

    assert!(content.contains("fn la_spec_openapi_coincide_con_docs_api_openapi_json()"));
    assert!(content.contains("`task api:openapi`"), "{content}");
    // A project from before the task has only the command.
    assert!(
        content.contains("`UPDATE_OPENAPI=1 cargo test -p api openapi`"),
        "{content}"
    );
    assert!(!content.contains("web:sync"), "{content}");
    assert!(!content.contains("web/"), "{content}");
    assert!(!content.contains("frontend"), "{content}");
}

#[test]
fn spec_test_of_an_api_without_entities_uses_the_empty_api() {
    let content = crate::generators::bootstrap::generate_bootstrap_content(&[], true).unwrap();

    assert!(content.contains("servicio_openapi(()).spec()"), "{content}");
}

#[test]
fn no_web_project_bootstrap_keeps_the_spec_test() {
    let dir = temp_dir("no_web_bootstrap");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("no-web-bootstrap", &dir).unwrap();

    scaffold::apply_no_web(&output).unwrap();

    let bootstrap = wiring(&output);
    assert!(
        bootstrap.contains("fn la_spec_openapi_coincide_con_docs_api_openapi_json()"),
        "{bootstrap}"
    );
    cleanup(&dir);
}

/// 44.2: what `scaffold`, `campo` and `notificaciones` say once the API changed — a task the project
/// has, or the command.
#[test]
fn the_next_step_after_an_api_change_is_something_the_project_can_run() {
    let dir = temp_dir("api_changed");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("api-changed", &dir).unwrap();
    let next = || crate::generators::bootstrap::api_changed(&output);

    assert!(next().contains("Siguiente: task web:sync"), "{}", next());

    scaffold::apply_no_web(&output).unwrap();
    assert!(next().contains("Siguiente: task api:openapi"), "{}", next());

    let taskfile = fs::read_to_string(output.join("Taskfile.yml")).unwrap();
    fs::write(
        output.join("Taskfile.yml"),
        taskfile.replace("  api:openapi:\n", "  otra:\n"),
    )
    .unwrap();
    assert!(
        next().contains("Siguiente: UPDATE_OPENAPI=1 cargo test -p api openapi"),
        "{}",
        next()
    );
    cleanup(&dir);
}

#[test]
fn web_project_syncs_the_spec_into_typescript_types() {
    let dir = temp_dir("web_sync");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("web-sync", &dir).unwrap();

    let taskfile = fs::read_to_string(output.join("Taskfile.yml")).unwrap();
    assert!(taskfile.contains("\n  web:sync:\n"), "{taskfile}");
    assert!(taskfile.contains("UPDATE_OPENAPI=1"), "{taskfile}");
    assert!(taskfile.contains("run openapi:types"), "{taskfile}");

    let package = fs::read_to_string(output.join("web/package.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&package).unwrap();
    let script = json["scripts"]["openapi:types"].as_str().unwrap();
    assert!(script.contains("../docs/api/openapi.json"), "{script}");
    assert!(script.contains("src/api/esquema.d.ts"), "{script}");
    assert!(json["dependencies"]["openapi-fetch"].is_string());
    assert!(json["devDependencies"]["openapi-typescript"].is_string());
    cleanup(&dir);
}

/// Radagast, 0.34: a 17th API did not compile (E0277), because poem implements `OpenApi` for
/// tuples of up to 16.
#[test]
fn more_than_16_apis_nest_in_tuples_poem_implements_openapi_for() {
    let entities: Vec<_> = ('a'..='q')
        .map(|c| puerto_toml::Entity {
            name: format!("Cosa{}", c.to_ascii_uppercase()),
            ..Default::default()
        })
        .collect();

    let content =
        crate::generators::bootstrap::generate_bootstrap_content(&entities, false).unwrap();

    let first_16: Vec<_> = ('a'..='p').map(|c| format!("api_cosa_{c}")).collect();
    let nested = format!("(({}), api_cosa_q)", first_16.join(", "));
    assert!(content.contains(&nested), "{content}");
}
