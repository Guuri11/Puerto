//! `puerto generar campo <Entidad> -- <campo:Tipo> …` (Fase 33.3): new fields on an entity that
//! already has code, without losing what the user wrote in its files.
//!
//! The entity is generated twice, in throwaway copies of the project: as `puerto.toml` describes it
//! and with the new fields. Every file that differs between the two is merged into the project's
//! (three-way, like git): the field lands, the user's edits stay, and a field that lands on a line
//! the user changed leaves conflict markers. A `--db` project also gets an `ALTER TABLE` migration.
//! Any entity with Puerto's code has them, whatever CRUD use cases it kept (52.2).
//!
//! `--generado` and `--por-defecto` (50.3) mark fields the same way, new or not: what the server
//! sets leaves the requests, and the table stays as it is.
//!
//! `puerto generar bloqueo-optimista <Entidad>` (50.2) brings an entity written before 0.37 up to
//! date the same way.

use std::fs;
use std::path::{Path, PathBuf};

use crate::generators::domain::has_optimistic_lock;
use crate::generators::infrastructure::{foreign_key_name, join_table_sql, sql_ddl_col};
use crate::generators::layout::{self, Layer, Place};
use crate::generators::naming::{
    crud_use_case, pascal_to_snake, pluralize, snake_to_kebab, to_pascal_case,
};
use crate::generators::scaffold::EntityShape;
use crate::generators::types::{
    columns, example_of, is_composite_vo, is_enum_vo, is_reference, is_vec_reference,
};
use crate::puerto_toml::{Entity, Field, PuertoConfig, ValueObjectDefinition};
use crate::tree::{NOT_COPIED, copy_project};

/// Never merged: the migrations, which this command writes itself.
const NOT_MERGED: &str = "migraciones";

pub fn run_add_fields(
    name: &str,
    base: &Path,
    new_fields: &[Field],
    server_set: &EntityShape,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let pascal = to_pascal_case(name);
    let snake = config.place(&pascal);
    let entity = entity_with_code(&config, base, &pascal, "generar campo")?;
    let marked = server_set.server_set_names();
    if new_fields.is_empty() && marked.is_empty() {
        return Err(format!(
            "faltan los campos, tras --: puerto generar campo {pascal} -- stock:i64"
        )
        .into());
    }
    let db = config.project.db;
    check_new_fields(new_fields, db)?;

    // An entity without fields has the default `nombre`: it stays.
    let mut fields = crate::generators::all_fields(&entity.fields);
    fields.extend(new_fields.iter().cloned());
    let fields = server_set.add_server_set(&pascal, fields)?;
    // What `scaffold` checks, on the whole list: a new field that repeats one, a reserved word…
    crate::validation::validate_unique_field_names(&fields)?;
    if db {
        for c in fields.iter().flat_map(columns) {
            crate::validation::validate_sql_field_name(&c.name)?;
        }
    }
    let vo_conflicts = crate::validation::validate_vo_coherence(&fields, &config.value_object);
    if !vo_conflicts.is_empty() {
        return Err(vo_conflicts.join("\n  ").into());
    }
    crate::validation::validate_references_before_writing(&pascal, &fields, &config, base)?;
    let changed = Entity {
        fields: fields.clone(),
        ..entity.clone()
    };
    let shape_errors = crate::validation::validate_entity_shape(&changed);
    if !shape_errors.is_empty() {
        return Err(shape_errors.join("\n  ").into());
    }

    let before = rendered(base, entity, db, &entity.fields, &config.value_object)?;
    let after = rendered(base, entity, db, &fields, &config.value_object)?;
    let merged = merge_into(base, before.path(), after.path(), |rel| {
        belongs_to(entity, base, rel)
    })?;

    let names: Vec<&str> = new_fields.iter().map(|f| f.name.as_str()).collect();
    if !names.is_empty() {
        println!("✓ puerto.toml: {pascal} gana {}", names.join(", "));
    }
    for f in fields.iter().filter(|f| marked.contains(&f.name.as_str())) {
        println!("✓ puerto.toml: {}", who_sets(f));
    }
    println!(
        "✓ {} fichero(s) puestos al día, sin tocar lo que habías escrito",
        merged.updated
    );
    merged.say_kept_both();
    // Before the repository, its CREATE TABLE is still to be written, with every field (47.4).
    if db
        && !names.is_empty()
        && base
            .join(layout::infra_file(&snake, "repositorio"))
            .exists()
    {
        // As `puerto.toml` reads them: a composite with its parts, a shared VO with its example.
        let added: Vec<Field> = crate::puerto_toml::read(after.path())?
            .entity
            .into_iter()
            .find(|e| e.name == pascal)
            .map(|e| e.fields)
            .unwrap_or_default()
            .into_iter()
            .filter(|f| names.contains(&f.name.as_str()))
            .collect();
        let migration = format!("anadir_{}_a_{}", names.join("_y_"), pluralize(&snake));
        crate::generators::migration::run_migration(
            &migration,
            base,
            Some(&add_columns_sql(&snake, &added)),
        )?;
        let initial = initial_values(&added);
        if !initial.is_empty() {
            println!(
                "  Las filas que ya existen reciben {}: cámbialo en la migración antes de aplicarla \
                 si no es lo que quieres.",
                initial.join(", ")
            );
        }
    }
    if crate::generators::consistency::is_wired(base, &snake) {
        println!("{}", crate::generators::bootstrap::api_changed(base));
    }

    merged.into_result("el campo")
}

