use crate::generators::layout::{self, Layer};
use std::path::Path;

use crate::generators::conflict::{OverwritePolicy, guard_entity_overwrite};
use crate::generators::{
    application::write_application_files,
    domain::write_domain_files,
    infrastructure::write_repository_files,
    migration::run_create_table_migration,
    naming::{CrudWrites, crud_use_case, crud_verb, pascal_to_snake, to_pascal_case},
    presentation::write_presentation_files,
    web::write_web_files,
};
use crate::puerto_toml::{Field, PuertoConfig, ValueObjectDefinition};

/// Low-level scaffold: the four crates of the entity's context (ADR-0023), its web slice, its
/// `[[entidad]]` block and the regenerated wiring. The CRUD use cases its block says (46.2), the five
/// when it has none yet.
pub fn run(
    name: &str,
    base: &Path,
    db: bool,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
) -> Result<(), Box<dyn std::error::Error>> {
    write_entity(name, base, db, fields, shared_vos)?;

    let pascal = to_pascal_case(name);
    let config = crate::puerto_toml::read(base)?;
    let web = config.project.web;
    let place = config.place(&pascal);
    let repo_name = if db {
        format!("Repositorio{pascal}Postgres")
    } else {
        format!("Repositorio{pascal}EnMemoria")
    };
    let crud = CrudWrites::of(base, &pascal);
    let dir = |layer| match place.module() {
        // Its files, in crates that are of more entities (ADR-0043).
        Some(_) => format!("{}/", layout::source_dir(&place, layer)),
        None => format!("{}/", layout::crate_dir(&place, layer)),
    };
    let width = dir(Layer::Infrastructure).len();
    for (layer, wrote) in [
        (
            Layer::Domain,
            format!("modelo, errores, puerto del repositorio, Madre{pascal}"),
        ),
        (Layer::Application, verbs(crud)),
        (Layer::Infrastructure, repo_name),
        (Layer::Rest, "rutas, dto, errores".to_string()),
    ] {
        println!("✓ {:<width$} {wrote}", dir(layer));
    }
    if web {
        let screens = if crud.create || crud.update {
            "lista, detalle y formulario"
        } else {
            "lista y detalle"
        };
        println!("✓ {:<width$} pantallas de {screens}", "web/");
    }
    Ok(())
}

/// The CRUD use cases of an entity, as the commands name them: `crear, obtener, listar`.
pub(crate) fn verbs(crud: CrudWrites) -> String {
    let verbs: Vec<&str> = crud.actions().into_iter().map(crud_verb).collect();
    verbs.join(", ")
}

/// The end of a scaffold's output, after its migration line (36.6).
fn say_done(base: &Path, entity: Option<&crate::puerto_toml::Entity>) {
    println!("✓ Hecho. Sin cablear nada a mano.");
    if let Some(entity) = entity {
        let access = crate::generators::auth::Access::of(base, &entity.name);
        for uc in &entity.use_cases {
            if let Some(note) = access.owner_note(uc, &format!("--solo-rol {uc}")) {
                println!("  {note}");
            }
        }
    }
    println!("{}", crate::generators::bootstrap::api_changed(base));
}

/// What [`run`] writes, without a word to the user: `generar campo` renders an entity in throwaway
/// copies of the project (Fase 33.3).
pub fn write_entity(
    name: &str,
    base: &Path,
    db: bool,
    fields: &[Field],
    shared_vos: &[ValueObjectDefinition],
) -> Result<(), Box<dyn std::error::Error>> {
    let pascal = to_pascal_case(name);
    let config = crate::puerto_toml::read(base)?;
    let web = config.project.web;
    let snake = config.place(&pascal);

    write_domain_files(&pascal, &snake, base, fields, shared_vos)?;
    write_application_files(&pascal, &snake, base, fields, shared_vos)?;
    write_repository_files(&pascal, &snake, base, db, fields, shared_vos)?;
    write_presentation_files(&pascal, &snake, base, fields)?;
    if web {
        write_web_files(&pascal, base, fields)?;
    }

    let mut use_cases = CrudWrites::of(base, &pascal).use_cases(&snake);
    // 27.18: an owned entity also lists its caller's rows.
    if fields.iter().any(|f| f.owner) {
        use_cases.push(crate::generators::naming::mine_use_case(&snake));
    }
    crate::puerto_toml::add_entity(base, &pascal, use_cases, db, fields.to_vec())?;
    crate::patchers::routes_rs::patch_routes_from_manifest(base, &pascal, &snake)?;
    crate::generators::bootstrap::regenerate_bootstrap(base)?;
    Ok(())
}

