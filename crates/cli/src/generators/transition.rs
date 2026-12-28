//! `puerto generar transicion <Entity> <verb>` (27.12): a state change from end to end — the
//! entity's method, its use case, its own route and, with screens, its button. Every layer gets a
//! file of its own; a file that already existed only gains a line.

use std::path::Path;

use crate::generators::bootstrap::{regenerate_bootstrap, uses_unit_of_work};
use crate::generators::crates::add_lib_module;
use crate::generators::layout::{self, Layer, Place};
use crate::generators::naming::{
    capitalize, crud_use_case, entity_ctx, event_variant, is_crud_entity, pascal_to_snake,
    snake_to_words, to_pascal_case, transition_use_case, write_file,
};
use crate::generators::render::render;
use crate::generators::types::is_enum_vo;

/// `internal` (27.13, `--interno`): no route, no button, no caller — the worker calls it.
/// `role_only` (28.2, `--solo-rol`): on an owned entity, only `roles` reach it, not the owner.
pub fn run_generate_transition(
    entity: &str,
    verb: &str,
    event: Option<&str>,
    roles: &[String],
    internal: bool,
    role_only: bool,
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = crate::puerto_toml::read(base)?;
    let pascal = to_pascal_case(entity);
    let snake = config.place(&pascal);
    let declared = config
        .entity
        .iter()
        .find(|e| e.name == pascal)
        .ok_or_else(|| format!("la entidad '{pascal}' no está en puerto.toml"))?;
    if !is_crud_entity(&snake, &declared.use_cases) {
        return Err(format!(
            "{pascal} no es una entidad CRUD: una transición busca, cambia y guarda una entidad \
             del scaffold"
        )
        .into());
    }
    if !base.join(layout::rest_file(&snake, "rutas")).exists() {
        return Err(format!(
            "{pascal} aún no tiene presentación: ejecuta antes `puerto generar presentacion \
             {pascal}`"
        )
        .into());
    }
    crate::validation::validate_transition_verb(verb)?;
    let uc = transition_use_case(verb, &snake);
    if declared.transitions.iter().any(|t| t == verb)
        || declared.use_cases.contains(&uc)
        || crate::generators::naming::entity_file_use_cases(&snake, &declared.fields).contains(&uc)
        || base.join(layout::domain_file(&snake, verb)).exists()
        || base.join(layout::use_case(&snake, &uc)).exists()
    {
        return Err(format!(
            "la transición '{verb}' (el caso de uso '{uc}') ya existe en {pascal}. Elige otro \
             verbo, o borra antes sus ficheros y su entrada en puerto.toml"
        )
        .into());
    }
    let uow = uses_unit_of_work(declared, config.project.has_events());
    if let Some(event) = event {
        if !uow {
            return Err(
                "--evento necesita un proyecto con eventos de dominio (`puerto nuevo --db \
                 --eventos db`)"
                    .into(),
            );
        }
        if !declared.events.iter().any(|e| e == event) {
            crate::validation::validate_event_name(&snake, event, &declared.events)?;
        }
    }
    if !roles.is_empty() && internal {
        return Err("--rol no va con --interno: una transición interna no tiene ruta".into());
    }
    if !roles.is_empty() && !config.project.has_auth() {
        return Err("--rol necesita un proyecto con auth (`puerto nuevo --auth`)".into());
    }
    for role in roles {
        crate::validation::validate_role_name(role)?;
    }
    if role_only && roles.is_empty() {
        return Err("--solo-rol necesita --rol: sin rol, nadie podría hacerla".into());
    }
    if role_only && declared.owner.is_none() {
        return Err(format!(
            "--solo-rol: {pascal} no tiene propietario (--propietario); sin él, una transición con \
             --rol ya solo la hace quien lo tiene"
        )
        .into());
    }

    // Everything checked: the manifest first, so the wiring regenerated below sees the use case.
    let entry = config
        .entity
        .iter_mut()
        .find(|e| e.name == pascal)
        .ok_or("la entidad desapareció de puerto.toml")?;
    entry.use_cases.push(uc.clone());
    entry.transitions.push(verb.to_string());
    if let Some(event) = event.filter(|e| !entry.events.iter().any(|d| d == e)) {
        entry.events.push(event.to_string());
    }
    if !roles.is_empty() {
        entry.roles.insert(uc.clone(), roles.to_vec());
    }
    if internal {
        entry.internal.push(uc.clone());
    }
    if role_only {
        entry.role_only.push(uc.clone());
    }
    crate::puerto_toml::write(base, &config)?;
    let access = crate::generators::auth::Access::in_config(&config, &pascal);
    // 28.2: on an owned entity its owner passes too, unless it is `solo_rol`.
    let owner = config
        .entity
        .iter()
        .find(|e| e.name == pascal)
        .and_then(|e| e.owner.clone())
        .filter(|_| access.checks_owner(&uc));

    let event_type = event.map_or_else(|| format!("{snake}_actualizado"), str::to_string);
    let mut ctx = entity_ctx(&pascal, &snake);
    ctx.insert("verb", verb);
    ctx.insert("verb_words", &snake_to_words(verb));
    ctx.insert("verb_label", &capitalize(&snake_to_words(verb)));
    ctx.insert("words", &snake_to_words(&snake));
    ctx.insert("uc", &uc);
    ctx.insert("uc_pascal", &to_pascal_case(&uc));
    ctx.insert("events", &uow);
    ctx.insert("uow", &uow);
    ctx.insert(
        "variant",
        &event.map_or_else(|| "Actualizado".to_string(), |e| event_variant(&snake, e)),
    );
    ctx.insert("event_type", &event_type);
    let auth = config.project.has_auth() && !internal;
    ctx.insert("actor", &auth);
    ctx.insert("protected", &auth);
    ctx.insert("roles", &access.route_roles(&uc));
    ctx.insert("owner", &owner.unwrap_or_default());
    ctx.insert("owner_roles", roles);
    ctx.insert("internal", &internal);

    let mut files = vec![
        (
            Layer::Domain,
            verb,
            layout::domain_file(&snake, verb),
            "domain/transition.tera",
        ),
        (
            Layer::Application,
            &uc,
            layout::use_case(&snake, &uc),
            "use_case/transition.tera",
        ),
    ];
    if !internal {
        files.push((
            Layer::Rest,
            &uc,
            layout::rest_file(&snake, &uc),
            "presentation/transition.tera",
        ));
    }
    for (layer, module, path, template) in &files {
        write_file(&base.join(path), &render(template, &ctx)?)?;
        add_lib_module(base, &layout::modules_file(&snake, *layer), module)?;
    }
    regenerate_bootstrap(base)?;

    let mut missing = vec![];
    if !internal {
        missing.extend(add_puede_to_dto(base, &pascal, &snake, verb)?);
    }
    let has_screens = !internal
        && base
            .join(crate::generators::web::detail_container(&snake))
            .exists();
    if config.project.web && has_screens {
        let config = crate::puerto_toml::read(base)?;
        missing.extend(crate::generators::web::add_transition_to_web(
            base, &config, &pascal, verb,
        )?);
    }

    println!("✓ Transición '{verb}' añadida a {pascal}:");
    for (_, _, path, _) in &files {
        println!("  {path}");
    }
    if config.project.web && has_screens {
        for path in crate::generators::web::transition_files(&snake, verb) {
            println!("  {}", path.display());
        }
    }
    println!("  puerto.toml, el cableado y bootstrap.rs actualizados.");
    if let Some(note) = access.owner_note(&uc, "--solo-rol") {
        println!("  {note}");
    }
    for line in &missing {
        eprintln!("⚠ {line}");
    }
    let rule = layout::domain_file(&snake, verb);
    if let Some(note) = crate::puerto_toml::read(base)?
        .entity
        .iter()
        .find(|e| e.name == pascal)
        .and_then(|e| state_the_put_changes(e, verb))
    {
        println!("  {note}");
    }
    println!(
        "  Escribe la regla en `puede_{verb}` ({rule}); si rechaza lo de `Madre{pascal}::aleatorio()`, \
         cambia también `Madre{pascal}::para_{verb}()`, en el mismo fichero: es de donde parten los \
         tests. Después, quita el `#[ignore]` de sus tests ahí y en {}.",
        layout::use_case(&snake, &uc)
    );
    Ok(())
}

