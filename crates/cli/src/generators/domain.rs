use crate::generators::crates::ContextDeps;
use crate::generators::layout::{self, Layer, Place};
use std::{fs, path::Path};

use serde_json::json;

use crate::generators::naming::{
    CrudWrites, entity_ctx, pascal_to_snake, to_pascal_case, write_file,
};
use crate::generators::render::{RenderError, render};
use crate::generators::types::{
    FieldCtx, field_ctx, field_rust_type, is_enum_vo, is_reference, is_shared_vo, is_value_object,
    literal_import, reference_import, resolve_type, type_import, vo_import_path, vo_inner_type,
};
use crate::puerto_toml::{Field, ValueObjectDefinition};

use crate::generators::effective_fields;

/// Imports `domain/model.tera` writes itself, for the always-present system fields. Field-derived
/// imports matching these must not be emitted again.
const MODEL_TEMPLATE_IMPORTS: &[&str] = &["chrono::{DateTime, Utc}", "uuid::Uuid"];

/// `events`: a CRUD entity of an `events` project, whose methods return the event they cause
/// (ADR-0026).
pub fn generate_model(
    pascal: &str,
    snake: &Place,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
    events: bool,
    optimistic: bool,
) -> Result<String, RenderError> {
    let eff = effective_fields(fields);

    let mut imports: Vec<String> = vec![];
    for f in &eff {
        if let Some(imp) = type_import(f) {
            // `model.tera` already imports chrono and uuid for the system fields (`id`,
            // `created_at`, …). A `DateTime<Utc>` or `Uuid` field would otherwise re-import
            // them: E0252, the name is defined multiple times.
            if !MODEL_TEMPLATE_IMPORTS.contains(&imp) && !imports.iter().any(|i| i == imp) {
                imports.push(imp.to_string());
            }
        }
    }
    for f in eff.iter().filter(|f| is_value_object(f)) {
        let import = vo_import_path(f, snake, shared_vos, true);
        if !imports.contains(&import) {
            imports.push(import);
        }
    }
    push_reference_imports(&mut imports, &eff, Some(pascal), snake, true);

    let field_ctxs: Vec<FieldCtx> = eff
        .iter()
        .map(|f| field_ctx(f, pascal, shared_vos))
        .collect();
    let files = crate::generators::types::file_ctxs(snake, fields);
    if !files.is_empty() {
        imports.push("puerto_nucleo::ficheros::Fichero".to_string());
    }
    let mut ctx = entity_ctx(pascal, snake);
    ctx.insert("imports", &imports);
    ctx.insert("fields", &field_ctxs);
    ctx.insert("files", &files);
    ctx.insert("events", &events);
    ctx.insert("optimistic", &optimistic);
    render("domain/model.tera", &ctx)
}

/// Whether the entity knows what it was read from (`leido_en`, ADR-0042), so a save over a row that
/// changed since is refused. Every new one does; one written before 0.37 is generated as it was
/// until `puerto generar bloqueo-optimista`. The code says it: the use cases, the row and the
/// repository of an entity go with its `modelo.rs`.
pub(crate) fn has_optimistic_lock(base: &Path, snake: &Place) -> bool {
    fs::read_to_string(base.join(layout::domain_file(snake, "modelo")))
        .map_or(true, |model| model.contains("pub leido_en: "))
}

/// Appends the id type of every reference among `fields`, once each. `own`: the entity of a file
/// that already has its id (defines or imports it), where a self reference (Fase 29) adds nothing.
/// `place`: whose file it is; `in_domain`: it goes in its domain crate.
pub(crate) fn push_reference_imports(
    imports: &mut Vec<String>,
    fields: &[Field],
    own: Option<&str>,
    place: &Place,
    in_domain: bool,
) {
    let others = fields
        .iter()
        .filter(|f| own.is_none() || f.references.as_deref() != own);
    for import in others.filter_map(|f| reference_import(f, place, in_domain)) {
        if !imports.contains(&import) {
            imports.push(import);
        }
    }
}

