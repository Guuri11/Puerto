use std::{fs, path::Path};

use crate::generators::layout::{Layer, Place};

/// Normalize any casing to PascalCase: `order_item` → `OrderItem`, `product` → `Product`.
pub fn to_pascal_case(s: &str) -> String {
    s.split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().to_string() + chars.as_str(),
            }
        })
        .collect()
}

/// Convert PascalCase to snake_case: `OrderItem` → `order_item`.
pub fn pascal_to_snake(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(ch.to_lowercase());
    }
    out
}

/// snake_case to kebab-case, the frontend's file names: `order_item` → `order-item`.
pub fn snake_to_kebab(snake: &str) -> String {
    snake.replace('_', "-")
}

/// snake_case to camelCase, as poem-openapi renames DTO fields on the wire and the frontend names
/// its variables: `in_stock` → `inStock`, `order_item` → `orderItem`.
pub fn snake_to_camel(snake: &str) -> String {
    let pascal = to_pascal_case(snake);
    let mut chars = pascal.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_lowercase().to_string() + chars.as_str(),
    }
}

/// snake_case to the words a screen shows: `in_stock` → `in stock`, `order_items` → `order items`.
pub fn snake_to_words(snake: &str) -> String {
    snake
        .split('_')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words a field name writes without their accent (identifiers have none, ADR-0024), as a screen
/// or a mail shows them. `anio` is how an identifier writes `año`.
const ACCENTED: &[(&str, &str)] = &[
    ("anio", "año"),
    ("articulo", "artículo"),
    ("capitulo", "capítulo"),
    ("categoria", "categoría"),
    ("codigo", "código"),
    ("contrasena", "contraseña"),
    ("credito", "crédito"),
    ("descripcion", "descripción"),
    ("dia", "día"),
    ("direccion", "dirección"),
    ("duracion", "duración"),
    ("edicion", "edición"),
    ("electronico", "electrónico"),
    ("genero", "género"),
    ("informacion", "información"),
    ("linea", "línea"),
    ("maximo", "máximo"),
    ("metodo", "método"),
    ("minimo", "mínimo"),
    ("movil", "móvil"),
    ("musica", "música"),
    ("numero", "número"),
    ("pagina", "página"),
    ("pais", "país"),
    ("publicacion", "publicación"),
    ("publico", "público"),
    ("razon", "razón"),
    ("region", "región"),
    ("revision", "revisión"),
    ("sesion", "sesión"),
    ("telefono", "teléfono"),
    ("titulo", "título"),
    ("ubicacion", "ubicación"),
    ("ultima", "última"),
    ("ultimo", "último"),
    ("unico", "único"),
    ("valoracion", "valoración"),
    ("version", "versión"),
];

/// What a screen or a mail calls a field (27.5): its words, each with its accent, the first one
/// capitalized — `anio_de_publicacion` → `Año de publicación`. `[[entidad.campos]] etiqueta`
/// overrides it.
pub fn etiqueta(snake: &str) -> String {
    let words: Vec<&str> = snake
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            ACCENTED
                .iter()
                .find(|(plain, _)| *plain == w)
                .map_or(w, |(_, accented)| *accented)
        })
        .collect();
    capitalize(&words.join(" "))
}

/// What a screen shows for an enum variant (27.9): its words, as [`etiqueta`] —
/// `EnRevision` → `En revisión`. `[[entidad.campos]] textos` overrides it.
pub fn texto_variante(variant: &str) -> String {
    etiqueta(&pascal_to_snake(variant))
}

/// A label inside a sentence: `Partido` → `partido`. One with another capital (`DNI`, a name from
/// `[[entidad.campos]] etiqueta`) stays as it is.
pub fn uncapitalize(label: &str) -> String {
    let mut chars = label.chars();
    match chars.next() {
        Some(first) if !chars.clone().any(char::is_uppercase) => {
            first.to_lowercase().to_string() + chars.as_str()
        }
        _ => label.to_string(),
    }
}

/// The first letter in upper case: a label (`in stock` → `In stock`).
pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().to_string() + chars.as_str(),
    }
}

/// Words whose plural is the word itself: they end in an unstressed `-is` / `-es` (or `-x`), which
/// no suffix rule can tell from a stressed one (`pais` → `paises`).
const INVARIABLE: &[&str] = &[
    "analisis",
    "crisis",
    "tesis",
    "sintesis",
    "hipotesis",
    "dosis",
    "lunes",
    "martes",
    "miercoles",
    "jueves",
    "viernes",
    "virus",
    "torax",
    "fenix",
];

/// The endings whose plural is `-es`; `z` has its own (`-ces`), and anything else takes `-s`.
const ES_ENDINGS: [&str; 9] = ["l", "r", "n", "d", "j", "s", "x", "y", "ch"];