/// 50.3: the state `actualizar` still takes from the request, past the rule and the event of
/// `verb`, with the command that takes it out; `None` if there is none.
pub(crate) fn state_the_put_changes(
    entity: &crate::puerto_toml::Entity,
    verb: &str,
) -> Option<String> {
    let pascal = &entity.name;
    let update = crud_use_case("update", &pascal_to_snake(pascal));
    let states: Vec<&crate::puerto_toml::Field> = entity
        .fields
        .iter()
        .filter(|f| is_enum_vo(f) && f.field_type == "String" && !f.generated && !f.unique)
        .collect();
    let first = states
        .first()
        .filter(|_| entity.use_cases.contains(&update))?;
    let value = first
        .default
        .as_ref()
        .or_else(|| first.enum_variants.as_ref()?.first())?;
    let names: Vec<String> = states.iter().map(|f| format!("`{}`", f.name)).collect();
    Some(format!(
        "Actualizar también cambia {}, sin pasar por `puede_{verb}`. Un estado que solo cambian las \
         transiciones: puerto generar campo {pascal} --generado {name} --por-defecto {name}={value}",
        names.join(", "),
        name = first.name,
    ))
}

/// 28.5: `puede_<verb>` in the entity's `Dto<Entity>` — the field at the end of the struct, its
/// line at the end of `from_dominio` — where `dto.tera` puts them, so a later `scaffold --forzar`
/// writes the same. Returns what it could not place: the user's file lacks the anchor.
fn add_puede_to_dto(
    base: &Path,
    pascal: &str,
    snake: &Place,
    verb: &str,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let rel = layout::rest_file(snake, "dto");
    let path = base.join(&rel);
    let Ok(src) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let field = format!(
        "    /// Si ahora se puede {verb} (`{pascal}::puede_{verb}`): la web oculta su botón si no.\n    \
         pub puede_{verb}: bool,\n"
    );
    let line = format!("            puede_{verb}: entidad.puede_{verb}().is_ok(),\n");
    match with_puede(&src, pascal, &field, &line) {
        Some(patched) => {
            write_file(&path, &patched)?;
            Ok(None)
        }
        None => Ok(Some(format!(
            "{rel}: no encuentro `pub struct Dto{pascal}` o su `from_dominio`; añade el campo \
             `pub puede_{verb}: bool` y `puede_{verb}: entidad.puede_{verb}().is_ok()`"
        ))),
    }
}

