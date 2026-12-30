//! Does `puerto.toml` describe the code that is actually on disk?
//!
//! `generado/bootstrap.rs` is written from the manifest alone: one `use` per entity, one per use
//! case, with no check that any of it exists. An entity declared but never scaffolded produced a
//! bootstrap full of E0433s — in the *generated* project, at `cargo build`, far from the command
//! that caused it.
//!
//! The list below is deliberately not "every file scaffold writes" (that is `conflict::entity_files`)
//! but exactly the files `bootstrap.rs` imports. Those are the ones whose absence does not compile.

use crate::generators::layout::{self, Layer};
use std::path::{Path, PathBuf};

use crate::generators::naming::pascal_to_snake;
use crate::puerto_toml::{Entity, PuertoConfig};

/// One entity whose declared code is not on disk.
#[derive(Debug)]
pub struct EntityDrift {
    pub entity: String,
    pub missing: Vec<PathBuf>,
    /// Some missing file sits in a directory that is on disk: it was deleted, not yet generated.
    /// Regenerating its layer would overwrite the files next to it (Fase 33.1).
    pub deleted: bool,
    /// Its domain is there, whole layers are not, and no generated file names them: it is being
    /// written a layer at a time, and the project compiles without it (Fase 47).
    pub pending: bool,
}

/// The files `bootstrap.rs` will import for this entity.
pub fn bootstrap_required_files(config: &PuertoConfig, entity: &Entity) -> Vec<PathBuf> {
    let snake = config.place(&entity.name);
    let mut files = vec![
        PathBuf::from(layout::domain_file(&snake, "repositorio")),
        PathBuf::from(layout::infra_file(&snake, "repositorio")),
        PathBuf::from(layout::rest_file(&snake, "rutas")),
    ];
    files.extend(
        entity
            .use_cases
            .iter()
            .map(|uc| PathBuf::from(layout::use_case(&snake, uc))),
    );
    // A transition's method, and the route `bootstrap.rs` mounts (27.12).
    for (verb, uc) in entity.transitions.iter().zip(entity.transition_use_cases()) {
        files.push(PathBuf::from(layout::domain_file(&snake, verb)));
        if !entity.internal.contains(&uc) {
            files.push(PathBuf::from(layout::rest_file(&snake, &uc)));
        }
    }
    // Fase 38: the use cases of its files, and the routes `bootstrap.rs` mounts.
    let file_use_cases = crate::generators::naming::entity_file_use_cases(&snake, &entity.fields);
    if !file_use_cases.is_empty() {
        files.push(PathBuf::from(layout::rest_file(&snake, "ficheros")));
    }
    files.extend(
        file_use_cases
            .iter()
            .map(|uc| PathBuf::from(layout::use_case(&snake, uc))),
    );
    files
}

/// Whether `base` looks like a generated project at all.
///
/// Without this, every unit test that writes a bare `puerto.toml` into a temp dir would report
/// every entity as drifted. A project with no `nucleo/` has nothing to be inconsistent *with*.
fn has_generated_tree(base: &Path) -> bool {
    base.join(layout::NUCLEO_DIR).is_dir()
}

/// The files the generated code imports for this entity: `bootstrap.rs`'s, plus — in a web
/// project, for an entity with screens — those `web/src/generado/*` import.
pub fn required_files(config: &PuertoConfig, entity: &Entity) -> Vec<PathBuf> {
    let mut files = bootstrap_required_files(config, entity);
    if config.project.web && crate::generators::web::has_web_slice(entity) {
        files.extend(crate::generators::web::web_required_files(entity));
    }
    files
}

fn any_missing(base: &Path, files: &[PathBuf]) -> bool {
    files.iter().any(|f| !base.join(f).exists())
}

/// Whether `cableado` builds this context.
pub fn is_wired(base: &Path, snake: &str) -> bool {
    std::fs::read_to_string(base.join(layout::CABLEADO_LIB))
        .is_ok_and(|src| src.contains(&format!("pub mod {snake} {{")))
}

/// Whether `web/src/generado/rutas.tsx` mounts its screens.
fn is_routed(base: &Path, snake: &str) -> bool {
    let kebab = crate::generators::naming::snake_to_kebab(snake);
    std::fs::read_to_string(base.join(layout::WEB_ROUTES))
        .is_ok_and(|src| src.contains(&format!("/contextos/{kebab}/")))
}

