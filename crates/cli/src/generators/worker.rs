//! The worker (ADR-0018 § 5, ADR-0036): the `presentacion/worker` crate `puerto nuevo --eventos`
//! writes — or the first `puerto generar tarea-programada` of a `--db` project without events —, its
//! `generado/registro.rs` (always regenerated from puerto.toml, on the project's transport) and
//! `puerto generar consumidor`.

use crate::generators::layout::{self, Layer, Place};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::generators::bootstrap::uses_unit_of_work;
use crate::generators::naming::{
    GeneratedFile, crud_events, event_variant, pascal_to_snake, to_pascal_case, write_file,
    write_generated,
};
use crate::generators::render::render;
use crate::puerto_toml::{Consumer, Entity, PuertoConfig};

/// The transport that needs a broker: its registry wires `puerto-kafka`, its outbox migration has
/// no `entregas_eventos` and its `docker-compose.yml` runs Redpanda.
pub const KAFKA_TRANSPORT: &str = "kafka";

/// Names the worker's generated code already uses: a consumer or a scheduled task named after one
/// would not compile.
pub(crate) const RESERVED_CONSUMER_TYPES: &[&str] = &[
    "Arc",
    "SobreEvento",
    "ManejadorEvento",
    "ResultadoManejo",
    "ConfigKafka",
    "PublicadorKafka",
    "SuscripcionKafka",
    "Bucles",
    "DescartadosPostgres",
    "EntregasPostgres",
    "OutboxPostgres",
    "SuscripcionPostgres",
    "ConfigWorker",
    "EjecucionesProgramadasPostgres",
    "Programacion",
];

/// A use case a consumer holds (`generar consumidor --usa`, 27.14), and where `cableado` builds it.
#[derive(Debug, Clone, Serialize)]
pub struct UsedUseCase {
    pub uc: String,
    pub uc_pascal: String,
    pub entity_snake: Place,
    /// Its entity's application code (ADR-0043): `aplicacion_pedido::linea_pedido`.
    pub aplicacion: String,
    /// `cableado::<entity>::construir` takes the pool: the entity is in Postgres.
    pub db: bool,
    /// Its params carry an `actor`: a protected use case of an auth project.
    pub actor: bool,
    /// A CRUD list: `todas_las_paginas` reads it whole.
    pub list: bool,
}

/// The entities that declare the use case `name`: two contexts can call theirs the same.
pub(crate) fn declaring<'a>(config: &'a PuertoConfig, name: &str) -> Vec<&'a Entity> {
    config
        .entity
        .iter()
        .filter(|e| e.use_cases.iter().any(|uc| uc == name))
        .collect()
}

/// `name`, a use case of `entity`, as the file that calls it needs it.
pub(crate) fn used_use_case(config: &PuertoConfig, entity: &Entity, name: &str) -> UsedUseCase {
    let snake = config.place(&entity.name);
    UsedUseCase {
        uc: name.to_string(),
        uc_pascal: to_pascal_case(name),
        db: entity.db,
        actor: config.project.has_auth() && !entity.internal.iter().any(|uc| uc == name),
        list: name == crate::generators::naming::crud_use_case("list", &snake),
        aplicacion: snake.path(Layer::Application),
        entity_snake: snake,
    }
}

/// The use cases `names` name, each with the entity that declares it; an unknown one is an error.
pub(crate) fn used_use_cases(
    config: &PuertoConfig,
    names: &[String],
) -> Result<Vec<UsedUseCase>, String> {
    let mut used: Vec<UsedUseCase> = vec![];
    for name in names {
        let entity = match declaring(config, name)[..] {
            [entity] => entity,
            [] => {
                return Err(format!(
                    "--usa: ningún [[entidad]] de puerto.toml declara el caso de uso '{name}'"
                ));
            }
            ref declaring => {
                let builders: Vec<String> = declaring
                    .iter()
                    .map(|e| format!("`cableado::{}::construir`", pascal_to_snake(&e.name)))
                    .collect();
                return Err(format!(
                    "--usa: '{name}' es un caso de uso de más de una entidad, y aquí no se puede \
                     decir de cuál. Genéralo sin él y constrúyelo a mano en su fichero, con {}",
                    builders.join(" o ")
                ));
            }
        };
        if used.iter().any(|u| &u.uc == name) {
            continue;
        }
        let use_case = used_use_case(config, entity, name);
        // 36.2: an owned list gives each caller their rows, and the system owns none.
        if use_case.list
            && crate::generators::auth::Access::in_config(config, &entity.name).checks_owner(name)
        {
            return Err(format!(
                "--usa: '{name}' le da a cada uno sus filas y el worker no es dueño de ninguna. \
                 Dale un caso de uso interno (`puerto generar caso-de-uso {} <accion> --interno`), \
                 o haz la lista solo de su rol (`--solo-rol {name}`)",
                entity.name
            ));
        }
        used.push(use_case);
    }
    Ok(used)
}