/// `--publico` and `--rol` of `puerto generar scaffold` in an auth project (ADR-0021 § 4): the
/// CRUD use cases whose routes take no `BearerAuth`, and the roles a route requires.
#[derive(Debug, Default, Clone)]
pub struct ScaffoldAccess {
    pub public: Vec<String>,
    pub roles: std::collections::BTreeMap<String, Vec<String>>,
    /// `--solo-rol` (28.2): the use cases of an owned entity only their roles reach.
    pub role_only: Vec<String>,
}

impl ScaffoldAccess {
    /// `--publico list_products,get_product` and `--rol create_product=admin,…` as the CLI got them.
    pub fn from_args(public: &[String], roles: &[String]) -> Result<Self, String> {
        let mut access = Self {
            public: public.to_vec(),
            ..Default::default()
        };
        for arg in roles {
            let (use_case, role) = arg.split_once('=').ok_or_else(|| {
                format!(
                    "--rol inválido '{arg}'. El formato es <caso_de_uso>=<rol>, p. ej. \
                     borrar_producto=admin"
                )
            })?;
            let roles = access.roles.entry(use_case.to_string()).or_default();
            if !roles.iter().any(|r| r == role) {
                roles.push(role.to_string());
            }
        }
        Ok(access)
    }

    /// `--solo-rol actualizar_entrada,…` (28.2) as the CLI got it.
    pub fn with_role_only(mut self, role_only: &[String]) -> Self {
        self.role_only = role_only.iter().map(|uc| uc.trim().to_string()).collect();
        self
    }

    fn is_empty(&self) -> bool {
        self.public.is_empty() && self.roles.is_empty() && self.role_only.is_empty()
    }
}

/// What a scaffold says about the entity beyond its field list: its uniques over several fields
/// (`--unico a,b`, repeatable), the order of its list (`--orden=-a,b`) and its private fields
/// (`--privado a,b`, auth projects). A re-scaffold without one keeps what the block says.
#[derive(Default)]
pub struct EntityShape {
    pub uniques: Vec<Vec<String>>,
    pub order: Vec<String>,
    pub private: Vec<String>,
    /// `--por-defecto estado=Pendiente` (27.17): `(field, value)`.
    pub defaults: Vec<(String, String)>,
    /// `--generado codigo` (27.17).
    pub generated: Vec<String>,
    /// `--propietario comprador_id` (27.18).
    pub owner: Option<String>,
    /// `--ejemplo cantidad=3` (28.3): `(field, value)`.
    pub examples: Vec<(String, String)>,
    /// `--textos 'estado.AlaVenta=A la venta'` (28.4), as the CLI got them.
    pub texts: Vec<String>,
    /// `--sin actualizar,borrar` (46.2), as the CLI got it: the verb or the whole use case.
    pub left_out: Vec<String>,
    /// `--contexto pedido` (Fase 51).
    pub context: Option<String>,
}

impl EntityShape {
    /// `--unico jugador_id,partido_id` (one group each), `--orden` and `--privado` as the CLI got
    /// them.
    pub fn from_args(uniques: &[String], order: &[String], private: &[String]) -> Self {
        let trimmed = |args: &[String]| args.iter().map(|a| a.trim().to_string()).collect();
        Self {
            uniques: uniques
                .iter()
                .map(|group| group.split(',').map(|f| f.trim().to_string()).collect())
                .collect(),
            order: trimmed(order),
            private: trimmed(private),
            ..Default::default()
        }
    }

