use crate::generators::layout::{self, Layer, Place};
use std::{fs, path::Path};

use serde::Serialize;

use crate::generators::naming::{
    GeneratedFile, Paths, crud_use_case, crud_use_cases, pascal_to_snake, to_pascal_case,
    write_file, write_generated,
};
use crate::generators::render::render;
use crate::puerto_toml::PuertoConfig;

#[derive(Serialize, Clone)]
struct BootstrapUseCase {
    action: String,
    uc_pascal: String,
    /// Unit-of-work entities only: which ports the use case is built with.
    repository: bool,
    uow: bool,
    /// A use case of a `fichero` field (Fase 38): built with the file store too.
    almacen: bool,
}

#[derive(Serialize)]
struct BootstrapEntity {
    pascal: String,
    snake: Place,
    #[serde(flatten)]
    paths: Paths,
    db: bool,
    /// Its writes go through a `Pg{Entity}UnitOfWorkFactory` (ADR-0018 § 2).
    uow: bool,
    /// Some use case is built with the repository / the unit of work factory.
    needs_repository: bool,
    needs_uow: bool,
    use_cases: Vec<BootstrapUseCase>,
    /// The fields of `Api{Entity}`: every use case but its transitions'.
    api_use_cases: Vec<BootstrapUseCase>,
    /// Its transitions' use cases (27.12), each on its own `Api{UseCase}`.
    transitions: Vec<BootstrapUseCase>,
    /// The use cases of its `fichero` fields (Fase 38), built by `construir_ficheros` and routed by
    /// `ApiFicheros{Entity}`.
    files: Vec<BootstrapUseCase>,
}

/// Whether an entity's writes go through a unit of work: in an `events` project, one with the five
/// CRUD use cases, and one without some of them but with its unit of work on disk (43.2, 46.2).
pub fn uses_unit_of_work(entity: &crate::puerto_toml::Entity, events: bool) -> bool {
    let crud = crud_use_cases(&pascal_to_snake(&entity.name));
    let whole = crud.iter().all(|uc| entity.use_cases.contains(uc));
    events && entity.db && (whole || entity.unit_of_work)
}

/// What the wiring templates know of each entity.
fn bootstrap_entities(config: &PuertoConfig) -> Vec<BootstrapEntity> {
    let events = config.project.has_events();
    config
        .entity
        .iter()
        .map(|entity| {
            let snake = config.place(&entity.name);
            let uow = uses_unit_of_work(entity, events);
            // With a unit of work, `create` only writes; `get` and `list` only read; the rest
            // (update, delete and every custom use case) read, then write. Without one, every use
            // case holds the repository.
            let create = crud_use_case("create", &snake);
            let reads = [
                crud_use_case("get", &snake),
                crud_use_case("list", &snake),
                crate::generators::naming::mine_use_case(&snake),
            ];
            let use_cases: Vec<BootstrapUseCase> = entity
                .use_cases
                .iter()
                .map(|uc| BootstrapUseCase {
                    action: uc.clone(),
                    uc_pascal: to_pascal_case(uc),
                    repository: !uow || *uc != create,
                    uow: uow && !reads.contains(uc),
                    almacen: false,
                })
                .collect();
            // Fase 38: uploading and removing write; downloading only reads.
            let files: Vec<BootstrapUseCase> =
                crate::generators::types::file_ctxs(&snake, &entity.fields)
                    .into_iter()
                    .flat_map(|f| {
                        [
                            (f.subir, f.subir_pascal, true),
                            (f.descargar, f.descargar_pascal, false),
                            (f.quitar, f.quitar_pascal, true),
                        ]
                    })
                    .map(|(action, uc_pascal, writes)| BootstrapUseCase {
                        action,
                        uc_pascal,
                        repository: true,
                        uow: uow && writes,
                        almacen: true,
                    })
                    .collect();
            let routed = entity.routed_transition_use_cases();
            let own = entity.api_use_cases();
            let pick = |names: &[String]| -> Vec<BootstrapUseCase> {
                use_cases
                    .iter()
                    .filter(|uc| names.contains(&uc.action))
                    .cloned()
                    .collect()
            };
            let (transitions, api_use_cases) = (pick(&routed), pick(&own));
            BootstrapEntity {
                pascal: entity.name.clone(),
                api_use_cases,
                transitions,
                files,
                db: entity.db,
                uow,
                needs_repository: use_cases.iter().any(|uc| uc.repository),
                needs_uow: use_cases.iter().any(|uc| uc.uow),
                use_cases,
                paths: Paths::of(&snake),
                snake,
            }
        })
        .collect()
}