/// `puerto generar bloqueo-optimista <Entidad>` (50.2, ADR-0042): what every new entity has — a
/// save over a row that changed since it was read is a `Conflicto` — merged into one written
/// before. No migration: `leido_en` is not a column.
pub fn run_optimistic_lock(name: &str, base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let pascal = to_pascal_case(name);
    let snake = config.place(&pascal);
    let entity = entity_with_code(&config, base, &pascal, "generar bloqueo-optimista")?;
    if has_optimistic_lock(base, &snake) {
        println!("{pascal} ya lo tiene: su modelo.rs lleva `leido_en`");
        return Ok(());
    }
    let db = config.project.db;
    let before = rendered(base, entity, db, &entity.fields, &config.value_object)?;
    // Without the old model, the generators write a new entity's.
    let copy = tempfile::tempdir()?;
    copy_project(base, copy.path())?;
    fs::remove_file(copy.path().join(layout::domain_file(&snake, "modelo")))?;
    let after = rendered(
        copy.path(),
        entity,
        db,
        &entity.fields,
        &config.value_object,
    )?;
    let merged = merge_into(base, before.path(), after.path(), |rel| {
        belongs_to(entity, base, rel)
    })?;

    println!(
        "✓ {pascal}: {} fichero(s) puestos al día, sin tocar lo que habías escrito",
        merged.updated
    );
    merged.say_kept_both();
    println!(
        "  Guardar una entidad que otro cambió desde que se leyó es ahora un `Conflicto` (409). Un \
         caso de uso tuyo que guarde dos veces la misma tiene que volver a leerla."
    );
    if db {
        println!("  La consulta de `guardar` cambió: task sqlx:prepare");
    }
    let answers_500 = responses_without_conflict(base, &snake);
    if !answers_500.is_empty() {
        println!(
            "  Un conflicto saldría como un 500 en estas respuestas: {}. Añádeles su variante \
             `Conflicto` (`#[oai(status = 409)]`) y su línea `StatusCode::CONFLICT` en `from_status`.",
            answers_500.join(", ")
        );
    }
    if crate::generators::consistency::is_wired(base, &snake) {
        println!("{}", crate::generators::bootstrap::api_changed(base));
    }

    merged.into_result("lo nuevo")
}

/// The response enums of the entity's routes (one with a `from_status`, written by hand or by a
/// Puerto before 0.35) that turn a `409` into a `500`. Not the ones that never save over a row.
pub(crate) fn responses_without_conflict(base: &Path, snake: &Place) -> Vec<String> {
    const NEVER_CONFLICT: [&str; 4] = [
        "RespuestaCrear",
        "RespuestaObtener",
        "RespuestaListar",
        "RespuestaDescargar",
    ];
    let dir = layout::source_dir(snake, Layer::Rest);
    let mut files: Vec<_> = fs::read_dir(base.join(&dir))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".rs"))
        .collect();
    files.sort();
    let mut found = Vec::new();
    for file in files {
        let source = fs::read_to_string(base.join(&dir).join(&file)).unwrap_or_default();
        for block in source.split("impl ").skip(1) {
            let block = block.split("\n}\n").next().unwrap_or_default();
            let name = block.split([' ', '{', '<']).next().unwrap_or_default();
            if block.contains("fn from_status(")
                && !block.contains("StatusCode::CONFLICT")
                && !NEVER_CONFLICT.iter().any(|read| name.starts_with(read))
            {
                found.push(format!("{name} ({dir}/{file})"));
            }
        }
    }
    found
}

