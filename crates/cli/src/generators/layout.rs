//! Where each piece of a generated project lives. Generators, patchers and checks ask this module
//! for every project path instead of spelling it. Paths are relative to the project root.
//!
//! One crate per context and layer (ADR-0023): `contextos/<c>/{dominio,aplicacion,
//! infraestructura,rest}`, plus `nucleo`, `migrador` and the binaries under `presentacion/`. An
//! entity is a context of its own, or a module in another's crates: its [`Place`] (ADR-0043).

use std::collections::BTreeMap;
use std::rc::Rc;

// ── workspace ─────────────────────────────────────────────────────────────────────────────────
pub const WORKSPACE_MANIFEST: &str = "Cargo.toml";
/// The project's tasks (Fase 34): generators append theirs at the end of its `tasks:`.
pub const TASKFILE: &str = "Taskfile.yml";
/// The project's tools (Fase 34.2): generators add the packages their tasks use.
pub const DEVENV_NIX: &str = "devenv.nix";
pub const CONTEXTS_DIR: &str = "contextos";

// ── nucleo: the shared value objects ──────────────────────────────────────────────────────────
pub const NUCLEO_DIR: &str = "nucleo";
pub const NUCLEO_SRC: &str = "nucleo/src";

// ── the frontend (`[proyecto] web`) ───────────────────────────────────────────────────────────
pub const WEB_DIR: &str = "web";
pub const WEB_GENERATED_DIR: &str = "web/src/generado";
pub const WEB_ROUTES: &str = "web/src/generado/rutas.tsx";

// ── migrations (`--db`) ───────────────────────────────────────────────────────────────────────
pub const MIGRATIONS_DIR: &str = "migraciones";
pub const MIGRADOR_DIR: &str = "migrador";

// ── the four crates of a context ──────────────────────────────────────────────────────────────

/// A layer of a context, and the crate it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Domain,
    Application,
    Infrastructure,
    Rest,
}

impl Layer {
    pub const ALL: [Layer; 4] = [
        Layer::Domain,
        Layer::Application,
        Layer::Infrastructure,
        Layer::Rest,
    ];

    /// The directory under `contextos/<c>/`.
    pub fn dir(self) -> &'static str {
        match self {
            Layer::Domain => "dominio",
            Layer::Application => "aplicacion",
            Layer::Infrastructure => "infraestructura",
            Layer::Rest => "rest",
        }
    }

    /// The crate name's prefix: `dominio_product`, `infra_product`.
    pub fn prefix(self) -> &'static str {
        match self {
            Layer::Domain => "dominio",
            Layer::Application => "aplicacion",
            Layer::Infrastructure => "infra",
            Layer::Rest => "rest",
        }
    }
}

/// Where an entity's code is (ADR-0043): its context, whose four crates hold it, and a module of
/// its own in them, unless the context is named after it. It reads as the entity's snake case name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    entity: String,
    /// The context of every entity of the project, by snake case name.
    contexts: Rc<BTreeMap<String, String>>,
}

impl Place {
    /// An entity at the root of a context of its own: `usuario`, `correo`, the demo's.
    pub fn root(name: &str) -> Self {
        Self::among(name, Rc::default())
    }

    pub fn among(entity: &str, contexts: Rc<BTreeMap<String, String>>) -> Self {
        Self {
            entity: entity.to_string(),
            contexts,
        }
    }

    /// The place of another entity of the project.
    pub fn of(&self, entity: &str) -> Self {
        Self::among(entity, Rc::clone(&self.contexts))
    }

    pub fn context(&self) -> &str {
        self.contexts.get(&self.entity).unwrap_or(&self.entity)
    }

    /// Its module in the crates of its context; `None` at their root.
    pub fn module(&self) -> Option<&str> {
        (self.context() != self.entity).then_some(self.entity.as_str())
    }

    /// Whether another entity's code is in the same crates.
    pub fn is_shared(&self) -> bool {
        self.contexts
            .iter()
            .any(|(entity, context)| *entity != self.entity && context == self.context())
    }

    /// Its code in `layer`, as another crate names it: `dominio_pedido::linea_pedido`.
    pub fn path(&self, layer: Layer) -> String {
        let name = crate_name(self, layer);
        match self.module() {
            Some(module) => format!("{name}::{module}"),
            None => name,
        }
    }