    /// `--propietario <field>` (27.18).
    pub fn with_owner(mut self, owner: Option<String>) -> Self {
        self.owner = owner
            .map(|o| o.trim().to_string())
            .filter(|o| !o.is_empty());
        self
    }

    /// `--ejemplo <field>=<value>,…` (28.3) as the CLI got it.
    pub fn with_examples(mut self, examples: &[String]) -> Self {
        self.examples = examples
            .iter()
            .map(|arg| match arg.split_once('=') {
                Some((field, value)) => (field.trim().to_string(), value.trim().to_string()),
                None => (arg.trim().to_string(), String::new()),
            })
            .collect();
        self
    }

    /// `--textos '<field>.<Variant>=<text>'` (28.4), repeatable, as the CLI got them.
    pub fn with_texts(mut self, texts: &[String]) -> Self {
        self.texts = texts.to_vec();
        self
    }

    /// `--sin <use cases>` (46.2) as the CLI got it.
    pub fn with_left_out(mut self, left_out: &[String]) -> Self {
        self.left_out = left_out.iter().map(|uc| uc.trim().to_string()).collect();
        self
    }

    /// `--contexto <context>` (Fase 51).
    pub fn with_context(mut self, context: Option<String>) -> Self {
        self.context = context.map(|c| c.trim().to_string());
        self
    }

    /// `config` with the entity `pascal` in its block, new or not, in the context it asks for: what
    /// its code and its references are checked against before anything is written.
    pub(crate) fn planned(
        &self,
        pascal: &str,
        config: &PuertoConfig,
        base: &Path,
    ) -> Result<PuertoConfig, String> {
        let mut planned = config.clone();
        if !planned.entity.iter().any(|e| e.name == pascal) {
            planned.entity.push(crate::puerto_toml::Entity {
                name: pascal.to_string(),
                context: self.own_context(pascal),
                ..Default::default()
            });
        }
        if let Some(asked) = &self.context {
            let is_new = !config.entity.iter().any(|e| e.name == pascal);
            crate::validation::validate_context(pascal, asked, &config.project)?;
            crate::validation::validate_context_on_disk(
                &planned.place(pascal),
                asked,
                is_new,
                base,
            )?;
        }
        Ok(planned)
    }

    /// What the block says: nothing for the context named after the entity.
    fn own_context(&self, pascal: &str) -> Option<String> {
        self.context
            .clone()
            .filter(|context| *context != pascal_to_snake(pascal))
    }

    /// The CRUD use cases to scaffold: those `block` says, or the five, without `--sin`'s. One the
    /// entity already has is refused: its files may hold hand-written code.
    fn crud(
        &self,
        pascal: &str,
        block: Option<&crate::puerto_toml::Entity>,
    ) -> Result<CrudWrites, String> {
        let snake = pascal_to_snake(pascal);
        let declared = block.map(|e| e.use_cases.as_slice()).unwrap_or_default();
        let mut crud = CrudWrites::among(&snake, declared);
        for name in &self.left_out {
            let Some(action) = ["create", "get", "list", "update", "delete"]
                .into_iter()
                .find(|a| name == crud_verb(a) || *name == crud_use_case(a, &snake))
            else {
                return Err(format!(
                    "--sin: '{name}' no es uno de los casos de uso que se pueden quitar: crear, \
                     actualizar y borrar"
                ));
            };
            let has = match action {
                "create" => &mut crud.create,
                "update" => &mut crud.update,
                "delete" => &mut crud.delete,
                _ => {
                    return Err(format!(
                        "--sin: '{name}' se genera siempre: de obtener y listar cuelgan la lista, \
                         el detalle y las referencias. Se pueden quitar crear, actualizar y borrar"
                    ));
                }
            };
            *has = false;
            let uc = crud_use_case(action, &snake);
            if declared.contains(&uc) {
                return Err(format!(
                    "--sin: {pascal} ya tiene {uc}, y Puerto no borra ficheros que has podido \
                     cambiar. Si lo acabas de generar, `puerto deshacer` y repite el scaffold con \
                     --sin; si no, quítalo a mano: sus ficheros, su ruta y su entrada en \
                     `casos_de_uso`, y después `puerto generar bootstrap`"
                ));
            }
        }
        Ok(crud)
    }