/// The entity `pascal`, which `command` can merge into: declared, and with the model Puerto writes. Not
/// the Saludo demo, whose code is another.
fn entity_with_code<'a>(
    config: &'a PuertoConfig,
    base: &Path,
    pascal: &str,
    command: &str,
) -> Result<&'a Entity, String> {
    let snake = config.place(pascal);
    let Some(entity) = config.entity.iter().find(|e| e.name == pascal) else {
        return Err(format!(
            "{pascal} no está en puerto.toml; una entidad nueva se crea con `puerto generar \
             scaffold {pascal} -- …`"
        ));
    };
    let modelo = layout::domain_file(&snake, "modelo");
    let source = fs::read_to_string(base.join(&modelo)).unwrap_or_default();
    if !source.contains(&format!("pub struct Props{pascal} ")) {
        return Err(format!(
            "{modelo} no tiene `Props{pascal}`: `{command}` cambia una entidad que escribió \
             `puerto generar scaffold`"
        ));
    }
    Ok(entity)
}

/// Who gives `field` its value, once the server does (27.17, 50.3).
fn who_sets(field: &Field) -> String {
    let name = &field.name;
    match (&field.default, field.generated) {
        (Some(value), true) => format!(
            "`{name}` empieza en {value} y solo lo cambian los métodos de la entidad: ni crear ni \
             actualizar lo piden"
        ),
        (Some(value), false) => format!("crear pone `{name}` en {value}; actualizar sí lo pide"),
        _ => format!("`{name}` lo inventa el servidor: ni crear ni actualizar lo piden"),
    }
}

/// A unique field would take the same value in every existing row; a required reference has no
/// id to give them.
fn check_new_fields(fields: &[Field], db: bool) -> Result<(), String> {
    for f in fields {
        if f.unique {
            return Err(format!(
                "{}: un campo único (`!`) no se añade con `generar campo`, porque las filas que ya \
                 existen tendrían todas el mismo valor. Añádelo sin `!`, y su índice único con \
                 `puerto generar migracion`",
                f.name
            ));
        }
        let required_reference =
            is_reference(f) && !is_vec_reference(f) && !f.field_type.starts_with("Option<");
        if db && required_reference {
            return Err(format!(
                "{}: una referencia obligatoria no se puede añadir a una tabla que ya tiene filas \
                 (no hay un id que darles). Añádela opcional, con `ref:opt:`",
                f.name
            ));
        }
    }
    Ok(())
}

/// A copy of the project with the entity written from `fields`, formatted like the project's own
/// files (every command ends with `cargo fmt`, ADR-0019): what its files would be without hand edits.
///
/// The generators always write `obtener` and `listar`, and take an entity without them for a new one,
/// with the five (`CrudWrites::among`). One that lost them (52.2) is written as if it had them, so
/// that only the writes it kept count, and its block and the wiring are put back after: what it lacks
/// is in the two copies alike, and never reaches the project.
fn rendered(
    base: &Path,
    entity: &Entity,
    db: bool,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let copy = tempfile::tempdir()?;
    copy_project(base, copy.path())?;
    let reads = ["get", "list"].map(|action| crud_use_case(action, &pascal_to_snake(&entity.name)));
    let lost: Vec<String> = reads
        .into_iter()
        .filter(|uc| !entity.use_cases.contains(uc))
        .collect();
    if !lost.is_empty() {
        set_use_cases(copy.path(), entity, [&entity.use_cases[..], &lost].concat())?;
    }
    crate::generators::scaffold::write_entity(&entity.name, copy.path(), db, fields, shared_vos)?;
    if !lost.is_empty() {
        set_use_cases(copy.path(), entity, entity.use_cases.clone())?;
        crate::generators::bootstrap::regenerate_bootstrap(copy.path())?;
    }
    crate::generators::format::format_project(copy.path())
        .map_err(|e| format!("no se puede comparar sin formatear: {e}"))?;
    Ok(copy)
}