    /// The same, as its own crate does: `crate::linea_pedido`.
    pub fn path_inside(&self) -> String {
        match self.module() {
            Some(module) => format!("crate::{module}"),
            None => "crate".to_string(),
        }
    }

    /// `other`'s code in `layer`, as this entity's code in that same layer names it.
    pub fn path_to(&self, other: &Self, layer: Layer) -> String {
        if self.context() == other.context() {
            other.path_inside()
        } else {
            other.path(layer)
        }
    }
}

impl std::ops::Deref for Place {
    type Target = str;

    fn deref(&self) -> &str {
        &self.entity
    }
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.entity)
    }
}

impl serde::Serialize for Place {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.entity)
    }
}

pub fn context_dir(c: &Place) -> String {
    format!("{CONTEXTS_DIR}/{}", c.context())
}

/// `dominio_product`: the crate's name, also its path in Rust code.
pub fn crate_name(c: &Place, layer: Layer) -> String {
    format!("{}_{}", layer.prefix(), c.context())
}

pub fn crate_dir(c: &Place, layer: Layer) -> String {
    format!("{}/{}", context_dir(c), layer.dir())
}

pub fn crate_manifest(c: &Place, layer: Layer) -> String {
    format!("{}/Cargo.toml", crate_dir(c, layer))
}

pub fn crate_lib(c: &Place, layer: Layer) -> String {
    format!("{}/src/lib.rs", crate_dir(c, layer))
}

/// The directory of the entity's files in a layer: the crate's `src`, or its module's.
pub fn source_dir(c: &Place, layer: Layer) -> String {
    let src = format!("{}/src", crate_dir(c, layer));
    match c.module() {
        Some(module) => format!("{src}/{module}"),
        None => src,
    }
}

/// The file that declares those files: the crate's `lib.rs`, or its module's.
pub fn modules_file(c: &Place, layer: Layer) -> String {
    match c.module() {
        Some(_) => format!("{}.rs", source_dir(c, layer)),
        None => crate_lib(c, layer),
    }
}

/// `module` without `.rs`: `crate_file(product, Layer::Domain, "modelo")`.
pub fn crate_file(c: &Place, layer: Layer, module: &str) -> String {
    format!("{}/{module}.rs", source_dir(c, layer))
}

/// `modelo`, `errores`, `repositorio`, `valores`, `eventos`, `unit_of_work`.
pub fn domain_file(c: &Place, module: &str) -> String {
    crate_file(c, Layer::Domain, module)
}

/// The use case's whole file: params, trait, double, implementation and tests (ADR-0023 § 4).
pub fn use_case(c: &Place, uc: &str) -> String {
    crate_file(c, Layer::Application, uc)
}

/// The Object Mother, behind the domain crate's `pruebas` feature.
pub fn mother(c: &Place) -> String {
    crate_file(c, Layer::Domain, "pruebas/madres")
}

/// `repositorio`, `fila`, `unit_of_work`.
pub fn infra_file(c: &Place, module: &str) -> String {
    crate_file(c, Layer::Infrastructure, module)
}

/// `rutas`, `dto`, `errores`.
pub fn rest_file(c: &Place, module: &str) -> String {
    crate_file(c, Layer::Rest, module)
}

// ── mail: the `correo` context (domain and infrastructure, no application) ────────────────────
pub const MAIL_CONTEXT: &str = "correo";

pub fn mail_port(name: &str) -> String {
    crate_file(&Place::root(MAIL_CONTEXT), Layer::Domain, name)
}

pub fn mail_adapter(name: &str) -> String {
    crate_file(&Place::root(MAIL_CONTEXT), Layer::Infrastructure, name)
}

/// `asunto.txt`, `cuerpo.html` and `cuerpo.txt` of a mail, next to its adapter.
pub fn mail_templates_dir(name: &str) -> String {
    format!(
        "{}/plantillas/{name}",
        crate_dir(&Place::root(MAIL_CONTEXT), Layer::Infrastructure)
    )
}

// ── auth: the `usuario` context ───────────────────────────────────────────────────────────────
pub const USER_CONTEXT: &str = "usuario";
pub const KEYCLOAK_REALM: &str = "keycloak/realm.json";