fn build_context(config: &PuertoConfig) -> tera::Context {
    let (entities, project) = (&config.entity, &config.project);
    let mut ctx = tera::Context::new();
    let wired = bootstrap_entities(config);
    // Each context once: several entities may share its crates (ADR-0043).
    let mut contexts: Vec<&str> = vec![];
    for entity in &wired {
        if !contexts.contains(&entity.snake.context()) {
            contexts.push(entity.snake.context());
        }
    }
    ctx.insert("contexts", &contexts);
    ctx.insert("entities", &wired);
    let auth = project.has_auth();
    // An auth project's users live in Postgres whenever the project has a database.
    let user_db = auth && project.db;
    // Before its first Postgres entity too: `recorridos.rs` calls `construir_app_con_pool` (48.5).
    ctx.insert("has_db", &(project.db || entities.iter().any(|e| e.db)));
    ctx.insert("web", &project.web);
    ctx.insert("auth", &auth);
    ctx.insert("user_db", &user_db);
    let local = project.auth.as_deref() == Some("local");
    ctx.insert("local", &local);
    // Fase 39: whether the local account cycle is wired; `regenerate_bootstrap` knows from disk.
    ctx.insert("cuenta", &local);
    // Fase 41 (ADR-0037): the live stream comes with the events, whose outbox notifies it.
    let en_vivo = project.has_events();
    ctx.insert("en_vivo", &en_vivo);
    ctx.insert("notificaciones", &project.notificaciones);
    // Fase 53 (ADR-0044): the personal keys come with the first tool.
    let claves = local && !config.tool.is_empty();
    ctx.insert("claves", &claves);
    ctx.insert("tools", &crate::generators::tools::served_tools(config));
    ctx.insert(
        "apis",
        &api_expression(
            entities,
            auth,
            local,
            claves,
            en_vivo,
            project.notificaciones,
        ),
    );
    ctx.insert("any_db", &entities.iter().any(|e| e.db));
    ctx.insert(
        "any_files",
        &entities
            .iter()
            .any(|e| !crate::generators::file_fields(&e.fields).is_empty()),
    );
    // The spec export test wraps a mock per use case in an `Arc`.
    ctx.insert(
        "wraps_mocks",
        &(auth || entities.iter().any(|e| !e.use_cases.is_empty())),
    );
    ctx
}

/// What `OpenApiService` serves: `()` with no API, the one `api_{snake}`, or a tuple of them —
/// `(api_me, api_usuario)` last in an auth project, then `api_auth` in a local one —
/// `(api_auth, api_claves)` with tools —, then `api_en_vivo` in one with events —
/// `(api_en_vivo, api_notificaciones)` with the inbox.
fn api_expression(
    entities: &[crate::puerto_toml::Entity],
    auth: bool,
    local: bool,
    claves: bool,
    en_vivo: bool,
    notificaciones: bool,
) -> String {
    // An entity and its transitions' APIs are one element: a tuple holds at most 16.
    let mut apis: Vec<String> = entities
        .iter()
        .map(|e| {
            let snake = pascal_to_snake(&e.name);
            let own = format!("api_{snake}");
            let mut rest: Vec<String> = e
                .routed_transition_use_cases()
                .iter()
                .map(|uc| format!("api_{uc}"))
                .collect();
            // Fase 38: the routes of its files, on their own `Api`.
            if !crate::generators::file_fields(&e.fields).is_empty() {
                rest.push(format!("api_ficheros_{snake}"));
            }
            if rest.is_empty() {
                own
            } else {
                format!("({own}, {})", rest.join(", "))
            }
        })
        .collect();
    if auth {
        // One element: a tuple holds at most 16.
        apis.push("(api_me, api_usuario)".into());
    }
    if claves {
        apis.push("(api_auth, api_claves)".into());
    } else if local {
        apis.push("api_auth".into());
    }
    if notificaciones {
        // One element: a tuple holds at most 16.
        apis.push("(api_en_vivo, api_notificaciones)".into());
    } else if en_vivo {
        apis.push("api_en_vivo".into());
    }
    // poem implements `OpenApi` for tuples of up to 16: past that, tuples of tuples.
    while apis.len() > 16 {
        apis = apis
            .chunks(16)
            .map(|c| match c {
                [single] => single.clone(),
                _ => format!("({})", c.join(", ")),
            })
            .collect();
    }
    match apis.as_slice() {
        [single] => single.clone(),
        _ => format!("({})", apis.join(", ")),
    }
}