fn set_use_cases(
    base: &Path,
    entity: &Entity,
    use_cases: Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = crate::puerto_toml::read(base)?;
    for block in config.entity.iter_mut().filter(|e| e.name == entity.name) {
        block.use_cases = use_cases.clone();
    }
    crate::puerto_toml::write(base, &config)
}

/// Whether `rel`, which differs between the two copies, is for the project at `base`. Always, but for
/// the frontend of an entity without Puerto's screens (52.2): only the files of its own it still has,
/// not a link to a form it lacks in the screens of another.
fn belongs_to(entity: &Entity, base: &Path, rel: &Path) -> bool {
    if !rel.starts_with("web") || crate::generators::web::has_web_slice(entity) {
        return true;
    }
    let kebab = snake_to_kebab(&pascal_to_snake(&entity.name));
    let its_own = rel.starts_with(format!("web/src/contextos/{kebab}"))
        || rel == Path::new(&format!("web/src/pruebas/{kebab}.ts"));
    rel.starts_with(layout::WEB_GENERATED_DIR) || (its_own && base.join(rel).exists())
}

#[derive(Debug, Default)]
struct Merged {
    updated: usize,
    conflicts: Vec<PathBuf>,
    /// Where the user and the generator added lines at the same place: both are there.
    kept_both: Vec<PathBuf>,
}

impl Merged {
    fn say_kept_both(&self) {
        if self.kept_both.is_empty() {
            return;
        }
        println!("  Lo tuyo y lo nuevo caían en el mismo sitio, y están los dos. Míralos:");
        for path in &self.kept_both {
            println!("    {}", path.display());
        }
    }

    /// An error that names the files with conflict markers; `what`: what landed on them.
    fn into_result(self, what: &str) -> Result<(), Box<dyn std::error::Error>> {
        if self.conflicts.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = self
            .conflicts
            .iter()
            .map(|p| format!("  {}", p.display()))
            .collect();
        Err(format!(
            "{} fichero(s) con conflictos: {what} cae sobre líneas que cambiaste a mano. Busca \
             `<<<<<<<` en cada uno, quédate con lo que quieras de los dos lados y compila:\n{}",
            self.conflicts.len(),
            list.join("\n")
        )
        .into())
    }
}

