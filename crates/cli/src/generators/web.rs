//! The frontend slice of an entity (`web/`, Phase 9 — ADR-0013, ADR-0025).
//!
//! `scaffold` writes it next to the Rust layers in a `[proyecto] web = true` project; `generate web`
//! writes it alone. The files under `generado/` are regenerated from puerto.toml with
//! `bootstrap.rs`, never patched. The screens work on the API's own types (ADR-0025).

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::generators::auth::Access;
use crate::generators::conflict::{OverwritePolicy, guard_files_overwrite};
use crate::generators::effective_fields;
use crate::generators::layout::Place;
use crate::generators::naming::{
    CrudWrites, GeneratedFile, capitalize, crud_use_case, pascal_to_snake, pluralize,
    snake_to_camel, snake_to_kebab, snake_to_words, to_pascal_case, write_file, write_generated,
};
use crate::generators::render::{RenderError, render};
use crate::generators::types::{WebFieldCtx, web_field_ctx};
use crate::puerto_toml::{Entity, Field, PuertoConfig};

/// Every frontend file `scaffold` writes for one entity, relative to the project root — what the
/// overwrite guard checks. `api/cliente.ts` and `pruebas/api-falsa.ts` (and its test) are not:
/// they are written once, with the first entity, and never overwritten.
pub fn web_entity_files(snake: &str) -> Vec<PathBuf> {
    let k = snake_to_kebab(snake);
    [
        format!("web/src/contextos/{k}/mensajes.ts"),
        format!("web/src/contextos/{k}/vistas/lista-{k}.tsx"),
        format!("web/src/contextos/{k}/vistas/detalle-{k}.tsx"),
        format!("web/src/contextos/{k}/vistas/formulario-{k}.tsx"),
        format!("web/src/contextos/{k}/contenedores/lista-{k}.tsx"),
        format!("web/src/contextos/{k}/contenedores/lista-{k}.test.tsx"),
        format!("web/src/contextos/{k}/contenedores/detalle-{k}.tsx"),
        format!("web/src/contextos/{k}/contenedores/detalle-{k}.test.tsx"),
        format!("web/src/contextos/{k}/contenedores/formulario-{k}.tsx"),
        format!("web/src/contextos/{k}/contenedores/formulario-{k}.test.tsx"),
        format!("web/src/pruebas/{k}.ts"),
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

/// `contenedores/detalle-<entity>.tsx`, relative to the project root.
pub fn detail_container(snake: &str) -> PathBuf {
    let k = snake_to_kebab(snake);
    PathBuf::from(format!(
        "web/src/contextos/{k}/contenedores/detalle-{k}.tsx"
    ))
}

/// The frontend files `generado/rutas.tsx` imports for one entity: without them
/// `bun run typecheck` fails, the way a missing module fails `cargo build` (see `consistency.rs`).
pub fn web_required_files(entity: &Entity) -> Vec<PathBuf> {
    let snake = pascal_to_snake(&entity.name);
    let k = snake_to_kebab(&snake);
    let mut screens = vec!["lista", "detalle"];
    if has_form(CrudWrites::among(&snake, &entity.use_cases)) {
        screens.push("formulario");
    }
    screens
        .into_iter()
        .map(|screen| {
            PathBuf::from(format!(
                "web/src/contextos/{k}/contenedores/{screen}-{k}.tsx"
            ))
        })
        .collect()
}

/// The form creates, edits or both; without either write (46.2) there is none.
fn has_form(crud: CrudWrites) -> bool {
    crud.create || crud.update
}

const CLIENT_FILE: &str = "web/src/api/cliente.ts";

/// Written with the first entity, never overwritten: both import `api/esquema.d.ts`, which exists
/// only after `task web:sync`, and a fresh project's `bun run typecheck` must pass.
const ONCE_FILES: [(&str, &str); 3] = [
    (CLIENT_FILE, "web/client.tera"),
    ("web/src/pruebas/api-falsa.ts", "web/fake_api.tera"),
    (
        "web/src/pruebas/api-falsa.test.ts",
        "web/fake_api_test.tera",
    ),
];

/// Written with the first `fichero` field (Fase 38), never overwritten: what every entity's files
/// share — the fields of the detail, the upload's options and the tests' recording client.
const FILE_ONCE_FILES: [(&str, &str); 5] = [
    (
        "web/src/compartido/ui/fichero.tsx",
        "web/ficheros/fichero.tsx",
    ),
    (
        "web/src/compartido/ui/fichero.test.tsx",
        "web/ficheros/fichero.test.tsx",
    ),
    ("web/src/api/ficheros.ts", "web/ficheros/ficheros.ts"),
    (
        "web/src/api/ficheros.test.ts",
        "web/ficheros/ficheros.test.ts",
    ),
    (
        "web/src/pruebas/api-que-apunta.ts",
        "web/ficheros/api-que-apunta.ts",
    ),
];

pub(crate) const KEYS_PAGE: &str = "web/src/claves/pagina-claves.tsx";

/// Fase 53: the personal keys of whoever has a session. The user's once written; `rutas.tsx` imports
/// the page.
const KEYS_ONCE_FILES: [(&str, &str); 3] = [
    (KEYS_PAGE, "web/claves/pagina-claves.tsx"),
    (
        "web/src/claves/pagina-claves.test.tsx",
        "web/claves/pagina-claves.test.tsx",
    ),
    ("web/src/pruebas/api-claves.ts", "web/claves/api-claves.ts"),
];

/// Written with the first entity of a project with events (Fase 41), never overwritten: the one
/// live connection of the app, the hook the screens reload with and the notices with a message.
const EN_VIVO_ONCE_FILES: [(&str, &str); 6] = [
    ("web/src/api/en-vivo.ts", "web/en_vivo/en-vivo.ts"),
    ("web/src/api/en-vivo.test.ts", "web/en_vivo/en-vivo.test.ts"),
    (
        "web/src/compartido/en-vivo.ts",
        "web/en_vivo/use-en-vivo.ts",
    ),
    (
        "web/src/compartido/en-vivo.test.tsx",
        "web/en_vivo/use-en-vivo.test.tsx",
    ),
    ("web/src/compartido/ui/avisos.tsx", "web/en_vivo/avisos.tsx"),
    (
        "web/src/compartido/ui/avisos.test.tsx",
        "web/en_vivo/avisos.test.tsx",
    ),
];

/// Whether `entity` gets a frontend slice: a list and a detail, with what each CRUD write it has adds
/// to them (46.2). The Saludo demo and custom-only entities have none.
pub fn has_web_slice(entity: &Entity) -> bool {
    web_slice_refusal(entity).is_none()
}

// ── Templates ─────────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct WebEntityCtx {
    pascal: String,
    snake: String,
    kebab: String,
    camel: String,
    /// snake_case plural: REST paths (`/order_items`) and routes.
    plural: String,
    plural_camel: String,
    /// The local variable holding one entity (`orderItem`) and a list of them (`orderItems`).
    ident: String,
    plural_ident: String,
    /// `Linea pedido` / `Lineas pedido` / `linea pedido` / `lineas pedido`: the screens' texts
    /// use them without an article, since the entity's gender is unknown (ADR-0024, Fase 22).
    label: String,
    label_plural: String,
    words: String,
    words_plural: String,
}

/// TypeScript's reserved words, and the names the templates already give their own locals: an
/// entity named after one cannot use its camelCase name as a variable (`const case = …`).
const TAKEN_IDENTIFIERS: &[&str] = &[
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    // locals and parameters of the generated files
    "api",
    "borrar",
    "campo",
    "codigo",
    "confirmando",
    "consulta",
    "creado",
    "cuerpo",
    "desplazamiento",
    "dueno",
    "encontrado",
    "etiqueta",
    "existente",
    "fallo",
    "fallos",
    "guardado",
    "guardados",
    "guardando",
    "guardar",
    "historial",
    "navegar",
    "objetivo",
    "opciones",
    "pantalla",
    "params",
    "peticion",
    "problema",
    "ruta",
    "select",
    "semilla",
    "sembrado",
    "titulo",
    "ubicacion",
    "usuario",
    "valor",
    "valores",
];

/// `name`, unless it is taken; then `name` + `suffix` (`case` → `caseElemento`).
fn identifier(name: &str, suffix: &str) -> String {
    if TAKEN_IDENTIFIERS.contains(&name) {
        format!("{name}{suffix}")
    } else {
        name.to_string()
    }
}

fn web_entity_ctx(pascal: &str) -> WebEntityCtx {
    let snake = pascal_to_snake(pascal);
    let plural = pluralize(&snake);
    let ident = identifier(&snake_to_camel(&snake), "Elemento");
    let plural_camel = snake_to_camel(&plural);
    // An uncountable noun (`series`) has no plural to tell the list from one of its items.
    let plural_ident = if plural_camel == ident {
        format!("{plural_camel}Lista")
    } else {
        identifier(&plural_camel, "Lista")
    };
    WebEntityCtx {
        pascal: pascal.to_string(),
        kebab: snake_to_kebab(&snake),
        camel: snake_to_camel(&snake),
        ident,
        plural_ident,
        plural_camel,
        label: capitalize(&snake_to_words(&snake)),
        label_plural: capitalize(&snake_to_words(&plural)),
        words: snake_to_words(&snake),
        words_plural: snake_to_words(&plural),
        plural,
        snake,
    }
}

/// What the screens of an auth project check (`PLAN.md` § 16.5): the roles that hide an action, and
/// whether deleting is protected (the use case may still answer `403`). Empty outside auth.
#[derive(Serialize)]
struct WebAccessCtx {
    auth: bool,
    /// What the creator needs to see what they created, and its list (27.8).
    get_roles: Vec<String>,
    list_roles: Vec<String>,
    /// Who cannot see what they created may still see its list: its roles do not hold all of
    /// `get_roles` (with them, seeing the list means seeing the detail).
    list_reachable: bool,
    create_roles: Vec<String>,
    update_roles: Vec<String>,
    delete_roles: Vec<String>,
    delete_protected: bool,
    /// What shows Editar and Borrar (`puede("admin") && puede("…")`; `""` for everyone): with an
    /// owner (27.18), `propio` or those roles.
    update_guard: String,
    delete_guard: String,
    /// The owner reaches it (27.18), unless it is `solo_rol` (28.2).
    update_owner: bool,
    delete_owner: bool,
}

/// The condition that shows an action of `use_case` — its roles and, when its use case lets the
/// owner through (27.18, 28.2), its owner.
fn guard(access: &Access, use_case: &str) -> String {
    let roles = access.roles(use_case);
    let roles_guard = roles
        .iter()
        .map(|r| format!("puede(\"{r}\")"))
        .collect::<Vec<_>>()
        .join(" && ");
    match (access.checks_owner(use_case), roles.len()) {
        (false, _) => roles_guard,
        (true, 0) => "propio".to_string(),
        (true, 1) => format!("(propio || {roles_guard})"),
        (true, _) => format!("(propio || ({roles_guard}))"),
    }
}

/// Without a write (46.2), its fields are those of nobody asking for a role.
fn web_access_ctx(access: &Access, snake: &str, crud: CrudWrites) -> WebAccessCtx {
    let uc = |action: &str| crud_use_case(action, snake);
    let roles_of = |has: bool, action: &str| {
        if has {
            access.roles(&uc(action))
        } else {
            vec![]
        }
    };
    let guard_of = |has: bool, action: &str| {
        if has {
            guard(access, &uc(action))
        } else {
            String::new()
        }
    };
    // 27.18: who creates a row owns it, so they always see its detail (unless `solo_rol`).
    let get_roles = if !crud.create || access.checks_owner(&uc("get")) {
        vec![]
    } else {
        access.roles(&uc("get"))
    };
    WebAccessCtx {
        auth: access.is_auth(),
        update_guard: guard_of(crud.update, "update"),
        delete_guard: guard_of(crud.delete, "delete"),
        update_owner: crud.update && access.checks_owner(&uc("update")),
        delete_owner: crud.delete && access.checks_owner(&uc("delete")),
        get_roles: get_roles.clone(),
        // 36.2: an owned list is everyone's (their rows), so only a `solo_rol` one asks for its role.
        list_roles: access.route_roles(&uc("list")),
        list_reachable: !get_roles
            .iter()
            .all(|role| access.route_roles(&uc("list")).contains(role)),
        create_roles: roles_of(crud.create, "create"),
        update_roles: roles_of(crud.update, "update"),
        delete_roles: roles_of(crud.delete, "delete"),
        delete_protected: crud.delete && access.is_protected(&uc("delete")),
    }
}

/// An entity this one references, as its form loads it (ADR-0022): once, whatever the number of
/// references to it.
#[derive(Serialize)]
struct WebTargetCtx {
    #[serde(flatten)]
    entity: WebEntityCtx,
    /// What an option shows: the target's first required `String` field (camelCase), else `id`;
    /// a user's `email` (Fase 30).
    label: String,
    /// The label read off `{ident}` (`cliente.nombre`): a user's, `usuario.email ?? usuario.id`.
    label_of: String,
    /// The auth project's `Usuario` (Fase 30): no page to link to, no `GET /usuarios/{id}`.
    is_user: bool,
    /// The references to it, in field order (camelCase) — their selects share its options.
    fields: Vec<String>,
    /// How many of them are a `<select>`: a set's (Fase 32) are checkboxes.
    selects: usize,
    /// Each reference's `camel: opcionesReferencia(…),` line in the form, and whether it fits.
    option_lines: Vec<OptionLineCtx>,
    /// The form test's `findAllByRole("option", { name: … })` fits on one line.
    option_test_inline: bool,
    /// The entity itself (Fase 29): its form leaves out the row it edits, its tests seed it in the
    /// entity's own collection.
    is_self: bool,
    /// What its list container calls it loaded: its plural, but `objetivos` for the entity itself,
    /// whose plural is the page.
    load_ident: String,
    /// The list's `useCarga(…)` loading it fits on one line.
    load_inline: bool,
    /// The form's `opcionesReferencia(…).filter(` of the entity itself fits on one line.
    options_inline: bool,
    /// The form test's targets for `dueno`: one `Madre{Target}.aleatorio({ id })` per reference.
    seeds: Vec<String>,
    /// `coleccion{Target}([…seeds]),` fits on one line; else, `seed_lines` go one by one.
    seeds_inline: bool,
    seed_lines: Vec<String>,
    /// The list's `const etiquetas{Target} = etiquetasReferencia(…);` fits on one line.
    labels_inline: bool,
}

/// A reference's options in its form: `camel: opcionesReferencia(plural, (ident) => label),`.
#[derive(Serialize)]
struct OptionLineCtx {
    camel: String,
    inline: bool,
}

/// A reference as the detail screen shows it (Phase 20.6): a link named by its target's label,
/// which the detail container loads.
#[derive(Serialize)]
struct WebReferenceCtx {
    camel: String,
    /// A reference to the entity itself (Fase 29): its tests seed the target beside the row.
    is_self: bool,
    /// What a screen calls the field, and the target's list path.
    label: String,
    ref_path: String,
    required: bool,
    /// The target's name in the tests (`MadreCliente`, `coleccionCliente`), and its label as the
    /// tests read it off `objetivo`.
    target_pascal: String,
    target_label_of: String,
    /// What the detail view calls to name it: `etiquetaCliente`.
    loader: String,
    /// The detail view's `<EnlaceReferencia … />` fits on one line, and the list view's.
    link_inline: bool,
    list_link_inline: bool,
    /// The detail test's `const objetivo = Madre….aleatorio({ id: … });` fits on one line, and so
    /// does its `const api = apiFalsa([…]);`.
    target_inline: bool,
    api_inline: bool,
    /// A `vec:ref` (Fase 32): one link per id; each `<EnlaceReferencia key={id} … />` fits on one
    /// line in the detail, and in the list.
    is_set: bool,
    set_link_inline: bool,
    set_list_link_inline: bool,
}

/// The entities `fields` (of `own`) reference, in the order they are first named. `config` gives
/// their fields; without it (or without the target in it) an option shows the id.
fn web_targets(fields: &[Field], own: &str, config: Option<&PuertoConfig>) -> Vec<WebTargetCtx> {
    let mut targets: Vec<WebTargetCtx> = vec![];
    for f in fields {
        let Some(target) = f.references.as_deref() else {
            continue;
        };
        let camel = snake_to_camel(&f.name);
        // A Mother's reference is present; `??` only satisfies `Partial`. A set (Fase 32), one per
        // id it holds.
        let (head, body, tail) = if crate::generators::types::is_vec_reference(f) {
            (
                format!("...(dueno.{camel} ?? []).map((id) =>"),
                format!("Madre{target}.aleatorio({{ id }})"),
                ")",
            )
        } else {
            (
                format!("Madre{target}.aleatorio({{"),
                format!("id: dueno.{camel} ?? crypto.randomUUID()"),
                " })",
            )
        };
        let seed = format!("{head} {body}{tail}");
        let seed_line = Some(format!("      {seed},"))
            .filter(|line| fits(line))
            .unwrap_or_else(|| format!("      {head}\n        {body},\n      {},", tail.trim()));
        let option_line =
            |camel: &str, t_plural: &str, ident: &str, label_of: &str| OptionLineCtx {
                camel: camel.to_string(),
                inline: fits(&format!(
                    "            {camel}: opcionesReferencia({t_plural}, ({ident}) => {label_of}),"
                )),
            };
        if let Some(known) = targets.iter_mut().find(|t| t.entity.pascal == target) {
            known.option_lines.push(option_line(
                &camel,
                &known.entity.plural_ident,
                &known.entity.ident,
                &known.label_of,
            ));
            known.fields.push(camel);
            known.selects += usize::from(!crate::generators::types::is_vec_reference(f));
            known.seeds.push(seed);
            known.seed_lines.push(seed_line);
            continue;
        }
        let is_self = target == own;
        let is_user = target == crate::validation::USER_ENTITY
            && config.is_some_and(|c| c.project.has_auth());
        // The entity itself is not in the manifest yet while it is scaffolded.
        let target_fields = if is_self {
            Some(fields.to_vec())
        } else {
            config
                .and_then(|c| c.entity.iter().find(|e| e.name == target))
                .map(|e| e.fields.clone())
        };
        let label = target_fields
            .and_then(|fields| {
                effective_fields(&fields)
                    .into_iter()
                    .find(|t| t.field_type == "String" && !crate::generators::types::is_enum_vo(t))
            })
            .map_or_else(|| "id".to_string(), |t| snake_to_camel(&t.name));
        // A user's email is optional (an OIDC provider may not give it).
        let label = if is_user { "email".to_string() } else { label };
        let entity = web_entity_ctx(target);
        let label_of = if is_user {
            format!("{0}.{label} ?? {0}.id", entity.ident)
        } else {
            format!("{}.{label}", entity.ident)
        };
        let load_ident = if is_self {
            "objetivos".to_string()
        } else {
            entity.plural_ident.clone()
        };
        let load_inline = fits(&format!(
            "  const {load_ident} = useCarga(() => desenvolver(api.GET(\"/{}\", PRIMERA_PAGINA)), [api]);",
            entity.plural
        ));
        let labels_inline = fits(&format!(
            "  const etiquetas{} = etiquetasReferencia({load_ident}, \"{label}\");",
            entity.pascal
        ));
        let options_inline = fits(&format!(
            "            {camel}: opcionesReferencia({0}, ({1}) => {1}.{label}).filter(",
            entity.plural_ident, entity.ident
        ));
        let option_test_inline = fits(&format!(
            "    const opciones = await screen.findAllByRole(\"option\", {{ name: {label_of} }});"
        ));
        let option_lines = vec![option_line(
            &camel,
            &entity.plural_ident,
            &entity.ident,
            &label_of,
        )];
        targets.push(WebTargetCtx {
            entity,
            label,
            label_of,
            is_user,
            option_lines,
            option_test_inline,
            fields: vec![camel],
            selects: usize::from(!crate::generators::types::is_vec_reference(f)),
            is_self,
            load_ident,
            load_inline,
            options_inline,
            seeds: vec![seed],
            seeds_inline: false,
            seed_lines: vec![seed_line],
            labels_inline,
        });
    }
    for t in &mut targets {
        t.seeds_inline = fits(&format!(
            "    coleccion{}([{}]),",
            t.entity.pascal,
            t.seeds.join(", ")
        ));
    }
    targets
}

/// Each reference of `entity`, as its detail screen and its test show it.
fn web_references(
    entity: &WebEntityCtx,
    web_fields: &[WebFieldCtx],
    fields: &[Field],
    targets: &[WebTargetCtx],
) -> Vec<WebReferenceCtx> {
    fields
        .iter()
        .zip(web_fields)
        .filter_map(|(field, web)| {
            let target = targets
                .iter()
                .find(|t| Some(t.entity.pascal.as_str()) == field.references.as_deref())?;
            let loader = format!("etiqueta{}", target.entity.pascal);
            let fallback = if web.required {
                ""
            } else {
                " ?? crypto.randomUUID()"
            };
            // A user has no page (Fase 30): no `ruta`.
            let ruta = if web.ref_path.is_empty() {
                String::new()
            } else {
                format!("ruta=\"{}\" ", web.ref_path)
            };
            let is_set = crate::generators::types::is_vec_reference(field);
            Some(WebReferenceCtx {
                is_set,
                set_link_inline: fits(&format!(
                    "          <EnlaceReferencia key={{id}} {ruta}id={{id}} cargar={{{loader}}} />"
                )),
                set_list_link_inline: fits(&format!(
                    "                  <EnlaceReferencia key={{id}} {ruta}id={{id}} etiquetas={{etiquetas{}}} />",
                    target.entity.pascal
                )),
                link_inline: fits(&format!(
                    "        <EnlaceReferencia {ruta}id={{{}.{}}} cargar={{{loader}}} />",
                    entity.ident, web.camel
                )),
                list_link_inline: fits(&format!(
                    "                <EnlaceReferencia {ruta}id={{{}.{}}} etiquetas={{etiquetas{}}} />",
                    entity.ident, web.camel, target.entity.pascal
                )),
                // A self reference's row points at the target, both in the entity's own
                // collection; its `apiFalsa([…])` always fits.
                target_inline: fits(&if target.is_self || is_set {
                    format!(
                        "    const sembrado = Madre{}.aleatorio({{ {}: {} }});",
                        entity.pascal,
                        web.camel,
                        if is_set { "[objetivo.id]" } else { "objetivo.id" }
                    )
                } else {
                    format!(
                        "    const objetivo = Madre{}.aleatorio({{ id: sembrado.{}{fallback} }});",
                        target.entity.pascal, web.camel
                    )
                }),
                api_inline: target.is_self
                    || fits(&format!(
                        "    const api = apiFalsa([coleccion{}([sembrado]), coleccion{}([objetivo])]);",
                        entity.pascal, target.entity.pascal
                    )),
                camel: web.camel.clone(),
                is_self: target.is_self,
                label: web.label.clone(),
                ref_path: web.ref_path.clone(),
                required: web.required,
                target_pascal: target.entity.pascal.clone(),
                target_label_of: if target.is_user {
                    format!("objetivo.{} ?? objetivo.id", target.label)
                } else {
                    format!("objetivo.{}", target.label)
                },
                loader,
            })
        })
        .collect()
}

fn entity_template_ctx(
    base: &Path,
    pascal: &str,
    fields: &[Field],
    access: &Access,
    config: Option<&PuertoConfig>,
) -> tera::Context {
    let entity = web_entity_ctx(pascal);
    let place = config.map_or_else(|| Place::root(&entity.snake), |c| c.place(pascal));
    let eff = effective_fields(fields);
    let mut web_fields: Vec<WebFieldCtx> = eff
        .iter()
        .map(|f| with_shared_texts(&entity.snake, f, web_field_ctx(f, &entity.ident)))
        .collect();
    // A self reference (Fase 29): the Mother's row is a first one, without a parent — left out,
    // as the form sends an empty select.
    let declared = config.and_then(|c| c.entity.iter().find(|e| e.name == pascal));
    let use_cases = declared.map(|e| e.use_cases.as_slice()).unwrap_or_default();
    let crud = CrudWrites::among(&entity.snake, use_cases);
    for (field, web) in eff.iter().zip(&mut web_fields) {
        // 46.2: with no `crear` to set a default, its field is one more of the form.
        web.defaulted &= crud.create;
        if field.references.as_deref() == Some(pascal)
            && !crate::generators::types::is_vec_reference(field)
        {
            web.mother = String::new();
        }
        // The auth project's user has no page to link to (Fase 30).
        if access.is_auth() && field.references.as_deref() == Some(crate::validation::USER_ENTITY) {
            web.ref_path = String::new();
        }
    }
    // The `compartido/formularios.ts` helpers each group of files calls.
    let helpers = |pick: fn(&WebFieldCtx) -> &Vec<&'static str>| {
        let mut names: Vec<&str> = web_fields
            .iter()
            .flat_map(|f| pick(f).iter().copied())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    };
    let mut ctx = tera::Context::from_serialize(&entity).unwrap_or_default();
    ctx.insert("crud", &crud);
    ctx.insert("has_form", &has_form(crud));
    ctx.insert("access", &web_access_ctx(access, &entity.snake, crud));
    let targets = web_targets(&eff, pascal, config);
    let mut form_helpers = helpers(|f| &f.to_form_helpers);
    form_helpers.extend(helpers(|f| &f.from_form_helpers));
    form_helpers.sort_unstable();
    form_helpers.dedup();
    // Biome's `useImportType`: an import of types only is `import type { … }`.
    let form_helpers_type_only = form_helpers.is_empty() && !targets.is_empty();
    if !targets.is_empty() {
        form_helpers.push(if form_helpers_type_only {
            "OpcionReferencia"
        } else {
            "type OpcionReferencia"
        });
    }
    ctx.insert("form_helpers", &form_helpers);
    ctx.insert("form_helpers_type_only", &form_helpers_type_only);
    ctx.insert("fill_helpers", &helpers(|f| &f.to_form_helpers));
    ctx.insert("display_helpers", &helpers(|f| &f.display_helpers));
    let groups = declared.map(|e| e.uniques.clone()).unwrap_or_default();
    // 27.18: the owner's field, which the detail compares with who is using the app.
    let owner_camel = eff
        .iter()
        .find(|f| f.owner)
        .map(|f| snake_to_camel(&f.name))
        .unwrap_or_default();
    ctx.insert("owner_camel", &owner_camel);
    // Fase 41 (ADR-0037): with events, the list and the detail reload when what they show changes.
    ctx.insert("en_vivo", &config.is_some_and(|c| c.project.has_events()));
    // The transitions with a route: an internal one (27.13) has no button.
    let verbs: Vec<String> = declared
        .map(|e| {
            e.transitions
                .iter()
                .zip(e.transition_use_cases())
                .filter(|(_, uc)| !e.internal.contains(uc))
                .map(|(verb, _)| verb.clone())
                .collect()
        })
        .unwrap_or_default();
    let files = web_files(&entity, fields);
    let problems = web_problems(
        &entity,
        &eff,
        &web_fields,
        &groups,
        &verbs,
        &files,
        crate::generators::domain::has_optimistic_lock(base, &place),
    );
    insert_files(&mut ctx, &entity, &files, access);
    // What the fake API's `PUT` keeps (27.17, 28.5): what the API sets, not the request — and the
    // files (Fase 38), which only their own routes change.
    let kept: Vec<String> = web_fields
        .iter()
        .filter(|f| f.generated)
        .map(|f| f.camel.clone())
        .chain(
            verbs
                .iter()
                .map(|verb| snake_to_camel(&format!("puede_{verb}"))),
        )
        .chain(files.iter().map(|f| f.camel.clone()))
        .collect();
    let kept = if crud.update { kept } else { vec![] };
    ctx.insert("coleccion_body", &coleccion_body(&entity, &kept));
    // 28.6: what references it links to creating that child from its detail.
    let children: Vec<ChildLinkCtx> = config
        .map(|c| child_links(base, c, pascal, None))
        .unwrap_or_default();
    ctx.insert("children", &children);
    ctx.insert(
        "transitions",
        &verbs
            .iter()
            .map(|verb| web_transition_ctx(&entity, verb, access, &owner_camel))
            .collect::<Vec<_>>(),
    );
    ctx.insert(
        "field_problem",
        &problems.iter().find(|p| p.field.is_some()),
    );
    ctx.insert(
        "duplicate",
        &problems.iter().find(|p| p.code.ends_with(".duplicado")),
    );
    ctx.insert("problems", &problems);
    ctx.insert(
        "list_load_inline",
        &fits(&format!(
            "  const {} = useCarga(() => desenvolver(api.GET(\"/{}\", {{ params: {{ query: consulta }} }})), [api, desplazamiento]);",
            entity.plural_ident, entity.plural
        )),
    );
    ctx.insert(
        "list_view_inline",
        &fits(&format!(
            "            <VistaLista{} {}={{{}.datos.elementos}}{} />",
            entity.pascal,
            entity.plural_ident,
            entity.plural_ident,
            targets
                .iter()
                .map(|t| format!(" etiquetas{0}={{etiquetas{0}}}", t.entity.pascal))
                .collect::<String>()
        )),
    );
    ctx.insert(
        "detail_load_inline",
        &fits(&format!(
            "  const {} = useCarga(() => desenvolver(api.GET(\"/{}/{{id}}\", {{ params: {{ path: {{ id }} }} }})), [api, id]);",
            entity.ident, entity.plural
        )),
    );
    ctx.insert(
        "detail_view_inline",
        &fits(&format!(
            "            <VistaDetalle{} {}={{{}.datos}}{} />",
            entity.pascal,
            entity.ident,
            entity.ident,
            targets
                .iter()
                .map(|t| format!(" etiqueta{0}={{etiqueta{0}}}", t.entity.pascal))
                .collect::<String>()
        )),
    );
    // 43.3: without inputs, what the form's functions receive goes unread.
    let unused = if web_fields.iter().all(|f| f.generated) {
        "_"
    } else {
        ""
    };
    ctx.insert("unused", unused);
    // Signatures and calls whose length depends on the entity's name.
    ctx.insert(
        "save_inline",
        &fits(&format!(
            "          : api.PUT(\"/{}/{{id}}\", {{ params: {{ path: {{ id: existente.id }} }}, body: cuerpo }}),",
            entity.plural
        )),
    );
    ctx.insert(
        "cancel_inline",
        &fits(&format!(
            "      <Link href={{id === undefined ? \"/{0}\" : `/{0}/${{id}}`}} className=\"link\">",
            entity.plural
        )),
    );
    ctx.insert(
        "to_form_inline",
        &fits(&format!(
            "export function aFormulario{0}({unused}{1}: {0} | null): ValoresFormulario{0} {{",
            entity.pascal, entity.ident
        )),
    );
    ctx.insert(
        "to_request_inline",
        &fits(&format!(
            "export function aPeticion{0}({unused}valores: ValoresFormulario{0}): Peticion{0} {{",
            entity.pascal
        )),
    );
    // The targets the form tests seed apart: the entity itself (Fase 29) is its own collection.
    let seeded: Vec<&WebTargetCtx> = targets.iter().filter(|t| !t.is_self).collect();
    ctx.insert("seeded_targets", &seeded);
    // Without other targets it always fits: no name is that long.
    ctx.insert(
        "self_api_inline",
        &(seeded.is_empty()
            || fits(&format!(
                "    const api = apiFalsa([coleccion{}([sembrado, objetivo]), ...referenciadosPor(sembrado)]);",
                entity.pascal
            ))),
    );
    // Biome keeps an array on one line while it fits: one target, few references.
    ctx.insert(
        "referenced_inline",
        &(seeded.iter().all(|t| t.seeds_inline)
            && fits(&format!(
                "  return [{}];",
                seeded
                    .iter()
                    .map(|t| format!("coleccion{}([{}])", t.entity.pascal, t.seeds.join(", ")))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
    );
    ctx.insert(
        "references",
        &web_references(&entity, &web_fields, &eff, &targets),
    );
    ctx.insert("fields", &web_fields);
    // `elegir`, the form tests' helper for a reference's `<select>`: a set (Fase 32) has none.
    ctx.insert(
        "selects",
        &web_fields.iter().any(|f| f.input == "reference"),
    );
    ctx.insert(
        "sets",
        &web_fields
            .iter()
            .zip(&eff)
            .filter(|(w, f)| w.input == "references" && f.references.as_deref() != Some(pascal))
            .map(|(w, f)| {
                serde_json::json!({
                    "camel": w.camel,
                    "label": w.label,
                    "target_pascal": f.references,
                })
            })
            .collect::<Vec<_>>(),
    );
    // 27.17: what the form edits (not a generated field) and what creating sends.
    let form_fields: Vec<&WebFieldCtx> = web_fields
        .iter()
        .filter(|f| !f.generated && (crud.update || !f.defaulted))
        .collect();
    let create_fields: Vec<&WebFieldCtx> = form_fields
        .iter()
        .copied()
        .filter(|f| !f.defaulted)
        .collect();
    let defaulted = form_fields.iter().any(|f| f.defaulted);
    ctx.insert("defaulted", &defaulted);
    // The one of `actualizar` has every input; the one of `crear`, all but the defaulted.
    let form_request = if defaulted || !crud.create {
        "PeticionActualizar"
    } else {
        "PeticionCrear"
    };
    ctx.insert("form_request", form_request);
    ctx.insert("form_fields", &form_fields);
    ctx.insert("create_fields", &create_fields);
    // 43.3: what the form and its test declare, only if something uses it (`noUnusedLocals`).
    ctx.insert(
        "reports",
        &form_fields.iter().any(|f| {
            if f.is_composite {
                f.parts
                    .iter()
                    .any(|p| !["checkbox", "select"].contains(&p.input))
            } else {
                f.input != "checkbox"
            }
        }),
    );
    let writes = |input: &str| !["checkbox", "reference", "references"].contains(&input);
    ctx.insert(
        "writes",
        &create_fields.iter().any(|f| {
            if f.is_composite {
                f.parts.iter().any(|p| writes(p.input))
            } else {
                writes(f.input)
            }
        }),
    );
    ctx.insert(
        "fills",
        &create_fields.iter().any(|f| f.input != "references"),
    );
    ctx.insert("targets", &targets);
    ctx
}

/// A `fichero` field on the screens (Fase 38): what `contenedores/ficheros-<k>.tsx` shows and the
/// routes it calls.
#[derive(Serialize)]
struct WebFileCtx {
    name: String,
    camel: String,
    pascal: String,
    upper: String,
    label: String,
    list: bool,
    /// `const RUTA_<CAMPO> = "/<plural>/{id}/<campo>" as const;`, and that of one of its files.
    route_line: String,
    item_route_line: String,
}

/// A route constant, broken after `=` when it does not fit (what Biome prints).
fn route_const(name: &str, path: &str) -> String {
    let line = format!("const {name} = \"{path}\" as const;");
    if fits(&line) {
        line
    } else {
        format!("const {name} =\n  \"{path}\" as const;")
    }
}

fn web_files(entity: &WebEntityCtx, fields: &[Field]) -> Vec<WebFileCtx> {
    crate::generators::types::file_ctxs(&entity.snake, fields)
        .into_iter()
        .map(|f| {
            let upper = f.name.to_uppercase();
            let route = format!("/{}/{{id}}/{}", entity.plural, f.name);
            WebFileCtx {
                route_line: route_const(&format!("RUTA_{upper}"), &route),
                item_route_line: route_const(
                    &format!("RUTA_{upper}_FICHERO"),
                    &format!("{route}/{{id_fichero}}"),
                ),
                name: f.name,
                camel: f.camel,
                pascal: f.pascal,
                upper,
                label: f.label,
                list: f.list,
            }
        })
        .collect()
}

/// A JSX element among others at `indent`: on one line when it fits, else an attribute per line.
fn jsx_element(indent: usize, tag: &str, attrs: &[String]) -> String {
    let pad = " ".repeat(indent);
    let line = format!("{pad}<{tag} {} />", attrs.join(" "));
    if fits(&line) {
        return line;
    }
    let lines: String = attrs.iter().map(|a| format!("{pad}  {a}\n")).collect();
    format!("{pad}<{tag}\n{lines}{pad}/>")
}

/// `const <var> = <element />;` at `indent`, as Biome prints it: on one line, or the element alone
/// in parentheses, or that with an attribute per line.
fn jsx_const(indent: usize, var: &str, tag: &str, attrs: &[String]) -> String {
    let pad = " ".repeat(indent);
    let element = format!("<{tag} {} />", attrs.join(" "));
    let line = format!("{pad}const {var} = {element};");
    if fits(&line) {
        return line;
    }
    let inner = format!("{pad}  {element}");
    let body = if fits(&inner) {
        inner
    } else {
        jsx_element(indent + 2, tag, attrs)
    };
    format!("{pad}const {var} = (\n{body}\n{pad});")
}

/// What the alert of a file says for each code of its routes (Fase 38).
fn file_problems(snake: &str, files: &[WebFileCtx]) -> Vec<WebProblemCtx> {
    let mut problems = vec![];
    for f in files {
        let label = &f.label;
        let mut codes = vec![
            (
                format!("{snake}.validacion.{}_vacio", f.name),
                format!("{label}: el fichero está vacío"),
            ),
            (
                format!("{snake}.{}_demasiado_grande", f.name),
                format!("{label}: el fichero es demasiado grande"),
            ),
            (
                format!("{snake}.{}_ilegible", f.name),
                format!("{label}: no se ha podido enviar el fichero"),
            ),
            (
                format!("{snake}.{}_no_encontrado", f.name),
                format!("{label}: el fichero ya no está"),
            ),
        ];
        if f.list {
            codes.push((
                format!("{snake}.validacion.{}_demasiados", f.name),
                format!("{label}: demasiados ficheros"),
            ));
        }
        for (code, text) in codes {
            problems.push(WebProblemCtx {
                code,
                field: None,
                label: String::new(),
                text,
            });
        }
    }
    if !files.is_empty() {
        problems.push(WebProblemCtx {
            code: format!("{snake}.almacen_no_disponible"),
            field: None,
            label: String::new(),
            text: "Los ficheros no están disponibles; inténtalo más tarde".to_string(),
        });
    }
    problems
}

/// What the screens of an entity with files need (Fase 38): its files, the detail's element that
/// shows them, and the screens of their tests.
fn insert_files(
    ctx: &mut tera::Context,
    entity: &WebEntityCtx,
    files: &[WebFileCtx],
    access: &Access,
) {
    let tag = format!("ContenedorFicheros{}", entity.pascal);
    let ident = &entity.ident;
    let guard = guard(access, &crud_use_case("update", &entity.snake));
    let editable = if guard.is_empty() {
        "editable".to_string()
    } else {
        // `(propio || …)`: its parentheses are for the `&&` of the buttons.
        let bare = guard.strip_prefix('(').and_then(|g| g.strip_suffix(')'));
        format!("editable={{{}}}", bare.unwrap_or(&guard))
    };
    ctx.insert(
        "files_element",
        &jsx_element(
            12,
            &tag,
            &[
                format!("{ident}={{{ident}.datos}}"),
                editable,
                format!("alCambiar={{{ident}.recargar}}"),
            ],
        ),
    );
    let screen = |editable: &str| {
        jsx_const(
            4,
            "pantalla",
            &tag,
            &[
                format!("{ident}={{sembrado}}"),
                editable.to_string(),
                "alCambiar={() => {}}".to_string(),
            ],
        )
    };
    ctx.insert("editable_screen", &screen("editable"));
    ctx.insert("readonly_screen", &screen("editable={false}"));
    ctx.insert("any_single", &files.iter().any(|f| !f.list));
    ctx.insert("any_list", &files.iter().any(|f| f.list));
    ctx.insert("first", &files.first());
    ctx.insert("files", files);
}

/// What the form says when the API answers a duplicate: no article, the entity's gender is unknown.
const DUPLICATE_TEXT: &str = "Estos valores ya están en uso";

/// An error code of the entity's API and what the screens say for it (`contextos/<k>/mensajes.ts`).
#[derive(Serialize)]
struct WebProblemCtx {
    code: String,
    /// The form field it is about (camelCase), shown under that input; `None` goes to the alert.
    field: Option<String>,
    /// That field's label — how a test finds its input.
    label: String,
    text: String,
}

/// The codes `errors.rs` declares, in its order: a required `String` field's `<field>_vacio`, a
/// value object's `<vo>_invalido`, then the entity-wide ones.
fn web_problems(
    entity: &WebEntityCtx,
    eff: &[Field],
    web_fields: &[WebFieldCtx],
    groups: &[Vec<String>],
    transitions: &[String],
    files: &[WebFileCtx],
    optimistic: bool,
) -> Vec<WebProblemCtx> {
    let snake = &entity.snake;
    let mut problems: Vec<WebProblemCtx> = vec![];
    for (f, web) in eff.iter().zip(web_fields) {
        // A composite value object (Fase 31): each required text part's own code, under its input.
        if web.is_composite {
            for (part, input) in f.parts.iter().zip(&web.parts) {
                let code = format!("{snake}.validacion.{}_{}_vacio", f.name, part.name);
                if part.field_type == "String" && !problems.iter().any(|p| p.code == code) {
                    problems.push(WebProblemCtx {
                        code,
                        field: Some(input.camel.clone()),
                        label: input.label.clone(),
                        text: format!("{}: campo obligatorio", input.label),
                    });
                }
            }
            continue;
        }
        // A checkbox has no message under it; its code (a bool VO never fails) goes to the alert, and
        // so do a generated field's (27.17), which has no input.
        let field = (web.input != "checkbox" && !web.generated).then(|| web.camel.clone());
        let mut add = |code: String, text: String| {
            if !problems.iter().any(|p| p.code == code) {
                problems.push(WebProblemCtx {
                    code,
                    field: field.clone(),
                    label: web.label.clone(),
                    text,
                });
            }
        };
        if f.field_type == "String" && f.value_object.is_none() {
            add(
                format!("{snake}.validacion.{}_vacio", f.name),
                format!("{}: campo obligatorio", web.label),
            );
        }
        if f.references.is_some() {
            add(
                format!("{snake}.validacion.{}_no_encontrado", f.name),
                format!("{}: no existe", web.label),
            );
        }
        if crate::generators::types::is_vec_reference(f) {
            add(
                format!("{snake}.validacion.{}_repetido", f.name),
                format!("{}: hay uno repetido", web.label),
            );
            add(
                format!("{snake}.validacion.{}_demasiados", f.name),
                format!("{}: demasiados", web.label),
            );
        }
        if let Some(vo) = &f.value_object {
            add(
                format!("{snake}.{}_invalido", pascal_to_snake(vo)),
                format!("{}: no válido", web.label),
            );
        }
    }
    problems.push(duplicate_problem(snake, eff, web_fields, groups));
    if optimistic {
        problems.push(WebProblemCtx {
            code: format!("{snake}.conflicto"),
            field: None,
            label: String::new(),
            text: "Alguien lo ha cambiado mientras tanto. Vuelve a intentarlo".to_string(),
        });
    }
    for (code, text) in [
        ("no_encontrado", "Ya no existe"),
        (
            "repositorio",
            "No se ha podido guardar; inténtalo más tarde",
        ),
        ("desconocido", "Algo ha ido mal"),
    ] {
        problems.push(WebProblemCtx {
            code: format!("{snake}.{code}"),
            field: None,
            label: String::new(),
            text: text.to_string(),
        });
    }
    problems.extend(file_problems(snake, files));
    // Last: `generar transicion` appends its own to a `mensajes.ts` already written.
    problems.extend(
        transitions
            .iter()
            .map(|verb| transition_problem(snake, verb)),
    );
    problems
}

/// The rejection of a transition (27.12), in the alert of its dialog.
fn transition_problem(snake: &str, verb: &str) -> WebProblemCtx {
    WebProblemCtx {
        code: format!("{snake}.validacion.no_se_puede_{verb}"),
        field: None,
        label: String::new(),
        text: format!("No se puede {}", snake_to_words(verb)),
    }
}

/// What a duplicate says (27.11): the API answers one `<entidad>.duplicado` whatever clashed, so it
/// names the one unique field (under its input) or the fields of the one unique group (in the
/// alert); with more than one, it cannot tell which, and says the values are taken.
fn duplicate_problem(
    snake: &str,
    eff: &[Field],
    web_fields: &[WebFieldCtx],
    groups: &[Vec<String>],
) -> WebProblemCtx {
    let code = format!("{snake}.duplicado");
    let label_of = |name: &str| {
        eff.iter()
            .zip(web_fields)
            .find(|(f, _)| f.name == name)
            .map(|(_, web)| web)
    };
    let unique: Vec<(&Field, &WebFieldCtx)> = eff
        .iter()
        .zip(web_fields)
        .filter(|(f, _)| f.unique)
        .collect();
    match (unique.as_slice(), groups) {
        ([(_, web)], []) => WebProblemCtx {
            code,
            field: (web.input != "checkbox" && !web.generated).then(|| web.camel.clone()),
            label: web.label.clone(),
            text: format!("{}: ya está en uso", web.label),
        },
        ([], [group]) => {
            let labels: Vec<String> = group
                .iter()
                .filter_map(|name| label_of(name))
                .enumerate()
                .map(|(i, web)| {
                    // `Jugador y partido`: one capital, at the start of the sentence.
                    if i == 0 {
                        web.label.clone()
                    } else {
                        crate::generators::naming::uncapitalize(&web.label)
                    }
                })
                .collect();
            let joined = match labels.split_last() {
                Some((last, [])) => last.clone(),
                Some((last, rest)) => format!("{} y {last}", rest.join(", ")),
                None => String::new(),
            };
            WebProblemCtx {
                code,
                field: None,
                label: String::new(),
                text: format!("{joined}: ya están en uso"),
            }
        }
        _ => WebProblemCtx {
            code,
            field: None,
            label: String::new(),
            text: DUPLICATE_TEXT.to_string(),
        },
    }
}

/// A transition (27.12) as the web shows it: its button (`contenedores/<uc>.tsx`), in the detail.
#[derive(Serialize)]
struct WebTransitionCtx {
    verb: String,
    verb_words: String,
    uc: String,
    uc_pascal: String,
    uc_kebab: String,
    /// What the button, the dialog and its confirmation say: `Cancelar concierto`.
    label: String,
    label_lower: String,
    code: String,
    /// Hidden from who has no session (protected) or lacks one of `roles`.
    protected: bool,
    roles: Vec<String>,
    /// The owner's field (camelCase) when its owner passes too (28.2); `""` otherwise.
    owner_camel: String,
    /// The entity the button gets, as the detail holds it (`entrada`).
    ident: String,
    /// 28.5: the DTO says whether it can be made now (`puedeCancelar`); the button hides if not.
    puede_camel: String,
    /// The seed of its test that cannot be made, on one line or on several.
    cannot_seed: String,
    /// Its line(s) in the detail's `card-actions`, indented.
    element: String,
    signature_inline: bool,
}

fn web_transition_ctx(
    entity: &WebEntityCtx,
    verb: &str,
    access: &Access,
    owner_camel: &str,
) -> WebTransitionCtx {
    let uc = crate::generators::naming::transition_use_case(verb, &entity.snake);
    let uc_pascal = to_pascal_case(&uc);
    let label = format!("{} {}", capitalize(&snake_to_words(verb)), entity.words);
    let ident = &entity.ident;
    let inline = format!(
        "              <Boton{uc_pascal} {ident}={{{ident}.datos}} alTerminar={{{ident}.recargar}} />"
    );
    let element = if fits(&inline) {
        inline
    } else {
        format!(
            "              <Boton{uc_pascal}\n                {ident}={{{ident}.datos}}\n                alTerminar={{{ident}.recargar}}\n              />"
        )
    };
    WebTransitionCtx {
        verb: verb.to_string(),
        verb_words: snake_to_words(verb),
        uc_kebab: snake_to_kebab(&uc),
        label_lower: crate::generators::naming::uncapitalize(&label),
        code: transition_problem(&entity.snake, verb).code,
        protected: access.is_protected(&uc),
        roles: access.roles(&uc),
        owner_camel: if access.checks_owner(&uc) {
            owner_camel.to_string()
        } else {
            String::new()
        },
        ident: ident.clone(),
        puede_camel: snake_to_camel(&format!("puede_{verb}")),
        cannot_seed: {
            let owner = if access.checks_owner(&uc) {
                format!("{owner_camel}: PROPIETARIO.id, ")
            } else {
                String::new()
            };
            let puede = snake_to_camel(&format!("puede_{verb}"));
            let inline = format!(
                "    const sembrado = Madre{}.aleatorio({{ {owner}{puede}: false }});",
                entity.pascal
            );
            if fits(&inline) {
                inline
            } else {
                let props: String = owner
                    .split(", ")
                    .filter(|p| !p.is_empty())
                    .map(|p| format!("      {p},\n"))
                    .collect();
                format!(
                    "    const sembrado = Madre{}.aleatorio({{\n{props}      {puede}: false,\n    }});",
                    entity.pascal
                )
            }
        },
        element,
        signature_inline: fits(&format!(
            "export function Boton{uc_pascal}({{ {ident}, alTerminar }}: {{ {ident}: {}; alTerminar: () => void }}) {{",
            entity.pascal
        )),
        label,
        uc_pascal,
        uc,
    }
}

/// The button of transition `verb` and its test, relative to the project root.
pub fn transition_files(snake: &str, verb: &str) -> [PathBuf; 2] {
    let k = snake_to_kebab(snake);
    let uc = snake_to_kebab(&crate::generators::naming::transition_use_case(verb, snake));
    [
        PathBuf::from(format!("web/src/contextos/{k}/contenedores/{uc}.tsx")),
        PathBuf::from(format!("web/src/contextos/{k}/contenedores/{uc}.test.tsx")),
    ]
}

/// Writes the button of each transition of the entity, and its test.
fn write_transition_files(
    base: &Path,
    ctx: &tera::Context,
    snake: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let transitions: Vec<serde_json::Value> = ctx
        .get("transitions")
        .and_then(|t| t.as_array().cloned())
        .unwrap_or_default();
    for t in transitions {
        let mut ctx = ctx.clone();
        for (key, value) in t.as_object().into_iter().flatten() {
            ctx.insert(key, value);
        }
        let verb = t["verb"].as_str().unwrap_or_default();
        let [button, test] = transition_files(snake, verb);
        write_file(
            &base.join(button),
            &render_ts("web/transition_button.tera", &ctx)?,
        )?;
        write_file(
            &base.join(test),
            &render_ts("web/transition_button_test.tera", &ctx)?,
        )?;
    }
    Ok(())
}

/// `generar transicion` in a project whose entity has screens: writes the button of `verb`, and
/// adds it to the files of the slice already written — its line and import in the detail, its
/// rejection in `mensajes.ts` — where the templates put them, so a later `generar web --forzar`
/// writes the same. Returns what it could not place: the user's file no longer has the anchor.
pub fn add_transition_to_web(
    base: &Path,
    config: &PuertoConfig,
    pascal: &str,
    verb: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let Some(entity) = config.entity.iter().find(|e| e.name == pascal) else {
        return Ok(vec![]);
    };
    let ctx = entity_template_ctx(
        base,
        pascal,
        &entity.fields,
        &Access::in_config(config, pascal),
        Some(config),
    );
    let web = web_entity_ctx(pascal);
    let only: Vec<serde_json::Value> = ctx
        .get("transitions")
        .and_then(|t| t.as_array())
        .into_iter()
        .flatten()
        .filter(|t| t["verb"] == verb)
        .cloned()
        .collect();
    let mut one = ctx.clone();
    one.insert("transitions", &only);
    write_transition_files(base, &one, &web.snake)?;

    let mut missing = vec![];
    let owner_camel = ctx
        .get("owner_camel")
        .and_then(|o| o.as_str())
        .unwrap_or_default()
        .to_string();
    let t = web_transition_ctx(&web, verb, &Access::in_config(config, pascal), &owner_camel);
    let k = &web.kebab;
    let detail = base.join(format!(
        "web/src/contextos/{k}/contenedores/detalle-{k}.tsx"
    ));
    let import = format!(
        "import {{ Boton{} }} from \"./{}\";",
        t.uc_pascal, t.uc_kebab
    );
    if let Ok(src) = std::fs::read_to_string(&detail) {
        match insert_transition_element(&src, &t.element) {
            Some(patched) => {
                let patched = insert_import(&patched, &import);
                write_file(&detail, &organize_imports(&patched))?;
            }
            None => missing.push(format!(
                "{}: no encuentro su `<div className=\"card-actions justify-end\">`; añade \
                 `{import}` y `{}` donde quieras el botón",
                detail.strip_prefix(base).unwrap_or(&detail).display(),
                t.element.trim()
            )),
        }
    }
    let messages = base.join(format!("web/src/contextos/{k}/mensajes.ts"));
    let problem = transition_problem(&web.snake, verb);
    let line = format!("  \"{}\": \"{}\",", problem.code, problem.text);
    let line = if fits(&line) {
        format!("{line}\n")
    } else {
        format!("  \"{}\":\n    \"{}\",\n", problem.code, problem.text)
    };
    if let Ok(src) = std::fs::read_to_string(&messages) {
        let close = src
            .find("const TEXTOS")
            .and_then(|start| src[start..].find("\n};").map(|i| start + i + 1));
        match close {
            Some(_) if src.contains(&format!("\"{}\":", problem.code)) => {}
            Some(at) => {
                let mut patched = src.clone();
                patched.insert_str(at, &line);
                write_file(&messages, &patched)?;
            }
            None => missing.push(format!(
                "{}: no encuentro `const TEXTOS`; añade `{}`",
                messages.strip_prefix(base).unwrap_or(&messages).display(),
                line.trim()
            )),
        }
    }
    // 28.5: the mother's rows can be made, so the tests that press the button find it, and the
    // fake API keeps it on a `PUT`.
    let mother = base.join(format!("web/src/pruebas/{k}.ts"));
    let body = ctx
        .get("coleccion_body")
        .and_then(|b| b.as_str())
        .unwrap_or_default()
        .to_string();
    if let Ok(src) = std::fs::read_to_string(&mother) {
        let patched = with_puede_in_mother(&src, &web.pascal, &t.puede_camel)
            .and_then(|src| with_coleccion_body(&src, &web.pascal, &body));
        match patched {
            Some(patched) if patched != src => write_file(&mother, &patched)?,
            Some(_) => {}
            None => missing.push(format!(
                "{}: no encuentro el `...cambios` de `aleatorio`; añade `{}: true,` a lo que devuelve",
                mother.strip_prefix(base).unwrap_or(&mother).display(),
                t.puede_camel
            )),
        }
    }
    Ok(missing)
}

/// The body of the web mother's `coleccion<Entity>`: the fake API's collection, keeping on a `PUT`
/// the fields in `kept`, on one line or with the list hugged as Biome writes it.
fn coleccion_body(entity: &WebEntityCtx, kept: &[String]) -> String {
    let call = format!(
        "  return coleccion(\"/{}\", \"{}\", semilla",
        entity.plural, entity.snake
    );
    if kept.is_empty() {
        return format!("{call});");
    }
    let quoted: Vec<String> = kept.iter().map(|k| format!("\"{k}\"")).collect();
    let comment =
        "  // Lo que actualizar conserva: lo que pone la API, no la petición (27.17, 28.5).";
    let inline = format!("{call}, {{}}, [{}]);", quoted.join(", "));
    if fits(&inline) {
        return format!("{comment}\n{inline}");
    }
    let items: String = quoted.iter().map(|q| format!("    {q},\n")).collect();
    format!("{comment}\n{call}, {{}}, [\n{items}  ]);")
}

/// The web mother with `body` as its `coleccion<pascal>`'s; `None` without that function.
fn with_coleccion_body(src: &str, pascal: &str, body: &str) -> Option<String> {
    let head = format!("export function coleccion{pascal}(semilla: {pascal}[] = []) {{\n");
    let start = src.find(&head)? + head.len();
    let end = start + src[start..].find("\n}")?;
    Some(format!("{}{body}{}", &src[..start], &src[end..]))
}

/// The web mother with `<puede>: true` in what `aleatorio` returns, last before `...cambios`, as
/// `test_support.tera` writes it; `None` without that `...cambios`. Unchanged when it is there.
fn with_puede_in_mother(src: &str, pascal: &str, puede: &str) -> Option<String> {
    let line = format!("      {puede}: true,\n");
    if src.contains(&line) {
        return Some(src.to_string());
    }
    let start = src.find("  aleatorio(")?;
    let one_line = format!(
        "    return {{ id: crypto.randomUUID(), ...Madre{pascal}.peticion(), ...cambios }};\n"
    );
    if src[start..].starts_with("  aleatorio(") && src[start..].contains(&one_line) {
        let multi = format!(
            "    return {{\n      id: crypto.randomUUID(),\n      ...Madre{pascal}.peticion(),\n{line}      ...cambios,\n    }};\n"
        );
        return Some(src.replacen(&one_line, &multi, 1));
    }
    let at = start + src[start..].find("      ...cambios,\n")?;
    let mut out = src.to_string();
    out.insert_str(at, &line);
    Some(out)
}

/// The detail with `element` in its `card-actions`, after the buttons of the transitions already
/// there (the template's order); `None` without that `<div>`. Unchanged when it is there.
fn insert_transition_element(src: &str, element: &str) -> Option<String> {
    insert_action(src, element, &["<Boton"])
}

/// The detail with `element` in its `card-actions`, after the elements there that start with one of
/// `after` (the template's order); `None` without that `<div>`. Unchanged when it is there.
fn insert_action(src: &str, element: &str, after: &[&str]) -> Option<String> {
    if src.contains(element) {
        return Some(src.to_string());
    }
    let anchor = "<div className=\"card-actions justify-end\">\n";
    // 46.2: a detail without actions has it closed.
    let closed = "            <div className=\"card-actions justify-end\" />\n";
    if src.contains(closed) {
        let open = format!("            {anchor}{element}\n            </div>\n");
        return Some(src.replacen(closed, &open, 1));
    }
    let mut at = src.find(anchor)? + anchor.len();
    // Past each of them, on one line or on several.
    loop {
        let rest = &src[at..];
        let line = rest.lines().next().unwrap_or_default().trim();
        if !after.iter().any(|prefix| line.starts_with(prefix)) {
            break;
        }
        let end = if line.ends_with("/>") {
            rest.find('\n')
        } else {
            rest.find("/>\n").map(|i| i + 2)
        };
        let Some(end) = end else { break };
        at += end + 1;
    }
    let mut out = src.to_string();
    out.insert_str(at, &format!("{element}\n"));
    Some(out)
}

/// `src` with `import` after its last import line, unless it is there.
fn insert_import(src: &str, import: &str) -> String {
    if src.contains(import) {
        return src.to_string();
    }
    let mut lines: Vec<&str> = src.lines().collect();
    let last = lines
        .iter()
        .rposition(|l| l.starts_with("import ") || l.starts_with("} from "))
        .map_or(0, |i| i + 1);
    lines.insert(last, import);
    let mut out = lines.join("\n");
    if src.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// A field of an escaparate's card (27.20): what it is called and what it shows.
#[derive(Serialize)]
struct ShownField<'a> {
    camel: &'a str,
    label: &'a str,
    display: String,
    is_enum: bool,
    texts_const: &'a str,
    options: &'a [crate::generators::types::WebOption],
}

/// What `escaparate/tarjetas <Entity>` renders from (27.20): the entity's slice context, the field
/// that titles each card, the fields it shows — not a private one (the list is public), a bare
/// `Uuid`, an optional reference, a user or the title — and the targets of the references it names.
pub fn escaparate_ctx(
    base: &Path,
    config: &PuertoConfig,
    pascal: &str,
) -> Result<tera::Context, String> {
    let entity = config
        .entity
        .iter()
        .find(|e| e.name == pascal)
        .ok_or_else(|| format!("la entidad '{pascal}' no está en puerto.toml"))?;
    if let Some(reason) = web_slice_refusal(entity) {
        return Err(format!("{pascal} no tiene pantallas web: {reason}"));
    }
    let access = Access::in_config(config, pascal);
    let web = web_entity_ctx(pascal);
    let list = crud_use_case("list", &web.snake);
    if access.is_protected(&list) {
        return Err(format!(
            "la lista de {pascal} no es pública: la portada no tiene sesión. Hazla pública \
             (`--publico {list}`) o elige otra entidad"
        ));
    }
    let eff = effective_fields(&entity.fields);
    let title = eff
        .iter()
        .find(|f| f.field_type == "String" && !crate::generators::types::is_enum_vo(f))
        .map(|f| f.name.clone());
    let web_fields: Vec<WebFieldCtx> = eff
        .iter()
        .map(|f| with_shared_texts(&web.snake, f, web_field_ctx(f, &web.ident)))
        .collect();
    let all_targets = web_targets(&eff, pascal, Some(config));
    let mut helpers: Vec<&str> = vec![];
    let mut targets = vec![];
    let mut shown = vec![];
    for (f, w) in eff.iter().zip(&web_fields) {
        let bare_uuid = f.references.is_none() && vo_inner(f) == "Uuid";
        let optional_ref = f.references.is_some() && f.field_type.starts_with("Option<");
        // A set (Fase 32) is a list of ids: a card has no room for one link per id.
        let set = crate::generators::types::is_vec_reference(f);
        // `GET /usuarios` needs a session the portada has not (Fase 30).
        let user_ref =
            access.is_auth() && f.references.as_deref() == Some(crate::validation::USER_ENTITY);
        if f.private
            || f.owner
            || bare_uuid
            || optional_ref
            || set
            || user_ref
            || Some(&f.name) == title.as_ref()
        {
            continue;
        }
        let display = match &f.references {
            Some(target) => {
                if let Some(t) = all_targets.iter().find(|t| &t.entity.pascal == target)
                    && !targets
                        .iter()
                        .any(|known: &&WebTargetCtx| known.entity.pascal == *target)
                {
                    targets.push(t);
                }
                helpers.push("etiquetasReferencia");
                format!(
                    "etiquetas{target}.get({0}.{1}) ?? {0}.{1}",
                    web.ident, w.camel
                )
            }
            None => {
                helpers.extend(w.display_helpers.iter().copied());
                w.display.clone()
            }
        };
        shown.push(ShownField {
            camel: &w.camel,
            label: &w.label,
            display,
            is_enum: w.is_enum,
            texts_const: &w.texts_const,
            options: &w.options,
        });
    }
    helpers.sort_unstable();
    helpers.dedup();
    let mut ctx = tera::Context::from_serialize(&web).map_err(|e| e.to_string())?;
    ctx.insert(
        "title",
        &title.map_or_else(|| "id".to_string(), |name| snake_to_camel(&name)),
    );
    ctx.insert("shown", &shown);
    ctx.insert("helpers", &helpers);
    ctx.insert("targets", &targets);
    // 28.6: each card creates the children that reference it, in the app.
    ctx.insert(
        "children",
        &child_links(base, config, pascal, Some(&web.ident)),
    );
    ctx.insert(
        "load_inline",
        &fits(&format!(
            "  const {} = useCarga(() => desenvolver(api.GET(\"/{}\", PRIMEROS)), [api]);",
            web.plural_ident, web.plural
        )),
    );
    Ok(ctx)
}

fn vo_inner(field: &Field) -> String {
    crate::generators::types::vo_inner_type(field)
}

/// The escaparate's files (27.20), relative to `web/`: the section and its test.
pub fn render_escaparate(
    base: &Path,
    config: &PuertoConfig,
    pascal: &str,
) -> Result<Vec<(&'static str, String)>, Box<dyn std::error::Error>> {
    let ctx = escaparate_ctx(base, config, pascal)?;
    Ok(vec![
        (
            "src/portada/escaparate.tsx",
            render_ts("web/bloques/escaparate/tarjetas/escaparate.tsx.tera", &ctx)?,
        ),
        (
            "src/portada/escaparate.test.tsx",
            render_ts(
                "web/bloques/escaparate/tarjetas/escaparate.test.tsx.tera",
                &ctx,
            )?,
        ),
    ])
}

/// Renders a TypeScript template and orders its imports the way Biome's `organizeImports` does,
/// so `bun run lint` passes on generated code.
fn render_ts(template: &str, ctx: &tera::Context) -> Result<String, RenderError> {
    render(template, ctx).map(|ts| organize_imports(&ts))
}

/// One template per file of the slice, in `web_entity_files` order.
const ENTITY_TEMPLATES: [&str; 11] = [
    "web/messages.tera",
    "web/list_view.tera",
    "web/detail_view.tera",
    "web/form_view.tera",
    "web/list_container.tera",
    "web/list_container_test.tera",
    "web/detail_container.tera",
    "web/detail_container_test.tera",
    "web/form_container.tera",
    "web/form_container_test.tera",
    "web/test_support.tera",
];

/// Writes the entity's frontend slice, and the [`ONCE_FILES`] that are missing.
pub fn write_web_files(
    pascal: &str,
    base: &Path,
    fields: &[Field],
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base).ok();
    let ctx = entity_template_ctx(
        base,
        pascal,
        fields,
        &Access::of(base, pascal),
        config.as_ref(),
    );
    let snake = pascal_to_snake(pascal);
    let crud = CrudWrites::of(base, pascal);
    for (path, template) in web_entity_files(&snake).iter().zip(ENTITY_TEMPLATES) {
        if template.starts_with("web/form_") && !has_form(crud) {
            continue;
        }
        write_file(&base.join(path), &render_ts(template, &ctx)?)?;
    }
    // Fase 38: the files of the detail, with their test; gone with the entity's last file.
    let k = snake_to_kebab(&snake);
    let has_files = !crate::generators::file_fields(fields).is_empty();
    for (file, template) in [
        ("tsx", "web/files_container.tera"),
        ("test.tsx", "web/files_container_test.tera"),
    ] {
        let path = base.join(format!(
            "web/src/contextos/{k}/contenedores/ficheros-{k}.{file}"
        ));
        if has_files {
            write_file(&path, &render_ts(template, &ctx)?)?;
        } else if path.exists() {
            std::fs::remove_file(path)?;
        }
    }
    write_transition_files(base, &ctx, &snake)?;
    // 28.6: the entity as it is being written — `puerto.toml` may not have it yet.
    if let Some(config) = &config {
        let entity = Entity {
            name: pascal.to_string(),
            use_cases: crud.use_cases(&snake),
            fields: fields.to_vec(),
            ..Default::default()
        };
        for line in write_create_link(base, config, &entity, &Access::of(base, pascal))? {
            eprintln!("⚠ {line}");
        }
    }
    let user = crate::validation::USER_ENTITY;
    let refs_user = config.as_ref().is_some_and(|c| c.project.has_auth())
        && fields.iter().any(|f| f.references.as_deref() == Some(user));
    // The user has no slice: its test support comes with the first screen that references one.
    let user_support = [(USER_TEST_SUPPORT, "web/test_support_user.tera")];
    let events = config.as_ref().is_some_and(|c| c.project.has_events());
    let once = ONCE_FILES
        .iter()
        .chain(user_support.iter().filter(|_| refs_user))
        .chain(FILE_ONCE_FILES.iter().filter(|_| has_files))
        .chain(EN_VIVO_ONCE_FILES.iter().filter(|_| events));
    for (path, template) in once {
        let path = base.join(path);
        if !path.exists() {
            write_file(&path, &render_ts(template, &tera::Context::new())?)?;
        }
    }
    Ok(())
}

// ── 28.6: create a child from its target ─────────────────────────────────────

/// The references of `entity` a link creates it from (28.6): one per target, the first — to
/// another entity with screens, not a set (Fase 32), not the user (Fase 30). None without `crear`
/// (46.2).
fn create_link_fields<'a>(config: &PuertoConfig, entity: &'a Entity) -> Vec<(&'a str, &'a str)> {
    let mut out: Vec<(&str, &str)> = vec![];
    if !CrudWrites::among(&pascal_to_snake(&entity.name), &entity.use_cases).create {
        return out;
    }
    for field in &entity.fields {
        let Some(target) = field.references.as_deref() else {
            continue;
        };
        if target == entity.name
            || target == crate::validation::USER_ENTITY
            || crate::generators::types::is_vec_reference(field)
            || out.iter().any(|(_, t)| *t == target)
            || !config
                .entity
                .iter()
                .any(|e| e.name == target && has_web_slice(e))
        {
            continue;
        }
        out.push((field.name.as_str(), target));
    }
    out
}

/// `contenedores/enlace-crear-<entity>.tsx` and its test, relative to the project root.
pub fn create_link_files(snake: &str) -> [PathBuf; 2] {
    let k = snake_to_kebab(snake);
    [
        PathBuf::from(format!(
            "web/src/contextos/{k}/contenedores/enlace-crear-{k}.tsx"
        )),
        PathBuf::from(format!(
            "web/src/contextos/{k}/contenedores/enlace-crear-{k}.test.tsx"
        )),
    ]
}

/// What `web/create_link.tera` and its test render from, with the line-width decisions Biome
/// would make.
#[derive(Serialize)]
struct CreateLinkCtx {
    pascal: String,
    kebab: String,
    plural: String,
    label: String,
    /// The camelCase reference it is created from in its test: the first.
    first: String,
    roles: Vec<String>,
    /// `!puede("a")` or `!(puede("a") && puede("b"))`.
    without_roles: String,
    signature: String,
    body: String,
    seed_line: String,
    other_line: String,
}

fn create_link_ctx(entity: &WebEntityCtx, campos: &[String], roles: Vec<String>) -> CreateLinkCtx {
    let pascal = &entity.pascal;
    let union = campos
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(" | ");
    let inline = format!(
        "export function EnlaceCrear{pascal}({{ campo, id, base = \"\" }}: {{ campo: {union}; id: string; base?: string }}) {{"
    );
    let signature = if fits(&inline) {
        inline
    } else {
        format!(
            "export function EnlaceCrear{pascal}({{\n  campo,\n  id,\n  base = \"\",\n}}: {{\n  campo: {union};\n  id: string;\n  base?: string;\n}}) {{"
        )
    };
    let label = format!("Crear {}", entity.words);
    let href = format!("{{`${{base}}/{}/nuevo?${{campo}}=${{id}}`}}", entity.plural);
    let one = format!("  return <Link href={href} className=\"btn btn-primary\">{label}</Link>;");
    let tag = format!("    <Link href={href} className=\"btn btn-primary\">");
    let body = if fits(&one) {
        one
    } else if fits(&tag) {
        format!("  return (\n{tag}\n      {label}\n    </Link>\n  );")
    } else {
        format!(
            "  return (\n    <Link\n      href={href}\n      className=\"btn btn-primary\"\n    >\n      {label}\n    </Link>\n  );"
        )
    };
    let first = campos.first().cloned().unwrap_or_default();
    let seed = format!("    const pantalla = <EnlaceCrear{pascal} campo=\"{first}\" id={{id}} />;");
    let seed_line = if fits(&seed) {
        seed
    } else {
        format!(
            "    const pantalla = (\n      <EnlaceCrear{pascal} campo=\"{first}\" id={{id}} />\n    );"
        )
    };
    let other =
        format!("        <EnlaceCrear{pascal} campo=\"{first}\" id={{crypto.randomUUID()}} />");
    let other_line = if fits(&other) {
        other
    } else {
        format!(
            "        <EnlaceCrear{pascal}\n          campo=\"{first}\"\n          id={{crypto.randomUUID()}}\n        />"
        )
    };
    let guards: Vec<String> = roles.iter().map(|r| format!("puede(\"{r}\")")).collect();
    let without_roles = match guards.as_slice() {
        [one] => format!("!{one}"),
        _ => format!("!({})", guards.join(" && ")),
    };
    CreateLinkCtx {
        pascal: pascal.clone(),
        kebab: entity.kebab.clone(),
        plural: entity.plural.clone(),
        label,
        first,
        roles,
        without_roles,
        signature,
        body,
        seed_line,
        other_line,
    }
}

/// A child's link in its target's screens (28.6): its import and its element, in the detail's
/// `card-actions` or, in the escaparate, a card's.
#[derive(Serialize)]
struct ChildLinkCtx {
    import: String,
    element: String,
}

/// The children of `target` with a link (28.6), in `puerto.toml` order: for its detail (`ident`
/// `None`, the page's `id`) or for the escaparate's cards (`Some(ident)`, under `rutaApp`). Not one
/// whose screens are still to be written: they add it to the detail themselves (Fase 47).
fn child_links(
    base: &Path,
    config: &PuertoConfig,
    target: &str,
    card: Option<&str>,
) -> Vec<ChildLinkCtx> {
    let mut links = vec![];
    for child in config
        .entity
        .iter()
        .filter(|e| e.name != target && has_web_slice(e))
        .filter(|e| {
            let [link, _] = create_link_files(&pascal_to_snake(&e.name));
            base.join(link).exists()
        })
    {
        let Some((field, _)) = create_link_fields(config, child)
            .into_iter()
            .find(|(_, t)| *t == target)
        else {
            continue;
        };
        links.push(child_link(&web_entity_ctx(&child.name), field, card));
    }
    links
}

fn child_link(child: &WebEntityCtx, field: &str, card: Option<&str>) -> ChildLinkCtx {
    let (pascal, k) = (&child.pascal, &child.kebab);
    let campo = snake_to_camel(field);
    let (from, indent, id, base) = match card {
        None => ("../../", 14, "{id}".to_string(), String::new()),
        Some(ident) => (
            "../contextos/",
            16,
            format!("{{{ident}.id}}"),
            " base={rutaApp}".to_string(),
        ),
    };
    let pad = " ".repeat(indent);
    let inline = format!("{pad}<EnlaceCrear{pascal} campo=\"{campo}\" id={id}{base} />");
    let element = if fits(&inline) {
        inline
    } else {
        let inner = " ".repeat(indent + 2);
        let base = base.trim();
        let base = if base.is_empty() {
            String::new()
        } else {
            format!("{inner}{base}\n")
        };
        format!(
            "{pad}<EnlaceCrear{pascal}\n{inner}campo=\"{campo}\"\n{inner}id={id}\n{base}{pad}/>"
        )
    };
    ChildLinkCtx {
        import: format!(
            "import {{ EnlaceCrear{pascal} }} from \"{from}{k}/contenedores/enlace-crear-{k}\";"
        ),
        element,
    }
}

/// Writes `entity`'s link and its test when it has a reference to create it from, and puts the link
/// in each target's detail already written. Returns what it could not place.
fn write_create_link(
    base: &Path,
    config: &PuertoConfig,
    entity: &Entity,
    access: &Access,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let fields = create_link_fields(config, entity);
    if fields.is_empty() {
        return Ok(vec![]);
    }
    let web = web_entity_ctx(&entity.name);
    let campos: Vec<String> = fields.iter().map(|(f, _)| snake_to_camel(f)).collect();
    let uc = crud_use_case("create", &web.snake);
    let ctx = tera::Context::from_serialize(create_link_ctx(&web, &campos, access.roles(&uc)))?;
    let [link, test] = create_link_files(&web.snake);
    write_file(&base.join(link), &render_ts("web/create_link.tera", &ctx)?)?;
    write_file(
        &base.join(test),
        &render_ts("web/create_link_test.tera", &ctx)?,
    )?;

    let mut missing = vec![];
    for (field, target) in fields {
        let t = web_entity_ctx(target);
        let detail = base.join(format!(
            "web/src/contextos/{k}/contenedores/detalle-{k}.tsx",
            k = t.kebab
        ));
        let Ok(src) = std::fs::read_to_string(&detail) else {
            continue;
        };
        let link = child_link(&web, field, None);
        match insert_action(&src, &link.element, &["<Boton", "<EnlaceCrear"]) {
            Some(patched) => {
                let patched = insert_import(&patched, &link.import);
                write_file(&detail, &organize_imports(&patched))?;
            }
            None => missing.push(format!(
                "{}: no encuentro su `<div className=\"card-actions justify-end\">`; añade `{}` y \
                 `{}` donde quieras el enlace",
                detail.strip_prefix(base).unwrap_or(&detail).display(),
                link.import,
                link.element.trim()
            )),
        }
    }
    Ok(missing)
}

/// `MadreUsuario` and `coleccionUsuario` (Fase 30), at the path a target's test support has.
const USER_TEST_SUPPORT: &str = "web/src/pruebas/usuario.ts";

/// An entity in `generado/rutas.tsx`, with the line-width decisions Biome would make.
#[derive(Serialize)]
struct RoutedEntityCtx {
    #[serde(flatten)]
    entity: WebEntityCtx,
    /// The routes of its form: `/nuevo` with `crear`, `/:id/editar` with `actualizar` (46.2).
    crud: CrudWrites,
    /// `<Route path="/…/:id/editar">{(params) => …}</Route>` fits on one line.
    edit_route_inline: bool,
    detail_route_inline: bool,
    /// The menu entry's `total: ({ api }) => contarTotal(…),` fits on one line.
    total_inline: bool,
    /// The screen sits behind `<RequiereAuth>`: a use case it calls is protected (auth projects).
    list_guarded: bool,
    new_guarded: bool,
    edit_guarded: bool,
    detail_guarded: bool,
    /// The roles its list asks for: the menu and the panel offer it only with them (27.8).
    list_roles: Vec<String>,
    /// Creating goes to the panel's `?guardado`: neither its detail nor its list is the creator's
    /// to see without their roles.
    saved_notice: bool,
    /// 27.18: it has an owner — «Mis …» in the menu, on `/mis_<plural>` — and its total fits a line.
    owner: bool,
    mine_total_inline: bool,
}

/// Indentation of a `<Route>` inside `RutasApp`.
const ROUTE_INDENT: usize = 6;

pub(super) fn fits(line: &str) -> bool {
    line.chars().count() <= LINE_WIDTH
}

/// Whether the frontend has the typed client of the API: from the first screens on, also when no
/// entity has them anymore (52.3). A fresh project has no `api/esquema.d.ts` to import yet.
fn has_client(base: &Path, config: &PuertoConfig) -> bool {
    config.entity.iter().any(has_web_slice) || base.join(CLIENT_FILE).exists()
}

/// Fase 53: `/perfil/claves`, once there is a tool to use a personal key with.
fn has_keys_page(base: &Path, config: &PuertoConfig) -> bool {
    !config.tool.is_empty() && has_client(base, config)
}

fn generated_ctx(base: &Path, config: &PuertoConfig) -> tera::Context {
    let mut sliced: Vec<RoutedEntityCtx> = config
        .entity
        .iter()
        .filter(|e| has_web_slice(e))
        .map(|e| {
            let entity = web_entity_ctx(&e.name);
            let access = Access::in_config(config, &e.name);
            let crud = CrudWrites::among(&entity.snake, &e.use_cases);
            let guarded = |action: &str| access.is_protected(&crud_use_case(action, &entity.snake));
            let route = |suffix: &str, container: &str| {
                fits(&format!(
                    "{:ROUTE_INDENT$}<Route path=\"/{}/:id{suffix}\">{{(params) => <Contenedor{container}{} id={{params.id}} />}}</Route>",
                    "", entity.plural, entity.pascal
                ))
            };
            RoutedEntityCtx {
                crud,
                edit_route_inline: route("/editar", "Formulario"),
                detail_route_inline: route("", "Detalle"),
                total_inline: fits(&format!(
                    "    total: ({{ api }}) => contarTotal(api.GET(\"/{}\", PAGINA_DE_UNO)),",
                    entity.plural
                )),
                owner: access.is_owned(),
                mine_total_inline: fits(&format!(
                    "    total: ({{ api }}) => contarTotal(api.GET(\"/mis_{}\", PAGINA_DE_UNO)),",
                    entity.plural
                )),
                list_guarded: guarded("list"),
                new_guarded: crud.create && guarded("create"),
                // The form loads the entity, then saves it.
                edit_guarded: crud.update && (guarded("get") || guarded("update")),
                detail_guarded: guarded("get"),
                list_roles: access.route_roles(&crud_use_case("list", &entity.snake)),
                saved_notice: crud.create
                    && !access.checks_owner(&crud_use_case("get", &entity.snake))
                    && !access.roles(&crud_use_case("get", &entity.snake)).is_empty()
                    && !access
                        .route_roles(&crud_use_case("list", &entity.snake))
                        .is_empty(),
                entity,
            }
        })
        .collect();
    sliced.sort_by(|a, b| compare_sources(&a.entity.kebab, &b.entity.kebab));
    // Every role a screen checks, once each: what the screen tests' caller holds.
    let mut roles: Vec<String> = vec![];
    for entity in config.entity.iter().filter(|e| has_web_slice(e)) {
        let access = Access::in_config(config, &entity.name);
        for role in access.all_roles(&entity.use_cases) {
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
    }
    let mut ctx = tera::Context::new();
    ctx.insert("auth", &config.project.has_auth());
    ctx.insert("local", &(config.project.auth.as_deref() == Some("local")));
    ctx.insert(
        "guarded",
        &sliced
            .iter()
            .any(|e| e.list_guarded || e.new_guarded || e.edit_guarded || e.detail_guarded),
    );
    // The panel counts every list: one that asks for a session would send there anyway (its 401).
    ctx.insert("panel_guarded", &sliced.iter().any(|e| e.list_guarded));
    ctx.insert(
        "menu_roles",
        &sliced
            .iter()
            .filter(|e| !e.list_roles.is_empty())
            .collect::<Vec<_>>(),
    );
    ctx.insert("saved_notice", &sliced.iter().any(|e| e.saved_notice));
    let client = has_client(base, config);
    ctx.insert("client", &client);
    // Fase 41: the live connection, built here with the client it goes through.
    ctx.insert("en_vivo", &(config.project.has_events() && client));
    ctx.insert("notificaciones", &config.project.notificaciones);
    ctx.insert("claves", &has_keys_page(base, config));
    ctx.insert("entities", &sliced);
    ctx.insert("roles", &roles);
    ctx.insert("ruta_app", config.project.app_path());
    ctx
}

/// 28.4: an enum's texts are `TEXTOS_<ENTIDAD>_<CAMPO>` of `generado/textos.ts`, which every
/// screen imports instead of keeping a copy.
fn with_shared_texts(snake: &str, field: &Field, mut web: WebFieldCtx) -> WebFieldCtx {
    if web.is_enum {
        let shared = format!(
            "TEXTOS_{}_{}",
            snake.to_uppercase(),
            field.name.to_uppercase()
        );
        web.display = web.display.replace(&web.texts_const, &shared);
        web.texts_const = shared;
    }
    web
}

/// An enum of `generado/textos.ts`: its constant and what each variant reads as.
#[derive(Serialize)]
struct EnumTexts {
    name: String,
    pascal: String,
    camel: String,
    options: Vec<crate::generators::types::WebOption>,
}

/// `web/src/generado/textos.ts` (28.4): the texts of every enum of every entity with screens;
/// `None` without one.
pub fn generate_web_texts(config: &PuertoConfig) -> Result<Option<String>, RenderError> {
    let mut texts = vec![];
    for entity in config.entity.iter().filter(|e| has_web_slice(e)) {
        let web = web_entity_ctx(&entity.name);
        for field in effective_fields(&entity.fields) {
            let ctx = with_shared_texts(&web.snake, &field, web_field_ctx(&field, &web.ident));
            if ctx.is_enum {
                texts.push(EnumTexts {
                    name: ctx.texts_const,
                    pascal: web.pascal.clone(),
                    camel: ctx.camel,
                    options: ctx.options,
                });
            }
        }
    }
    if texts.is_empty() {
        return Ok(None);
    }
    let mut ctx = tera::Context::new();
    ctx.insert("texts", &texts);
    render_ts("web/textos.tera", &ctx).map(Some)
}

/// `web/src/generado/dependencias.ts` — the composition root.
pub fn generate_web_dependencies(
    base: &Path,
    config: &PuertoConfig,
) -> Result<String, RenderError> {
    render_ts("web/dependencies.tera", &generated_ctx(base, config))
}

/// `web/src/generado/rutas.tsx` — the route table and the menu entries.
pub fn generate_web_routes(base: &Path, config: &PuertoConfig) -> Result<String, RenderError> {
    render_ts("web/routes.tera", &generated_ctx(base, config))
}

/// `web/src/generado/roles.ts` — auth projects only.
pub fn generate_web_roles(base: &Path, config: &PuertoConfig) -> Result<String, RenderError> {
    render_ts("web/roles.tera", &generated_ctx(base, config))
}

/// Rewrites the `generado/*` files from puerto.toml. Nothing in a project without `web`.
pub fn regenerate_web(
    base: &Path,
    config: &PuertoConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    if !config.project.web {
        return Ok(());
    }
    // Fase 41: what `dependencias.ts` and `rutas.tsx` import with events — missing in a project
    // from before, whose entities were written without them.
    let routable = crate::generators::consistency::routable(base, config);
    if config.project.has_events() && has_client(base, &routable) {
        for (path, template) in EN_VIVO_ONCE_FILES {
            let path = base.join(path);
            if !path.exists() {
                write_file(&path, &render_ts(template, &tera::Context::new())?)?;
            }
        }
    }
    if has_keys_page(base, &routable) {
        let mut ctx = tera::Context::new();
        ctx.insert("proyecto", &config.project.name);
        for (path, template) in KEYS_ONCE_FILES {
            let path = base.join(path);
            if !path.exists() {
                write_file(&path, &render_ts(template, &ctx)?)?;
            }
        }
    }
    Ok(write_generated(base, &web_generated_files(base, config)?)?)
}

/// The `web/src/generado/*` files. None in a project without `web`.
pub fn web_generated_files(
    base: &Path,
    config: &PuertoConfig,
) -> Result<Vec<GeneratedFile>, RenderError> {
    if !config.project.web {
        return Ok(vec![]);
    }
    let config = &crate::generators::consistency::routable(base, config);
    let generated = |file: &str| format!("{}/{file}", crate::generators::layout::WEB_GENERATED_DIR);
    let mut files = vec![
        (
            generated("dependencias.ts"),
            Some(generate_web_dependencies(base, config)?),
        ),
        (
            generated("rutas.tsx"),
            Some(generate_web_routes(base, config)?),
        ),
        (generated("textos.ts"), generate_web_texts(config)?),
    ];
    if config.project.has_auth() {
        files.push((
            generated("roles.ts"),
            Some(generate_web_roles(base, config)?),
        ));
    }
    // The menu's tests, while a list asks for a role (27.8): without one there is nothing to hide.
    let ctx = generated_ctx(base, config);
    let hides = ctx
        .get("menu_roles")
        .and_then(|v| v.as_array())
        .is_some_and(|roles| !roles.is_empty());
    let routes_test = hides
        .then(|| render_ts("web/routes_test.tera", &ctx))
        .transpose()?;
    files.push((generated("rutas.test.tsx"), routes_test));
    Ok(files)
}

/// Why `entity` gets no frontend slice in a web project, or `None` when it gets one.
pub fn web_slice_refusal(entity: &Entity) -> Option<String> {
    let snake = pascal_to_snake(&entity.name);
    let missing: Vec<String> = ["get", "list"]
        .iter()
        .map(|action| crud_use_case(action, &snake))
        .filter(|uc| !entity.use_cases.contains(uc))
        .collect();
    if missing.is_empty() {
        return None;
    }
    Some(format!(
        "no tiene endpoints CRUD a los que llamen las pantallas (faltan {})",
        missing.join(", ")
    ))
}

/// `puerto generar web <Name>` — the frontend slice alone, plus the `generado/*` files.
pub fn run_generate_web(
    name: &str,
    base: &Path,
    overwrite: OverwritePolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = crate::puerto_toml::read(base)?;
    let pascal = to_pascal_case(name);
    if !config.project.web {
        return Err(
            "este proyecto no tiene frontend ([proyecto] web no es true en puerto.toml)".into(),
        );
    }
    let Some(entity) = config.entity.iter().find(|e| e.name == pascal) else {
        return Err(format!(
            "{pascal} no está en puerto.toml. Ejecuta antes `puerto generar scaffold {pascal}`."
        )
        .into());
    };
    if let Some(reason) = web_slice_refusal(entity) {
        return Err(format!("{pascal} no tiene pantallas web: {reason}").into());
    }
    let snake = pascal_to_snake(&pascal);
    guard_files_overwrite(base, &snake, &web_entity_files(&snake), overwrite)?;

    write_web_files(&pascal, base, &entity.fields)?;

    let kebab = snake_to_kebab(&snake);
    println!("✓ web/src/contextos/{kebab}/: contenedores, vistas, mensajes");
    println!("✓ web/src/generado/: dependencias.ts, rutas.tsx");
    crate::generators::bootstrap::finish_layer(base, &pascal, None)
}

// ── Import order ──────────────────────────────────────────────────────────────

/// One `import … from "…";` line as the templates write it.
#[derive(Debug, PartialEq)]
struct Import {
    /// `import type { … }`.
    type_only: bool,
    /// `import createClient, { … }`.
    default: Option<String>,
    /// The named specifiers, each with its own `type ` when it has one.
    names: Vec<String>,
    source: String,
}

fn parse_import(line: &str) -> Option<Import> {
    let rest = line.strip_prefix("import ")?.strip_suffix(';')?;
    let (clause, source) = rest.rsplit_once(" from ")?;
    let source = source.strip_prefix('"')?.strip_suffix('"')?.to_string();
    let (type_only, clause) = match clause.strip_prefix("type ") {
        Some(c) => (true, c),
        None => (false, clause),
    };
    let (default, named) = match clause.find('{') {
        Some(0) => (None, clause),
        Some(i) => (
            Some(clause[..i].trim_end().trim_end_matches(',').to_string()),
            &clause[i..],
        ),
        None => (Some(clause.to_string()), ""),
    };
    let names = named
        .trim_start_matches('{')
        .trim_end_matches('}')
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(String::from)
        .collect();
    Some(Import {
        type_only,
        default,
        names,
        source,
    })
}

/// Biome's group of an import source: `bun:` protocols, then packages, then relative paths —
/// those farthest up the tree (`../../`) first, `./` last.
fn source_rank(source: &str) -> (u8, isize) {
    if source.starts_with("./") {
        (2, 0)
    } else if source.starts_with("../") {
        (2, -(source.matches("../").count() as isize))
    } else if source.contains(':') {
        (0, 0)
    } else {
        (1, 0)
    }
}

/// Compares sources within a group: `/` before any other character, so a directory sorts before
/// its longer siblings (`order/` before `order-item/`).
fn compare_sources(a: &str, b: &str) -> Ordering {
    source_rank(a).cmp(&source_rank(b)).then_with(|| {
        let key = |s: &str| {
            s.chars()
                .map(|c| if c == '/' { '\0' } else { c })
                .collect::<String>()
        };
        key(a).cmp(&key(b))
    })
}

/// Specifiers sort as Biome's natural order does, ignoring their `type ` keyword: letter by letter
/// case-insensitively, except that the same letter in upper case comes first — `Product` before
/// `parseStatus`, but `fakeOrder` before `OrderMother`.
fn specifier_key(name: &str) -> Vec<(char, bool)> {
    name.trim_start_matches("type ")
        .chars()
        .map(|c| (c.to_ascii_lowercase(), c.is_ascii_lowercase()))
        .collect()
}

/// Biome's `lineWidth` in the template's `biome.json`.
const LINE_WIDTH: usize = 100;

fn print_import(import: &Import) -> String {
    let keyword = if import.type_only {
        "import type"
    } else {
        "import"
    };
    let default = import.default.as_deref().map(|d| {
        if import.names.is_empty() {
            format!("{d} ")
        } else {
            format!("{d}, ")
        }
    });
    let default = default.unwrap_or_default();
    if import.names.is_empty() {
        return format!("{keyword} {default}from \"{}\";", import.source);
    }
    let one_line = format!(
        "{keyword} {default}{{ {} }} from \"{}\";",
        import.names.join(", "),
        import.source
    );
    // Like Prettier, Biome never breaks an import of a single specifier, however long.
    if one_line.chars().count() <= LINE_WIDTH || import.names.len() == 1 {
        return one_line;
    }
    let names: String = import.names.iter().map(|n| format!("  {n},\n")).collect();
    format!(
        "{keyword} {default}{{\n{names}}} from \"{}\";",
        import.source
    )
}

/// Sorts the contiguous block of single-line imports in `ts` (sources, then the specifiers of each)
/// and wraps the ones over the line width — what `biome check` expects. Everything else is left
/// as rendered.
pub fn organize_imports(ts: &str) -> String {
    let lines: Vec<&str> = ts.split_inclusive('\n').collect();
    let Some(start) = lines.iter().position(|l| l.starts_with("import ")) else {
        return ts.to_string();
    };
    let end = lines[start..]
        .iter()
        .position(|l| !l.starts_with("import "))
        .map_or(lines.len(), |n| start + n);
    let parsed: Option<Vec<Import>> = lines[start..end]
        .iter()
        .map(|l| parse_import(l.trim_end()))
        .collect();
    let Some(mut imports) = parsed else {
        return ts.to_string();
    };
    for import in &mut imports {
        import.names.sort_by_key(|name| specifier_key(name));
    }
    imports.sort_by(|a, b| compare_sources(&a.source, &b.source));

    let mut out: String = lines[..start].concat();
    for import in &imports {
        out.push_str(&print_import(import));
        out.push('\n');
    }
    out.push_str(&lines[end..].concat());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_add_puede_to_what_the_mother_returns_once() {
        let short = "  aleatorio(cambios: Partial<C> = {}): C {\n    return { id: crypto.randomUUID(), ...MadreC.peticion(), ...cambios };\n  },\n";
        let long = with_puede_in_mother(short, "C", "puedeCancelar").unwrap();
        assert_eq!(
            long,
            "  aleatorio(cambios: Partial<C> = {}): C {\n    return {\n      id: crypto.randomUUID(),\n      ...MadreC.peticion(),\n      puedeCancelar: true,\n      ...cambios,\n    };\n  },\n"
        );
        let two = with_puede_in_mother(&long, "C", "puedeAgotar").unwrap();
        assert!(
            two.contains("      puedeCancelar: true,\n      puedeAgotar: true,\n      ...cambios,")
        );
        assert_eq!(with_puede_in_mother(&two, "C", "puedeAgotar").unwrap(), two);
        assert!(with_puede_in_mother("export {};\n", "C", "puedeAgotar").is_none());
    }

    /// 46.2: the detail of an entity without writes has no action to go after.
    #[test]
    fn should_open_the_empty_actions_of_a_detail_for_its_first_button() {
        let empty = "          <div>\n            <div className=\"card-actions justify-end\" />\n          </div>\n";
        let button = "              <BotonLeerAviso aviso={aviso.datos} />";

        assert_eq!(
            insert_transition_element(empty, button).as_deref(),
            Some(
                "          <div>\n            <div className=\"card-actions justify-end\">\n              <BotonLeerAviso aviso={aviso.datos} />\n            </div>\n          </div>\n"
            )
        );
    }

    #[test]
    fn should_sort_relative_imports_by_distance_then_path() {
        let ts = "import { b } from \"./b\";\nimport { a } from \"../x/a\";\nimport { c } from \"../../c\";\nimport { Route } from \"wouter\";\nimport { test } from \"bun:test\";\n\nconst x = 1;\n";

        assert_eq!(
            organize_imports(ts),
            "import { test } from \"bun:test\";\nimport { Route } from \"wouter\";\nimport { c } from \"../../c\";\nimport { a } from \"../x/a\";\nimport { b } from \"./b\";\n\nconst x = 1;\n"
        );
    }

    #[test]
    fn should_sort_a_directory_before_its_longer_siblings() {
        assert_eq!(
            compare_sources("../features/order/routes", "../features/order-item/routes"),
            Ordering::Less
        );
        assert_eq!(
            compare_sources("../test-support/product", "../test-support/render"),
            Ordering::Less
        );
        assert_eq!(
            compare_sources("../test-support/shipment", "../test-support/render"),
            Ordering::Greater
        );
    }

    #[test]
    fn should_sort_specifiers_case_insensitively_ignoring_type() {
        let ts = "import { toUserForm, UserFormView, type Apple } from \"./x\";\n";

        assert_eq!(
            organize_imports(ts),
            "import { type Apple, toUserForm, UserFormView } from \"./x\";\n"
        );
    }

    #[test]
    fn should_put_the_upper_case_letter_first_when_specifiers_differ_only_in_case_there() {
        // Biome's order: `parseStatus` before `type Product` failed `bun run lint`.
        let ts = "import { parseStatus, type Product, type ProductDraft } from \"./model\";\n";

        assert_eq!(
            organize_imports(ts),
            "import { type Product, type ProductDraft, parseStatus } from \"./model\";\n"
        );
    }

    #[test]
    fn should_wrap_an_import_over_the_line_width_unless_it_has_one_specifier() {
        let long = "import { InventoryAdjustmentFormView, toInventoryAdjustmentDraft } from \"../views/inventory-adjustment-form-view\";\n";
        let single = "import { InventoryAdjustmentDetailContainer } from \"../../features/inventory-adjustment/containers/inventory-adjustment-detail-container\";\n";

        assert_eq!(
            organize_imports(long),
            "import {\n  InventoryAdjustmentFormView,\n  toInventoryAdjustmentDraft,\n} from \"../views/inventory-adjustment-form-view\";\n"
        );
        assert_eq!(organize_imports(single), single);
    }

    #[test]
    fn should_keep_default_and_type_only_imports() {
        let ts = "import type { paths } from \"./schema\";\nimport createClient, { type Client } from \"openapi-fetch\";\n";

        assert_eq!(
            organize_imports(ts),
            "import createClient, { type Client } from \"openapi-fetch\";\nimport type { paths } from \"./schema\";\n"
        );
    }

    #[test]
    fn should_leave_text_after_the_header_comment_alone() {
        let ts = "// header\n\nimport { b } from \"./b\";\nimport { a } from \"./a\";\n";

        assert_eq!(
            organize_imports(ts),
            "// header\n\nimport { a } from \"./a\";\nimport { b } from \"./b\";\n"
        );
    }

    fn entity(name: &str, use_cases: Vec<String>, fields: Vec<Field>) -> Entity {
        Entity {
            name: name.into(),
            use_cases,
            db: false,
            fields,
            ..Default::default()
        }
    }

    #[test]
    fn should_not_name_a_variable_after_a_reserved_word_or_an_uncountable_plural() {
        let case = web_entity_ctx("Case");
        assert_eq!(
            (case.ident.as_str(), case.plural_ident.as_str()),
            ("caseElemento", "cases")
        );

        let analisis = web_entity_ctx("Analisis");
        assert_eq!(
            (analisis.ident.as_str(), analisis.plural_ident.as_str()),
            ("analisis", "analisisLista")
        );

        let linea = web_entity_ctx("LineaPedido");
        assert_eq!(
            (linea.ident.as_str(), linea.plural_ident.as_str()),
            ("lineaPedido", "lineasPedido")
        );
    }

    #[test]
    fn should_slice_only_entities_with_a_detail_and_a_list_whatever_their_fields() {
        let crud: Vec<String> = ["get", "list"]
            .iter()
            .map(|action| crud_use_case(action, "order_item"))
            .collect();
        assert!(has_web_slice(&entity("OrderItem", crud.clone(), vec![])));
        assert!(!has_web_slice(&entity(
            "Saludo",
            vec!["obtener_saludo".into()],
            vec![]
        )));
        let date = Field {
            name: "due".into(),
            field_type: "DateTime<Utc>".into(),
            ..Default::default()
        };
        assert!(has_web_slice(&entity("OrderItem", crud, vec![date])));
        assert!(
            web_slice_refusal(&entity("Saludo", vec!["obtener_saludo".into()], vec![]))
                .is_some_and(|r| r.contains("faltan listar_saludos"))
        );
    }
}