/// The entities the wiring may name (47.1): one whose code is not all there waits for it. One that
/// was already wired stays, whatever it lacks: the compiler has to say so, instead of the API
/// losing its routes in silence.
pub fn wireable(base: &Path, config: &PuertoConfig) -> PuertoConfig {
    let mut wired = config.clone();
    wired.entity.retain(|e| {
        !any_missing(base, &bootstrap_required_files(config, e))
            || is_wired(base, &pascal_to_snake(&e.name))
    });
    wired
}

/// [`wireable`], for the screens `web/src/generado/*` imports.
pub fn routable(base: &Path, config: &PuertoConfig) -> PuertoConfig {
    let mut config = config.clone();
    config.entity.retain(|e| {
        !any_missing(base, &crate::generators::web::web_required_files(e))
            || is_routed(base, &pascal_to_snake(&e.name))
    });
    config
}

/// What [`changed_generated_files`] found.
#[derive(Default)]
pub struct ChangedFiles {
    /// Paths in the project.
    pub files: Vec<String>,
    /// Why the Rust ones could not be compared.
    pub not_compared: Option<String>,
}

/// The files rewritten whole from puerto.toml that are not what Puerto writes (48.1): changed by
/// hand, or puerto.toml was. A missing one is for the compiler to say.
pub fn changed_generated_files(
    base: &Path,
    config: &PuertoConfig,
) -> Result<ChangedFiles, Box<dyn std::error::Error>> {
    let mut changed = ChangedFiles::default();
    let mut rust = vec![];
    for (path, expected) in crate::generators::bootstrap::generated_files(base, config)? {
        let Ok(on_disk) = std::fs::read_to_string(base.join(&path)) else {
            continue;
        };
        if expected.as_ref() == Some(&on_disk) {
            continue;
        }
        match expected {
            Some(expected) if path.ends_with(".rs") => rust.push((path, expected, on_disk)),
            _ => changed.files.push(path),
        }
    }
    let sources: Vec<(&str, &str)> = rust
        .iter()
        .map(|(path, expected, _)| (path.as_str(), expected.as_str()))
        .collect();
    match crate::generators::format::format_sources(base, &sources) {
        Ok(formatted) => {
            for ((path, _, on_disk), expected) in rust.iter().zip(formatted) {
                if *on_disk != expected {
                    changed.files.push(path.clone());
                }
            }
        }
        Err(e) => changed.not_compared = Some(e),
    }
    changed.files.sort();
    Ok(changed)
}

/// Where a change to the generated file `path` goes instead.
pub fn where_the_change_goes(path: &str) -> &'static str {
    match path {
        layout::CABLEADO_LIB => "presentacion/cableado/src/<contexto>/casos.rs",
        layout::BOOTSTRAP_RS => "presentacion/api/src/app.rs",
        layout::REGISTRY_RS => {
            "presentacion/worker/src/consumidores/ o presentacion/worker/src/tareas_programadas/"
        }
        layout::WEB_ROUTES => "web/src/rutas.tsx",
        _ => "puerto.toml",
    }
}

/// One line per entity that is all there and that the generated code does not name: it compiles,
/// and the API or the web serve nothing of it.
pub fn unwired_entities(base: &Path, config: &PuertoConfig) -> Vec<String> {
    if !base.join(layout::CABLEADO_LIB).exists() {
        return vec![];
    }
    let mut lines = vec![];
    for entity in &config.entity {
        let snake = pascal_to_snake(&entity.name);
        let what = if !any_missing(base, &bootstrap_required_files(config, entity))
            && !is_wired(base, &snake)
        {
            "tiene todas sus capas, pero el cableado no la nombra: la API no sirve sus rutas"
        } else if config.project.web
            && crate::generators::web::has_web_slice(entity)
            && !any_missing(base, &crate::generators::web::web_required_files(entity))
            && !is_routed(base, &snake)
        {
            "tiene pantallas, pero la web no las monta"
        } else {
            continue;
        };
        lines.push(format!(
            "la entidad '{}' {what}. Ejecuta `puerto generar bootstrap`",
            entity.name
        ));
    }
    lines
}