pub fn generate_mother(
    pascal: &str,
    snake: &Place,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
) -> Result<String, RenderError> {
    let eff = effective_fields(fields);

    // A primitive field's *type* appears in the Mother struct (`Option<DateTime<Utc>>`); a VO
    // field's type is the VO, and only its default literal (`Joined::new(Utc::now())`) names a
    // primitive.
    let mut imports: Vec<String> = vec![];
    let primitive_imports = eff.iter().filter_map(|f| {
        if is_value_object(f) {
            literal_import(f)
        } else {
            type_import(f)
        }
    });
    let vo_imports = eff
        .iter()
        .filter(|f| is_value_object(f))
        .map(|f| vo_import_path(f, snake, shared_vos, true));
    for import in primitive_imports.map(str::to_string).chain(vo_imports) {
        if !imports.contains(&import) {
            imports.push(import);
        }
    }
    push_reference_imports(&mut imports, &eff, Some(pascal), snake, true);
    if eff.iter().any(|f| f.references.as_deref() == Some(pascal)) {
        imports.push(format!("{}::modelo::Id{pascal}", snake.path_inside()));
    }

    let field_ctxs: Vec<FieldCtx> = eff
        .iter()
        .map(|f| field_ctx(f, pascal, shared_vos))
        .collect();
    let unique_values: Vec<serde_json::Value> = eff
        .iter()
        .filter_map(|f| {
            let (ty, value) = crate::generators::types::unique_value(f)?;
            Some(json!({ "name": f.name, "ty": ty, "value": value }))
        })
        .collect();
    let mut ctx = entity_ctx(pascal, snake);
    ctx.insert("imports", &imports);
    ctx.insert("fields", &field_ctxs);
    ctx.insert("unique_values", &unique_values);
    render("domain/mother.tera", &ctx)
}

pub fn generate_value_objects(
    pascal: &str,
    place: &Place,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
) -> Result<String, RenderError> {
    let eff = effective_fields(fields);
    let vo_fields: Vec<&Field> = eff
        .iter()
        .filter(|f| is_value_object(f) && !is_shared_vo(f, shared_vos))
        .collect();

    if vo_fields.is_empty() {
        return Ok(String::new());
    }

    let mut imports = vec![format!("{}::errores::Error{pascal}", place.path_inside())];
    for f in vo_fields.iter().filter(|f| !is_enum_vo(f)) {
        let Some(import) = resolve_type(&vo_inner_type(f))
            .ok()
            .and_then(|m| m.needs_import)
        else {
            continue;
        };
        if !imports.iter().any(|i| i == import) {
            imports.push(import.to_string());
        }
    }

    let vos: Vec<serde_json::Value> = vo_fields
        .iter()
        .map(|f| {
            let class = crate::generators::types::vo_class(f).unwrap_or_default();
            json!({
                "vo": f.value_object,
                "vo_snake": pascal_to_snake(f.value_object.as_deref().unwrap_or_default()),
                "inner": vo_inner_type(f),
                "variants": if is_enum_vo(f) { f.enum_variants.clone() } else { None },
                "class": class,
                "ruled": !class.is_empty(),
            })
        })
        .collect();

    let mut ctx = tera::Context::new();
    ctx.insert("pascal", pascal);
    ctx.insert("imports", &imports);
    ctx.insert("vos", &vos);
    render("domain/value_objects.tera", &ctx)
}

/// A use case trait whose Params carry every field as its primitive type. `template_imports` are
/// the imports the template writes itself. `actor`: a protected use case of an auth project — its
/// Params also carry the caller.
pub(crate) fn generate_use_case_trait(
    template: &str,
    template_imports: &[&str],
    pascal: &str,
    snake: &Place,
    fields: &[Field],
    actor: bool,
) -> Result<String, RenderError> {
    // 27.17: crear does not ask for what the server sets; actualizar keeps a generated field.
    let eff: Vec<Field> = effective_fields(fields)
        .into_iter()
        .filter(|f| match template {
            t if t.ends_with("use_case_create.tera") => {
                !f.generated && f.default.is_none() && !f.owner
            }
            t if t.ends_with("use_case_update.tera") => !f.generated && !f.owner,
            _ => true,
        })
        .collect();
    let mut extra_imports: Vec<String> = vec![];
    for imp in eff
        .iter()
        .flat_map(crate::generators::types::columns)
        .filter_map(|f| type_import(&f))
    {
        if !template_imports.contains(&imp) && !extra_imports.iter().any(|i| i == imp) {
            extra_imports.push(imp.to_string());
        }
    }
    push_reference_imports(&mut extra_imports, &eff, None, snake, false);
    // Params hold primitives — but a reference's id type, like the entity's own id.
    // A composite value object (Fase 31), one primitive per column: `direccion_calle: String`.
    let params_fields: Vec<serde_json::Value> = eff
        .iter()
        .flat_map(crate::generators::types::columns)
        .map(|f| {
            let ty = if is_reference(&f) {
                field_rust_type(&f)
            } else {
                f.field_type.clone()
            };
            json!({ "name": f.name, "field_type": ty })
        })
        .collect();

    let mut ctx = entity_ctx(pascal, snake);
    ctx.insert("extra_imports", &extra_imports);
    ctx.insert("params_fields", &params_fields);
    ctx.insert("actor", &actor);
    render(template, &ctx)
}