    /// [`Self::texts`] as `(field, variant, text)`; a malformed one is refused.
    fn parsed_texts(&self) -> Result<Vec<(String, String, String)>, String> {
        self.texts
            .iter()
            .map(|arg| {
                arg.split_once('=')
                    .and_then(|(key, text)| {
                        let (field, variant) = key.split_once('.')?;
                        Some((field.trim().into(), variant.trim().into(), text.into()))
                    })
                    .ok_or_else(|| {
                        format!(
                            "--textos inválido '{arg}': el formato es campo.Variante=texto, p. ej. \
                             'estado.AlaVenta=A la venta'"
                        )
                    })
            })
            .collect()
    }

    /// `--por-defecto <field>=<value>,…` and `--generado <field>,…` (27.17) as the CLI got them.
    pub fn with_server_set(mut self, defaults: &[String], generated: &[String]) -> Self {
        self.defaults = defaults
            .iter()
            .map(|arg| match arg.split_once('=') {
                Some((field, value)) => (field.trim().to_string(), value.trim().to_string()),
                None => (arg.trim().to_string(), String::new()),
            })
            .collect();
        self.generated = generated.iter().map(|g| g.trim().to_string()).collect();
        self
    }

    /// The fields `--por-defecto` and `--generado` name.
    pub(crate) fn server_set_names(&self) -> Vec<&str> {
        let defaults = self.defaults.iter().map(|(name, _)| name);
        defaults
            .chain(&self.generated)
            .map(String::as_str)
            .collect()
    }