/// `web`: the project has a frontend, whose task exports the spec too (ADR-0013).
#[cfg(test)]
pub fn generate_bootstrap_content(
    entities: &[crate::puerto_toml::Entity],
    web: bool,
) -> Result<String, crate::generators::render::RenderError> {
    let project = crate::puerto_toml::Project {
        web,
        ..Default::default()
    };
    generate_bootstrap_for(entities, &project)
}

/// `project`: whether it has a frontend (the task that exports the spec), domain events (its CRUD
/// entities are wired with a unit of work), auth (the authenticator, `GET /me`) and a database.
#[cfg(test)]
pub fn generate_bootstrap_for(
    entities: &[crate::puerto_toml::Entity],
    project: &crate::puerto_toml::Project,
) -> Result<String, crate::generators::render::RenderError> {
    let config = PuertoConfig {
        entity: entities.to_vec(),
        project: project.clone(),
        ..Default::default()
    };
    render("bootstrap/bootstrap.tera", &build_context(&config))
}

/// `puerto generar bootstrap` — refuses when the manifest describes code that is not on disk.
///
/// The write itself is unconditional in `regenerate_bootstrap()` (scaffold calls it right after
/// writing the very files in question). The refusal belongs to the standalone command, which is
/// the one a user runs against a manifest they hand-edited.
pub fn run_bootstrap_command(
    base: &Path,
    allow_missing: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let (pending, broken): (Vec<_>, Vec<_>) =
        crate::generators::consistency::missing_entity_files(base, &config)
            .into_iter()
            .partition(|d| d.pending);
    if !allow_missing {
        let mut lines = crate::generators::consistency::drift_lines(&broken);
        lines.extend(crate::generators::consistency::missing_consumer_files(
            base, &config,
        ));
        lines.extend(crate::generators::consistency::missing_scheduled_task_files(base, &config));
        lines.extend(crate::generators::consistency::missing_mail_files(
            base, &config,
        ));
        lines.extend(crate::generators::consistency::broken_tools(base, &config));
        if !lines.is_empty() {
            return Err(format!(
                "no se escribe un cableado generado que no compilaría:\n  {}\n\nPasa \
                 --permitir-faltantes para escribirlo igualmente.",
                lines.join("\n  ")
            )
            .into());
        }
    }
    regenerate_bootstrap(base)?;
    println!("✓ bootstrap.rs regenerado.");
    if config.project.web {
        println!("✓ web/src/generado/ regenerado.");
    }
    for line in crate::generators::consistency::drift_lines(&pending) {
        eprintln!("⚠ {line}");
    }
    Ok(())
}

/// What to run once a command changed the API: the spec export fails `task test` until then.
pub fn api_changed(base: &Path) -> String {
    let web = crate::puerto_toml::read(base).is_ok_and(|c| c.project.web);
    let taskfile = fs::read_to_string(base.join(layout::TASKFILE)).unwrap_or_default();
    let (command, does) = if web {
        (
            "task web:sync",
            "exporta la especificación y regenera los tipos de la web",
        )
    } else if taskfile.contains("\n  api:openapi:") {
        ("task api:openapi", "exporta docs/api/openapi.json")
    } else {
        // A project from before the task (0.34.1).
        (
            "UPDATE_OPENAPI=1 cargo test -p api openapi",
            "exporta docs/api/openapi.json",
        )
    };
    format!("\nLa API cambió. Siguiente: {command}   ({does})")
}