/// Entities declared in the manifest whose code is missing.
pub fn missing_entity_files(base: &Path, config: &PuertoConfig) -> Vec<EntityDrift> {
    if !has_generated_tree(base) {
        return vec![];
    }
    config
        .entity
        .iter()
        .filter_map(|entity| {
            let missing: Vec<PathBuf> = required_files(config, entity)
                .into_iter()
                .filter(|f| !base.join(f).exists())
                .collect();
            let deleted = missing
                .iter()
                .any(|f| base.join(f).parent().is_some_and(Path::is_dir));
            let snake = config.place(&entity.name);
            let is_screen = |f: &PathBuf| f.starts_with(layout::WEB_DIR);
            let pending = !deleted
                && base
                    .join(layout::domain_file(&snake, "repositorio"))
                    .exists()
                && (missing.iter().all(is_screen) || !is_wired(base, &snake))
                && (!missing.iter().any(is_screen) || !is_routed(base, &snake));
            (!missing.is_empty()).then(|| EntityDrift {
                entity: entity.name.clone(),
                missing,
                deleted,
                pending,
            })
        })
        .collect()
}

/// One line per `[[consumidor]]` whose handler is not on disk: the worker's `registry.rs` imports
/// it. Empty in a project without `worker/`.
pub fn missing_consumer_files(base: &Path, config: &PuertoConfig) -> Vec<String> {
    if !base.join(layout::WORKER_SRC).is_dir() {
        return vec![];
    }
    config
        .consumer
        .iter()
        .filter(|c| !base.join(layout::consumer(&c.name)).exists())
        .map(|c| {
            format!(
                "consumidor '{0}': falta {1}; quita su bloque [[consumidor]] y ejecuta \
                 `puerto generar consumidor {0} --tras {2}`",
                c.name,
                layout::consumer(&c.name),
                c.events.join(",")
            )
        })
        .collect()
}

/// One line per `[[tarea_programada]]` whose file is not on disk: the registry imports it.
pub fn missing_scheduled_task_files(base: &Path, config: &PuertoConfig) -> Vec<String> {
    config
        .scheduled
        .iter()
        .filter(|t| !base.join(layout::scheduled_task(&t.name)).exists())
        .map(|t| {
            format!(
                "tarea programada '{0}': falta {1}; quita su bloque [[tarea_programada]] y ejecuta \
                 `puerto generar tarea-programada {0} --cron \"{2}\"`",
                t.name,
                layout::scheduled_task(&t.name),
                t.cron
            )
        })
        .collect()
}

/// One line per problem of each `[[herramienta]]` (`bootstrap.rs` does not serve one that has any), and
/// per one whose file is not on disk.
pub fn broken_tools(base: &Path, config: &PuertoConfig) -> Vec<String> {
    let mut lines = vec![];
    for tool in &config.tool {
        let name = &tool.name;
        let mut problems = crate::generators::tools::problems(config, tool);
        if config.tool.iter().filter(|t| t.name == *name).count() > 1 {
            problems.push("está repetida".into());
        }
        let file = layout::tool(name);
        if !base.join(&file).exists() {
            problems.push(format!(
                "falta {file}; quita su bloque [[herramienta]] y ejecuta `puerto generar herramienta \
                 {name} --usa {} --efecto {}`",
                tool.uses.join(","),
                tool.effect
            ));
        }
        lines.extend(
            problems
                .into_iter()
                .map(|p| format!("herramienta '{name}': {p}")),
        );
    }
    lines
}

/// One line per file of a `[[correo]]` that is not on disk: the mail does not compile without it.
pub fn missing_mail_files(base: &Path, config: &PuertoConfig) -> Vec<String> {
    let mut lines = vec![];
    for mail in &config.mail {
        let name = &mail.name;
        let mut paths = vec![
            layout::mail_port(name),
            layout::mail_adapter(name),
            format!("{}/asunto.txt", layout::mail_templates_dir(name)),
            format!("{}/cuerpo.html", layout::mail_templates_dir(name)),
        ];
        // Sent on events: the worker's registry imports its consumer.
        if !mail.on.is_empty() {
            paths.push(layout::consumer(&format!("correo_{name}")));
        }
        for path in paths {
            if !base.join(&path).exists() {
                lines.push(format!(
                    "correo '{name}': falta {path}; recupéralo, o quita el bloque [[correo]] y los \
                     demás ficheros del correo, y ejecuta `puerto generar correo {name}`"
                ));
            }
        }
    }
    lines
}