    /// `fields` with `--por-defecto` and `--generado` on the ones they name, the rest as they are
    /// (50.3): `generar campo` adds to what the entity has, a scaffold says it all again.
    pub(crate) fn add_server_set(
        &self,
        pascal: &str,
        mut fields: Vec<Field>,
    ) -> Result<Vec<Field>, String> {
        fn named<'a>(
            fields: &'a mut [Field],
            pascal: &str,
            name: &str,
        ) -> Result<&'a mut Field, String> {
            fields
                .iter_mut()
                .find(|f| f.name == name)
                .ok_or_else(|| format!("'{name}' no es un campo de {pascal}"))
        }
        for (name, value) in &self.defaults {
            named(&mut fields, pascal, name)?.default = Some(value.clone());
        }
        for name in &self.generated {
            named(&mut fields, pascal, name)?.generated = true;
        }
        for field in &fields {
            crate::validation::validate_server_set(field)?;
        }
        Ok(fields)
    }

    fn is_empty(&self) -> bool {
        self.uniques.is_empty()
            && self.order.is_empty()
            && self.owner.is_none()
            && self.left_out.is_empty()
            && self.context.is_none()
    }

    /// `fields` with `--privado` applied: the named ones private. Without `--privado`, a field keeps
    /// what the block (`declared`) said of it — a re-scaffold that passes its fields again. A name
    /// that is no field is refused, before anything is written.
    pub(crate) fn mark_private(
        &self,
        pascal: &str,
        fields: Vec<Field>,
        declared: &[Field],
    ) -> Result<Vec<Field>, String> {
        let named = |flag: &str, names: Vec<&String>| -> Result<(), String> {
            match names
                .into_iter()
                .find(|name| !fields.iter().any(|f| &f.name == *name))
            {
                Some(unknown) => Err(format!(
                    "{pascal}: {flag}: '{unknown}' no es un campo de {pascal}"
                )),
                None => Ok(()),
            }
        };
        named("privado", self.private.iter().collect())?;
        named(
            "por-defecto",
            self.defaults.iter().map(|(f, _)| f).collect(),
        )?;
        named("generado", self.generated.iter().collect())?;
        named("propietario", self.owner.iter().collect())?;
        named("ejemplo", self.examples.iter().map(|(f, _)| f).collect())?;
        let texts = self.parsed_texts().map_err(|e| format!("{pascal}: {e}"))?;
        named("textos", texts.iter().map(|(f, _, _)| f).collect())?;
        let before = |f: &Field| declared.iter().find(|d| d.name == f.name);
        // 27.17: without the flags, a field keeps what the block said of it.
        let server_set = self.defaults.is_empty() && self.generated.is_empty();
        let marked: Vec<Field> = fields
            .into_iter()
            .map(|f| Field {
                private: if self.private.is_empty() {
                    f.private || before(&f).is_some_and(|d| d.private)
                } else {
                    self.private.contains(&f.name)
                },
                default: if server_set {
                    f.default
                        .clone()
                        .or_else(|| before(&f).and_then(|d| d.default.clone()))
                } else {
                    self.defaults
                        .iter()
                        .find(|(name, _)| *name == f.name)
                        .map(|(_, value)| value.clone())
                },
                generated: if server_set {
                    f.generated || before(&f).is_some_and(|d| d.generated)
                } else {
                    self.generated.contains(&f.name)
                },
                // 27.18: without `--propietario`, the block's owner stays.
                owner: match &self.owner {
                    Some(owner) => *owner == f.name,
                    None => f.owner || before(&f).is_some_and(|d| d.owner),
                },
                // 28.4: `--textos` adds to (or changes) what the field, or else the block, says.
                texts: {
                    let mut kept = f
                        .texts
                        .clone()
                        .or_else(|| before(&f).and_then(|d| d.texts.clone()));
                    for (_, variant, text) in texts.iter().filter(|(name, _, _)| *name == f.name) {
                        kept.get_or_insert_with(Default::default)
                            .insert(variant.clone(), text.clone());
                    }
                    kept
                },
                // 28.3: without `--ejemplo`, a field keeps the block's.
                own_example: match self.examples.iter().find(|(name, _)| *name == f.name) {
                    Some((_, value)) => Some(value.clone()),
                    None => f
                        .own_example
                        .clone()
                        .or_else(|| before(&f).and_then(|d| d.own_example.clone())),
                },
                ..f
            })
            .map(|f| Field {
                example: f.example.clone().or_else(|| f.own_example.clone()),
                ..f
            })
            .collect();
        let errors: Vec<String> = marked
            .iter()
            .filter_map(|f| crate::validation::validate_server_set(f).err())
            .collect();
        if !errors.is_empty() {
            return Err(format!("{pascal}: {}", errors.join("\n  ")));
        }
        Ok(marked)
    }
}

/// `shape` checked against the entity's fields, before anything is written. Both callers
/// (`scaffold`, `generar dominio`) write a CRUD entity.
pub(crate) fn check_shape(
    pascal: &str,
    fields: &[Field],
    shape: &EntityShape,
    crud: CrudWrites,
) -> Result<(), Box<dyn std::error::Error>> {
    let errors = crate::validation::validate_entity_shape(&crate::puerto_toml::Entity {
        name: pascal.to_string(),
        use_cases: crud.use_cases(&pascal_to_snake(pascal)),
        fields: fields.to_vec(),
        uniques: shape.uniques.clone(),
        order: shape.order.clone(),
        ..Default::default()
    });
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("{pascal}: {}", errors.join("\n  ")).into())
    }
}

