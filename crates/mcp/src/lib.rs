//! The tools of a Puerto project, served over MCP (ADR-0044): Claude Code, or any client of the
//! protocol, uses them as someone, with one of their personal keys.
//!
//! A tool is not a use case: it is a file of the project's that calls one or several, and it declares
//! what it does ([`Efecto`]). What each effect allows is decided here, for every tool, never by the
//! model nor by the tool. The `bootstrap.rs` of a project mounts them at `/api/mcp`:
//!
//! ```ignore
//! let herramientas = Herramientas::new()
//!     .herramienta("completar_tarea", Efecto::Cambiar, &[], CompletarTarea::construir(&pool));
//! rutas(api, &config, disponible).at("/api/mcp", puerto_mcp::servicio(herramientas, claves, usos))
//! ```

mod servidor;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use puerto_nucleo::Principal;
use puerto_nucleo::claves::ClavePersonal;
use rmcp::model::JsonObject;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// For the arguments of a tool: `#[derive(JsonSchema)] #[schemars(crate = "puerto_mcp::schemars")]`.
pub use schemars;
pub use servidor::{VIGENCIA_CONFIRMACION, servicio};

/// What a tool does to the data of the app, and so what is asked of whoever uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Efecto {
    /// Only reads: any key.
    Leer,
    /// Changes something that can be undone: a key that may change things, and it is recorded.
    Cambiar,
    /// Changes something that cannot (delete, pay, send): besides, the person says yes each time.
    Confirmar,
}

/// One tool. It calls use cases, and answers the model in prose.
#[async_trait]
pub trait Herramienta: Send + Sync + 'static {
    /// What the model reads to decide whether to use it.
    const DESCRIPCION: &'static str;
    /// Its schema comes from here: the comment of each field is its description.
    type Argumentos: DeserializeOwned + JsonSchema + Send + Sync;

    /// What the model is answered. An `Err` tells it what to do next.
    async fn ejecutar(
        &self,
        actor: &Principal,
        argumentos: Self::Argumentos,
    ) -> Result<String, String>;

    /// What the person is asked before running one that needs their yes. An `Err` goes to the model,
    /// and nobody is asked. Blank, as it is unless written, it asks with the tool's name and arguments.
    async fn pregunta(
        &self,
        _actor: &Principal,
        _argumentos: &Self::Argumentos,
    ) -> Result<String, String> {
        Ok(String::new())
    }
}

/// The tools of a project.
#[derive(Default)]
pub struct Herramientas {
    /// In order: a client caches the list as it comes.
    por_nombre: BTreeMap<&'static str, Registrada>,
}

impl Herramientas {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one. `roles` are every role of the routes of its use cases: a tool does not go through
    /// them, and they are asked here.
    pub fn herramienta<H: Herramienta>(
        mut self,
        nombre: &'static str,
        efecto: Efecto,
        roles: &'static [&'static str],
        herramienta: H,
    ) -> Self {
        let registrada = Registrada {
            efecto,
            roles,
            descripcion: H::DESCRIPCION,
            esquema: Arc::new(esquema::<H::Argumentos>()),
            herramienta: Arc::new(herramienta),
        };
        self.por_nombre.insert(nombre, registrada);
        self
    }
}

/// The JSON Schema of a tool's arguments. `schema_for!` of a struct is always an object.
fn esquema<T: JsonSchema>() -> JsonObject {
    match schemars::schema_for!(T).to_value() {
        Value::Object(esquema) => esquema,
        _ => JsonObject::new(),
    }
}

struct Registrada {
    efecto: Efecto,
    roles: &'static [&'static str],
    descripcion: &'static str,
    esquema: Arc<JsonObject>,
    herramienta: Arc<dyn Invocable>,
}

impl Registrada {
    /// Whether this key, in the hands of its owner, may use it.
    fn alcanza(&self, actor: &Principal, clave: &ClavePersonal) -> bool {
        (self.efecto == Efecto::Leer || clave.puede_cambiar)
            && self.roles.iter().all(|rol| actor.tiene_rol(rol))
    }
}

/// A [`Herramienta`] whatever its arguments: they come as JSON, and what does not fit is the model's
/// to fix.
#[async_trait]
trait Invocable: Send + Sync {
    /// What the arguments lack, without running anything.
    fn comprobar(&self, argumentos: &Value) -> Result<(), String>;
    async fn preguntar(&self, actor: &Principal, argumentos: &Value) -> Result<String, String>;
    async fn invocar(&self, actor: &Principal, argumentos: &Value) -> Result<String, String>;
}

fn leer_argumentos<T: DeserializeOwned>(argumentos: &Value) -> Result<T, String> {
    T::deserialize(argumentos).map_err(|err| format!("Los argumentos no encajan: {err}"))
}

#[async_trait]
impl<H: Herramienta> Invocable for H {
    fn comprobar(&self, argumentos: &Value) -> Result<(), String> {
        leer_argumentos::<H::Argumentos>(argumentos).map(|_| ())
    }

    async fn preguntar(&self, actor: &Principal, argumentos: &Value) -> Result<String, String> {
        self.pregunta(actor, &leer_argumentos(argumentos)?).await
    }

    async fn invocar(&self, actor: &Principal, argumentos: &Value) -> Result<String, String> {
        self.ejecutar(actor, leer_argumentos(argumentos)?).await
    }
}