/// Contexts on disk with no `[[entidad]]` block — the inverse drift. Not an error: the code
/// compiles, it is just invisible to every Puerto command.
pub fn orphan_entity_dirs(base: &Path, config: &PuertoConfig) -> Vec<String> {
    if !has_generated_tree(base) {
        return vec![];
    }
    let declared: Vec<String> = config
        .entity
        .iter()
        .map(|e| config.place(&e.name).context().to_string())
        .collect();

    let Ok(entries) = std::fs::read_dir(base.join(layout::CONTEXTS_DIR)) else {
        return vec![];
    };

    let mut orphans: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        // `correo` holds the mails: not an entity. An auth project's `usuario` is written once by
        // `puerto nuevo --auth`, outside the manifest.
        .filter(|name| name != layout::MAIL_CONTEXT && !declared.contains(name))
        .filter(|name| !(config.project.has_auth() && name == layout::USER_CONTEXT))
        .collect();
    orphans.sort();
    orphans
}

/// The `generar` subcommands that write what is missing, in the order they go.
///
/// Mid-way through the domain-first workflow the domain layer is already written and only the
/// later ones are missing — telling the user to run `scaffold` there is wrong twice over: it would
/// refuse (the files exist) and, forced, it would overwrite the domain they just wrote.
fn missing_layers(missing: &[PathBuf]) -> Vec<&'static str> {
    let layers = [
        (Layer::Domain, "scaffold"),
        (Layer::Application, "aplicacion"),
        (Layer::Infrastructure, "repositorio"),
        (Layer::Rest, "presentacion"),
    ];
    let mut commands: Vec<&str> = layers
        .into_iter()
        .filter(|(layer, _)| {
            let dir = format!("/{}/", layer.dir());
            missing.iter().any(|p| p.to_string_lossy().contains(&dir))
        })
        .map(|(_, command)| command)
        .collect();
    if missing.iter().any(|p| p.starts_with(layout::WEB_DIR)) {
        commands.push("web");
    }
    commands
}

/// The command that fixes this drift.
fn suggested_command(entity: &str, missing: &[PathBuf]) -> String {
    let command = missing_layers(missing).first().copied().unwrap_or("web");
    format!("puerto generar {command} {entity}")
}

/// The layer to generate next, read from disk: they can be written in any order.
pub fn next_layer(base: &Path, config: &PuertoConfig, entity: &str) -> Option<String> {
    missing_entity_files(base, config)
        .into_iter()
        .find(|d| d.entity == entity && d.pending)
        .map(|d| suggested_command(&d.entity, &d.missing))
}

/// One human-readable line per drifted entity, for error and warning output.
pub fn drift_lines(drifts: &[EntityDrift]) -> Vec<String> {
    drifts
        .iter()
        .map(|d| {
            if d.pending {
                let layers = missing_layers(&d.missing);
                let layers = match layers.split_last() {
                    Some((last, [])) => last.to_string(),
                    Some((last, rest)) => format!("{} y {last}", rest.join(", ")),
                    None => String::new(),
                };
                return format!(
                    "la entidad '{}' está a medias: falta generar {layers}. Siguiente: `{}`",
                    d.entity,
                    suggested_command(&d.entity, &d.missing)
                );
            }
            let paths: Vec<String> = d.missing.iter().map(|p| p.display().to_string()).collect();
            let fix = if d.deleted {
                "Recupéralo; o, si lo quitaste a propósito, quítalo también de puerto.toml (de \
                 `casos_de_uso`, si es un caso de uso) y ejecuta `puerto generar bootstrap`"
                    .to_string()
            } else {
                format!("Ejecuta `{}`", suggested_command(&d.entity, &d.missing))
            };
            format!(
                "la entidad '{}' está en puerto.toml, pero falta su código ({}). {fix}",
                d.entity,
                paths.join(", "),
            )
        })
        .collect()
}