/// Every file `after` changed with respect to `before`, merged into `base`: written as is where
/// `base` still has what `before` has, merged three-way where it was edited. A file the user
/// deleted stays deleted, and one `wanted` rejects is left alone.
fn merge_into(
    base: &Path,
    before: &Path,
    after: &Path,
    wanted: impl Fn(&Path) -> bool,
) -> Result<Merged, Box<dyn std::error::Error>> {
    let mut merged = Merged::default();
    for rel in files_under(after, Path::new(""))? {
        if !wanted(&rel) {
            continue;
        }
        let theirs = fs::read(after.join(&rel))?;
        let ancestor = fs::read(before.join(&rel)).ok();
        if ancestor.as_deref() == Some(theirs.as_slice()) {
            continue;
        }
        let ours = fs::read(base.join(&rel)).ok();
        let content = match (ours, ancestor) {
            (Some(ours), _) if ours == theirs => continue,
            // Deleted by hand: it stays deleted.
            (None, Some(_)) => continue,
            (None, None) => theirs,
            (Some(ours), Some(ancestor)) if ours == ancestor => theirs,
            // Edited by hand, or a file of the user's where the new one goes: three-way.
            (Some(ours), ancestor) => {
                let text = |bytes: Vec<u8>| String::from_utf8(bytes).ok();
                let (Some(ancestor), Some(ours), Some(new)) =
                    (text(ancestor.unwrap_or_default()), text(ours), text(theirs))
                else {
                    merged.conflicts.push(rel);
                    continue;
                };
                match diffy::merge(&ancestor, &ours, &new) {
                    Ok(clean) => clean.into_bytes(),
                    Err(with_markers) => {
                        let (content, conflicts) = keep_both_additions(&with_markers);
                        if conflicts {
                            merged.conflicts.push(rel.clone());
                        } else {
                            merged.kept_both.push(rel.clone());
                        }
                        content.into_bytes()
                    }
                }
            }
        };
        let path = base.join(&rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
        merged.updated += 1;
    }
    Ok(merged)
}

/// A merge with conflict markers, without those of a conflict where neither side changed a line: the
/// two only added theirs at the same place — an error variant, a test —, and both stay, the user's
/// first (52.2, ADR-0030). Also whether some conflict is left.
fn keep_both_additions(with_markers: &str) -> (String, bool) {
    let (mut out, mut conflicts) = (String::new(), false);
    let mut rest = with_markers;
    while let Some((before, ours, original, theirs, after)) = next_conflict(rest) {
        out.push_str(before);
        if original.is_empty() {
            out.push_str(ours);
            out.push_str(theirs);
        } else {
            conflicts = true;
            out.push_str(&rest[before.len()..rest.len() - after.len()]);
        }
        rest = after;
    }
    out.push_str(rest);
    // One it could not read is a conflict too.
    (out, conflicts || rest.contains("<<<<<<< ours"))
}

/// The first conflict of a diffy merge: what goes before, its three sides, and what goes after.
fn next_conflict(text: &str) -> Option<(&str, &str, &str, &str, &str)> {
    let (before, rest) = split_at_line(text, "<<<<<<< ours")?;
    let (ours, rest) = split_at_line(rest, "||||||| original")?;
    let (original, rest) = split_at_line(rest, "=======")?;
    let (theirs, after) = split_at_line(rest, ">>>>>>> theirs")?;
    Some((before, ours, original, theirs, after))
}

/// `text` around its first line that is `line`.
fn split_at_line<'a>(text: &'a str, line: &str) -> Option<(&'a str, &'a str)> {
    let mut start = 0;
    for current in text.split_inclusive('\n') {
        let end = start + current.len();
        if current.trim_end_matches('\n') == line {
            return Some((&text[..start], &text[end..]));
        }
        start = end;
    }
    None
}