/// Writes a checked `shape` to the entity's `[[entidad]]` block (creating the block) before any
/// file is rendered: the generators read it back from there.
pub(crate) fn record_shape(
    base: &Path,
    pascal: &str,
    db: bool,
    fields: &[Field],
    shape: &EntityShape,
    crud: CrudWrites,
) -> Result<(), Box<dyn std::error::Error>> {
    if shape.is_empty() {
        return Ok(());
    }
    let mut config = crate::puerto_toml::read(base)?;
    match config.entity.iter_mut().find(|e| e.name == pascal) {
        // What is not given stays as the block says.
        Some(entity) => {
            if !shape.uniques.is_empty() {
                entity.uniques = shape.uniques.clone();
            }
            if !shape.order.is_empty() {
                entity.order = shape.order.clone();
            }
            if shape.owner.is_some() {
                entity.owner = shape.owner.clone();
            }
            if shape.context.is_some() {
                entity.context = shape.own_context(pascal);
            }
        }
        None => config.entity.push(crate::puerto_toml::Entity {
            name: pascal.to_string(),
            use_cases: crud.use_cases(&pascal_to_snake(pascal)),
            db,
            fields: fields.to_vec(),
            uniques: shape.uniques.clone(),
            order: shape.order.clone(),
            owner: shape.owner.clone(),
            context: shape.own_context(pascal),
            ..Default::default()
        }),
    }
    crate::puerto_toml::write(base, &config)
}

/// Checks `access` against the entity's CRUD use cases and writes it to its `[[entidad]]` block,
/// before any file is rendered: the generators read it back from there. A re-scaffold without
/// flags keeps what the block says.
fn record_access(
    base: &Path,
    pascal: &str,
    db: bool,
    fields: &[Field],
    access: &ScaffoldAccess,
    writes: CrudWrites,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = crate::puerto_toml::read(base)?;
    if !config.project.has_auth() {
        if !access.is_empty() {
            return Err(
                "--publico, --rol y --solo-rol necesitan un proyecto con auth (`puerto nuevo \
                 --auth oidc`)"
                    .into(),
            );
        }
        return Ok(());
    }
    let snake = pascal_to_snake(pascal);
    let crud = writes.use_cases(&snake);
    let block = config.entity.iter().find(|e| e.name == pascal);
    // What the flags say of the CRUD use cases, next to what the block says of the rest (its
    // transitions'), which a scaffold does not write.
    let kept = |uc: &String| !crud.contains(uc);
    let mut roles = access.roles.clone();
    let mut role_only = access.role_only.clone();
    if let Some(block) = block {
        for (uc, r) in block.roles.iter().filter(|(uc, _)| kept(uc)) {
            roles.entry(uc.clone()).or_insert_with(|| r.clone());
        }
        role_only.extend(block.role_only.iter().filter(|uc| kept(uc)).cloned());
    }
    let checked = crate::puerto_toml::Entity {
        name: pascal.to_string(),
        use_cases: block.map_or_else(|| crud.clone(), |b| b.use_cases.clone()),
        public: access.public.clone(),
        roles,
        role_only,
        owner: fields.iter().find(|f| f.owner).map(|f| f.name.clone()),
        transitions: block.map(|b| b.transitions.clone()).unwrap_or_default(),
        internal: block.map(|b| b.internal.clone()).unwrap_or_default(),
        ..Default::default()
    };
    // A re-scaffold: the routes are rewritten as the block already says.
    if block.is_some() && access.is_empty() {
        return Ok(());
    }
    let errors = crate::validation::validate_entity_access(&checked);
    if !errors.is_empty() {
        return Err(format!("{pascal}: {}", errors.join("\n  ")).into());
    }
    match config.entity.iter_mut().find(|e| e.name == pascal) {
        Some(entity) => {
            entity.public = checked.public;
            entity.roles = checked.roles;
            entity.role_only = checked.role_only;
        }
        None => config.entity.push(crate::puerto_toml::Entity {
            db,
            fields: fields.to_vec(),
            use_cases: crud,
            transitions: vec![],
            internal: vec![],
            owner: None,
            ..checked
        }),
    }
    crate::puerto_toml::write(base, &config)
}

/// `puerto generar scaffold <Name>` without `--publico` / `--rol`.
/// Reads `project.db` from `puerto.toml`, always generates full CRUD.
/// `cli_fields` are fields passed from the CLI (e.g. `title:String price:i64`).
///
/// Refuses to overwrite an already-generated entity unless `--forzar`; see `conflict.rs`.
#[cfg(test)]
pub fn run_scaffold(
    name: &str,
    base: &Path,
    cli_fields: &[Field],
    overwrite: OverwritePolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    run_scaffold_with_access(
        name,
        base,
        cli_fields,
        overwrite,
        &ScaffoldAccess::default(),
    )
}