/// `src` with `field` before the end of `pub struct Dto<pascal> {` and `line` before the end of
/// the `Self {` of its `from_dominio`; `None` without either. Unchanged when it has them.
fn with_puede(src: &str, pascal: &str, field: &str, line: &str) -> Option<String> {
    if src.contains(field.lines().nth(1)?.trim()) {
        return Some(src.to_string());
    }
    let start = src.find(&format!("pub struct Dto{pascal} {{\n"))?;
    let close = start + src[start..].find("\n}\n")? + 1;
    let mut out = src.to_string();
    out.insert_str(close, field);
    let from = out.find(&format!(
        "pub fn from_dominio(entidad: &{pascal}) -> Self {{\n"
    ))?;
    let end = from + out[from..].find("\n        }\n    }\n")? + 1;
    out.insert_str(end, line);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_add_puede_to_the_dto_and_its_from_dominio_once() {
        let dto = "pub struct DtoConcierto {\n    pub id: Uuid,\n}\n\nimpl DtoConcierto {\n    pub fn from_dominio(entidad: &Concierto) -> Self {\n        Self {\n            id: entidad.id.valor(),\n        }\n    }\n}\n";
        let field = "    /// Doc.\n    pub puede_cancelar: bool,\n";
        let line = "            puede_cancelar: entidad.puede_cancelar().is_ok(),\n";

        let patched = with_puede(dto, "Concierto", field, line).unwrap();

        assert_eq!(
            patched,
            "pub struct DtoConcierto {\n    pub id: Uuid,\n    /// Doc.\n    pub puede_cancelar: bool,\n}\n\nimpl DtoConcierto {\n    pub fn from_dominio(entidad: &Concierto) -> Self {\n        Self {\n            id: entidad.id.valor(),\n            puede_cancelar: entidad.puede_cancelar().is_ok(),\n        }\n    }\n}\n"
        );
        assert_eq!(
            with_puede(&patched, "Concierto", field, line).unwrap(),
            patched
        );
        assert!(with_puede("pub struct Otro {}\n", "Concierto", field, line).is_none());
    }
}