/// The files under `root/rel`, relative to `root`, outside [`NOT_COPIED`] and [`NOT_MERGED`].
fn files_under(root: &Path, rel: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = vec![];
    for entry in fs::read_dir(root.join(rel))? {
        let entry = entry?;
        let path = rel.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            let name = entry.file_name();
            if name == NOT_MERGED || NOT_COPIED.iter().any(|d| name == *d) {
                continue;
            }
            files.extend(files_under(root, &path)?);
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

/// The migration that adds `fields` to the entity's table. A required column gets a `DEFAULT` for
/// the rows that already exist, dropped right after: a fresh `CREATE TABLE` has none.
pub fn add_columns_sql(snake: &str, fields: &[Field]) -> String {
    let table = pluralize(snake);
    let initial = initial_values(fields);
    let mut sql = String::new();
    if !initial.is_empty() {
        sql.push_str(&format!(
            "-- Las filas que ya existen reciben: {}.\n-- Si no es lo que quieres, cámbialo aquí \
             antes de aplicarla: después, cada fila conserva su valor.\n\n",
            initial.join(", ")
        ));
    }
    for field in fields {
        if is_vec_reference(field) {
            // A set: the existing rows start with none.
            sql.push_str(join_table_sql(snake, field).trim_start());
            continue;
        }
        for column in columns(field) {
            let ddl = sql_ddl_col(&column.name, &column.field_type);
            let ddl = ddl.trim_start();
            match (initial_value(field, &column), field.references.as_deref()) {
                (_, Some(target)) => {
                    // Only an optional reference gets here (`check_new_fields`).
                    sql.push_str(&format!(
                        "ALTER TABLE {table} ADD COLUMN {ddl} CONSTRAINT {} REFERENCES {} (id);\n\
                         CREATE INDEX {table}_{name}_idx ON {table} ({name});\n",
                        foreign_key_name(&table, &column.name),
                        pluralize(&pascal_to_snake(target)),
                        name = column.name,
                    ));
                }
                (Some(value), None) => sql.push_str(&format!(
                    "ALTER TABLE {table} ADD COLUMN {ddl} DEFAULT {value};\n\
                     ALTER TABLE {table} ALTER COLUMN {} DROP DEFAULT;\n",
                    column.name
                )),
                (None, None) => sql.push_str(&format!("ALTER TABLE {table} ADD COLUMN {ddl};\n")),
            }
        }
    }
    sql
}

/// `columna = valor` for each required column `fields` add.
fn initial_values(fields: &[Field]) -> Vec<String> {
    fields
        .iter()
        .filter(|f| !is_vec_reference(f) && !is_reference(f))
        .flat_map(|f| {
            columns(f)
                .into_iter()
                .filter_map(move |c| initial_value(f, &c).map(|v| format!("{} = {v}", c.name)))
        })
        .collect()
}

/// What the rows that already exist get in `column` of `field` (decided with Sergio, 2026-11-26): a
/// zero of its type. `None` for a nullable column, and for an array or `JSONB` one, whose `'{}'`
/// default is already in its type (as in a `CREATE TABLE`). A value object whose `new` rejects the
/// zero — the row could no longer be read — gets the valid value its tests use instead.
fn initial_value(field: &Field, column: &Field) -> Option<String> {
    let ty = column.field_type.as_str();
    if ty.starts_with("Option<") || ty.starts_with("Vec<") || ty.starts_with("HashMap<") {
        return None;
    }
    let quoted = |text: &str| format!("'{}'", text.replace('\'', "''"));
    // 50.3: what `crear` gives a new row.
    if let Some(value) = &field.default {
        return Some(if ty == "String" {
            quoted(value)
        } else {
            value.clone()
        });
    }
    if is_enum_vo(field) {
        return field
            .enum_variants
            .as_ref()
            .and_then(|variants| variants.first())
            .map(|first| quoted(first));
    }
    // A composite rejects an empty required part; a plain value object, an empty string.
    let validated = is_composite_vo(field) || field.value_object.is_some();
    match ty {
        "String" if validated => Some(quoted(example_of(field).unwrap_or("example"))),
        "String" => Some(quoted("")),
        "i64" | "f64" => Some(
            example_of(field)
                .filter(|_| field.value_object.is_some())
                .unwrap_or("0")
                .to_string(),
        ),
        "bool" => Some("FALSE".to_string()),
        "Uuid" => Some(quoted("00000000-0000-0000-0000-000000000000")),
        "DateTime<Utc>" => Some("NOW()".to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::naming::write_file;
    use crate::puerto_toml::parse_field_arg;

    fn field(arg: &str) -> Field {
        parse_field_arg(arg).unwrap()
    }

    #[test]
    fn should_give_existing_rows_a_zero_and_drop_the_default_for_a_required_column() {
        // Act
        let sql = add_columns_sql("producto", &[field("stock:i64")]);

        // Assert
        assert!(
            sql.contains("ALTER TABLE productos ADD COLUMN stock BIGINT NOT NULL DEFAULT 0;"),
            "{sql}"
        );
        assert!(
            sql.contains("ALTER TABLE productos ALTER COLUMN stock DROP DEFAULT;"),
            "{sql}"
        );
        assert!(
            sql.starts_with("-- Las filas que ya existen reciben: stock = 0.\n"),
            "{sql}"
        );
    }

    #[test]
    fn should_add_an_optional_column_as_null_without_a_default() {
        // Act
        let sql = add_columns_sql("producto", &[field("nota:opt:String")]);

        // Assert
        assert_eq!(sql, "ALTER TABLE productos ADD COLUMN nota TEXT;\n");
    }

    #[test]
    fn should_give_each_type_its_zero() {
        for (arg, value) in [
            ("nombre:String", "''"),
            ("precio:f64", "0"),
            ("activo:bool", "FALSE"),
            ("externo:Uuid", "'00000000-0000-0000-0000-000000000000'"),
            ("visto:DateTime", "NOW()"),
        ] {
            // Act
            let f = field(arg);
            let sql = add_columns_sql("producto", std::slice::from_ref(&f));

            // Assert
            assert!(
                sql.contains(&format!(
                    "{} DEFAULT {value};",
                    sql_ddl_col(&f.name, &f.field_type).trim_start()
                )),
                "{arg}: {sql}"
            );
        }
    }

    #[test]
    fn should_give_a_value_object_a_value_its_new_accepts() {
        // An empty string would make every existing row unreadable: `Nombre::new("")` rejects it.
        for (arg, value) in [
            ("titulo:Titulo:String", "'example'"),
            ("estado:Estado:enum:Borrador/Publicado", "'Borrador'"),
            ("contacto:Contacto:email", "'ana@ejemplo.es'"),
            ("precio:Precio:dinero", "0"),
        ] {
            // Act
            let sql = add_columns_sql("producto", &[field(arg)]);

            // Assert
            assert!(sql.contains(&format!("DEFAULT {value};")), "{arg}: {sql}");
        }
    }

    #[test]
    fn should_keep_the_array_default_of_its_type() {
        // Act
        let sql = add_columns_sql("producto", &[field("etiquetas:vec:String")]);

        // Assert
        assert_eq!(
            sql,
            "ALTER TABLE productos ADD COLUMN etiquetas TEXT[] NOT NULL DEFAULT '{}';\n"
        );
    }

    #[test]
    fn should_add_an_optional_reference_with_its_foreign_key_and_index() {
        // Act
        let sql = add_columns_sql("pedido", &[field("revisor_id:ref:opt:Cliente")]);

        // Assert
        assert!(
            sql.contains(
                "ALTER TABLE pedidos ADD COLUMN revisor_id UUID CONSTRAINT pedidos_revisor_id_fkey \
                 REFERENCES clientes (id);"
            ),
            "{sql}"
        );
        assert!(
            sql.contains("CREATE INDEX pedidos_revisor_id_idx ON pedidos (revisor_id);"),
            "{sql}"
        );
    }

    #[test]
    fn should_add_a_set_as_its_join_table() {
        // Act
        let sql = add_columns_sql("pedido", &[field("etiquetas:vec:ref:Etiqueta")]);

        // Assert
        assert!(sql.starts_with("CREATE TABLE pedidos_etiquetas ("), "{sql}");
        assert!(!sql.contains("ALTER TABLE"), "{sql}");
    }

    #[test]
    fn should_refuse_a_unique_field_and_a_required_reference_with_a_database() {
        // Act / Assert
        assert!(
            check_new_fields(&[field("sku:String!")], false)
                .unwrap_err()
                .contains("único")
        );
        assert!(
            check_new_fields(&[field("cliente_id:ref:Cliente")], true)
                .unwrap_err()
                .contains("ref:opt:")
        );
        assert!(check_new_fields(&[field("cliente_id:ref:Cliente")], false).is_ok());
        assert!(check_new_fields(&[field("cliente_id:ref:opt:Cliente")], true).is_ok());
    }

    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, content) in files {
            write_file(&dir.path().join(path), content).unwrap();
        }
        dir
    }

    #[test]
    fn should_write_the_new_file_where_nothing_was_changed_by_hand() {
        // Arrange
        let before = tree(&[("a.rs", "uno\ndos\n")]);
        let after = tree(&[("a.rs", "uno\ndos\ntres\n"), ("nuevo.rs", "x\n")]);
        let project = tree(&[("a.rs", "uno\ndos\n")]);

        // Act
        let merged = merge_into(project.path(), before.path(), after.path(), |_| true).unwrap();

        // Assert
        assert_eq!(merged.updated, 2);
        assert!(merged.conflicts.is_empty());
        assert_eq!(
            fs::read_to_string(project.path().join("a.rs")).unwrap(),
            "uno\ndos\ntres\n"
        );
        assert_eq!(
            fs::read_to_string(project.path().join("nuevo.rs")).unwrap(),
            "x\n"
        );
    }

    #[test]
    fn should_keep_a_hand_edit_away_from_the_new_lines() {
        // Arrange
        let before = tree(&[("a.rs", "uno\ndos\ntres\ncuatro\ncinco\n")]);
        let after = tree(&[("a.rs", "uno\ndos\ntres\ncuatro\ncinco\nseis\n")]);
        let project = tree(&[("a.rs", "UNO a mano\ndos\ntres\ncuatro\ncinco\n")]);

        // Act
        let merged = merge_into(project.path(), before.path(), after.path(), |_| true).unwrap();

        // Assert
        assert!(merged.conflicts.is_empty());
        assert_eq!(
            fs::read_to_string(project.path().join("a.rs")).unwrap(),
            "UNO a mano\ndos\ntres\ncuatro\ncinco\nseis\n"
        );
    }

    #[test]
    fn should_leave_conflict_markers_where_the_new_lines_meet_a_hand_edit() {
        // Arrange
        let before = tree(&[("a.rs", "uno\ndos\n")]);
        let after = tree(&[("a.rs", "uno\ndos generado\n")]);
        let project = tree(&[("a.rs", "uno\ndos a mano\n")]);

        // Act
        let merged = merge_into(project.path(), before.path(), after.path(), |_| true).unwrap();

        // Assert
        assert_eq!(merged.conflicts, [PathBuf::from("a.rs")]);
        let content = fs::read_to_string(project.path().join("a.rs")).unwrap();
        assert!(content.contains("<<<<<<<"), "{content}");
        assert!(
            content.contains("dos a mano") && content.contains("dos generado"),
            "{content}"
        );
    }

    /// 52.2: an error variant of the user's where the field's goes, and a line they had changed.
    #[test]
    fn should_keep_both_where_the_two_only_add_and_mark_only_a_changed_line() {
        // Arrange
        let before = tree(&[
            ("errores.rs", "enum {\n    Uno,\n}\n"),
            ("dto.rs", "a\n}\n\n\nb\n"),
        ]);
        let after = tree(&[
            ("errores.rs", "enum {\n    Uno,\n    Campo,\n}\n"),
            ("dto.rs", "a\ncampo\n}\n\n\nb campo\n"),
        ]);
        let project = tree(&[
            ("errores.rs", "enum {\n    Uno,\n    Mio,\n}\n"),
            ("dto.rs", "a\nmio\n}\n\n\nb mio\n"),
        ]);

        // Act
        let merged = merge_into(project.path(), before.path(), after.path(), |_| true).unwrap();

        // Assert
        let read = |file: &str| fs::read_to_string(project.path().join(file)).unwrap();
        assert_eq!(
            read("errores.rs"),
            "enum {\n    Uno,\n    Mio,\n    Campo,\n}\n"
        );
        assert_eq!(
            read("dto.rs"),
            "a\nmio\ncampo\n}\n\n\n<<<<<<< ours\nb mio\n||||||| original\nb\n=======\nb campo\n\
             >>>>>>> theirs\n"
        );
        assert_eq!(merged.kept_both, [PathBuf::from("errores.rs")]);
        assert_eq!(merged.conflicts, [PathBuf::from("dto.rs")]);
    }

    #[test]
    fn should_not_bring_back_a_file_deleted_by_hand() {
        // Arrange
        let before = tree(&[("a.rs", "uno\n")]);
        let after = tree(&[("a.rs", "uno\ndos\n")]);
        let project = tree(&[("otro.rs", "x\n")]);

        // Act
        merge_into(project.path(), before.path(), after.path(), |_| true).unwrap();

        // Assert
        assert!(!project.path().join("a.rs").exists());
    }

    #[cfg(unix)]
    #[test]
    fn should_copy_neither_links_nor_the_devenv_state() {
        // Arrange
        let project = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        write_file(&project.path().join("src/lib.rs"), "").unwrap();
        write_file(&project.path().join(".devenv/state/x"), "").unwrap();
        write_file(&project.path().join(".direnv/x"), "").unwrap();
        write_file(&elsewhere.path().join("f"), "").unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), project.path().join("dir")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path().join("f"), project.path().join("f")).unwrap();
        let copy = tempfile::tempdir().unwrap();

        // Act
        copy_project(project.path(), copy.path()).unwrap();

        // Assert
        assert!(copy.path().join("src/lib.rs").exists());
        for skipped in [".devenv", ".direnv", "dir", "f"] {
            assert!(!copy.path().join(skipped).exists(), "{skipped}");
        }
    }

    #[test]
    fn should_say_which_path_it_could_not_copy() {
        // Act
        let err = copy_project(Path::new("/no/existe"), Path::new("/tampoco"))
            .unwrap_err()
            .to_string();

        // Assert
        assert!(err.starts_with("no se puede copiar /no/existe: "), "{err}");
    }
}
