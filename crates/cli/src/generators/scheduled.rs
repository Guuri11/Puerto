//! `puerto generar tarea-programada` (Fase 40, ADR-0036): a `[[tarea_programada]]`, its file in
//! `presentacion/worker/src/tareas_programadas/` and its line in the worker's registry. In a `--db`
//! project without events, the first one writes the worker.

use std::fs;
use std::path::Path;

use crate::generators::layout;
use crate::generators::naming::{to_pascal_case, write_file};
use crate::generators::render::render;
use crate::generators::worker::{
    RESERVED_CONSUMER_TYPES, UsedUseCase, apply_worker_to_new_project, ensure_scheduled_tasks,
    regenerate_registry, used_use_cases, with_module,
};
use crate::puerto_toml::ScheduledTask;
use crate::validation::{validate_cron, validate_scheduled_task_name, validate_zone};

/// `presentacion/worker/src/tareas_programadas/<name>.rs`: a `TareaProgramada` that only logs, holding
/// the `uses` use cases built from `cableado` — with its test.
pub fn generate_scheduled_task(
    task: &ScheduledTask,
    uses: &[UsedUseCase],
) -> Result<String, Box<dyn std::error::Error>> {
    let mut ctx = tera::Context::new();
    ctx.insert("name", &task.name);
    ctx.insert("pascal", &to_pascal_case(&task.name));
    ctx.insert("cron", &task.cron);
    ctx.insert("zone", task.zone.as_deref().unwrap_or("UTC"));
    ctx.insert("uses", uses);
    // `cableado::<c>::construir` once per context, in the order the use cases name them.
    let mut contexts: Vec<(&str, bool)> = vec![];
    for u in uses {
        if !contexts.iter().any(|(c, _)| *c == u.entity_snake) {
            contexts.push((&u.entity_snake, u.db));
        }
    }
    ctx.insert("contexts", &contexts);
    ctx.insert("actor", &uses.iter().any(|u| u.actor));
    ctx.insert("list", &uses.iter().find(|u| u.list));
    Ok(render("worker/scheduled_task.tera", &ctx)?)
}

/// `puerto generar tarea-programada <name> --cron <expr> [--zona <zone>] [--usa <use_case>[,…]]`:
/// declares the task, writes its file (holding the `uses` use cases) and its module, and regenerates
/// the registry — writing the worker first in a project that has none. Refuses a project without a
/// database, a bad name, cron or zone, a name a task or a consumer already has, a use case no entity
/// declares, and a file already on disk (it is never overwritten).
pub fn run_generate_scheduled_task(
    name: &str,
    cron: &str,
    zone: Option<&str>,
    uses: &[String],
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    if !config.project.db {
        return Err(
            "las tareas programadas necesitan un proyecto creado con `puerto nuevo --db`: el \
             worker reclama cada disparo en Postgres, para que lo ejecute una sola réplica"
                .into(),
        );
    }
    validate_scheduled_task_name(name)?;
    let pascal = to_pascal_case(name);
    if RESERVED_CONSUMER_TYPES.contains(&pascal.as_str()) {
        return Err(format!(
            "la tarea programada '{name}' daría el tipo `{pascal}`, que el worker ya usa"
        )
        .into());
    }
    if config.scheduled.iter().any(|t| t.name == name) {
        return Err(format!("la tarea programada '{name}' ya está declarada").into());
    }
    let mail_consumer = name.strip_prefix("correo_").is_some_and(|mail| {
        config
            .mail
            .iter()
            .any(|m| m.name == mail && !m.on.is_empty())
    });
    if config.consumer.iter().any(|c| c.name == name) || mail_consumer {
        return Err(format!(
            "'{name}' ya es un consumidor del worker, y los dos serían el tipo `{pascal}` del \
             registro. Elige otro nombre"
        )
        .into());
    }
    validate_cron(cron)?;
    if let Some(zone) = zone {
        validate_zone(zone)?;
    }
    let uses = used_use_cases(&config, uses)?;
    let path = base.join(layout::scheduled_task(name));
    if path.exists() {
        return Err(format!(
            "{} ya existe, y nunca se sobrescribe. Bórralo o elige otro nombre",
            path.display()
        )
        .into());
    }
    let task = ScheduledTask {
        name: name.to_string(),
        cron: cron.to_string(),
        zone: zone.map(str::to_string),
    };
    let content = generate_scheduled_task(&task, &uses)?;

    let had_worker = base.join(layout::WORKER_DIR).is_dir();
    crate::puerto_toml::add_scheduled_task(base, task)?;
    write_file(&path, &content)?;
    if !had_worker {
        apply_worker_to_new_project(base)?;
    }
    ensure_scheduled_tasks(base)?;
    let modules = base.join(layout::SCHEDULED_TASKS_RS);
    fs::write(&modules, with_module(&fs::read_to_string(&modules)?, name))?;
    crate::generators::worker::add_used_dependencies(base, &uses)?;
    regenerate_registry(base, &crate::puerto_toml::read(base)?)?;

    let hour = zone.unwrap_or("UTC");
    println!("✓ Tarea programada '{name}' añadida: `{cron}` ({hour})");
    if !had_worker {
        println!(
            "  El proyecto no tenía worker: presentacion/worker lo ejecuta. Arráncalo con `task worker`."
        );
    }
    println!(
        "  presentacion/worker/src/tareas_programadas/{name}.rs es tuyo: lo ejecuta una réplica en \
         cada disparo, y no se reintenta si falla."
    );
    println!("  `task programadas:ejecuciones` lista las últimas.");
    Ok(())
}