/// Spanish plural of a snake_case name (docs/glosario.md), inflecting its first word — the head of
/// a Spanish name: `linea_pedido` → `lineas_pedido`. `z` becomes `ces` (`lapices`), the consonants
/// Spanish words end in take `es` (`ciudades`, `leyes`), and a vowel or any other consonant takes `s`
/// (`productos`, `chats`); a few words are invariable (`analisis`).
pub fn pluralize(snake: &str) -> String {
    let (word, tail) = match snake.find('_') {
        Some(i) => snake.split_at(i),
        None => (snake, ""),
    };
    let plural = if INVARIABLE.contains(&word) {
        word.to_string()
    } else if let Some(stem) = word.strip_suffix('z') {
        format!("{stem}ces")
    } else if ES_ENDINGS.iter().any(|ending| word.ends_with(ending)) {
        format!("{word}es")
    } else {
        format!("{word}s")
    };
    format!("{plural}{tail}")
}

/// The names every entity template starts from: `pascal` (`LineaPedido`), `snake` (`linea_pedido`),
/// `plural` (`lineas_pedido` — tables and REST paths) and `plural_pascal` (`LineasPedido`).
pub fn entity_ctx(pascal: &str, snake: &Place) -> tera::Context {
    let plural = pluralize(snake);
    let mut ctx = tera::Context::new();
    ctx.insert("pascal", pascal);
    ctx.insert("snake", snake);
    ctx.insert("plural_pascal", &to_pascal_case(&plural));
    ctx.insert("plural", &plural);
    ctx.extend(tera::Context::from_serialize(Paths::of(snake)).unwrap_or_default());
    ctx
}

/// How the templates name an entity's code (ADR-0043): `{{ dominio }}::modelo` from another crate,
/// `{{ here }}::modelo` from its own.
#[derive(serde::Serialize)]
pub struct Paths {
    here: String,
    dominio: String,
    aplicacion: String,
    infra: String,
    rest: String,
}

impl Paths {
    pub fn of(place: &Place) -> Self {
        Self {
            here: place.path_inside(),
            dominio: place.path(Layer::Domain),
            aplicacion: place.path(Layer::Application),
            infra: place.path(Layer::Infrastructure),
            rest: place.path(Layer::Rest),
        }
    }
}

/// The verb a CRUD action is named with in the generated code (docs/glosario.md).
pub fn crud_verb(action: &str) -> &'static str {
    match action {
        "create" => "crear",
        "get" => "obtener",
        "list" => "listar",
        "update" => "actualizar",
        "delete" => "borrar",
        _ => unreachable!("unknown CRUD action {action}"),
    }
}

/// The module name of one scaffolded use case: `list` is named after the plural
/// (`listar_productos`), the others after the entity (`crear_producto`). `action` is Puerto's own
/// key (`create`, `get`, `list`, `update`, `delete`).
pub fn crud_use_case(action: &str, snake: &str) -> String {
    if action == "list" {
        format!("{}_{}", crud_verb(action), pluralize(snake))
    } else {
        format!("{}_{snake}", crud_verb(action))
    }
}

/// The use case that lists the caller's rows of an owned entity (27.18): `listar_mis_entradas`.
pub fn mine_use_case(snake: &str) -> String {
    format!("listar_mis_{}", pluralize(snake))
}

/// The use case of a transition (27.12): `cancelar` of `linea_pedido` is `cancelar_linea_pedido`.
pub fn transition_use_case(verb: &str, snake: &str) -> String {
    format!("{verb}_{snake}")
}

/// The three use cases a `fichero` field brings (Fase 38): `subir_`, `descargar_` and
/// `quitar_<campo>_<entidad>`. Derived from the field, never listed in `casos_de_uso`.
pub fn file_use_cases(field: &str, snake: &str) -> [String; 3] {
    ["subir", "descargar", "quitar"].map(|verb| format!("{verb}_{field}_{snake}"))
}

/// Every use case the `fichero` fields of an entity bring (Fase 38), field by field.
pub fn entity_file_use_cases(snake: &str, fields: &[crate::puerto_toml::Field]) -> Vec<String> {
    crate::generators::file_fields(fields)
        .iter()
        .flat_map(|f| file_use_cases(&f.name, snake))
        .collect()
}

/// The five use cases `scaffold` and `generate domain` create for an entity.
pub fn crud_use_cases(snake: &str) -> Vec<String> {
    ["create", "get", "list", "update", "delete"]
        .iter()
        .map(|action| crud_use_case(action, snake))
        .collect()
}

/// Whether an entity came from a scaffold, whatever writes `--sin` left out of it (46.2): it reads
/// one row and lists them, which is what its references, its screens and its transitions need. A
/// simple entity (`obtener_saludo`) does not.
pub fn is_crud_entity(snake: &str, use_cases: &[String]) -> bool {
    ["get", "list"]
        .iter()
        .all(|action| use_cases.contains(&crud_use_case(action, snake)))
}

/// The CRUD writes an entity has: all three, unless `scaffold --sin` left some out (46.2). Its
/// block in `puerto.toml` says which; the templates read it as `crud`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct CrudWrites {
    pub create: bool,
    pub update: bool,
    pub delete: bool,
}