/// What `generar aplicacion|repositorio|presentacion|web` end with (47.2): the wiring, once the
/// last layer of the API is there, and what comes next. Both read from disk: the layers can be
/// written in any order. `layer` is `None` for the screens, whose types come from the spec.
pub fn finish_layer(
    base: &Path,
    pascal: &str,
    layer: Option<Layer>,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::generators::consistency::{is_wired, next_layer};
    let config = crate::puerto_toml::read(base)?;
    let snake = pascal_to_snake(pascal);
    let was_wired = is_wired(base, &snake);
    regenerate_bootstrap(base)?;
    let wired = is_wired(base, &snake);
    if wired && !was_wired {
        println!("✓ {pascal} cableada: la API sirve sus rutas");
    }
    let api = wired && (!was_wired || matches!(layer, Some(Layer::Rest) | None));
    if api {
        println!("{}", api_changed(base));
    }
    if let Some(next) = next_layer(base, &config, pascal) {
        println!("\n  {}: {next}", if api { "Después" } else { "Siguiente" });
    }
    Ok(())
}

/// Read puerto.toml and overwrite the generated wiring: `presentacion/cableado/src/lib.rs`,
/// `presentacion/api/src/generado/bootstrap.rs` and, in a web project, `web/src/generado/*`. The
/// `cableado` and `api` crates gain the crates of every context.
///
/// Warns — rather than refuses — on manifest/filesystem drift: this runs inside `scaffold`, where
/// the entity being generated is fine and it is some *other* declared entity that is missing. That
/// one is not wired (47.1): its crates are not there, and Cargo would load nothing.
pub fn regenerate_bootstrap(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;

    let mut broken = crate::generators::consistency::missing_entity_files(base, &config);
    broken.retain(|d| !d.pending);
    for line in crate::generators::consistency::drift_lines(&broken)
        .into_iter()
        .chain(crate::generators::consistency::missing_consumer_files(
            base, &config,
        ))
        .chain(crate::generators::consistency::missing_scheduled_task_files(base, &config))
        .chain(crate::generators::consistency::missing_mail_files(
            base, &config,
        ))
        .chain(crate::generators::consistency::broken_tools(base, &config))
    {
        eprintln!("⚠ {line}");
    }

    let wired = crate::generators::consistency::wireable(base, &config);
    let ctx = wiring_context(base, &wired);
    sync_cableado_manifest(base, &render("bootstrap/cableado_cargo.tera", &ctx)?)?;
    write_generated(base, &wiring_files(&ctx)?)?;
    if wired
        .entity
        .iter()
        .any(|e| !crate::generators::file_fields(&e.fields).is_empty())
    {
        add_files_to_project(base)?;
    }
    if config.project.db {
        // `construir_app_con_pool` takes a `sqlx::PgPool`.
        add_crate_dependency(
            base,
            layout::API_MANIFEST,
            "dependencies",
            "sqlx",
            "{ workspace = true }",
        )?;
    }
    for entity in &wired.entity {
        let snake = config.place(&entity.name);
        add_crate_dependency(
            base,
            layout::API_MANIFEST,
            "dependencies",
            &layout::crate_name(&snake, Layer::Rest),
            "{ workspace = true }",
        )?;
        if !entity.use_cases.is_empty() {
            // The spec export test builds every API from the use cases' doubles.
            add_crate_dependency(
                base,
                layout::API_MANIFEST,
                "dev-dependencies",
                &layout::crate_name(&snake, Layer::Application),
                "{ workspace = true, features = [\"pruebas\"] }",
            )?;
        }
    }

    write_use_case_builders(base, &wired)?;

    crate::generators::crates::sync_workspace_dependencies(base)?;
    crate::generators::events::regenerate_events(base, &config)?;
    crate::generators::worker::regenerate_registry(base, &config)?;
    crate::generators::web::regenerate_web(base, &config)?;

    Ok(())
}

