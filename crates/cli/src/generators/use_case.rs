use crate::generators::layout;
use std::path::Path;

use crate::generators::bootstrap::regenerate_bootstrap;
use crate::generators::naming::{
    crud_use_cases, entity_ctx, is_crud_entity, pascal_to_snake, to_pascal_case, write_file,
};
use crate::generators::render::render;
use crate::patchers::routes_rs::patch_routes_use_cases;

#[cfg(test)]
pub fn run_use_case(
    entity: &str,
    action: &str,
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    run_use_case_with(entity, action, false, base)
}

/// `internal` (27.13, `--interno`): no route calls it — no caller in its params, no field in
/// `Api{Entity}`; `[[entidad]] internos` records it.
pub fn run_use_case_with(
    entity: &str,
    action: &str,
    internal: bool,
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let pascal = to_pascal_case(entity);
    let snake = pascal_to_snake(&pascal);
    let uc = action.to_string();
    let uc_pascal = to_pascal_case(&uc);

    crate::validation::validate_use_case_name(&uc)?;

    let path = base.join(layout::use_case(&snake, &uc));

    // Checked before the first byte is written: re-running this command — or naming one of the
    // scaffolded CRUD use cases — used to replace a working implementation with a `todo!()` stub.
    let config = crate::puerto_toml::read(base)?;
    let declared = config
        .entity
        .iter()
        .find(|e| e.name == pascal)
        .ok_or_else(|| format!("la entidad '{pascal}' no está en puerto.toml"))?;
    if declared.use_cases.contains(&uc)
        || path.exists()
        || crate::generators::naming::entity_file_use_cases(&snake, &declared.fields).contains(&uc)
    {
        return Err(format!(
            "el caso de uso '{uc}' ya existe en {pascal}. Elige otro nombre, o borra antes sus \
             ficheros y su entrada en puerto.toml"
        )
        .into());
    }

    // 46.2: a stub under the name of a CRUD use case `--sin` left out would pass for it.
    if is_crud_entity(&snake, &declared.use_cases) && crud_use_cases(&snake).contains(&uc) {
        return Err(format!(
            "'{uc}' es el nombre de un caso de uso CRUD, y {pascal} se generó sin él (`--sin`). \
             Elige otro nombre; para tenerlo, añádelo a `casos_de_uso` en puerto.toml y ejecuta \
             `puerto generar scaffold {pascal} --forzar`"
        )
        .into());
    }

    let lib = layout::crate_lib(&snake, layout::Layer::Application);
    if !base.join(&lib).exists() {
        return Err(format!(
            "{pascal} aún no tiene capa de aplicación: ejecuta antes `puerto generar aplicacion \
             {pascal}`"
        )
        .into());
    }

    crate::puerto_toml::add_use_case(base, &pascal, &uc)?;
    if internal {
        crate::puerto_toml::add_internal(base, &pascal, &uc)?;
    }

    let uow =
        crate::generators::bootstrap::uses_unit_of_work(declared, config.project.has_events());
    let mut ctx = entity_ctx(&pascal, &snake);
    ctx.insert("uc", &uc);
    ctx.insert("uc_pascal", &uc_pascal);
    ctx.insert("uow", &uow);
    // Protected by default, as the routes: its params carry the caller. An internal one has none.
    ctx.insert("actor", &(config.project.has_auth() && !internal));

    write_file(
        &path,
        &crate::generators::merge::merge_use_case(
            &render("use_case/trait.tera", &ctx)?,
            &render("use_case/impl.tera", &ctx)?,
        ),
    )?;

    crate::generators::crates::add_lib_module(base, &lib, &uc)?;
    if !internal {
        patch_routes_use_cases(base, &pascal, &snake, std::slice::from_ref(&uc))?;
    }
    regenerate_bootstrap(base)?;

    println!(
        "✓ Caso de uso {uc_pascal} añadido a {pascal}: {}",
        layout::use_case(&snake, &uc)
    );
    let config = crate::puerto_toml::read(base)?;
    if let Some(next) = crate::generators::consistency::next_layer(base, &config, &pascal)
        && !crate::generators::consistency::is_wired(base, &snake)
    {
        println!(
            "  puerto.toml actualizado. Se cablea con su entidad, cuando tenga todas sus capas."
        );
        println!("  Siguiente: {next}");
        return Ok(());
    }
    println!("  puerto.toml actualizado y bootstrap.rs regenerado.");
    if internal {
        println!("  Interno: sin ruta. Lo construye cableado::{snake}::construir.");
    } else {
        println!(
            "  Api{pascal} ya tiene `{uc}`: llámalo desde un endpoint en {}.",
            layout::rest_file(&snake, "rutas")
        );
    }

    Ok(())
}