/// One handler of an `#[OpenApi] impl`, as text: its doc comments and attributes, then its
/// signature and body.
struct Handler<'a> {
    attributes: Vec<&'a str>,
    signature: String,
    body: Vec<&'a str>,
}

/// The handlers of the `#[OpenApi] impl` in a rustfmt-formatted `rutas.rs`: items indented four
/// spaces, from `#[OpenApi]` to the `}` that closes the impl.
fn handlers(routes: &str) -> Vec<Handler<'_>> {
    let mut lines = routes
        .lines()
        .skip_while(|line| line.trim() != "#[OpenApi]");
    lines.next();
    let mut handlers = vec![];
    let mut attributes = vec![];
    let mut current: Option<Handler> = None;
    for line in lines.take_while(|line| *line != "}") {
        let item = line
            .strip_prefix("    ")
            .filter(|rest| !rest.starts_with(' '));
        match item {
            Some(rest) if rest.starts_with("///") || rest.starts_with("#[") => {
                handlers.extend(current.take());
                attributes.push(rest);
            }
            Some(rest) if rest.starts_with("async fn ") || rest.starts_with("fn ") => {
                handlers.extend(current.take());
                current = Some(Handler {
                    attributes: std::mem::take(&mut attributes),
                    signature: rest.to_string(),
                    body: vec![],
                });
            }
            _ => {
                if let Some(handler) = current.as_mut() {
                    // A signature rustfmt split over lines ends at the line that opens the body.
                    if !handler.signature.trim_end().ends_with('{') {
                        handler.signature.push_str(line.trim());
                    } else {
                        handler.body.push(line);
                    }
                }
            }
        }
    }
    handlers.extend(current);
    handlers
}

impl Handler<'_> {
    /// Whether the body calls use case `uc`: `self.{uc}.execute(…)`, on one line or split by
    /// rustfmt (`self\n.{uc}\n.execute(`).
    fn calls(&self, uc: &str) -> bool {
        let joined: String = self.body.iter().map(|line| line.trim()).collect();
        joined.contains(&format!(".{uc}.ejecutar("))
    }

    /// `auth: BearerAuth` — not the `BearerAuthOpcional` of a public route with private fields.
    fn takes_bearer_auth(&self) -> bool {
        self.signature
            .match_indices("BearerAuth")
            .any(|(at, _)| !self.signature[at..].starts_with("BearerAuthOpcional"))
    }

    fn requires_role(&self, role: &str) -> bool {
        let attribute = format!("#[requiere_rol(\"{role}\")]");
        self.attributes.iter().any(|line| line.trim() == attribute)
    }
}