/// The contexts of `uses`, in the order the use cases name them, and whether each is built from the
/// pool: `cableado::<c>::construir` once per context.
pub(crate) fn used_contexts(uses: &[UsedUseCase]) -> Vec<(&str, bool)> {
    let mut contexts: Vec<(&str, bool)> = vec![];
    for u in uses {
        if !contexts.iter().any(|(c, _)| *c == &*u.entity_snake) {
            contexts.push((&u.entity_snake, u.db));
        }
    }
    contexts
}

/// An event type some entity declares, and where its constant lives.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeclaredEvent {
    pub event_type: String,
    /// `PRODUCT_CREATED`, exported by the entity's `events.rs`.
    pub constant: String,
    /// `product_created`: a function name in the consumer's tests.
    pub const_lower: String,
    /// The `{Entity}Event` variant: `Created`.
    pub variant: String,
    pub entity_pascal: String,
    pub entity_snake: Place,
    /// Its entity's domain code (ADR-0043): `dominio_pedido::linea_pedido`.
    pub dominio: String,
}

/// Every event type the project's entities record: the CRUD ones of each entity that writes
/// through a unit of work, then its custom ones.
pub fn declared_events(config: &PuertoConfig) -> Vec<DeclaredEvent> {
    config
        .entity
        .iter()
        .filter(|e| uses_unit_of_work(e, config.project.has_events()))
        .flat_map(|entity| {
            let snake = config.place(&entity.name);
            crud_events(&snake)
                .into_iter()
                .chain(
                    entity
                        .events
                        .iter()
                        .map(|event| (event_variant(&snake, event), event.clone())),
                )
                .map(|(variant, event_type)| DeclaredEvent {
                    constant: event_type.to_uppercase(),
                    const_lower: event_type.clone(),
                    event_type,
                    variant,
                    entity_pascal: entity.name.clone(),
                    entity_snake: snake.clone(),
                    dominio: snake.path(Layer::Domain),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether the project at `config` has a `worker/`: every `events` project does, and every one with
/// a `[[tarea_programada]]`.
pub fn has_worker(config: &PuertoConfig) -> bool {
    config.project.events.is_some() || !config.scheduled.is_empty()
}

fn on_kafka(config: &PuertoConfig) -> bool {
    config.project.events.as_deref() == Some(KAFKA_TRANSPORT)
}

/// The declared events `consumer` subscribes to, in its order. Errors on one nobody declares.
pub(crate) fn subscribed(
    consumer: &Consumer,
    declared: &[DeclaredEvent],
) -> Result<Vec<DeclaredEvent>, String> {
    consumer
        .events
        .iter()
        .map(|event| {
            declared
                .iter()
                .find(|d| d.event_type == *event)
                .cloned()
                .ok_or_else(|| undeclared_event(event, declared))
        })
        .collect()
}

fn undeclared_event(event: &str, declared: &[DeclaredEvent]) -> String {
    let known: Vec<&str> = declared.iter().map(|d| d.event_type.as_str()).collect();
    if known.is_empty() {
        format!(
            "ninguna entidad declara el evento '{event}': aún no hay entidades CRUD que registren \
             eventos"
        )
    } else {
        format!(
            "ninguna entidad declara el evento '{event}'. Los declarados: {}",
            known.join(", ")
        )
    }
}

#[derive(Serialize)]
struct RegistryConsumer {
    name: String,
    pascal: String,
    /// The constants it is routed: `PRODUCT_CREATED`.
    events: Vec<String>,
    /// The aggregates whose topics it reads (Kafka): `product`, sorted.
    aggregates: Vec<String>,
    /// The handler, as the registry builds it: `{Consumer}::construir(&pool)` for a `[[consumidor]]`, the
    /// `Send{Mail}Mail { … }` of a mail sent on events.
    handler: String,
}

/// A `[[tarea_programada]]` as the registry wires it.
#[derive(Debug, Serialize)]
struct RegistryTask<'a> {
    name: &'a str,
    pascal: String,
    cron: &'a str,
    zone: Option<&'a str>,
}

/// `presentacion/worker/src/generado/registro.rs`: the relay and every `[[consumidor]]`, on the project's
/// transport, and every `[[tarea_programada]]`. Without events, only the scheduled tasks.
pub fn generate_registry(config: &PuertoConfig) -> Result<String, Box<dyn std::error::Error>> {
    let tasks: Vec<RegistryTask> = config
        .scheduled
        .iter()
        .map(|t| RegistryTask {
            name: &t.name,
            pascal: to_pascal_case(&t.name),
            cron: &t.cron,
            zone: t.zone.as_deref(),
        })
        .collect();
    if !config.project.has_events() {
        let mut ctx = tera::Context::new();
        ctx.insert("events", &false);
        ctx.insert(
            "imports",
            &[
                "puerto_eventos::{Bucles, ConfigWorker, Programacion}",
                "puerto_sqlx::programadas::EjecucionesProgramadasPostgres",
            ],
        );
        ctx.insert("consumers", &Vec::<RegistryConsumer>::new());
        ctx.insert("modules", &Vec::<(&str, &str)>::new());
        ctx.insert("mails", &false);
        ctx.insert("tasks", &tasks);
        return Ok(render("worker/registry.tera", &ctx)?);
    }
    let declared = declared_events(config);
    // entity snake → the constants its consumers name, in declaration order.
    let mut constants: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut consumers = vec![];
    for consumer in &config.consumer {
        let events = subscribed(consumer, &declared)
            .map_err(|e| format!("consumer '{}': {e}", consumer.name))?;
        for event in &events {
            let names = constants.entry(event.dominio.clone()).or_default();
            if !names.contains(&event.constant) {
                names.push(event.constant.clone());
            }
        }
        let mut aggregates: Vec<String> =
            events.iter().map(|e| e.entity_snake.to_string()).collect();
        aggregates.sort();
        aggregates.dedup();
        let pascal = to_pascal_case(&consumer.name);
        consumers.push(RegistryConsumer {
            name: consumer.name.clone(),
            handler: format!("{pascal}::construir(&pool)"),
            pascal,
            events: events.into_iter().map(|e| e.constant).collect(),
            aggregates,
        });
    }
    // Each mail sent on events is one more consumer, `correo_<name>` (ADR-0020 § 3).
    let mut template_mailers: Vec<String> = vec![];
    for mail in config.mail.iter().filter(|m| !m.on.is_empty()) {
        let consumer = Consumer {
            name: format!("correo_{}", mail.name),
            events: mail.on.clone(),
        };
        let events =
            subscribed(&consumer, &declared).map_err(|e| format!("mail '{}': {e}", mail.name))?;
        for event in &events {
            let names = constants.entry(event.dominio.clone()).or_default();
            if !names.contains(&event.constant) {
                names.push(event.constant.clone());
            }
        }
        let mut aggregates: Vec<String> =
            events.iter().map(|e| e.entity_snake.to_string()).collect();
        aggregates.sort();
        aggregates.dedup();
        let mail_pascal = to_pascal_case(&mail.name);
        template_mailers.push(format!(
            "infra_correo::{}::EnviadorCorreo{mail_pascal}Plantilla",
            mail.name
        ));
        let pascal = format!("EnviarCorreo{mail_pascal}");
        consumers.push(RegistryConsumer {
            handler: format!(
                "{pascal} {{ enviador: Arc::new(EnviadorCorreo{mail_pascal}Plantilla::new(enviador.clone())), \
                 correos_enviados: correos_enviados.clone() }}"
            ),
            name: consumer.name,
            pascal,
            events: events.into_iter().map(|e| e.constant).collect(),
            aggregates,
        });
    }
    let mails = !template_mailers.is_empty();

    let mut imports: Vec<String> = constants
        .into_iter()
        .map(|(dominio, mut names)| {
            names.sort();
            format!("{dominio}::eventos::{}", braced(&names))
        })
        .collect();
    let kafka = on_kafka(config);
    let adapters: &[&str] = match (kafka, consumers.is_empty()) {
        (false, true) => &["EntregasPostgres", "OutboxPostgres"],
        (false, false) => &[
            "DescartadosPostgres",
            "EntregasPostgres",
            "OutboxPostgres",
            "SuscripcionPostgres",
        ],
        (true, true) => &["OutboxPostgres"],
        (true, false) => &["DescartadosPostgres", "OutboxPostgres"],
    };
    let adapters: Vec<String> = adapters.iter().map(|a| a.to_string()).collect();
    imports.push(format!("puerto_sqlx::eventos::{}", braced(&adapters)));
    if mails {
        imports.push("puerto_sqlx::correo::CorreosEnviadosPostgres".into());
        imports.extend(template_mailers);
    }
    if tasks.is_empty() {
        imports.push("puerto_eventos::{Bucles, ConfigWorker}".into());
    } else {
        imports.push("puerto_eventos::{Bucles, ConfigWorker, Programacion}".into());
        imports.push("puerto_sqlx::programadas::EjecucionesProgramadasPostgres".into());
    }
    if kafka {
        let types = if consumers.is_empty() {
            "{ConfigKafka, PublicadorKafka}"
        } else {
            "{ConfigKafka, PublicadorKafka, SuscripcionKafka}"
        };
        imports.push(format!("puerto_kafka::{types}"));
    }
    if mails {
        imports.push("puerto_correo::{ConfigCorreo, EnviadorCorreoSmtp}".into());
    }

    let mut modules: Vec<(&str, &str)> = consumers
        .iter()
        .map(|c| (c.name.as_str(), c.pascal.as_str()))
        .collect();
    modules.sort_unstable();

    let mut ctx = tera::Context::new();
    ctx.insert("imports", &imports);
    ctx.insert("consumers", &consumers);
    ctx.insert("modules", &modules);
    ctx.insert("mails", &mails);
    ctx.insert("events", &true);
    ctx.insert("tasks", &tasks);
    if !kafka {
        return Ok(render("worker/registry.tera", &ctx)?);
    }
    // Every aggregate that records events gets its topic at startup, subscribed to or not: the
    // relay publishes them all.
    let mut aggregates: Vec<String> = declared
        .into_iter()
        .map(|e| e.entity_snake.to_string())
        .collect();
    aggregates.sort();
    aggregates.dedup();
    ctx.insert("aggregates", &aggregates);
    ctx.insert("project", &config.project.name);
    Ok(render("worker/registry_kafka.tera", &ctx)?)
}

/// `A` or `{A, B}`, as rustfmt writes a `use`.
fn braced(names: &[String]) -> String {
    match names {
        [single] => single.clone(),
        _ => format!("{{{}}}", names.join(", ")),
    }
}

/// `presentacion/worker/src/consumidores/<name>.rs`: a `ManejadorEvento` that matches each subscribed event,
/// decodes its snapshot (dead-lettering what does not decode), logs and acks — with its tests.
pub fn generate_consumer(
    name: &str,
    events: &[DeclaredEvent],
    uses: &[UsedUseCase],
) -> Result<String, Box<dyn std::error::Error>> {
    let Some(first) = events.first() else {
        return Err(format!("el consumidor '{name}' no se suscribe a ningún evento").into());
    };
    let mut by_entity: BTreeMap<&str, (Vec<String>, &str)> = BTreeMap::new();
    for event in events {
        let (names, pascal) = by_entity
            .entry(&event.dominio)
            .or_insert((vec![], &event.entity_pascal));
        names.push(event.constant.clone());
        if !names.contains(&format!("Snapshot{pascal}")) {
            names.push(format!("Snapshot{pascal}"));
        }
    }
    let imports: Vec<String> = by_entity
        .into_iter()
        .map(|(dominio, (mut names, _))| {
            names.sort();
            format!("{dominio}::eventos::{}", braced(&names))
        })
        .collect();

    let mut ctx = tera::Context::new();
    ctx.insert("name", name);
    ctx.insert("pascal", &to_pascal_case(name));
    ctx.insert("events", events);
    ctx.insert("first", first);
    ctx.insert("imports", &imports);
    ctx.insert("uses", uses);
    ctx.insert("contexts", &used_contexts(uses));
    ctx.insert("actor", &uses.iter().any(|u| u.actor));
    ctx.insert("list", &uses.iter().find(|u| u.list));
    Ok(render("worker/consumer.tera", &ctx)?)
}

/// Rewrites `registry.rs` of a project that has a worker — after `generar bootstrap`, a scaffold
/// and `generar consumidor`, like `bootstrap.rs`.
pub fn regenerate_registry(
    base: &Path,
    config: &PuertoConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(registry) = registry_file(base, config)? else {
        return Ok(());
    };
    write_generated(base, &[registry])?;
    add_worker_dependencies(base, config)
}

/// `registro.rs`, in a project that has a worker.
pub fn registry_file(
    base: &Path,
    config: &PuertoConfig,
) -> Result<Option<GeneratedFile>, Box<dyn std::error::Error>> {
    if !has_worker(config) || !base.join(layout::WORKER_GENERATED_DIR).is_dir() {
        return Ok(None);
    }
    let content = generate_registry(config)?;
    Ok(Some((layout::REGISTRY_RS.into(), Some(content))))
}

/// The project crates the worker's code names: the domain of every context whose events a
/// consumer decodes (its Object Mother too, in the consumers' tests), and the `correo` context
/// once a mail is sent on events. Added to `presentacion/worker/Cargo.toml`, never removed.
fn add_worker_dependencies(
    base: &Path,
    config: &PuertoConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::generators::bootstrap::add_crate_dependency;
    let declared = declared_events(config);
    let mut crates: Vec<String> = vec![];
    let subscriptions =
        config
            .consumer
            .iter()
            .cloned()
            .chain(
                config
                    .mail
                    .iter()
                    .filter(|m| !m.on.is_empty())
                    .map(|m| Consumer {
                        name: format!("correo_{}", m.name),
                        events: m.on.clone(),
                    }),
            );
    for consumer in subscriptions {
        for event in subscribed(&consumer, &declared)? {
            let name = layout::crate_name(&event.entity_snake, Layer::Domain);
            if !crates.contains(&name) {
                crates.push(name);
            }
        }
    }
    crates.sort();
    for name in &crates {
        add_crate_dependency(
            base,
            layout::WORKER_MANIFEST,
            "dependencies",
            name,
            "{ workspace = true }",
        )?;
        add_crate_dependency(
            base,
            layout::WORKER_MANIFEST,
            "dev-dependencies",
            name,
            "{ workspace = true, features = [\"pruebas\"] }",
        )?;
    }
    if config.mail.iter().any(|m| !m.on.is_empty()) {
        let correo = &Place::root(layout::MAIL_CONTEXT);
        for layer in [Layer::Domain, Layer::Infrastructure] {
            add_crate_dependency(
                base,
                layout::WORKER_MANIFEST,
                "dependencies",
                &layout::crate_name(correo, layer),
                "{ workspace = true }",
            )?;
        }
        add_crate_dependency(
            base,
            layout::WORKER_MANIFEST,
            "dev-dependencies",
            &layout::crate_name(correo, Layer::Domain),
            "{ workspace = true, features = [\"pruebas\"] }",
        )?;
    }
    Ok(())
}

/// 36.5: the `eventos_procesados` table `procesar_una_vez` reads and marks, once per project.
pub(crate) fn write_processed_events_migration(
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    write_migration_once(
        base,
        "eventos_procesados",
        "infrastructure/processed_events.sql",
    )
}

/// The migration `<version>_<name>.sql` from `template`, unless the project has one of that name.
pub(crate) fn write_migration_once(
    base: &Path,
    name: &str,
    template: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let suffix = format!("_{name}.sql");
    let written = fs::read_dir(base.join(layout::MIGRATIONS_DIR)).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(&suffix))
    });
    if !written {
        let sql = render(template, &tera::Context::new())?;
        crate::generators::migration::run_migration(name, base, Some(&sql))?;
    }
    Ok(())
}

/// `consumidores/comun.rs` and its `pub mod`, unless they are there: `puerto nuevo --eventos`, and
/// `generar consumidor` in a worker written before them.
fn write_shared_module(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join(layout::consumer(SHARED_CONSUMER_MODULE));
    if !path.exists() {
        write_file(&path, &render("worker/shared.tera", &tera::Context::new())?)?;
    }
    let modules = base.join(layout::CONSUMERS_RS);
    fs::write(
        &modules,
        with_module(&fs::read_to_string(&modules)?, SHARED_CONSUMER_MODULE),
    )?;
    Ok(())
}

/// What a file that holds use cases names: `cableado`, and the application crate of each (its
/// doubles in the tests). Added to `manifest`, the worker's or the API's, never removed.
pub(crate) fn add_used_dependencies(
    base: &Path,
    manifest: &str,
    uses: &[UsedUseCase],
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::generators::bootstrap::add_crate_dependency;
    if uses.is_empty() {
        return Ok(());
    }
    add_crate_dependency(
        base,
        manifest,
        "dependencies",
        "cableado",
        "{ workspace = true }",
    )?;
    // `EventosProcesadosEnMemoria` in a consumer's tests (36.5), `MadrePrincipal` in a tool's.
    add_crate_dependency(
        base,
        manifest,
        "dev-dependencies",
        "puerto-nucleo",
        "{ workspace = true, features = [\"pruebas\"] }",
    )?;
    for u in uses {
        let name = layout::crate_name(&u.entity_snake, Layer::Application);
        add_crate_dependency(
            base,
            manifest,
            "dependencies",
            &name,
            "{ workspace = true }",
        )?;
        add_crate_dependency(
            base,
            manifest,
            "dev-dependencies",
            &name,
            "{ workspace = true, features = [\"pruebas\"] }",
        )?;
    }
    Ok(())
}

/// `consumers.rs` with `pub mod {name};` among its module declarations, sorted as rustfmt keeps
/// them; every other line stays where it was, ahead of them.
pub(crate) fn with_module(src: &str, name: &str) -> String {
    let declaration = format!("pub mod {name};");
    let (mut modules, other): (Vec<&str>, Vec<&str>) = src
        .lines()
        .partition(|line| line.starts_with("pub mod ") && line.ends_with(';'));
    if !modules.contains(&declaration.as_str()) {
        modules.push(&declaration);
    }
    modules.sort_unstable();
    other
        .into_iter()
        .chain(modules)
        .map(|line| format!("{line}\n"))
        .collect()
}

/// The tasks a project with a worker gets.
const WORKER_TASKS: &str = r#"
  worker:
    desc: "Arranca el worker: hace de relay del outbox y ejecuta los consumidores (health en el WORKER_PORT de .env)"
    deps: [docker-compose:up]
    cmd: cargo run -p worker

  eventos:descartados:
    desc: Lista los 20 eventos descartados más recientes
    deps: [docker-compose:up]
    cmd: >-
      docker compose exec -T postgres psql -U devuser -d @DB@ -c
      "SELECT registrado_en, consumidor, tipo_evento, intentos, motivo, detalle FROM descartados ORDER BY registrado_en DESC LIMIT 20"
"#;

/// `task worker` of a worker without events (ADR-0036): only scheduled tasks.
const WORKER_TASK_WITHOUT_EVENTS: &str = r#"
  worker:
    desc: "Arranca el worker: ejecuta las tareas programadas (health en el WORKER_PORT de .env)"
    deps: [docker-compose:up]
    cmd: cargo run -p worker
"#;

/// The task the first scheduled task adds.
const SCHEDULED_TASKS_TASK: &str = r#"
  programadas:ejecuciones:
    desc: Lista las 20 ejecuciones de tareas programadas más recientes
    deps: [docker-compose:up]
    cmd: >-
      docker compose exec -T postgres psql -U devuser -d @DB@ -c
      "SELECT tarea, programada_para, terminada_en - empezada_en AS duracion, error FROM ejecuciones_programadas ORDER BY programada_para DESC LIMIT 20"
"#;

/// The `worker/` crate of a fresh `events` project, born with the `limpiar_registros` scheduled
/// task (ADR-0036): [`write_worker`], then that task.
pub fn apply_worker_to_new_project(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    write_worker(base)?;
    crate::generators::scheduled::add_cleanup(base)
}

/// The `worker/` crate: the member, its runtime dependencies, the files, `task worker` /
/// `task eventos:descartados` and `WORKER_PORT` — and on the `kafka` transport `puerto-kafka`,
/// Redpanda in `docker-compose.yml` and `KAFKA_BROKERS`. Without events (the first scheduled task of
/// a `--db` project), the same worker without relay or consumers.
pub(crate) fn write_worker(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let events = config.project.has_events();
    let kafka = on_kafka(&config);
    crate::generators::project::add_workspace_dependency(base, "puerto-eventos")?;
    if kafka {
        crate::generators::project::add_workspace_dependency(base, "puerto-kafka")?;
    }

    let mut ctx = tera::Context::new();
    ctx.insert("kafka", &kafka);
    ctx.insert("events", &events);
    let mut files = vec![
        (
            layout::WORKER_MANIFEST.to_string(),
            "worker/cargo_toml.tera",
        ),
        (
            format!("{}/AGENTS.md", layout::WORKER_DIR),
            "worker/agents.tera",
        ),
        (
            format!("{}/main.rs", layout::WORKER_SRC),
            "worker/main.tera",
        ),
        (
            format!("{}/generado.rs", layout::WORKER_SRC),
            "worker/generated.tera",
        ),
    ];
    if events {
        files.push((layout::CONSUMERS_RS.to_string(), "worker/consumers.tera"));
    }
    for (path, template) in files {
        write_file(&base.join(path), &render(template, &ctx)?)?;
    }
    write_file(
        &base.join(layout::WORKER_DIR).join("CLAUDE.md"),
        crate::generators::project::CLAUDE_MD,
    )?;
    if events {
        write_shared_module(base)?;
    }
    write_file(
        &base.join(layout::REGISTRY_RS),
        &generate_registry(&config)?,
    )?;
    crate::generators::crates::sync_workspace_dependencies(base)?;

    let tasks = if events {
        WORKER_TASKS
    } else {
        WORKER_TASK_WITHOUT_EVENTS
    };
    crate::generators::project::add_tasks(
        base,
        "worker",
        &tasks.replace("@DB@", &database(&config)),
    )?;

    for file in [".env", ".env.example"] {
        let path = base.join(file);
        let mut content = fs::read_to_string(&path).unwrap_or_default();
        if !content.contains("WORKER_PORT") {
            content.push_str("\n# Worker\nWORKER_PORT=8081\n");
        }
        if kafka && !content.contains("KAFKA_BROKERS") {
            // KAFKA_TOPIC_PREFIX defaults to the project name.
            content.push_str(
                "\n# Kafka (Redpanda, en docker-compose.yml)\nKAFKA_BROKERS=localhost:9092\n",
            );
        }
        fs::write(&path, content)?;
    }
    if kafka {
        add_redpanda_to_compose(base)?;
        crate::generators::project::add_devenv_packages(
            base,
            "--eventos kafka: librdkafka se compila con cmake y las cabeceras de curl",
            &["cmake", "curl", "pkg-config"],
        )?;
    }
    Ok(())
}

/// The development database's name: the project's, with `_` for `-`.
fn database(config: &PuertoConfig) -> String {
    config.project.name.replace('-', "_")
}

/// What every worker with scheduled tasks needs, once: `tareas_programadas.rs` and its `mod` in
/// `main.rs`, `chrono` in its manifest, the `ejecuciones_programadas` migration and
/// `task programadas:ejecuciones`. A worker written before them gets them with its first task.
pub(crate) fn ensure_scheduled_tasks(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let modules = base.join(layout::SCHEDULED_TASKS_RS);
    if !modules.exists() {
        write_file(
            &modules,
            &render("worker/scheduled_tasks.tera", &tera::Context::new())?,
        )?;
    }
    let main = base.join(format!("{}/main.rs", layout::WORKER_SRC));
    let src = fs::read_to_string(&main)?;
    if !src.lines().any(|l| l == "mod tareas_programadas;") {
        fs::write(
            &main,
            src.replacen(
                "mod generado;\n",
                "mod generado;\nmod tareas_programadas;\n",
                1,
            ),
        )?;
    }
    crate::generators::bootstrap::add_crate_dependency(
        base,
        layout::WORKER_MANIFEST,
        "dependencies",
        "chrono",
        "{ workspace = true }",
    )?;
    crate::generators::crates::sync_workspace_dependencies(base)?;

    write_migration_once(
        base,
        "ejecuciones_programadas",
        "infrastructure/scheduled.sql",
    )?;
    let config = crate::puerto_toml::read(base)?;
    crate::generators::project::add_tasks(
        base,
        "programadas:ejecuciones",
        &SCHEDULED_TASKS_TASK.replace("@DB@", &database(&config)),
    )
}

/// The Redpanda service the `kafka` transport runs against in development, next to Postgres.
const REDPANDA_SERVICE: &str = r#"  redpanda:
    image: docker.redpanda.com/redpandadata/redpanda:v24.2.7
    command:
      - redpanda
      - start
      - --mode
      - dev-container
      - --smp
      - "1"
      - --kafka-addr
      - PLAINTEXT://0.0.0.0:9092
      - --advertise-kafka-addr
      - PLAINTEXT://localhost:${KAFKA_HOST_PORT:-9092}
    ports:
      - "${KAFKA_HOST_PORT:-9092}:9092"
    volumes:
      - redpanda-data:/var/lib/redpanda/data
    restart: unless-stopped
    healthcheck:
      test: ["CMD-SHELL", "rpk cluster health | grep -q 'Healthy:.*true'"]
      interval: 5s
      timeout: 5s
      retries: 10
"#;

/// Adds Redpanda to the `docker-compose.yml` `puerto nuevo --db` wrote: its service after the
/// others, its volume after theirs.
fn add_redpanda_to_compose(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join("docker-compose.yml");
    let src = fs::read_to_string(&path)?;
    if src.contains("redpanda:") {
        return Ok(());
    }
    let Some(at) = src.find("\nvolumes:\n") else {
        return Err(format!(
            "{}: no tiene `volumes:` en el nivel superior",
            path.display()
        )
        .into());
    };
    let out = format!(
        "{}{}{}  redpanda-data:\n",
        &src[..=at],
        REDPANDA_SERVICE,
        &src[at..]
    );
    fs::write(&path, out)?;
    Ok(())
}

/// The module of what several consumers share (27.14): written once, never a consumer.
pub const SHARED_CONSUMER_MODULE: &str = "comun";

#[cfg(test)]
pub fn run_generate_consumer(
    name: &str,
    events: &[String],
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    run_generate_consumer_with(name, events, &[], base)
}

/// `puerto generar consumidor <name> --tras <event_type>[,…] [--usa <use_case>[,…]]`: declares the
/// consumer, writes its handler (holding the `uses` use cases, built from `cableado`), declares its
/// module and regenerates the registry. Refuses an existing name, an event no entity declares, a
/// use case no entity declares, and a file already on disk (it is never overwritten).
pub fn run_generate_consumer_with(
    name: &str,
    events: &[String],
    uses: &[String],
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let (consumer, subscribed) = check_new_consumer(&config, name, events, base)?;
    let uses = used_use_cases(&config, uses)?;
    let content = generate_consumer(name, &subscribed, &uses)?;
    write_new_consumer(base, consumer, &content)?;
    add_used_dependencies(base, layout::WORKER_MANIFEST, &uses)?;
    if !uses.is_empty() {
        write_processed_events_migration(base)?;
    }
    regenerate_registry(base, &crate::puerto_toml::read(base)?)?;

    println!(
        "✓ Consumidor '{name}' añadido, tras: {}",
        subscribed
            .iter()
            .map(|e| e.event_type.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "  presentacion/worker/src/consumidores/{name}.rs es tuyo: hazlo idempotente, puede recibir \
         un evento dos veces."
    );
    println!(
        "  presentacion/worker/src/generado/registro.rs regenerado. Arráncalo con `task worker`."
    );
    Ok(())
}

/// What `generar consumidor` checks before writing anything (also `generar notificacion`, whose
/// consumer it is): a worker, a free name, declared events and no file on disk. The consumer to
/// declare and the events it subscribes to.
pub(crate) fn check_new_consumer(
    config: &PuertoConfig,
    name: &str,
    events: &[String],
    base: &Path,
) -> Result<(Consumer, Vec<DeclaredEvent>), Box<dyn std::error::Error>> {
    if !has_worker(config) {
        return Err(
            "este proyecto no tiene worker: los consumidores necesitan un proyecto creado con \
             `puerto nuevo --db --eventos db|kafka`"
                .into(),
        );
    }
    crate::validation::validate_consumer_name(name)?;
    if name == SHARED_CONSUMER_MODULE {
        return Err(format!(
            "'{name}' es el módulo de lo que comparten los consumidores              (presentacion/worker/src/consumidores/{name}.rs). Elige otro nombre"
        )
        .into());
    }
    let pascal = to_pascal_case(name);
    let taken = RESERVED_CONSUMER_TYPES.contains(&pascal.as_str())
        || config.entity.iter().any(|e| {
            [
                format!("Evento{}", e.name),
                format!("Snapshot{}", e.name),
                format!("Madre{}", e.name),
            ]
            .contains(&pascal)
        });
    if taken {
        return Err(format!(
            "el consumidor '{name}' daría el tipo `{pascal}`, que el worker ya usa"
        )
        .into());
    }
    if config.consumer.iter().any(|c| c.name == name) {
        return Err(format!("el consumidor '{name}' ya está declarado").into());
    }
    if config.scheduled.iter().any(|t| t.name == name) {
        return Err(format!(
            "'{name}' ya es una tarea programada del worker, y los dos serían el tipo `{pascal}` \
             del registro. Elige otro nombre"
        )
        .into());
    }
    if let Some(mail) = name
        .strip_prefix("correo_")
        .filter(|mail| config.mail.iter().any(|m| m.name == *mail))
    {
        return Err(format!(
            "el consumidor '{name}' está reservado: el worker ejecuta el correo '{mail}' como el \
             consumidor 'correo_{mail}'. Elige otro nombre"
        )
        .into());
    }
    if events.is_empty() {
        return Err("un consumidor necesita al menos un evento: --tras <tipo_evento>".into());
    }
    let mut unique: Vec<String> = vec![];
    for event in events {
        if !unique.contains(event) {
            unique.push(event.clone());
        }
    }
    let consumer = Consumer {
        name: name.to_string(),
        events: unique,
    };
    let subscribed = subscribed(&consumer, &declared_events(config))?;

    let path = base.join(layout::consumer(name));
    if path.exists() {
        return Err(format!(
            "{} ya existe, y nunca se sobrescribe. Bórralo o elige otro nombre",
            path.display()
        )
        .into());
    }
    Ok((consumer, subscribed))
}

/// Declares `consumer`, writes its handler and its `pub mod`, and `consumidores/comun.rs` if the
/// worker lacks it.
pub(crate) fn write_new_consumer(
    base: &Path,
    consumer: Consumer,
    content: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join(layout::consumer(&consumer.name));
    let name = consumer.name.clone();
    crate::puerto_toml::add_consumer(base, consumer)?;
    write_file(&path, content)?;
    let modules = base.join(layout::CONSUMERS_RS);
    fs::write(&modules, with_module(&fs::read_to_string(&modules)?, &name))?;
    write_shared_module(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_sort_only_module_declarations_when_a_consumer_is_added() {
        let src = "pub mod zeta;\npub mod helpers {}\n";

        let out = with_module(src, "alpha");

        assert_eq!(out, "pub mod helpers {}\npub mod alpha;\npub mod zeta;\n");
    }

    #[test]
    fn should_not_declare_a_module_twice() {
        assert_eq!(with_module("pub mod audit;\n", "audit"), "pub mod audit;\n");
    }
}
