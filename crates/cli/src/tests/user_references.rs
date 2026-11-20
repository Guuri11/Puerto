use super::*;
use crate::commands::new::{NewOptions, new_project};

// ── Fase 30: references to the user (`responsable_id:ref:Usuario`) ─────────

/// `puerto nuevo --auth oidc --sin-demo`, with or without a database and the frontend.
fn auth_project(name: &str, db: bool, web: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            auth: Some("oidc".into()),
            db,
            no_db: !db,
            no_web: !web,
            no_demo: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

fn read(output: &Path, file: &str) -> String {
    fs::read_to_string(output.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The project with a `Tarea` whose `responsable_id` is a user.
fn tarea_project(name: &str, db: bool, web: bool) -> (PathBuf, PathBuf) {
    let (dir, output) = auth_project(name, db, web);
    let fields = vec![
        puerto_toml::parse_field_arg("titulo:String").unwrap(),
        puerto_toml::parse_field_arg("responsable_id:ref:Usuario").unwrap(),
    ];
    scaffold::run_scaffold("Tarea", &output, &fields, OverwritePolicy::Ask).unwrap();
    (dir, output)
}

#[test]
fn new_with_auth_lists_the_users_to_any_caller_with_a_session() {
    let (dir, output) = auth_project("user_refs_list", false, false);

    let port = read(&output, "contextos/usuario/dominio/src/repositorio.rs");
    assert!(
        port.contains(
            "async fn buscar_todos(&self, pagina: PeticionPagina) -> Result<Pagina<Usuario>, ErrorRepositorio>;"
        ),
        "{port}"
    );
    let use_case = read(
        &output,
        "contextos/usuario/aplicacion/src/listar_usuarios.rs",
    );
    assert!(use_case.contains("pub trait ListarUsuarios"), "{use_case}");
    assert!(
        use_case.contains("pub struct ListarUsuariosImpl"),
        "{use_case}"
    );
    assert!(use_case.contains("pub ListarUsuarios {}"), "{use_case}");
    let routes = read(&output, "contextos/usuario/rest/src/rutas.rs");
    assert!(
        routes.contains("#[oai(path = \"/usuarios\", method = \"get\""),
        "{routes}"
    );
    assert!(routes.contains("auth: BearerAuth"), "{routes}");
    assert!(!routes.contains("    #[requiere_rol"), "{routes}");
    let dto = read(&output, "contextos/usuario/rest/src/dto.rs");
    assert!(dto.contains("pub struct DtoPaginaUsuario"), "{dto}");
    assert!(dto.contains("pub email: Option<String>,"), "{dto}");
    let lib = read(&output, "contextos/usuario/rest/src/lib.rs");
    assert!(
        lib.contains("pub mod dto;") && lib.contains("pub mod rutas;"),
        "{lib}"
    );
    assert!(
        read(&output, "contextos/usuario/rest/Cargo.toml").contains("aplicacion_usuario = "),
        "the routes call the use case"
    );
    let bootstrap = wiring(&output);
    assert!(bootstrap.contains("ListarUsuariosImpl"), "{bootstrap}");
    assert!(bootstrap.contains("api_usuario"), "{bootstrap}");
    assert!(validate::run_validate(&output).is_ok());
    cleanup(&dir);
}

#[test]
fn new_with_auth_and_db_seeds_a_user_for_the_tests_that_reference_one() {
    let (dir, output) = auth_project("user_refs_seed", true, false);

    let seed = read(
        &output,
        "contextos/usuario/infraestructura/src/pruebas/siembra.rs",
    );
    assert!(
        seed.contains("pub async fn sembrar(pool: &PgPool) -> Usuario"),
        "{seed}"
    );
    let lib = read(&output, "contextos/usuario/infraestructura/src/lib.rs");
    assert!(
        lib.contains("#[cfg(any(test, feature = \"pruebas\"))]\npub mod pruebas {"),
        "{lib}"
    );
    assert!(
        read(&output, "contextos/usuario/infraestructura/Cargo.toml").contains("pruebas = "),
        "the seed is behind a feature"
    );
    let repository = read(
        &output,
        "contextos/usuario/infraestructura/src/repositorio.rs",
    );
    assert!(
        repository.contains("ORDER BY email NULLS LAST, id"),
        "{repository}"
    );
    cleanup(&dir);
}

#[test]
fn scaffold_references_the_user_by_its_typed_id_and_its_table() {
    let (dir, output) = tarea_project("user_refs_scaffold", true, false);

    let ctx = "contextos/tarea";
    let model = read(&output, &format!("{ctx}/dominio/src/modelo.rs"));
    assert!(
        model.contains("use dominio_usuario::modelo::IdUsuario;"),
        "{model}"
    );
    assert!(model.contains("pub responsable_id: IdUsuario,"), "{model}");
    assert!(
        read(&output, &format!("{ctx}/dominio/Cargo.toml"))
            .contains("dominio_usuario = { workspace = true }")
    );
    assert!(
        read(&output, &format!("{ctx}/infraestructura/Cargo.toml"))
            .contains("infra_usuario = { workspace = true, optional = true }")
    );
    let seed = read(
        &output,
        &format!("{ctx}/infraestructura/src/pruebas/siembra.rs"),
    );
    assert!(
        seed.contains("infra_usuario::pruebas::siembra::sembrar(pool).await.id"),
        "{seed}"
    );
    let migration = fs::read_dir(output.join("migraciones"))
        .unwrap()
        .flatten()
        .find(|e| {
            e.file_name()
                .to_string_lossy()
                .ends_with("_crear_tabla_tarea.sql")
        })
        .map(|e| fs::read_to_string(e.path()).unwrap())
        .unwrap();
    assert!(
        migration.contains("CONSTRAINT tareas_responsable_id_fkey REFERENCES usuarios (id)"),
        "{migration}"
    );
    assert!(validate::run_validate(&output).is_ok());
    cleanup(&dir);
}

#[test]
fn the_screens_name_a_user_by_their_email_without_a_link() {
    let (dir, output) = tarea_project("user_refs_web", false, true);
    let web = "web/src/contextos/tarea";

    let form = read(&output, &format!("{web}/contenedores/formulario-tarea.tsx"));
    assert!(
        form.contains(
            r#"const usuarios = useCarga(() => desenvolver(api.GET("/usuarios", PRIMERA_PAGINA)), [api]);"#
        ),
        "{form}"
    );
    // `usuario` is `useAuth()`'s: the target's ident is `usuarioElemento`, which wraps the line.
    assert!(
        form.contains(
            "responsableId: opcionesReferencia(\n              usuarios,\n              (usuarioElemento) => usuarioElemento.email ?? usuarioElemento.id,\n            ),"
        ),
        "{form}"
    );
    // There is no page of a user to link to.
    let detail = read(&output, &format!("{web}/vistas/detalle-tarea.tsx"));
    assert!(
        detail.contains("<EnlaceReferencia id={tarea.responsableId} cargar={etiquetaUsuario} />"),
        "{detail}"
    );
    let list = read(&output, &format!("{web}/vistas/lista-tarea.tsx"));
    assert!(
        list.contains("<EnlaceReferencia id={tarea.responsableId} etiquetas={etiquetasUsuario} />"),
        "{list}"
    );
    let detail_container = read(&output, &format!("{web}/contenedores/detalle-tarea.tsx"));
    assert!(
        detail_container.contains(r#"api.GET("/usuarios", PRIMERA_PAGINA)"#),
        "{detail_container}"
    );
    let form_test = read(
        &output,
        &format!("{web}/contenedores/formulario-tarea.test.tsx"),
    );
    assert!(
        form_test.contains(
            "import { coleccionUsuario, MadreUsuario } from \"../../../pruebas/usuario\";"
        ),
        "{form_test}"
    );
    // Written with the first screen that references a user: it imports `api-falsa.ts`, which
    // comes with the first slice too.
    let support = read(&output, "web/src/pruebas/usuario.ts");
    assert!(support.contains("export const MadreUsuario"), "{support}");
    assert!(
        support.contains("return coleccion(\"/usuarios\", \"usuario\", semilla);"),
        "{support}"
    );
    cleanup(&dir);
}

#[test]
fn the_public_escaparate_leaves_a_user_out() {
    // Arrange: a public list, whose cards the portada shows without a session.
    let (dir, output) = auth_project("user_refs_escaparate", false, true);
    let fields = vec![
        puerto_toml::parse_field_arg("titulo:String").unwrap(),
        puerto_toml::parse_field_arg("plazas:i64").unwrap(),
        puerto_toml::parse_field_arg("responsable_id:ref:Usuario").unwrap(),
    ];
    let access = scaffold::ScaffoldAccess::from_args(&["listar_tareas".to_string()], &[]).unwrap();
    scaffold::run_scaffold_with_access("Tarea", &output, &fields, OverwritePolicy::Ask, &access)
        .unwrap();
    let config = puerto_toml::read(&output).unwrap();

    // Act
    let ctx = crate::generators::web::escaparate_ctx(&config, "Tarea").unwrap();

    // Assert: `GET /usuarios` needs a session.
    let shown = ctx.get("shown").unwrap().to_string();
    assert!(shown.contains("plazas"), "{shown}");
    assert!(!shown.contains("responsableId"), "{shown}");
    cleanup(&dir);
}