/// Auth projects: one line per use case whose handler in `rutas.rs` does not match what
/// `puerto.toml` says of it — a `public` route that takes `BearerAuth`, a protected one that does
/// not, a role in `roles` with no `#[requiere_rol]`. Textual: a use case whose handler is not
/// found (renamed, moved) is not checked.
pub fn auth_drift(base: &Path, config: &PuertoConfig) -> Vec<String> {
    if !config.project.has_auth() {
        return vec![];
    }
    let mut lines = vec![];
    for entity in &config.entity {
        let snake = config.place(&entity.name);
        let transitions = entity.transition_use_cases();
        // An internal use case has no handler (27.13).
        for uc in entity
            .use_cases
            .iter()
            .filter(|uc| !entity.internal.contains(uc))
        {
            // A transition's handler is in its own file (27.12).
            let path = if transitions.contains(uc) {
                layout::rest_file(&snake, uc)
            } else {
                layout::rest_file(&snake, "rutas")
            };
            let Ok(routes) = std::fs::read_to_string(base.join(&path)) else {
                continue;
            };
            let handlers = handlers(&routes);
            let Some(handler) = handlers.iter().find(|h| h.calls(uc)) else {
                continue;
            };
            let public = entity.public.contains(uc);
            if public && handler.takes_bearer_auth() {
                lines.push(format!(
                    "entidad '{}': '{uc}' es público en puerto.toml, pero su handler en {path} \
                     recibe BearerAuth",
                    entity.name
                ));
            }
            if !public && !handler.takes_bearer_auth() {
                lines.push(format!(
                    "entidad '{}': '{uc}' está protegido en puerto.toml, pero su handler en {path} \
                     no recibe BearerAuth: cualquiera puede llamarlo. Añade `auth: BearerAuth`, o \
                     ponlo en `publicos`",
                    entity.name
                ));
            }
            // 27.18: an owned entity's use case checks these roles itself, next to the owner.
            let in_use_case = entity.owner.is_some()
                && crate::generators::auth::owner_checked_use_cases(entity).contains(uc);
            for role in entity
                .roles
                .get(uc)
                .into_iter()
                .flatten()
                .filter(|_| !in_use_case)
            {
                if !handler.requires_role(role) {
                    lines.push(format!(
                        "entidad '{}': '{uc}' exige el rol '{role}' en puerto.toml, pero su \
                         handler en {path} no tiene #[requiere_rol(\"{role}\")]",
                        entity.name
                    ));
                }
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_files_cover_every_use_case() {
        let entity = Entity {
            name: "OrderItem".into(),
            use_cases: vec!["crear_order_item".into(), "listar_order_item".into()],
            db: false,
            fields: vec![],
            ..Default::default()
        };
        let files = bootstrap_required_files(&PuertoConfig::default(), &entity);

        assert!(files.contains(&PathBuf::from(
            "contextos/order_item/aplicacion/src/crear_order_item.rs"
        )));
        assert!(files.contains(&PathBuf::from(
            "contextos/order_item/aplicacion/src/listar_order_item.rs"
        )));
        assert!(files.contains(&PathBuf::from("contextos/order_item/rest/src/rutas.rs")));
    }

    #[test]
    fn required_files_cover_the_use_cases_and_routes_of_each_file() {
        let entity = Entity {
            name: "Documento".into(),
            use_cases: vec!["crear_documento".into()],
            fields: vec![crate::puerto_toml::Field {
                name: "portada".into(),
                field_type: "Option<Fichero>".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let files = bootstrap_required_files(&PuertoConfig::default(), &entity);

        for path in [
            "contextos/documento/rest/src/ficheros.rs",
            "contextos/documento/aplicacion/src/subir_portada_documento.rs",
            "contextos/documento/aplicacion/src/descargar_portada_documento.rs",
            "contextos/documento/aplicacion/src/quitar_portada_documento.rs",
        ] {
            assert!(files.contains(&PathBuf::from(path)), "{path}");
        }
    }

    #[test]
    fn suggests_scaffold_when_nothing_exists_and_the_next_layer_otherwise() {
        let all = vec![
            PathBuf::from("contextos/invoice/dominio/src/repositorio.rs"),
            PathBuf::from("contextos/invoice/infraestructura/src/repositorio.rs"),
        ];
        assert_eq!(
            suggested_command("Invoice", &all),
            "puerto generar scaffold Invoice"
        );

        // Domain already written (not in the missing list) — the domain-first flow's next step.
        let mid_flow = vec![
            PathBuf::from("contextos/invoice/aplicacion/src/crear_invoice.rs"),
            PathBuf::from("contextos/invoice/infraestructura/src/repositorio.rs"),
        ];
        assert_eq!(
            suggested_command("Invoice", &mid_flow),
            "puerto generar aplicacion Invoice"
        );

        let only_presentation = vec![PathBuf::from("contextos/invoice/rest/src/rutas.rs")];
        assert_eq!(
            suggested_command("Invoice", &only_presentation),
            "puerto generar presentacion Invoice"
        );

        let only_web = vec![PathBuf::from(
            "web/src/contextos/invoice/contenedores/lista-invoice.tsx",
        )];
        assert_eq!(
            suggested_command("Invoice", &only_web),
            "puerto generar web Invoice"
        );
    }

    #[test]
    fn a_directory_without_a_generated_tree_never_drifts() {
        let config = PuertoConfig {
            project: crate::puerto_toml::Project {
                name: "x".into(),
                db: false,
                web: false,
                events: None,
                auth: None,
                ..Default::default()
            },
            entity: vec![Entity {
                name: "Ghost".into(),
                use_cases: vec![],
                db: false,
                fields: vec![],
                ..Default::default()
            }],
            value_object: vec![],
            consumer: vec![],
            mail: vec![],
            scheduled: vec![],
            tool: vec![],
        };
        let dir = std::env::temp_dir();
        assert!(missing_entity_files(&dir, &config).is_empty());
    }
    const ROUTES: &str = r#"use std::sync::Arc;

#[OpenApi]
impl ApiProduct {
    /// Create a new Product
    #[oai(path = "/products", method = "post", tag = "ApiTags::Product")]
    #[requiere_rol("admin")]
    async fn create(
        &self,
        auth: BearerAuth,
        body: Json<PeticionCrearProduct>,
    ) -> RespuestaCrearProduct {
        match self
            .crear_product
            .ejecutar(ParamsCrearProduct {
                actor: auth.0,
            })
            .await
        {
            Ok(entity) => todo!(),
        }
    }

    /// List Products
    #[oai(path = "/products", method = "get", tag = "ApiTags::Product")]
    async fn list(&self, limit: Query<Option<u32>>) -> ListProductsResponse {
        match self.listar_products.ejecutar(ListProductsParams { page }).await {
            Ok(page) => todo!(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn should_create() {
        let response = api.crear_product.ejecutar(params).await;
    }
}
"#;

    #[test]
    fn should_read_each_handler_with_its_attributes_and_signature() {
        let handlers = handlers(ROUTES);

        assert_eq!(handlers.len(), 2);
        assert!(handlers[0].calls("crear_product"));
        assert!(handlers[0].takes_bearer_auth());
        assert!(handlers[0].requires_role("admin"));
        assert!(!handlers[0].requires_role("editor"));
        assert!(handlers[1].calls("listar_products"));
        assert!(!handlers[1].calls("crear_product"));
        assert!(!handlers[1].takes_bearer_auth());
    }

    fn auth_project(dir: &Path, entity: Entity) -> PuertoConfig {
        std::fs::create_dir_all(dir.join("contextos/product/rest/src")).unwrap();
        std::fs::write(dir.join("contextos/product/rest/src/rutas.rs"), ROUTES).unwrap();
        PuertoConfig {
            project: crate::puerto_toml::Project {
                name: "x".into(),
                auth: Some("oidc".into()),
                ..Default::default()
            },
            entity: vec![entity],
            value_object: vec![],
            consumer: vec![],
            mail: vec![],
            scheduled: vec![],
            tool: vec![],
        }
    }

    fn product(public: &[&str], roles: &[(&str, &str)]) -> Entity {
        Entity {
            name: "Product".into(),
            use_cases: vec!["crear_product".into(), "listar_products".into()],
            public: public.iter().map(|s| s.to_string()).collect(),
            roles: roles
                .iter()
                .map(|(uc, role)| (uc.to_string(), vec![role.to_string()]))
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn should_find_no_auth_drift_when_routes_match_the_manifest() {
        let dir = std::env::temp_dir().join("puerto_auth_drift_ok");
        let config = auth_project(
            &dir,
            product(&["listar_products"], &[("crear_product", "admin")]),
        );

        assert_eq!(auth_drift(&dir, &config), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_report_auth_drift_when_routes_disagree_with_the_manifest() {
        let dir = std::env::temp_dir().join("puerto_auth_drift_bad");
        // create_product listed public (but takes BearerAuth), list_products protected (but takes
        // none), and a role the handler does not require.
        let config = auth_project(
            &dir,
            product(&["crear_product"], &[("listar_products", "editor")]),
        );

        let lines = auth_drift(&dir, &config);

        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(
            lines[0].contains("'crear_product' es público en puerto.toml"),
            "{lines:?}"
        );
        assert!(
            lines[1].contains("'listar_products' está protegido"),
            "{lines:?}"
        );
        assert!(
            lines[2].contains("#[requiere_rol(\"editor\")]"),
            "{lines:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_not_check_auth_drift_when_the_project_has_no_auth() {
        let dir = std::env::temp_dir().join("puerto_auth_drift_off");
        let mut config = auth_project(&dir, product(&["crear_product"], &[]));
        config.project.auth = None;

        assert_eq!(auth_drift(&dir, &config), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