// ── presentacion ──────────────────────────────────────────────────────────────────────────────
/// The generated composition crate: repositories, units of work and use cases (ADR-0023 § 7).
pub const CABLEADO_MANIFEST: &str = "presentacion/cableado/Cargo.toml";
pub const CABLEADO_LIB: &str = "presentacion/cableado/src/lib.rs";

/// The cableado module of an entity: `casos.rs` lives in it (Fase 33.2).
pub fn cableado_context_dir(c: &str) -> String {
    format!("presentacion/cableado/src/{c}")
}

/// How each use case of an entity is built: the user's (Fase 33.2, ADR-0029).
pub fn cableado_use_cases(c: &str) -> String {
    format!("{}/casos.rs", cableado_context_dir(c))
}

pub const API_MANIFEST: &str = "presentacion/api/Cargo.toml";
pub const API_LIB: &str = "presentacion/api/src/lib.rs";
pub const BOOTSTRAP_RS: &str = "presentacion/api/src/generado/bootstrap.rs";
/// The modules of the tools of an assistant (ADR-0044).
pub const TOOLS_RS: &str = "presentacion/api/src/herramientas.rs";
/// The tests over the whole API (48.5): the user's, written once by `puerto nuevo`.
pub const JOURNEYS_RS: &str = "presentacion/api/tests/recorridos.rs";

// ── worker ────────────────────────────────────────────────────────────────────────────────────
pub const WORKER_DIR: &str = "presentacion/worker";
pub const WORKER_MANIFEST: &str = "presentacion/worker/Cargo.toml";
pub const WORKER_SRC: &str = "presentacion/worker/src";
pub const WORKER_GENERATED_DIR: &str = "presentacion/worker/src/generado";
pub const REGISTRY_RS: &str = "presentacion/worker/src/generado/registro.rs";
pub const CONSUMERS_RS: &str = "presentacion/worker/src/consumidores.rs";
pub const SCHEDULED_TASKS_RS: &str = "presentacion/worker/src/tareas_programadas.rs";

/// The file of the `[[herramienta]]` `name` (ADR-0044).
pub fn tool(name: &str) -> String {
    format!("presentacion/api/src/herramientas/{name}.rs")
}

/// The file of the `[[tarea_programada]]` `name` (ADR-0036).
pub fn scheduled_task(name: &str) -> String {
    format!("{WORKER_SRC}/tareas_programadas/{name}.rs")
}

pub fn consumer(name: &str) -> String {
    format!("{WORKER_SRC}/consumidores/{name}.rs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_name_each_crate_after_its_layer_and_context() {
        let names: Vec<String> = Layer::ALL
            .iter()
            .map(|l| crate_name(&Place::root("order_item"), *l))
            .collect();
        assert_eq!(
            names,
            [
                "dominio_order_item",
                "aplicacion_order_item",
                "infra_order_item",
                "rest_order_item"
            ]
        );
        assert_eq!(
            crate_dir(&Place::root("order_item"), Layer::Infrastructure),
            "contextos/order_item/infraestructura"
        );
    }

    #[test]
    fn should_place_an_entity_in_a_module_of_its_context_unless_it_is_named_after_it() {
        let contexts = [
            ("pedido", "pedido"),
            ("linea", "pedido"),
            ("cliente", "cliente"),
        ]
        .map(|(entity, context)| (entity.to_string(), context.to_string()));
        let root = Place::among("pedido", Rc::new(contexts.into()));
        let (line, customer) = (root.of("linea"), root.of("cliente"));

        assert_eq!(
            domain_file(&root, "modelo"),
            "contextos/pedido/dominio/src/modelo.rs"
        );
        assert_eq!(
            mother(&line),
            "contextos/pedido/dominio/src/linea/pruebas/madres.rs"
        );
        assert_eq!(
            modules_file(&line, Layer::Rest),
            "contextos/pedido/rest/src/linea.rs"
        );
        assert_eq!(line.path(Layer::Domain), "dominio_pedido::linea");
        assert_eq!(line.path_to(&root, Layer::Domain), "crate");
        assert_eq!(root.path_to(&line, Layer::Domain), "crate::linea");
        assert_eq!(line.path_to(&customer, Layer::Domain), "dominio_cliente");
        assert_eq!((root.is_shared(), customer.is_shared()), (true, false));
    }
}