pub fn generate_shared_value_objects(vos: &[ValueObjectDefinition]) -> Result<String, RenderError> {
    render_shared("domain/shared_value_objects.tera", vos)
}

pub fn generate_shared_errors_combined(
    vos: &[ValueObjectDefinition],
) -> Result<String, RenderError> {
    render_shared("domain/shared_errors.tera", vos)
}

fn render_shared(template: &str, vos: &[ValueObjectDefinition]) -> Result<String, RenderError> {
    if vos.is_empty() {
        return Ok(String::new());
    }
    let vos: Vec<serde_json::Value> = vos
        .iter()
        .map(|v| {
            let class = v.class.as_deref().unwrap_or_default();
            json!({
                "vo": v.name,
                "vo_snake": pascal_to_snake(&v.name),
                "inner": v.inner_type,
                "class": class,
                "ruled": !class.is_empty(),
                "composite": !v.fields.is_empty(),
                "parts": v.fields.iter().map(composite_part).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut ctx = tera::Context::new();
    ctx.insert("vos", &vos);
    render(template, &ctx)
}

/// One field of a composite value object (Fase 31) in `nucleo`: its type, its getter, whether
/// `new` trims and rejects it empty, and the valid value its tests pass.
fn composite_part(part: &Field) -> serde_json::Value {
    let ty = part.field_type.as_str();
    let (getter_type, getter_body) = match ty {
        "String" => ("&str".to_string(), format!("&self.{}", part.name)),
        "Option<String>" => (
            "Option<&str>".to_string(),
            format!("self.{}.as_deref()", part.name),
        ),
        _ => (ty.to_string(), format!("self.{}", part.name)),
    };
    let literal = if ty.starts_with("Option<") {
        "None".to_string()
    } else {
        crate::generators::types::props_literal(part)
    };
    json!({
        "name": part.name,
        "ty": ty,
        "getter_type": getter_type,
        "getter_body": getter_body,
        "required_string": ty == "String",
        "literal": literal,
    })
}

/// `nucleo/src/{valores,errores}.rs` from the declared shared value objects, and `nucleo`'s
/// `lib.rs` declaring them.
pub fn write_shared_vo_files(
    base: &Path,
    shared_vos: &[ValueObjectDefinition],
) -> Result<(), Box<dyn std::error::Error>> {
    if shared_vos.is_empty() {
        return Ok(());
    }
    let src = base.join(layout::NUCLEO_SRC);
    write_file(
        &src.join("valores.rs"),
        &generate_shared_value_objects(shared_vos)?,
    )?;
    write_file(
        &src.join("errores.rs"),
        &generate_shared_errors_combined(shared_vos)?,
    )?;
    crate::generators::crates::write_lib(base, layout::NUCLEO_DIR, NUCLEO_HEADER)?;
    Ok(())
}

/// The doc comment of `nucleo/src/lib.rs` (the template's).
pub const NUCLEO_HEADER: &str = "//! Lo que comparten todos los contextos: los objetos valor declarados con\n\
     //! `puerto generar objeto-valor` (ADR-0023 de Puerto). Sin E/S y sin depender de ningún contexto.\n";

/// The context's domain crate: model, errors, value objects, repository port, events and unit of
/// work (`events` projects), the Object Mother, then its `Cargo.toml` and `lib.rs`.
pub fn write_domain_files(
    pascal: &str,
    snake: &Place,
    base: &Path,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
) -> Result<(), Box<dyn std::error::Error>> {
    let write = |module: &str, content: String| {
        write_file(&base.join(layout::domain_file(snake, module)), &content)
    };

    let eff = effective_fields(fields);
    // A composite value object (Fase 31) rejects through `Validacion`: no variant of its own.
    let vo_fields: Vec<serde_json::Value> = eff
        .iter()
        .filter(|f| !crate::generators::types::is_composite_vo(f))
        .filter_map(|f| f.value_object.as_deref())
        .map(|vo| json!({ "vo_pascal": vo, "vo_snake": pascal_to_snake(vo) }))
        .collect();
    let access = crate::generators::auth::Access::of(base, pascal);
    // Before `modelo.rs` is written: it is the one that says it.
    let optimistic = has_optimistic_lock(base, snake);
    let mut errors_ctx = entity_ctx(pascal, snake);
    errors_ctx.insert("optimistic", &optimistic);
    errors_ctx.insert("vo_fields", &vo_fields);
    errors_ctx.insert("auth", &access.is_auth());
    errors_ctx.insert("references", &eff.iter().any(is_reference));
    errors_ctx.insert("files", &!crate::generators::file_fields(fields).is_empty());
    if let Some(first) = eff.iter().find(|f| is_reference(f)) {
        errors_ctx.insert("first_reference", &first.name);
    }
    // The repository port filters the list by each reference (18.4).
    let mut ctx = entity_ctx(pascal, snake);
    let field_ctxs: Vec<FieldCtx> = eff
        .iter()
        .map(|f| field_ctx(f, pascal, shared_vos))
        .collect();
    let mut reference_imports = vec![];
    push_reference_imports(&mut reference_imports, &eff, Some(pascal), snake, true);
    crate::generators::types::insert_field_lists(&mut ctx, &field_ctxs);
    ctx.insert("reference_imports", &reference_imports);
    let config = crate::puerto_toml::read(base).ok();
    let events = config.as_ref().is_some_and(|c| c.project.has_events());
    let mut repository_ctx = ctx.clone();
    repository_ctx.insert("events", &events);
    repository_ctx.insert("optimistic", &optimistic);

    write(
        "modelo",
        generate_model(pascal, snake, fields, shared_vos, events, optimistic)?,
    )?;
    write("errores", render("domain/errors.tera", &errors_ctx)?)?;
    let valores = base.join(layout::domain_file(snake, "valores"));
    if eff
        .iter()
        .any(|f| is_value_object(f) && !is_shared_vo(f, shared_vos))
    {
        write(
            "valores",
            generate_value_objects(pascal, snake, fields, shared_vos)?,
        )?;
    } else if valores.exists() {
        // A forced re-scaffold without local VOs: the old file names error variants that the new
        // errores.rs no longer has.
        fs::remove_file(valores)?;
    }
    write(
        "repositorio",
        render("domain/repository.tera", &repository_ctx)?,
    )?;
    if events {
        // Custom events survive a re-scaffold: they are the entity's block in puerto.toml.
        let custom = config
            .as_ref()
            .and_then(|c| c.entity.iter().find(|e| e.name == pascal))
            .map(|e| e.events.clone())
            .unwrap_or_default();
        write(
            "eventos",
            crate::generators::events::generate_events(pascal, snake, fields, shared_vos, &custom)?,
        )?;
        write(
            "unit_of_work",
            crate::generators::events::generate_domain_unit_of_work(pascal, snake, optimistic)?,
        )?;
    }
    write_file(
        &base.join(layout::mother(snake)),
        &generate_mother(pascal, snake, fields, shared_vos)?,
    )?;
    // 27.17: written once — the user's from then on, like a transition's method.
    let generated: Vec<&str> = eff
        .iter()
        .filter(|f| f.generated && f.default.is_none())
        .map(|f| f.name.as_str())
        .collect();
    let generados = base.join(layout::domain_file(snake, "generados"));
    if !generated.is_empty() && !generados.exists() {
        let mut ctx = entity_ctx(pascal, snake);
        ctx.insert("words", &crate::generators::naming::snake_to_words(snake));
        ctx.insert("generated", &generated);
        write_file(&generados, &render("domain/generated.tera", &ctx)?)?;
    }
    write_shared_vo_files(base, shared_vos)?;
    crate::generators::crates::finish(
        base,
        snake,
        Layer::Domain,
        &ContextDeps::read(base, snake, fields),
    )
}

/// `puerto generar dominio <Name> [-- fields]` — the first step of the domain-first workflow.
///
/// `cli_fields` are the trailing `-- name:Type` arguments, already parsed and type-checked.
/// They are persisted to puerto.toml here, which is what makes the later layered commands
/// (`application`, `repository`, `presentation`) field-aware: they all read their fields back
/// from the manifest.
#[cfg(test)]
pub fn run_generate_domain(
    name: &str,
    base: &Path,
    cli_fields: &[Field],
) -> Result<(), Box<dyn std::error::Error>> {
    run_generate_domain_with(
        name,
        base,
        cli_fields,
        &crate::generators::scaffold::EntityShape::default(),
    )
}

/// [`run_generate_domain`] with `--unico`: written to the block for the layers that follow.
pub fn run_generate_domain_with(
    name: &str,
    base: &Path,
    cli_fields: &[Field],
    shape: &crate::generators::scaffold::EntityShape,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let pascal = to_pascal_case(name);

    crate::validation::validate_entity_name(&pascal)?;
    if config.project.has_auth() {
        crate::validation::validate_auth_entity_name(&pascal)?;
    }

    if config.entity.iter().any(|e| e.name == pascal) {
        return Err(format!(
            "{pascal} ya está en puerto.toml. Usa `puerto generar caso-de-uso` para añadirle un caso \
             de uso."
        )
        .into());
    }

    crate::validation::validate_entity_table(&pascal, &config.project)?;
    let planned = shape.planned(&pascal, &config, base)?;
    let snake = planned.place(&pascal);

    // Refused above when its block exists: a new entity, with the five CRUD use cases.
    let crud = CrudWrites::among(&snake, &[]);
    let fields = shape.mark_private(&pascal, cli_fields.to_vec(), &[])?;
    if !config.project.has_auth() && fields.iter().any(|f| f.private) {
        return Err("--privado necesita un proyecto con auth (`puerto nuevo --auth oidc`)".into());
    }
    let shared_vos = config.value_object.clone();

    crate::validation::validate_unique_field_names(&fields)?;
    if config.project.db {
        for c in fields.iter().flat_map(crate::generators::types::columns) {
            crate::validation::validate_sql_field_name(&c.name)?;
        }
    }

    let vo_conflicts = crate::validation::validate_vo_coherence(&fields, &shared_vos);
    if !vo_conflicts.is_empty() {
        return Err(vo_conflicts.join("\n  ").into());
    }
    crate::validation::validate_references_before_writing(&pascal, &fields, &planned, base)?;
    crate::generators::scaffold::check_shape(&pascal, &fields, shape, crud)?;

    write_domain_files(&pascal, &snake, base, &fields, &shared_vos)?;
    let has_vo = fields.iter().any(is_value_object);
    let has_local_vo = fields
        .iter()
        .any(|f| is_value_object(f) && !is_shared_vo(f, &shared_vos));

    let use_cases = crud.use_cases(&snake);
    crate::puerto_toml::add_entity(base, &pascal, use_cases, config.project.db, fields.clone())?;
    crate::generators::scaffold::record_shape(
        base,
        &pascal,
        config.project.db,
        &fields,
        shape,
        crud,
    )?;

    let dir = layout::source_dir(&snake, Layer::Domain);
    if has_local_vo {
        println!("✓ {dir}/: modelo, errores, objetos valor, puerto del repositorio, Madre{pascal}");
    } else if has_vo {
        println!(
            "✓ {dir}/: modelo, errores (objetos valor compartidos), puerto del repositorio, Madre{pascal}"
        );
    } else {
        println!("✓ {dir}/: modelo, errores, puerto del repositorio, Madre{pascal}");
    }
    if !shared_vos.is_empty() {
        println!(
            "✓ {}/: objetos valor compartidos y sus errores",
            layout::NUCLEO_DIR
        );
    }
    println!("✓ puerto.toml: {pascal} registrada");
    println!();
    println!("  Siguiente: puerto generar aplicacion {pascal}");
    Ok(())
}
