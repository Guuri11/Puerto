// Fase 28: what Aforo (rebuilt with Puerto 0.28) found missing.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn project(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(Some(name.replace('_', "-")), options, Some(dir.clone())).unwrap();
    (dir, output)
}

fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn no_portada(options: NewOptions) -> NewOptions {
    NewOptions {
        no_portada: true,
        ..options
    }
}

// ── 28.1: fixes without design ──────────────────────────────────────────────

#[test]
fn a_rejected_request_is_logged_once_by_its_use_case_not_again_by_its_route() {
    let (dir, output) = project(
        "aforo_one_log_line",
        no_portada(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    scaffold::run_scaffold(
        "Concierto",
        &output,
        &[scaffold_test_field("titulo", "String")],
        OverwritePolicy::Force,
    )
    .unwrap();
    scaffold::run_generate_transition("Concierto", "cancelar", None, &[], false, false, &output)
        .unwrap();

    for path in [
        "contextos/concierto/rest/src/rutas.rs",
        "contextos/concierto/rest/src/cancelar_concierto.rs",
        "contextos/saludo/rest/src/rutas.rs",
        "presentacion/AGENTS.md",
    ] {
        let content = read(&output, path);
        assert!(
            !content.contains("falló\")"),
            "{path} logs the rejection again:\n{content}"
        );
    }
    // The use case still logs it, once.
    let caso = read(
        &output,
        "contextos/concierto/aplicacion/src/cancelar_concierto.rs",
    );
    assert!(caso.contains("err(level = \"warn\")"), "{caso}");
    cleanup(&dir);
}

#[test]
fn the_makefile_help_names_the_port_variables_not_fixed_ports() {
    let (dir, output) = project(
        "aforo_makefile_ports",
        no_portada(NewOptions {
            db: true,
            events: Some("db".into()),
            no_web: true,
            ..Default::default()
        }),
    );
    let makefile = read(&output, "Makefile");
    for target in ["run:", "worker:"] {
        let line = makefile
            .lines()
            .find(|l| l.starts_with(target))
            .unwrap_or_else(|| panic!("no {target} in:\n{makefile}"));
        assert!(!line.contains(":808"), "{line}");
    }
    let run = makefile.lines().find(|l| l.starts_with("run:")).unwrap();
    assert!(run.contains("SERVICE_PORT"), "{run}");
    let worker = makefile.lines().find(|l| l.starts_with("worker:")).unwrap();
    assert!(worker.contains("WORKER_PORT"), "{worker}");
    cleanup(&dir);
}

#[test]
fn sembrar_shows_the_output_of_conceder_only_when_it_fails() {
    let (dir, output) = project(
        "aforo_sembrar_quiet",
        no_portada(NewOptions {
            db: true,
            auth: Some("local".into()),
            no_web: true,
            ..Default::default()
        }),
    );
    let script = read(&output, "scripts/sembrar.sh");
    let conceder = &script[script.find("conceder() {").unwrap()..];
    let conceder = &conceder[..conceder.find("\n}").unwrap()];
    // docker compose writes its progress to stderr: kept, and shown only on a failure.
    assert!(conceder.contains("2>&1"), "{conceder}");
    assert!(conceder.contains(">&2"), "{conceder}");
    assert!(conceder.contains("exit 1"), "{conceder}");
    cleanup(&dir);
}

#[test]
fn portada_producto_replaces_the_untouched_bienvenida_without_forzar() {
    let (dir, output) = project(
        "aforo_portada_producto",
        NewOptions {
            no_db: true,
            portada: true,
            ..Default::default()
        },
    );
    let installed =
        crate::generators::blocks::run_install("portada/producto", &output, OverwritePolicy::Ask)
            .unwrap();
    assert!(
        installed
            .written
            .iter()
            .any(|p| p.ends_with("src/paginas/portada.tsx")),
        "{installed:?}"
    );
    cleanup(&dir);
}

#[test]
fn portada_producto_still_protects_a_bienvenida_changed_by_hand() {
    let (dir, output) = project(
        "aforo_portada_changed",
        NewOptions {
            no_db: true,
            portada: true,
            ..Default::default()
        },
    );
    let page = output.join("web/src/paginas/portada.tsx");
    let changed = read(&output, "web/src/paginas/portada.tsx").replace("Entrar", "Pasa");
    fs::write(&page, &changed).unwrap();
    let refused =
        crate::generators::blocks::run_install("portada/producto", &output, OverwritePolicy::Ask);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(fs::read_to_string(&page).unwrap(), changed);
    cleanup(&dir);
}

// ── 28.2: the owner and the role — `solo_rol`, and the transitions ──────────

/// An auth project (`oidc`, in memory) with or without its web.
fn auth_project(name: &str, web: bool) -> (PathBuf, PathBuf) {
    project(
        name,
        no_portada(NewOptions {
            no_db: true,
            no_web: !web,
            auth: Some("oidc".into()),
            ..Default::default()
        }),
    )
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// `Entrada { titular, comprador_id }`, owned by `comprador_id` unless `owner` is empty.
fn scaffold_entrada(
    output: &Path,
    owner: &str,
    roles: &[&str],
    role_only: &[&str],
) -> Result<(), String> {
    let fields: Vec<puerto_toml::Field> = ["titular:String", "comprador_id:Uuid"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    let access = scaffold::ScaffoldAccess::from_args(&[], &strings(roles))
        .map_err(|e| e.to_string())?
        .with_role_only(&strings(role_only));
    let shape =
        scaffold::EntityShape::default().with_owner((!owner.is_empty()).then(|| owner.to_string()));
    scaffold::run_scaffold_with_options(
        "Entrada",
        output,
        &fields,
        OverwritePolicy::Force,
        &access,
        &shape,
    )
    .map_err(|e| e.to_string())
}

fn transicion_entrada(
    output: &Path,
    verb: &str,
    roles: &[&str],
    role_only: bool,
) -> Result<(), String> {
    scaffold::run_generate_transition(
        "Entrada",
        verb,
        None,
        &strings(roles),
        false,
        role_only,
        output,
    )
    .map_err(|e| e.to_string())
}

fn entrada(output: &Path) -> puerto_toml::Entity {
    puerto_toml::read(output)
        .unwrap()
        .entity
        .into_iter()
        .find(|e| e.name == "Entrada")
        .unwrap()
}

/// The handler of `rutas.rs` whose signature starts with `async fn <name>(`, attributes included.
fn handler<'a>(routes: &'a str, name: &str) -> &'a str {
    let at = routes
        .find(&format!("async fn {name}("))
        .unwrap_or_else(|| panic!("{name}: {routes}"));
    let start = routes[..at].rfind("#[oai(").unwrap();
    &routes[start..at]
}

const OWNER_CHECK: &str = "entidad.comprador_id != params.actor.id_usuario";

#[test]
fn solo_rol_needs_an_owner_and_a_role_on_a_use_case_that_checks_the_owner() {
    let (dir, output) = auth_project("aforo_solo_rol_refused", false);

    let err = scaffold_entrada(
        &output,
        "",
        &["actualizar_entrada=admin"],
        &["actualizar_entrada"],
    )
    .unwrap_err();
    assert!(err.contains("propietario"), "{err}");
    let err = scaffold_entrada(&output, "comprador_id", &[], &["actualizar_entrada"]).unwrap_err();
    assert!(err.contains("rol"), "{err}");
    let err = scaffold_entrada(
        &output,
        "comprador_id",
        &["crear_entrada=admin"],
        &["crear_entrada"],
    )
    .unwrap_err();
    assert!(err.contains("crear_entrada"), "{err}");
    assert!(
        !output.join("contextos/entrada").exists(),
        "a refused scaffold writes nothing"
    );
    cleanup(&dir);
}

#[test]
fn solo_rol_keeps_the_role_on_the_route_and_the_owner_out_of_the_use_case() {
    let (dir, output) = auth_project("aforo_solo_rol", false);

    scaffold_entrada(
        &output,
        "comprador_id",
        &["actualizar_entrada=admin", "borrar_entrada=admin"],
        &["actualizar_entrada"],
    )
    .unwrap();

    assert_eq!(entrada(&output).role_only, vec!["actualizar_entrada"]);
    let routes = read(&output, "contextos/entrada/rest/src/rutas.rs");
    assert!(
        handler(&routes, "actualizar").contains("#[requiere_rol(\"admin\")]"),
        "{routes}"
    );
    // Owner or role: the use case checks the role, not the route.
    assert!(
        !handler(&routes, "borrar").contains("requiere_rol"),
        "{routes}"
    );
    let update = read(
        &output,
        "contextos/entrada/aplicacion/src/actualizar_entrada.rs",
    );
    assert!(!update.contains(OWNER_CHECK), "{update}");
    let delete = read(
        &output,
        "contextos/entrada/aplicacion/src/borrar_entrada.rs",
    );
    assert!(delete.contains(OWNER_CHECK), "{delete}");
    let config = puerto_toml::read(&output).unwrap();
    assert_eq!(
        crate::generators::consistency::auth_drift(&output, &config),
        Vec::<String>::new()
    );

    // A re-scaffold without the flag keeps it.
    scaffold_entrada(&output, "", &[], &[]).unwrap();
    assert_eq!(entrada(&output).role_only, vec!["actualizar_entrada"]);
    cleanup(&dir);
}

#[test]
fn a_transition_of_an_owned_entity_checks_its_owner_unless_it_is_solo_rol() {
    let (dir, output) = auth_project("aforo_transition_owner", false);
    scaffold_entrada(&output, "comprador_id", &[], &[]).unwrap();

    transicion_entrada(&output, "anular", &[], false).unwrap();
    let anular = read(
        &output,
        "contextos/entrada/aplicacion/src/anular_entrada.rs",
    );
    assert!(anular.contains(OWNER_CHECK), "{anular}");
    assert!(
        anular.contains("fn deberia_responder_prohibido_cuando_quien_llama_no_es_su_propietario()"),
        "{anular}"
    );

    transicion_entrada(&output, "confirmar", &["taquilla"], false).unwrap();
    let validar = read(
        &output,
        "contextos/entrada/aplicacion/src/confirmar_entrada.rs",
    );
    assert!(validar.contains(OWNER_CHECK), "{validar}");
    assert!(
        validar.contains("params.actor.tiene_rol(\"taquilla\")"),
        "{validar}"
    );
    assert!(
        !read(&output, "contextos/entrada/rest/src/confirmar_entrada.rs").contains("requiere_rol"),
        "the use case checks the role, next to the owner"
    );

    transicion_entrada(&output, "reembolsar", &["admin"], true).unwrap();
    let reembolsar = read(
        &output,
        "contextos/entrada/aplicacion/src/reembolsar_entrada.rs",
    );
    assert!(!reembolsar.contains(OWNER_CHECK), "{reembolsar}");
    assert!(
        read(&output, "contextos/entrada/rest/src/reembolsar_entrada.rs")
            .contains("#[requiere_rol(\"admin\")]")
    );
    assert_eq!(entrada(&output).role_only, vec!["reembolsar_entrada"]);
    let config = puerto_toml::read(&output).unwrap();
    assert_eq!(
        crate::generators::consistency::auth_drift(&output, &config),
        Vec::<String>::new()
    );
    cleanup(&dir);
}

#[test]
fn transicion_solo_rol_needs_a_role_and_an_owner() {
    let (dir, output) = auth_project("aforo_transition_solo_rol_refused", false);
    scaffold_entrada(&output, "", &[], &[]).unwrap();

    let err = transicion_entrada(&output, "anular", &["admin"], true).unwrap_err();
    assert!(err.contains("propietario"), "{err}");
    scaffold_entrada(&output, "comprador_id", &[], &[]).unwrap();
    let err = transicion_entrada(&output, "anular", &[], true).unwrap_err();
    assert!(err.contains("--rol"), "{err}");
    cleanup(&dir);
}

#[test]
fn the_button_of_a_transition_gets_the_entity_and_shows_to_its_owner() {
    let (dir, output) = auth_project("aforo_transition_button", true);
    scaffold_entrada(
        &output,
        "comprador_id",
        &["borrar_entrada=admin"],
        &["borrar_entrada"],
    )
    .unwrap();
    transicion_entrada(&output, "anular", &[], false).unwrap();

    let button = read(
        &output,
        "web/src/contextos/entrada/contenedores/anular-entrada.tsx",
    );
    assert!(button.contains("entrada,"), "{button}");
    assert!(
        button.contains("usuario?.id === entrada.compradorId"),
        "{button}"
    );
    assert!(
        button.contains(
            "api.POST(\"/entradas/{id}/anular\", { params: { path: { id: entrada.id } } })"
        ),
        "{button}"
    );
    let detail = read(
        &output,
        "web/src/contextos/entrada/contenedores/detalle-entrada.tsx",
    );
    assert!(
        detail.contains("<BotonAnularEntrada entrada={entrada.datos}"),
        "{detail}"
    );
    // Borrar is solo_rol: only the role shows it.
    assert!(detail.contains("{puede(\"admin\") && ("), "{detail}");
    let test = read(
        &output,
        "web/src/contextos/entrada/contenedores/anular-entrada.test.tsx",
    );
    assert!(test.contains("su propietario"), "{test}");
    cleanup(&dir);
}

#[test]
fn validar_refuses_solo_rol_without_an_owner_or_its_roles() {
    let entity = |owner: Option<&str>, roles: &[(&str, &str)]| puerto_toml::Entity {
        name: "Entrada".into(),
        use_cases: crate::generators::naming::crud_use_cases("entrada"),
        owner: owner.map(str::to_string),
        roles: roles
            .iter()
            .map(|(uc, r)| (uc.to_string(), vec![r.to_string()]))
            .collect(),
        role_only: vec!["actualizar_entrada".into()],
        ..Default::default()
    };
    let errors = crate::validation::validate_entity_access(&entity(
        None,
        &[("actualizar_entrada", "admin")],
    ));
    assert!(errors.iter().any(|e| e.contains("solo_rol")), "{errors:?}");
    let errors = crate::validation::validate_entity_access(&entity(Some("comprador_id"), &[]));
    assert!(errors.iter().any(|e| e.contains("solo_rol")), "{errors:?}");
    let errors = crate::validation::validate_entity_access(&entity(
        Some("comprador_id"),
        &[("actualizar_entrada", "admin")],
    ));
    assert_eq!(errors, Vec::<String>::new());
}

// ── 28.3: the example of a local value object ───────────────────────────────

fn scaffold_entrada_with_examples(
    output: &Path,
    args: &[&str],
    examples: &[&str],
) -> Result<(), String> {
    let fields: Vec<puerto_toml::Field> = args
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    let shared = puerto_toml::read(output).unwrap().value_object;
    let fields = puerto_toml::apply_shared_vo_inference(fields, &shared);
    let shape = scaffold::EntityShape::default().with_examples(&strings(examples));
    scaffold::run_scaffold_with_options(
        "Entrada",
        output,
        &fields,
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
        &shape,
    )
    .map_err(|e| e.to_string())
}

#[test]
fn a_local_value_object_takes_the_example_its_tests_use() {
    let (dir, output) = project(
        "aforo_local_example",
        no_portada(NewOptions {
            no_db: true,
            ..Default::default()
        }),
    );
    let args = ["titular:String", "cantidad:Cantidad:i64"];

    scaffold_entrada_with_examples(&output, &args, &["cantidad=3"]).unwrap();

    let field = |output: &Path| {
        entrada(output)
            .fields
            .into_iter()
            .find(|f| f.name == "cantidad")
            .unwrap()
    };
    assert_eq!(field(&output).own_example.as_deref(), Some("3"));
    let mother = read(&output, "contextos/entrada/dominio/src/pruebas/madres.rs");
    assert!(mother.contains("Cantidad::new(3)"), "{mother}");
    assert!(!mother.contains("Cantidad::new(42)"), "{mother}");
    let web_mother = read(&output, "web/src/pruebas/entrada.ts");
    assert!(web_mother.contains("cantidad: 3,"), "{web_mother}");

    // A re-scaffold without the flag keeps it.
    scaffold_entrada_with_examples(&output, &args, &[]).unwrap();
    assert_eq!(field(&output).own_example.as_deref(), Some("3"));
    cleanup(&dir);
}

#[test]
fn the_example_of_a_field_is_refused_where_it_would_not_be_used() {
    let (dir, output) = project(
        "aforo_local_example_refused",
        no_portada(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    scaffold::run_value_object("Email", "String", None, &output).unwrap();
    let args = [
        "titular:String",
        "cantidad:Cantidad:i64",
        "estado:Estado:enum:Libre/Vendida",
        "nota:Nota:opt:String",
        "email:Email",
    ];
    for (example, why) in [
        ("cantidad=tres", "tres"),
        ("titular=Ana", "objeto valor"),
        ("estado=Libre", "enum"),
        ("nota=hola", "Option"),
        ("email=ana@ejemplo.es", "compartido"),
        ("aforo=3", "aforo"),
    ] {
        let err = scaffold_entrada_with_examples(&output, &args, &[example]).unwrap_err();
        assert!(err.contains(why), "{example}: {err}");
    }
    assert!(!output.join("contextos/entrada").exists());
    cleanup(&dir);
}

#[test]
fn validar_refuses_the_example_of_a_field_that_cannot_use_it() {
    let (dir, output) = project(
        "aforo_validar_example",
        no_portada(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    scaffold_entrada_with_examples(&output, &["cantidad:Cantidad:i64"], &["cantidad=3"]).unwrap();
    assert!(validate::run_validate(&output).is_ok());
    let toml = read(&output, "puerto.toml").replace("ejemplo = \"3\"", "ejemplo = \"tres\"");
    fs::write(output.join("puerto.toml"), toml).unwrap();
    let err = validate::run_validate(&output).unwrap_err().to_string();
    assert!(err.contains("tres"), "{err}");
    cleanup(&dir);
}

// ── 28.4: the texts of the enums — `--textos` and `generado/textos.ts` ──────

const CONCIERTO_ARGS: [&str; 2] = ["titulo:String", "estado:Estado:enum:AlaVenta/Agotado"];

fn scaffold_concierto_with_texts(output: &Path, texts: &[&str]) -> Result<(), String> {
    let fields: Vec<puerto_toml::Field> = CONCIERTO_ARGS
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    let shape = scaffold::EntityShape::default().with_texts(&strings(texts));
    scaffold::run_scaffold_with_options(
        "Concierto",
        output,
        &fields,
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
        &shape,
    )
    .map_err(|e| e.to_string())
}

fn web_project(name: &str) -> (PathBuf, PathBuf) {
    project(
        name,
        no_portada(NewOptions {
            no_db: true,
            ..Default::default()
        }),
    )
}

const TEXTOS: &str = "web/src/generado/textos.ts";

#[test]
fn textos_sets_what_a_variant_reads_and_every_screen_takes_it_from_generado() {
    let (dir, output) = web_project("aforo_textos");
    assert!(!output.join(TEXTOS).exists(), "no enum, no texts");

    scaffold_concierto_with_texts(&output, &["estado.AlaVenta=A la venta"]).unwrap();

    let estado = |output: &Path| {
        puerto_toml::read(output)
            .unwrap()
            .entity
            .into_iter()
            .find(|e| e.name == "Concierto")
            .unwrap()
            .fields
            .into_iter()
            .find(|f| f.name == "estado")
            .unwrap()
    };
    assert_eq!(
        estado(&output)
            .texts
            .unwrap()
            .get("AlaVenta")
            .map(String::as_str),
        Some("A la venta")
    );
    let textos = read(&output, TEXTOS);
    assert!(
        textos.contains("export const TEXTOS_CONCIERTO_ESTADO: Record<string, string> = {"),
        "{textos}"
    );
    assert!(textos.contains("  AlaVenta: \"A la venta\","), "{textos}");
    assert!(textos.contains("  Agotado: \"Agotado\","), "{textos}");
    let import = "import { TEXTOS_CONCIERTO_ESTADO } from \"../../../generado/textos\";";
    for view in [
        "lista-concierto",
        "detalle-concierto",
        "formulario-concierto",
    ] {
        let src = read(
            &output,
            &format!("web/src/contextos/concierto/vistas/{view}.tsx"),
        );
        assert!(src.contains(import), "{view}:\n{src}");
        assert!(
            !src.contains("const TEXTOS_"),
            "{view} keeps its own copy:\n{src}"
        );
    }
    let form = read(
        &output,
        "web/src/contextos/concierto/vistas/formulario-concierto.tsx",
    );
    assert!(
        form.contains("Object.entries(TEXTOS_CONCIERTO_ESTADO)"),
        "{form}"
    );
    let rules = read(&output, "web/.dependency-cruiser.cjs");
    assert!(rules.contains("generado/(?!textos\\\\.ts$)"), "{rules}");

    // A re-scaffold without the flag keeps them.
    scaffold_concierto_with_texts(&output, &[]).unwrap();
    assert!(estado(&output).texts.is_some());

    // Changing them is puerto.toml and `generar bootstrap`: the screens stay as they are.
    let views = read(
        &output,
        "web/src/contextos/concierto/vistas/lista-concierto.tsx",
    );
    let toml = read(&output, "puerto.toml").replace("A la venta", "En venta");
    fs::write(output.join("puerto.toml"), toml).unwrap();
    scaffold::run_bootstrap_command(&output, false).unwrap();
    assert!(read(&output, TEXTOS).contains("  AlaVenta: \"En venta\","));
    assert_eq!(
        read(
            &output,
            "web/src/contextos/concierto/vistas/lista-concierto.tsx"
        ),
        views
    );
    cleanup(&dir);
}

#[test]
fn textos_is_refused_off_an_enum_or_off_its_variants() {
    let (dir, output) = web_project("aforo_textos_refused");
    for (texts, why) in [
        ("titulo.Uno=Uno", "enum"),
        ("estado.Nada=Nada", "Nada"),
        ("estado.AlaVenta=", "vacío"),
        ("estado=A la venta", "campo.Variante=texto"),
        ("aforo.AlaVenta=A la venta", "aforo"),
    ] {
        let err = scaffold_concierto_with_texts(&output, &[texts]).unwrap_err();
        assert!(err.contains(why), "{texts}: {err}");
    }
    assert!(!output.join("contextos/concierto").exists());
    cleanup(&dir);
}

#[test]
fn the_escaparate_takes_the_texts_from_generado() {
    let (dir, output) = project(
        "aforo_textos_escaparate",
        NewOptions {
            no_db: true,
            portada: true,
            ..Default::default()
        },
    );
    let fields: Vec<puerto_toml::Field> = CONCIERTO_ARGS
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold("Concierto", &output, &fields, OverwritePolicy::Force).unwrap();
    crate::generators::blocks::run_install("portada/producto", &output, OverwritePolicy::Force)
        .unwrap();
    crate::generators::blocks::run_install_for(
        "escaparate/tarjetas",
        Some("Concierto"),
        &output,
        OverwritePolicy::Force,
    )
    .unwrap();

    let escaparate = read(&output, "web/src/portada/escaparate.tsx");
    assert!(
        escaparate.contains("import { TEXTOS_CONCIERTO_ESTADO } from \"../generado/textos\";"),
        "{escaparate}"
    );
    assert!(!escaparate.contains("const TEXTOS_"), "{escaparate}");
    cleanup(&dir);
}

// ── 28.5: the button of a transition, only when it can be made — `puede_<verbo>` ──

fn scaffold_concierto(output: &Path) {
    let fields: Vec<puerto_toml::Field> = CONCIERTO_ARGS
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold("Concierto", output, &fields, OverwritePolicy::Force).unwrap();
}

fn transicion_concierto(output: &Path, verb: &str, internal: bool) {
    scaffold::run_generate_transition("Concierto", verb, None, &[], internal, false, output)
        .unwrap();
}

#[test]
fn the_rule_of_a_transition_is_puede_verbo_and_the_dto_says_it() {
    let (dir, output) = web_project("aforo_puede");
    scaffold_concierto(&output);

    transicion_concierto(&output, "cancelar", false);
    transicion_concierto(&output, "agotar", true);

    let domain = read(&output, "contextos/concierto/dominio/src/cancelar.rs");
    assert!(
        domain.contains("pub fn puede_cancelar(&self) -> Result<(), ErrorConcierto> {"),
        "{domain}"
    );
    assert!(domain.contains("self.puede_cancelar()?;"), "{domain}");
    assert!(
        domain.contains("entidad.puede_cancelar()"),
        "its tests check it: {domain}"
    );
    let dto = read(&output, "contextos/concierto/rest/src/dto.rs");
    assert!(dto.contains("pub puede_cancelar: bool,"), "{dto}");
    assert!(
        dto.contains("puede_cancelar: entidad.puede_cancelar().is_ok(),"),
        "{dto}"
    );
    assert!(
        !dto.contains("puede_agotar"),
        "an internal one has no button: {dto}"
    );
    let mother = read(&output, "web/src/pruebas/concierto.ts");
    assert!(mother.contains("puedeCancelar: true,"), "{mother}");
    let button = read(
        &output,
        "web/src/contextos/concierto/contenedores/cancelar-concierto.tsx",
    );
    assert!(
        button.contains("if (!concierto.puedeCancelar) return null;"),
        "{button}"
    );
    let test = read(
        &output,
        "web/src/contextos/concierto/contenedores/cancelar-concierto.test.tsx",
    );
    assert!(test.contains("puedeCancelar: false"), "{test}");

    // A re-scaffold writes the same, from `transiciones`.
    scaffold_concierto(&output);
    assert_eq!(read(&output, "contextos/concierto/rest/src/dto.rs"), dto);
    assert_eq!(read(&output, "web/src/pruebas/concierto.ts"), mother);
    cleanup(&dir);
}

#[test]
fn generar_transicion_adds_puede_verbo_to_a_dto_changed_by_hand() {
    let (dir, output) = web_project("aforo_puede_hand");
    scaffold_concierto(&output);
    let dto_path = output.join("contextos/concierto/rest/src/dto.rs");
    let dto = read(&output, "contextos/concierto/rest/src/dto.rs").replace(
        "pub struct DtoConcierto {",
        "/// Mío.\npub struct DtoConcierto {",
    );
    fs::write(&dto_path, &dto).unwrap();

    transicion_concierto(&output, "cancelar", false);

    let dto = read(&output, "contextos/concierto/rest/src/dto.rs");
    assert!(dto.contains("/// Mío."), "{dto}");
    assert!(dto.contains("pub puede_cancelar: bool,"), "{dto}");
    assert!(
        dto.contains("puede_cancelar: entidad.puede_cancelar().is_ok(),"),
        "{dto}"
    );
    cleanup(&dir);
}

// ── 28.6: create a child from its target — `EnlaceCrear<Entidad>` ───────────

fn scaffold_args(output: &Path, name: &str, args: &[&str]) {
    let fields: Vec<puerto_toml::Field> = args
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    scaffold::run_scaffold(name, output, &fields, OverwritePolicy::Force).unwrap();
}

const LINK: &str = "web/src/contextos/entrada/contenedores/enlace-crear-entrada.tsx";
const LINK_TEST: &str = "web/src/contextos/entrada/contenedores/enlace-crear-entrada.test.tsx";
const CONCIERTO_DETAIL: &str = "web/src/contextos/concierto/contenedores/detalle-concierto.tsx";
const LINK_ELEMENT: &str = "<EnlaceCrearEntrada campo=\"conciertoId\" id={id} />";
const LINK_IMPORT: &str =
    "import { EnlaceCrearEntrada } from \"../../entrada/contenedores/enlace-crear-entrada\";";

#[test]
fn a_child_gets_a_link_that_creates_it_from_the_detail_of_its_target() {
    let (dir, output) = web_project("aforo_enlace_crear");
    scaffold_args(&output, "Concierto", &["titulo:String"]);

    scaffold_args(
        &output,
        "Entrada",
        &["titular:String", "concierto_id:ref:Concierto"],
    );

    let link = read(&output, LINK);
    assert!(
        link.contains("export function EnlaceCrearEntrada("),
        "{link}"
    );
    assert!(link.contains("campo: \"conciertoId\";"), "{link}");
    assert!(
        link.contains("`${base}/entradas/nuevo?${campo}=${id}`"),
        "{link}"
    );
    assert!(link.contains("Crear entrada"), "{link}");
    assert!(!link.contains("useAuth"), "no auth: {link}");
    let test = read(&output, LINK_TEST);
    assert!(
        test.contains("`/entradas/nuevo?conciertoId=${id}`"),
        "{test}"
    );
    let detail = read(&output, CONCIERTO_DETAIL);
    assert!(detail.contains(LINK_ELEMENT), "{detail}");
    assert!(detail.contains(LINK_IMPORT), "{detail}");

    // The target's screens written again: the same detail.
    scaffold_args(&output, "Concierto", &["titulo:String"]);
    assert_eq!(read(&output, CONCIERTO_DETAIL), detail);
    // And the child's again: one link, once.
    scaffold_args(
        &output,
        "Entrada",
        &["titular:String", "concierto_id:ref:Concierto"],
    );
    assert_eq!(
        read(&output, CONCIERTO_DETAIL)
            .matches(LINK_ELEMENT)
            .count(),
        1
    );
    cleanup(&dir);
}

#[test]
fn no_link_for_a_set_a_self_reference_or_the_user() {
    let (dir, output) = project(
        "aforo_enlace_crear_none",
        no_portada(NewOptions {
            no_db: true,
            auth: Some("oidc".into()),
            ..Default::default()
        }),
    );
    scaffold_args(&output, "Etiqueta", &["nombre:String"]);
    scaffold_args(
        &output,
        "Tarea",
        &[
            "titulo:String",
            "padre_id:ref:opt:Tarea",
            "etiquetas:vec:ref:Etiqueta",
            "responsable_id:ref:Usuario",
        ],
    );

    assert!(
        !output
            .join("web/src/contextos/tarea/contenedores/enlace-crear-tarea.tsx")
            .exists()
    );
    assert!(
        !read(
            &output,
            "web/src/contextos/etiqueta/contenedores/detalle-etiqueta.tsx"
        )
        .contains("EnlaceCrear")
    );
    cleanup(&dir);
}

#[test]
fn the_link_hides_only_from_a_caller_without_the_role_of_crear() {
    let (dir, output) = auth_project("aforo_enlace_crear_rol", true);
    scaffold_args(&output, "Concierto", &["titulo:String"]);
    let fields: Vec<puerto_toml::Field> = ["titular:String", "concierto_id:ref:Concierto"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    let access =
        scaffold::ScaffoldAccess::from_args(&[], &strings(&["crear_entrada=taquilla"])).unwrap();
    scaffold::run_scaffold_with_options(
        "Entrada",
        &output,
        &fields,
        OverwritePolicy::Force,
        &access,
        &scaffold::EntityShape::default(),
    )
    .unwrap();

    let link = read(&output, LINK);
    assert!(
        link.contains("if (usuario !== null && !puede(\"taquilla\")) return null;"),
        "{link}"
    );
    let test = read(&output, LINK_TEST);
    assert!(test.contains("no tiene su rol"), "{test}");
    cleanup(&dir);
}

#[test]
fn the_escaparate_card_creates_a_child_too() {
    let (dir, output) = project(
        "aforo_enlace_escaparate",
        NewOptions {
            no_db: true,
            portada: true,
            ..Default::default()
        },
    );
    scaffold_args(&output, "Concierto", &["titulo:String"]);
    scaffold_args(
        &output,
        "Entrada",
        &["titular:String", "concierto_id:ref:Concierto"],
    );
    crate::generators::blocks::run_install("portada/producto", &output, OverwritePolicy::Force)
        .unwrap();
    crate::generators::blocks::run_install_for(
        "escaparate/tarjetas",
        Some("Concierto"),
        &output,
        OverwritePolicy::Force,
    )
    .unwrap();

    let escaparate = read(&output, "web/src/portada/escaparate.tsx");
    assert!(
        escaparate.contains(
            "<EnlaceCrearEntrada campo=\"conciertoId\" id={concierto.id} base={rutaApp} />"
        ),
        "{escaparate}"
    );
    assert!(
        escaparate.contains(
            "import { EnlaceCrearEntrada } from \"../contextos/entrada/contenedores/enlace-crear-entrada\";"
        ),
        "{escaparate}"
    );
    cleanup(&dir);
}

// ── v0.30.0's release: the edit test raced the loading of its references ──

#[test]
fn the_edit_test_waits_for_each_required_reference_before_saving() {
    // A required <select> without its option blocks the submit: on a slow CI runner the edit test
    // clicked Guardar before `/clientes` answered, and never left the form.
    let (dir, output) = web_project("aforo_edit_waits_for_refs");
    scaffold_args(&output, "Cliente", &["nombre:String"]);
    scaffold_args(
        &output,
        "Pedido",
        &[
            "cliente_id:ref:Cliente",
            "revisor_id:ref:opt:Cliente",
            "total:i64",
        ],
    );

    let test = read(
        &output,
        "web/src/contextos/pedido/contenedores/formulario-pedido.test.tsx",
    );
    let edit = &test[test.find("debería guardar la edición").unwrap()..];
    let edit = &edit[..edit.find("\n  });").unwrap()];
    let wait = edit
        .find("await elegir(\"Cliente\", sembrado.clienteId);")
        .expect(edit);
    assert!(wait < edit.find("// Actuar").unwrap(), "{edit}");
    assert!(
        !edit.contains("revisorId"),
        "an optional one does not block the submit: {edit}"
    );
    cleanup(&dir);
}