/// What `cableado/src/lib.rs` and `bootstrap.rs` are rendered with: `wired`, the entities with all
/// their layers, and the pieces an older project may lack.
fn wiring_context(base: &Path, wired: &PuertoConfig) -> tera::Context {
    let mut ctx = build_context(wired);
    // A local project from before Fase 39 has no account cycle (ADR-0035): wiring it would name use
    // cases it lacks. It is wired once `solicitar_restablecimiento` is there.
    let user = Place::root(layout::USER_CONTEXT);
    let cycle = layout::use_case(&user, "solicitar_restablecimiento");
    ctx.insert(
        "cuenta",
        &(wired.project.auth.as_deref() == Some("local") && base.join(cycle).exists()),
    );
    // Likewise the login attempts (46.1): a `login.rs` from before them has no field to fill.
    let login = base.join(layout::use_case(&user, "login"));
    ctx.insert(
        "intentos",
        &std::fs::read_to_string(login).is_ok_and(|src| src.contains("AlmacenIntentos")),
    );
    ctx
}

fn wiring_files(
    ctx: &tera::Context,
) -> Result<[GeneratedFile; 2], crate::generators::render::RenderError> {
    Ok([
        (
            layout::CABLEADO_LIB.into(),
            Some(render("bootstrap/cableado.tera", ctx)?),
        ),
        (
            layout::BOOTSTRAP_RS.into(),
            Some(render("bootstrap/bootstrap.tera", ctx)?),
        ),
    ])
}

/// Every file `generar bootstrap` rewrites whole, as it would leave them but for `cargo fmt`.
pub fn generated_files(
    base: &Path,
    config: &PuertoConfig,
) -> Result<Vec<GeneratedFile>, Box<dyn std::error::Error>> {
    let wired = crate::generators::consistency::wireable(base, config);
    let mut files = wiring_files(&wiring_context(base, &wired))?.to_vec();
    files.extend(crate::generators::events::events_files(base, config)?);
    files.extend(crate::generators::worker::registry_file(base, config)?);
    files.extend(crate::generators::web::web_generated_files(base, config)?);
    Ok(files)
}

/// `presentacion/cableado/Cargo.toml` gains the crates of `generated` it lacks and keeps the rest:
/// `casos.rs` is the user's, and so is what it needs (44.8). Only a crate of a context that is no
/// longer there goes: with it, Cargo does not load the workspace.
fn sync_cableado_manifest(base: &Path, generated: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join(layout::CABLEADO_MANIFEST);
    if !path.exists() {
        return Ok(write_file(&path, generated)?);
    }
    let src = fs::read_to_string(&path)?;
    let is_gone = |line: &str| {
        let Some(name) = line.trim_end().strip_suffix(" = { workspace = true }") else {
            return false;
        };
        !generated.contains(line)
            && Layer::ALL.into_iter().any(|layer| {
                name.strip_prefix(&format!("{}_", layer.prefix()))
                    .is_some_and(|c| {
                        !base
                            .join(layout::crate_manifest(&Place::root(c), layer))
                            .exists()
                    })
            })
    };
    let kept: String = src
        .split_inclusive('\n')
        .filter(|line| !is_gone(line))
        .collect();
    if kept != src {
        fs::write(&path, kept)?;
    }
    let (_, dependencies) = generated.split_once("[dependencies]\n").unwrap_or_default();
    for (name, value) in dependencies.lines().filter_map(|l| l.split_once(" = ")) {
        add_crate_dependency(base, layout::CABLEADO_MANIFEST, "dependencies", name, value)?;
    }
    Ok(())
}

