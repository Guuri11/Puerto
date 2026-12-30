//! `puerto generar herramienta` (Fase 53.3, ADR-0044): a `[[herramienta]]`, its file in
//! `presentacion/api/src/herramientas/` and its line in `bootstrap.rs`, which serves them all at
//! `/api/mcp`. The first one brings the personal keys: their migration and their routes.

use std::fs;
use std::path::Path;

use clap::ValueEnum;
use serde::Serialize;

use crate::generators::auth::Access;
use crate::generators::bootstrap::{add_crate_dependency, api_changed, regenerate_bootstrap};
use crate::generators::layout::{self, Layer};
use crate::generators::naming::{crud_use_case, to_pascal_case, transition_use_case, write_file};
use crate::generators::render::render;
use crate::generators::worker::{
    UsedUseCase, add_used_dependencies, declaring, used_contexts, used_use_case, with_module,
    write_migration_once,
};
use crate::puerto_toml::{Effect, Entity, PuertoConfig, Tool};

/// The types a tool's file names, besides its own.
const RESERVED_TOOL_TYPES: &[&str] = &["Arc", "Argumentos", "Herramienta", "Principal"];

/// Whether `use_case` is known to write: a CRUD one that does, or a transition. What a use case of
/// the project's does, only its author knows.
fn writes(entity: &Entity, use_case: &str) -> bool {
    let snake = crate::generators::naming::pascal_to_snake(&entity.name);
    ["create", "update", "delete"]
        .iter()
        .any(|action| use_case == crud_use_case(action, &snake))
        || entity
            .transitions
            .iter()
            .any(|verb| use_case == transition_use_case(verb, &snake))
}

/// The effect of a tool that does not say: reading, only when its use cases are named so.
fn default_effect(uses: &[String]) -> Effect {
    let all = |prefixes: &[&str]| {
        uses.iter()
            .all(|uc| prefixes.iter().any(|p| uc.starts_with(p)))
    };
    if all(&["obtener_", "listar_"]) {
        Effect::Read
    } else if uses.iter().any(|uc| uc.starts_with("borrar_")) {
        Effect::Confirm
    } else {
        Effect::Change
    }
}

/// What is wrong with a `[[herramienta]]`, for its command and for `puerto validar`. One with a
/// problem is not served: without its use cases, nobody knows which roles it asks for.
pub fn problems(config: &PuertoConfig, tool: &Tool) -> Vec<String> {
    let mut found = vec![];
    if config.project.auth.as_deref() != Some("local") {
        found.push(
            "las herramientas necesitan un proyecto con `--auth local`: se usan con una clave \
             personal, que es de una cuenta del propio proyecto"
                .to_string(),
        );
    }
    found.extend(crate::validation::validate_tool_name(&tool.name).err());
    let pascal = to_pascal_case(&tool.name);
    if RESERVED_TOOL_TYPES.contains(&pascal.as_str()) {
        found.push(format!(
            "'{}' daría el tipo `{pascal}`, que su fichero ya usa. Elige otro nombre",
            tool.name
        ));
    }
    if tool.uses.is_empty() {
        found.push("no llama a ningún caso de uso: --usa <caso_de_uso>,…".into());
    }
    for name in &tool.uses {
        match declaring(config, name)[..] {
            [] => found.push(format!(
                "ningún [[entidad]] de puerto.toml declara el caso de uso '{name}'"
            )),
            [entity] if entity.internal.contains(name) => found.push(format!(
                "'{name}' es interno (`[[entidad]] internos`): no recibe quién lo llama, así que no \
                 puede comprobar qué le toca"
            )),
            [entity] if tool.effect == Effect::Read && writes(entity, name) => {
                found.push(format!(
                    "'{name}' cambia datos, y el efecto 'leer' lo dejaría hacer con cualquier \
                     clave: cambiar o confirmar"
                ));
            }
            [_] => {}
            _ => found.push(format!(
                "'{name}' es un caso de uso de más de una entidad, y no se sabe de cuál son los \
                 roles que tiene que pedir. Llama de otra forma a uno de los dos"
            )),
        }
    }
    found
}