impl CrudWrites {
    /// Those of an entity with `use_cases`; all three for one that is not a CRUD entity yet.
    pub fn among(snake: &str, use_cases: &[String]) -> Self {
        let has = |action: &str| {
            !is_crud_entity(snake, use_cases) || use_cases.contains(&crud_use_case(action, snake))
        };
        Self {
            create: has("create"),
            update: has("update"),
            delete: has("delete"),
        }
    }

    /// Those of the block of `pascal` in the project at `base`.
    pub fn of(base: &std::path::Path, pascal: &str) -> Self {
        let use_cases = crate::puerto_toml::read(base)
            .ok()
            .and_then(|config| config.entity.into_iter().find(|e| e.name == pascal))
            .map(|entity| entity.use_cases)
            .unwrap_or_default();
        Self::among(&pascal_to_snake(pascal), &use_cases)
    }

    /// The CRUD actions of the entity, the reads included.
    pub fn actions(self) -> Vec<&'static str> {
        [
            ("create", self.create),
            ("get", true),
            ("list", true),
            ("update", self.update),
            ("delete", self.delete),
        ]
        .into_iter()
        .filter_map(|(action, has)| has.then_some(action))
        .collect()
    }

    /// The use cases of [`Self::actions`].
    pub fn use_cases(self, snake: &str) -> Vec<String> {
        self.actions()
            .iter()
            .map(|action| crud_use_case(action, snake))
            .collect()
    }
}

/// The events every CRUD write records (ADR-0018 § 3): `(variant, event_type)`, past tense.
pub fn crud_events(snake: &str) -> Vec<(String, String)> {
    ["creado", "actualizado", "borrado"]
        .iter()
        .map(|verb| (to_pascal_case(verb), format!("{snake}_{verb}")))
        .collect()
}

/// The `{Entity}Event` variant of a custom event: the event type without the entity prefix, in
/// PascalCase — `product_published` → `Published`, `price_changed` → `PriceChanged`.
pub fn event_variant(snake: &str, event_type: &str) -> String {
    let unprefixed = event_type
        .strip_prefix(snake)
        .and_then(|rest| rest.strip_prefix('_'))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(event_type);
    to_pascal_case(unprefixed)
}

/// Writes `content` to `path`, creating parent directories. The error names the path — a bare
/// `Permission denied (os error 13)` does not tell the user which file.
pub fn write_file(path: &Path, content: &str) -> Result<(), std::io::Error> {
    let with_path = |e: std::io::Error| {
        std::io::Error::new(
            e.kind(),
            format!("no se puede escribir {}: {e}", path.display()),
        )
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(with_path)?;
    }
    fs::write(path, content).map_err(with_path)
}

/// A file rewritten whole from puerto.toml, by its path in the project: what it says, or `None` if
/// the project must not have it. `puerto validar` compares them with the disk (48.1).
pub type GeneratedFile = (String, Option<String>);

pub fn write_generated(base: &Path, files: &[GeneratedFile]) -> Result<(), std::io::Error> {
    for (path, content) in files {
        let path = base.join(path);
        match content {
            Some(content) => write_file(&path, content)?,
            None if path.exists() => fs::remove_file(path)?,
            None => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_write_each_word_of_the_dictionary_with_its_accent() {
        for (field, label) in [
            ("titulo", "Título"),
            ("direccion", "Dirección"),
            ("codigo", "Código"),
            ("genero", "Género"),
            ("descripcion", "Descripción"),
            ("telefono", "Teléfono"),
            ("numero", "Número"),
            ("categoria", "Categoría"),
            ("pais", "País"),
            ("dia", "Día"),
            ("anio", "Año"),
            ("linea", "Línea"),
            ("ultimo", "Último"),
            ("publico", "Público"),
            ("musica", "Música"),
        ] {
            assert_eq!(etiqueta(field), label, "{field}");
        }
    }

    #[test]
    fn should_leave_a_word_without_accent_as_it_is() {
        assert_eq!(etiqueta("ciudad"), "Ciudad");
        assert_eq!(etiqueta("in_stock"), "In stock");
    }

    #[test]
    fn should_lower_a_label_inside_a_sentence_unless_it_has_another_capital() {
        assert_eq!(uncapitalize("Partido"), "partido");
        assert_eq!(uncapitalize("Código postal"), "código postal");
        assert_eq!(uncapitalize("DNI"), "DNI");
    }

    #[test]
    fn should_read_an_enum_variant_as_its_words() {
        assert_eq!(texto_variante("Borrador"), "Borrador");
        assert_eq!(texto_variante("EnRevision"), "En revisión");
        assert_eq!(texto_variante("AlaVenta"), "Ala venta");
    }

    #[test]
    fn should_accent_every_word_of_a_compound_and_capitalize_only_the_first() {
        assert_eq!(etiqueta("codigo_postal"), "Código postal");
        assert_eq!(etiqueta("fecha_ultima_revision"), "Fecha última revisión");
        assert_eq!(etiqueta("anio_de_publicacion"), "Año de publicación");
    }
}