/// `presentacion/cableado/src/<c>/casos.rs`, how each use case of a context is built (Fase 33.2,
/// ADR-0029): the user's. Written whole when missing; otherwise only the function of a use case
/// it lacks (no `fn <use case>(`) is appended. Never rewritten.
fn write_use_case_builders(
    base: &Path,
    config: &PuertoConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    for entity in bootstrap_entities(config) {
        if entity.use_cases.is_empty() {
            continue;
        }
        let path = base.join(layout::cableado_use_cases(&entity.snake));
        let existing = fs::read_to_string(&path).ok();
        let missing: Vec<&BootstrapUseCase> = entity
            .use_cases
            .iter()
            .chain(&entity.files)
            .filter(|uc| {
                existing
                    .as_deref()
                    .is_none_or(|src| !src.contains(&format!("fn {}(", uc.action)))
            })
            .collect();
        if missing.is_empty() {
            continue;
        }
        let mut ctx = tera::Context::new();
        ctx.insert("entity", &entity);
        ctx.insert("use_cases", &missing);
        ctx.insert("header", &existing.is_none());
        let functions = render("bootstrap/cableado_casos.tera", &ctx)?;
        let content = match existing {
            Some(src) => format!("{}\n{functions}", src.trim_end()),
            None => functions,
        };
        write_file(&path, &content)?;
    }
    Ok(())
}

/// What the first `fichero` field brings to a project (Fase 38): `puerto-ficheros` in the `api`
/// binary (with `s3`, so `FICHEROS_URL=s3://…` needs no rebuild), `FICHEROS_URL` in `.env` and
/// `.env.example`, and the local store's directory in `.gitignore`. Each only once.
fn add_files_to_project(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    add_crate_dependency(
        base,
        layout::API_MANIFEST,
        "dependencies",
        "puerto-ficheros",
        "{ workspace = true, features = [\"s3\"] }",
    )?;
    let vars = "\n# Ficheros (ADR-0034 de Puerto): dónde van sus bytes. En producción, s3://<bucket> con las\n\
                # AWS_* (AWS_ENDPOINT para R2 o MinIO). FICHEROS_TAMANO_MAXIMO, en bytes (10 MiB por defecto).\n\
                FICHEROS_URL=file://./ficheros\n";
    for file in [".env", ".env.example"] {
        let path = base.join(file);
        let mut content = fs::read_to_string(&path).unwrap_or_default();
        if content.contains("FICHEROS_URL") {
            continue;
        }
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(vars);
        fs::write(&path, content)?;
    }
    let gitignore = base.join(".gitignore");
    let mut ignored = fs::read_to_string(&gitignore).unwrap_or_default();
    if !ignored.lines().any(|l| l == "/ficheros") {
        if !ignored.is_empty() && !ignored.ends_with('\n') {
            ignored.push('\n');
        }
        ignored.push_str("/ficheros\n");
        fs::write(&gitignore, ignored)?;
    }
    Ok(())
}

/// Adds `name = value` to the `[section]` of the crate manifest `manifest` (a path under `base`)
/// unless it is there: at the end of the section, which is created at the end of the file when
/// missing. How a binary gains a crate of the project (ADR-0023 § 7).
pub fn add_crate_dependency(
    base: &Path,
    manifest: &str,
    section: &str,
    name: &str,
    value: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join(manifest);
    let src = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // As Cargo reads it: `name.workspace = true` and `[section.name]` are there too.
    let declared = crate::generators::crates::parse_manifest(&path, &src)?;
    if declared.get(section).is_some_and(|s| s.get(name).is_some()) {
        return Ok(());
    }
    let header = format!("[{section}]\n");
    let line = format!("{name} = {value}\n");
    let out = match src.find(&header) {
        Some(at) => {
            let body = at + header.len();
            let end = src[body..].find("\n[").map_or(src.len(), |i| body + i + 1);
            let end = body + src[body..end].trim_end().len();
            let sep = if end > body { "\n" } else { "" };
            format!("{}{sep}{}{}", &src[..end], line.trim_end(), &src[end..])
        }
        None => {
            let sep = if src.ends_with('\n') { "\n" } else { "\n\n" };
            format!("{src}{sep}{header}{line}")
        }
    };
    fs::write(&path, out)?;
    Ok(())
}