/// [`run_scaffold`] with `--publico` / `--rol`. In an auth project every CRUD route takes
/// `BearerAuth` except the `public` ones; outside one, `access` must be empty.
#[cfg(test)]
pub fn run_scaffold_with_access(
    name: &str,
    base: &Path,
    cli_fields: &[Field],
    overwrite: OverwritePolicy,
    access: &ScaffoldAccess,
) -> Result<(), Box<dyn std::error::Error>> {
    run_scaffold_with_options(
        name,
        base,
        cli_fields,
        overwrite,
        access,
        &EntityShape::default(),
    )
}

/// [`run_scaffold_with_access`] with `--unico`.
pub fn run_scaffold_with_options(
    name: &str,
    base: &Path,
    cli_fields: &[Field],
    overwrite: OverwritePolicy,
    access: &ScaffoldAccess,
    shape: &EntityShape,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let db = config.project.db;
    let shared_vos = config.value_object.clone();
    let pascal = to_pascal_case(name);
    let block = config.entity.iter().find(|e| e.name == pascal);
    let crud = shape.crud(&pascal, block)?;
    let declared = block.map(|e| e.fields.clone()).unwrap_or_default();
    let fields = if !cli_fields.is_empty() {
        cli_fields.to_vec()
    } else {
        declared.clone()
    };
    let fields = shape.mark_private(&pascal, fields, &declared)?;
    let example_errors: Vec<String> = fields
        .iter()
        .filter_map(|f| crate::validation::validate_own_example(f, &shared_vos).err())
        .chain(
            fields
                .iter()
                .filter(|f| f.texts.is_some() || crate::generators::types::is_file(f))
                .filter_map(|f| crate::validation::validate_field(f).err()),
        )
        .collect();
    if !example_errors.is_empty() {
        return Err(format!("{pascal}: {}", example_errors.join("\n  ")).into());
    }
    if !config.project.has_auth() && fields.iter().any(|f| f.private) {
        return Err(
            "--privado necesita un proyecto con auth (`puerto nuevo --auth oidc`): sin sesión, \
             nadie vería nunca el campo"
                .into(),
        );
    }

    // Checked before the first byte is written — a half-overwritten project is worse than a
    // refused command.
    crate::validation::validate_entity_name(&pascal)?;
    if config.project.has_auth() {
        crate::validation::validate_auth_entity_name(&pascal)?;
    }
    if !config.entity.iter().any(|e| e.name == pascal) {
        crate::validation::validate_entity_table(&pascal, &config.project)?;
    }
    crate::validation::validate_unique_field_names(&fields)?;
    if db {
        for c in fields.iter().flat_map(crate::generators::types::columns) {
            crate::validation::validate_sql_field_name(&c.name)?;
        }
    }
    let vo_conflicts = crate::validation::validate_vo_coherence(&fields, &shared_vos);
    if !vo_conflicts.is_empty() {
        return Err(vo_conflicts.join("\n  ").into());
    }
    let planned = shape.planned(&pascal, &config, base)?;
    crate::validation::validate_references_before_writing(&pascal, &fields, &planned, base)?;
    guard_entity_overwrite(
        base,
        &planned.place(&pascal),
        db,
        config.project.web,
        overwrite,
    )?;
    // Checked before the access is written: a refused shape leaves nothing behind.
    check_shape(&pascal, &fields, shape, crud)?;
    if let Some(owner) = fields.iter().find(|f| f.owner) {
        let public = if access.is_empty() {
            config
                .entity
                .iter()
                .find(|e| e.name == pascal)
                .map(|e| e.public.clone())
                .unwrap_or_default()
        } else {
            access.public.clone()
        };
        crate::validation::validate_owner(
            &pascal_to_snake(&pascal),
            owner,
            config.project.has_auth(),
            &public,
        )?;
    }
    record_access(base, &pascal, db, &fields, access, crud)?;
    record_shape(base, &pascal, db, &fields, shape, crud)?;

    run(name, base, db, &fields, &shared_vos)?;
    let entity = crate::puerto_toml::read(base)?
        .entity
        .into_iter()
        .find(|e| e.name == pascal);
    if db {
        let snake = pascal_to_snake(&pascal);
        let groups = entity
            .as_ref()
            .map(|e| e.uniques.clone())
            .unwrap_or_default();
        let migration_sql =
            crate::generators::infrastructure::create_table_sql_with(&snake, &fields, &groups);
        run_create_table_migration(&snake, base, &migration_sql)?;
    }
    say_done(base, entity.as_ref());
    Ok(())
}