/// The use cases of a tool without [`problems`], once each.
fn uses_of<'a>(config: &'a PuertoConfig, tool: &Tool) -> Vec<(&'a Entity, UsedUseCase)> {
    let mut uses: Vec<(&Entity, UsedUseCase)> = vec![];
    for name in &tool.uses {
        if let Some(entity) = declaring(config, name).first()
            && !uses.iter().any(|(_, u)| u.uc == *name)
        {
            uses.push((entity, used_use_case(config, entity, name)));
        }
    }
    uses
}

/// Every role the routes of its use cases require: a tool calls them without going through one. What
/// a use case checks by itself (the owner) still holds.
fn roles_of(config: &PuertoConfig, tool: &Tool) -> Vec<String> {
    let mut roles: Vec<String> = vec![];
    for (entity, used) in uses_of(config, tool) {
        for role in Access::in_config(config, &entity.name).route_roles(&used.uc) {
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
    }
    roles
}

/// A tool as `bootstrap.rs` mounts it.
#[derive(Serialize)]
pub struct ServedTool {
    name: String,
    pascal: String,
    /// The variant of `puerto_mcp::Efecto`.
    effect: &'static str,
    roles: Vec<String>,
}

/// The tools `bootstrap.rs` serves: every one without [`problems`].
pub fn served_tools(config: &PuertoConfig) -> Vec<ServedTool> {
    config
        .tool
        .iter()
        .filter(|tool| problems(config, tool).is_empty())
        .map(|tool| ServedTool {
            name: tool.name.clone(),
            pascal: to_pascal_case(&tool.name),
            effect: match tool.effect {
                Effect::Read => "Leer",
                Effect::Change => "Cambiar",
                Effect::Confirm => "Confirmar",
            },
            roles: roles_of(config, tool),
        })
        .collect()
}

/// `presentacion/api/src/herramientas/<name>.rs`: a `Herramienta` that answers it is not written yet,
/// holding its use cases built from `cableado` — with its test.
fn generate_tool(
    tool: &Tool,
    uses: &[UsedUseCase],
) -> Result<String, crate::generators::render::RenderError> {
    let mut ctx = tera::Context::new();
    ctx.insert("name", &tool.name);
    ctx.insert("pascal", &to_pascal_case(&tool.name));
    ctx.insert("effect", &tool.effect);
    ctx.insert("uses", uses);
    ctx.insert("contexts", &used_contexts(uses));
    ctx.insert("actor", &uses.iter().any(|u| u.actor));
    ctx.insert("list", &uses.iter().find(|u| u.list));
    render("tools/tool.tera", &ctx)
}

/// `puerto generar herramienta <name> --usa <use_case>[,…] [--efecto …]`. Everything is checked
/// before anything is written; its file is never overwritten.
pub fn run_generate_tool(
    name: &str,
    uses: &[String],
    effect: Option<Effect>,
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let tool = Tool {
        name: name.to_string(),
        effect: effect.unwrap_or_else(|| default_effect(uses)),
        uses: uses.to_vec(),
    };
    let found = problems(&config, &tool);
    if !found.is_empty() {
        return Err(found.join("\n").into());
    }
    if config.tool.iter().any(|t| t.name == name) {
        return Err(format!("la herramienta '{name}' ya está declarada").into());
    }
    let path = base.join(layout::tool(name));
    if path.exists() {
        return Err(format!(
            "{} ya existe, y nunca se sobrescribe. Bórralo o elige otro nombre",
            path.display()
        )
        .into());
    }
    let used: Vec<UsedUseCase> = uses_of(&config, &tool)
        .into_iter()
        .map(|(_, u)| u)
        .collect();
    let content = generate_tool(&tool, &used)?;
    let roles = roles_of(&config, &tool);
    let first = config.tool.is_empty();
    let effect = tool.effect;

    crate::puerto_toml::add_tool(base, tool)?;
    write_file(&path, &content)?;
    if first {
        add_tools_to_project(base)?;
    }
    let modules = base.join(layout::TOOLS_RS);
    fs::write(&modules, with_module(&fs::read_to_string(&modules)?, name))?;
    add_used_dependencies(base, layout::API_MANIFEST, &used)?;
    // The entity a tool looks for by its words before acting on it.
    for u in &used {
        add_crate_dependency(
            base,
            layout::API_MANIFEST,
            "dependencies",
            &layout::crate_name(&u.entity_snake, Layer::Domain),
            "{ workspace = true }",
        )?;
    }
    regenerate_bootstrap(base)?;

    let meaning = effect
        .to_possible_value()
        .and_then(|v| v.get_help().map(ToString::to_string))
        .unwrap_or_default();
    println!("✓ Herramienta '{name}' añadida. Su efecto, `{effect}`: {meaning}");
    if !roles.is_empty() {
        println!(
            "  Solo es para quien tiene {}: lo piden las rutas de sus casos de uso.",
            roles.join(" y ")
        );
    }
    println!(
        "  {} es tuyo: su descripción, sus argumentos y `ejecutar`, por escribir.",
        layout::tool(name)
    );
    if first {
        println!("  Aplica la migración: task sqlx:migrate");
        let page = base.join(crate::generators::web::KEYS_PAGE).exists();
        if page {
            println!(
                "\n  Cada uno crea sus claves en /perfil/claves ({}, tuyo). Enlázala desde tu perfil, \
                 web/src/paginas/perfil.tsx:\n    \
                 import {{ Link }} from \"wouter\";\n    \
                 <Link href=\"/perfil/claves\" className=\"link\">Claves personales</Link>",
                crate::generators::web::KEYS_PAGE
            );
        }
        println!(
            "\n  Para usarla desde Claude Code, crea una clave personal con tu sesión ({}) y:\n    \
             claude mcp add --transport http {} http://localhost:8080/api/mcp \\\n      \
             --header \"Authorization: Bearer <clave>\"",
            if page {
                "/perfil/claves"
            } else {
                "POST /api/claves"
            },
            config.project.name
        );
        println!("{}", api_changed(base));
    }
    Ok(())
}

/// What `presentacion/AGENTS.md` says of the tools, from the first one on.
const AGENTS_SECTION: &str = r#"## Las herramientas de un asistente

`presentacion/api/src/herramientas/<nombre>.rs` es lo que Claude Code, o cualquier cliente de MCP,
puede hacer en la app en nombre de alguien. Las añade `puerto generar herramienta`, las sirve
`puerto-mcp` en `/api/mcp` (`generado/bootstrap.rs`) y se llaman con una clave personal, que crea cada
uno con su sesión (`/api/claves`): no abre ninguna otra ruta, ni una sesión abre esta.

- **Una herramienta es una tarea entera** de las que se piden con una frase, no un caso de uso suelto:
  busca por lo que diría la persona, no por un id, y si no da con una enumera las que hay para que el
  modelo repita; contesta corto y sin UUID.
- Llama a casos de uso, con `actor` (la persona de la clave) en sus `Params`: nunca a un repositorio.
- **`[[herramienta]] efecto`** en `puerto.toml`, no en el código: `leer`, con cualquier clave;
  `cambiar`, con una que puede hacer cambios, y queda apuntado; `confirmar` (borrar, pagar, enviar),
  además, la persona dice que sí a `pregunta` cada vez. Lo hace cumplir `puerto-mcp`, no el modelo.
- **`usa`** son sus casos de uso, y de ahí salen los roles que pide: los de sus rutas, porque no pasa por
  ellas. Si llama a otro, añádelo ahí y ejecuta `puerto generar bootstrap`.
- Los argumentos de un cambio quedan apuntados 30 días (`/api/claves/usos`): nunca una contraseña.

"#;

/// What the first tool brings: the module, the runtime crate and what the tools name, the migration
/// of the keys, and what `presentacion/AGENTS.md` says of them.
fn add_tools_to_project(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let modules = base.join(layout::TOOLS_RS);
    if !modules.exists() {
        write_file(
            &modules,
            &render("tools/tools.tera", &tera::Context::new())?,
        )?;
    }
    let lib = base.join(layout::API_LIB);
    fs::write(
        &lib,
        with_module(&fs::read_to_string(&lib)?, "herramientas"),
    )?;
    for name in ["async-trait", "puerto-mcp", "puerto-nucleo", "serde"] {
        add_crate_dependency(
            base,
            layout::API_MANIFEST,
            "dependencies",
            name,
            "{ workspace = true }",
        )?;
    }
    write_migration_once(base, "herramientas", "infrastructure/tools.sql")?;
    crate::generators::project::add_agents_section(
        base,
        "presentacion",
        "## Patrón de un handler\n",
        AGENTS_SECTION,
    )
}