/// CLI entry point for `puerto generar objeto-valor <Name> <type>`.
///
/// Validated here, at the command that writes it: an invalid declaration used to land in
/// puerto.toml and only surface later, in `puerto validar` or as uncompilable generated code.
/// `example` (27.15, `--ejemplo`): the value its fields' tests use, checked against `inner_type`.
pub fn run_value_object(
    name: &str,
    inner_type: &str,
    example: Option<&str>,
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    // A class with a rule (27.16) stands for its primitive: `Email email`.
    let class = crate::puerto_toml::VO_CLASSES
        .iter()
        .find(|(class, _)| *class == inner_type);
    let inner_type = &class.map_or_else(
        || crate::puerto_toml::expand_type(inner_type),
        |(_, ty)| ty.to_string(),
    );
    crate::validation::validate_vo_name(name)?;
    crate::validation::validate_shared_vo_inner_type(inner_type)?;
    if let Some(example) = example {
        crate::validation::validate_vo_example(inner_type, example)?;
    }

    let config = crate::puerto_toml::read(base)?;
    if config.value_object.iter().any(|vo| vo.name == name) {
        return Err(format!(
            "el objeto valor compartido '{name}' ya está declarado en puerto.toml"
        )
        .into());
    }
    crate::puerto_toml::add_value_object(base, name, inner_type)?;
    if example.is_some() || class.is_some() {
        let mut config = crate::puerto_toml::read(base)?;
        if let Some(vo) = config.value_object.iter_mut().find(|vo| vo.name == name) {
            vo.example = example.map(str::to_string);
            vo.class = class.map(|(class, _)| class.to_string());
        }
        crate::puerto_toml::write(base, &config)?;
    }
    println!("✓ Objeto valor compartido '{name}' añadido a puerto.toml");
    Ok(())
}

/// CLI entry point for `puerto generar objeto-valor <Name> -- campo:Tipo …` (Fase 31): a composite
/// value object, one column per field. Validated here, like [`run_value_object`].
pub fn run_composite_value_object(
    name: &str,
    raw_fields: &[String],
    example: Option<&str>,
    base: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    crate::validation::validate_vo_name(name)?;
    let fields: Vec<crate::puerto_toml::Field> = raw_fields
        .iter()
        .map(|arg| crate::puerto_toml::parse_field_arg(arg))
        .collect::<Result<_, _>>()?;
    let vo = crate::puerto_toml::ValueObjectDefinition {
        name: name.to_string(),
        example: example.map(str::to_string),
        fields,
        ..Default::default()
    };
    let errors = crate::validation::validate_composite_vo(&vo);
    if !errors.is_empty() {
        return Err(errors.join("\n  ").into());
    }

    let mut config = crate::puerto_toml::read(base)?;
    if config.value_object.iter().any(|v| v.name == name) {
        return Err(format!(
            "el objeto valor compartido '{name}' ya está declarado en puerto.toml"
        )
        .into());
    }
    config.value_object.push(vo);
    crate::puerto_toml::write(base, &config)?;
    println!("✓ Objeto valor compuesto '{name}' añadido a puerto.toml");
    Ok(())
}
