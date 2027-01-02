use super::*;

// ── T-07: compile matrix ──────────────────────────────────────────────────
//
// The structural tests above assert on substrings of the generated *text*. Nothing there proves
// the text is valid Rust — which is how `Option<VO>`/`Vec<VO>` (T-01), `--no-demo` (T-02) and
// use-case-less entities (T-03) shipped broken. These scenarios generate a real project, scaffold
// into it, and run `cargo test --workspace` inside it: the only assertion that cannot be fooled.
//
// They are `#[ignore]`d (slow) and run via `make test/full`.

/// One end-to-end generation scenario.
pub(super) struct Scenario<'a> {
    /// Temp-dir suffix and snapshot name; must be unique per scenario.
    pub(super) name: &'a str,
    /// A `--db` project (`puerto nuevo --db`): Pg repositories, migrations.
    pub(super) db: bool,
    /// `puerto nuevo --db --eventos <transport>`: units of work, `events.rs`, the outbox.
    pub(super) events: Option<&'a str>,
    /// `puerto nuevo --auth <mode>`: the `User` entity, the provisioning authenticator, `GET /me`.
    pub(super) auth: Option<&'a str>,
    /// Strip the Saludo demo before scaffolding (`puerto nuevo --sin-demo`).
    pub(super) no_demo: bool,
    /// Strip the web frontend (`puerto nuevo --sin-web`).
    pub(super) no_web: bool,
    /// Shared VOs declared in puerto.toml before any scaffold (`(name, inner_type, --ejemplo)`). An
    /// `inner_type` with a `:` is a composite one's fields (Fase 31): `"calle:String cp:opt:String"`.
    pub(super) shared_vos: &'a [(&'a str, &'a str, Option<&'a str>)],
    /// Entities to scaffold: `(PascalName, CLI field args)`.
    pub(super) entities: &'a [(&'a str, &'a [&'a str])],
    /// Auth projects: `(PascalName, --public use cases, --role use_case=role)` of a scaffold.
    pub(super) access: &'a [Access<'a>],
    /// Auth projects: `(PascalName, --solo-rol use cases)` of a scaffold (28.2).
    pub(super) role_only: &'a [(&'a str, &'a [&'a str])],
    /// `(PascalName, --contexto)` of a scaffold (Fase 51).
    pub(super) contexts: &'a [(&'a str, &'a str)],
    /// `(PascalName, --sin)` of a scaffold (46.2).
    pub(super) left_out: &'a [(&'a str, &'a [&'a str])],
    /// `(PascalName, --unico groups, --orden keys, --privado fields)` of a scaffold (Phase 20.7–20.9).
    pub(super) shapes: &'a [Shape<'a>],
    /// Custom use cases added after scaffolding: `(PascalEntity, snake_action)`.
    pub(super) use_cases: &'a [(&'a str, &'a str)],
    /// Transitions added after the custom use cases (`puerto generar transicion`): `(PascalEntity,
    /// verb, --evento, --rol, --interno, --solo-rol)`.
    pub(super) transitions: &'a [Transition<'a>],
    /// Internal use cases (`puerto generar caso-de-uso --interno`, 27.13): `(PascalEntity, action)`.
    pub(super) internal_use_cases: &'a [(&'a str, &'a str)],
    /// Custom events declared after scaffolding (`puerto generar evento`): `(PascalEntity, name)`.
    pub(super) entity_events: &'a [(&'a str, &'a str)],
    /// Worker consumers added last (`puerto generar consumidor`): `(name, event types, --usa)`.
    pub(super) consumers: &'a [(&'a str, &'a [&'a str], &'a [&'a str])],
    /// Mails added after the consumers (`puerto generar correo`): `(name, CLI field args, --tras,
    /// --to)`.
    pub(super) mails: &'a [Mail<'a>],
    /// Notifications added after the mails (`puerto generar notificacion`, Fase 42.1): `(name,
    /// --tras, --para)`.
    pub(super) notifications: &'a [Notification<'a>],
    /// Scheduled tasks added after the mails (`puerto generar tarea-programada`, Fase 40): `(name,
    /// --cron, --zona, --usa)`.
    pub(super) scheduled: &'a [ScheduledTask<'a>],
    /// `puerto generar herramienta`, after every entity: `(name, --usa, --efecto)`.
    pub(super) tools: &'a [Tool<'a>],
    /// `puerto nuevo --portada --ruta-app <path>`: the portada at `/`, the app under the path.
    pub(super) portada: Option<&'a str>,
    /// Blocks installed last, with `--forzar` (`puerto generar web-bloque`, ADR-0028).
    pub(super) blocks: &'a [&'a str],
}

pub(super) type Access<'a> = (&'a str, &'a [&'a str], &'a [&'a str]);

/// `(entity, --unico, --orden, --privado, --por-defecto, --generado, --propietario)`.
pub(super) type Shape<'a> = (
    &'a str,
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    &'a [&'a str],
    Option<&'a str>,
);

pub(super) type Transition<'a> = (&'a str, &'a str, Option<&'a str>, &'a [&'a str], bool, bool);

pub(super) type Mail<'a> = (&'a str, &'a [&'a str], &'a [&'a str], Option<&'a str>);

pub(super) type Notification<'a> = (&'a str, &'a [&'a str], &'a str);

pub(super) type ScheduledTask<'a> = (&'a str, &'a str, Option<&'a str>, &'a [&'a str]);

pub(super) type Tool<'a> = (&'a str, &'a [&'a str], Option<puerto_toml::Effect>);

// The scenarios, shared with the snapshot tests (`generated_output.rs`): one proves the output
// compiles, the other that it did not change.

/// Every field type and value object, one entity per combination: each is a crate of its own, so an
/// import only one of them leaves unused still fails (Fase 45.4). With the blocks of a project
/// without auth that are not the default ones, and the app under `/app`.
pub(super) const EVERY_TYPE: Scenario = Scenario {
    name: "every_type",
    db: false,
    events: None,
    auth: None,
    access: &[],
    no_demo: false,
    no_web: false,
    // 27.15: their examples reach the mothers, the route and use-case tests and the web's.
    shared_vos: &[
        ("Email", "String", Some("ana@ejemplo.es")),
        ("Money", "i64", Some("1250")),
        // 27.16: a shared class with a rule; its field takes it from here.
        ("Amount", "dinero", None),
        // Fase 31: a composite one, one column per field.
        (
            "Direccion",
            "calle:String ciudad:String cp:opt:String numero:i64",
            None,
        ),
        // One with no required `String`: its test only checks it is created.
        ("Medidas", "ancho:i64 alto:i64", None),
    ],
    mails: &[],
    use_cases: &[
        ("Producto", "archive_producto"),
        // 43.1: the same use case name in two contexts.
        ("Producto", "ver_muro"),
        ("Categoria", "ver_muro"),
    ],
    // 27.12: a transition with neither events nor auth.
    transitions: &[("Producto", "archivar", None, &[], false, false)],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    contexts: &[],
    entities: &[
        (
            "Producto",
            &[
                "title:String",
                "price:i64",
                "in_stock:bool",
                "rate:f64",
                "released_at:DateTime",
                "meta:map",
                // Once missing here, which is how the generators shipped dropping a `Uuid` from
                // every params struct and DTO.
                "categoria_id:Uuid",
            ],
        ),
        ("Categoria", &["name:Name:String"]),
        ("Reserva", &["reference:String", "tenant_id:TenantId:Uuid"]),
        (
            "Articulo",
            &["name:Name:String", "sku:Sku:String!", "weight:Weight:i64"],
        ),
        (
            "Persona",
            &[
                "name:String",
                "middle_name:MiddleName:opt:String",
                "tags:Tag:vec:String",
            ],
        ),
        // Its only `String` is an enum, which has no `value()`.
        ("Billete", &["state:State:enum:Open/Closed"]),
        (
            "Cliente",
            &[
                "name:String",
                "email:Email",
                "credit:Money",
                "total:Amount",
                "address:Direccion",
            ],
        ),
        (
            "Cuenta",
            &[
                "title:String",
                "price:i64",
                "name:Name:String",
                "sku:Sku:String!",
                "note:opt:String",
                "middle_name:MiddleName:opt:String",
                "tags:Tag:vec:String",
                "status:Status:enum:Active/Archived",
                "email:Email",
                // 27.16: the value objects with a rule, and their tests.
                "contact:Contact:email",
                "fee:Fee:dinero",
            ],
        ),
        // 9.2: a two-word name (`linea-pedido` files, `/lineas_pedido`).
        (
            "LineaPedido",
            &[
                "title:String",
                "quantity:i64",
                "rate:f64",
                "in_stock:bool",
                "ref_id:Uuid",
                "sku:Sku:String",
                "size:Medidas",
            ],
        ),
        // 9.3: every type an input holds, on an entity named after a TypeScript keyword.
        (
            "Case",
            &[
                "title:String",
                "summary:opt:String",
                "views:opt:i64",
                "ratio:opt:f64",
                "urgent:opt:bool",
                "due_at:opt:DateTime",
                "opened_at:DateTime",
                "tags:vec:String",
                "scores:vec:i64",
                "meta:map",
                "status:Status:enum:Open/Closed",
                "middle_name:MiddleName:opt:String",
                "labels:Label:vec:String",
            ],
        ),
        // 46.2: a form that only creates, and one that only edits, what the server makes up too.
        ("Voto", &["title:String", "urgent:bool"]),
        ("Ajuste", &["title:String", "code:String!"]),
        // 50.3: what only the entity's methods change, of each type a default takes.
        (
            "Tramite",
            &[
                "title:String",
                "state:State:enum:Open/Closed",
                "attempts:i64",
                "rate:f64",
                "done:bool",
                "origin:Origin:String",
            ],
        ),
    ],
    // 27.17: the server sets them — `status` on create, `sku` made up by the domain.
    shapes: &[
        // 52.4: a list ordered by every optional type.
        (
            "Case",
            &[],
            &[
                "-due_at",
                "views",
                "-ratio",
                "summary",
                "middle_name",
                "-urgent",
            ],
            &[],
            &[],
            &[],
            None,
        ),
        (
            "Cuenta",
            &[],
            &[],
            &[],
            &["status=Archived"],
            &["sku"],
            None,
        ),
        ("Ajuste", &[], &[], &[], &[], &["code"], None),
        (
            "Tramite",
            &[],
            &[],
            &[],
            &[
                "state=Open",
                "attempts=0",
                "rate=1.5",
                "done=false",
                "origin=web",
            ],
            &["state", "attempts", "rate", "done", "origin"],
            None,
        ),
    ],
    role_only: &[],
    portada: Some("/app"),
    notifications: &[],
    scheduled: &[],
    blocks: &[
        "marco/superior",
        "panel/resumen",
        "tema/pizarra",
        "portada/producto",
    ],
    left_out: &[("Voto", &["actualizar", "borrar"]), ("Ajuste", &["crear"])],
    tools: &[],
};

/// Phase 18 (ADR-0022): references — required, optional, two to one target, a chain
/// (`EnvioCertificado` → `Pedido` → `Cliente`), a unique one (one-to-one) and two targets on one
/// form (`EnvioCertificado` → `Pedido`, `Cliente`). Fase 29: self references, alone (`Cliente`) and beside
/// another target (`Pedido`), on an entity others reference.
const REFERENCE_ENTITIES: &[(&str, &[&str])] = &[
    // Fase 32: the target of a set.
    ("Etiqueta", &["nombre:String"]),
    (
        "Cliente",
        &[
            "name:Name:String",
            "email:String!",
            "padre_id:ref:opt:Cliente",
        ],
    ),
    (
        "Pedido",
        &[
            "cliente_id:ref:Cliente",
            "reviewer_id:ref:opt:Cliente",
            "total:i64",
            "origen_id:ref:opt:Pedido",
            // Fase 32: a set of another entity's rows, and of its own.
            "etiquetas:vec:ref:Etiqueta",
            "relacionados:vec:ref:Pedido",
        ],
    ),
    (
        "EnvioCertificado",
        &[
            "pedido_id:ref:Pedido!",
            "destinatario_id:ref:opt:Cliente",
            "carrier:String",
            // A set whose links do not fit on one line of the detail; `relacionados`' do.
            "anteriores:vec:ref:EnvioCertificado",
        ],
    ),
    // 46.2: without `actualizar`, no row to leave out of its own select; without `borrar`, no dialog.
    (
        "Comentario",
        &[
            "pedido_id:ref:Pedido",
            "texto:String",
            "padre_id:ref:opt:Comentario",
        ],
    ),
    ("Nota", &["pedido_id:ref:Pedido", "texto:String"]),
];

pub(super) const REFERENCES: Scenario = Scenario {
    name: "references",
    db: false,
    events: None,
    auth: None,
    access: &[],
    no_demo: false,
    no_web: false,
    shared_vos: &[],
    mails: &[],
    use_cases: &[],
    transitions: &[],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    contexts: &[],
    entities: REFERENCE_ENTITIES,
    // 52.4: ordered by an optional reference.
    shapes: &[("Pedido", &[], &["-reviewer_id"], &[], &[], &[], None)],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[("Comentario", &["actualizar"]), ("Nota", &["borrar"])],
    tools: &[],
};

pub(super) const REFERENCES_DB: Scenario = Scenario {
    name: "references_db",
    db: true,
    ..REFERENCES
};

/// [`REFERENCE_ENTITIES`]' shapes under other names, next to entities that take theirs.
const SUPPLY_PROVEEDOR: (&str, &[&str]) = (
    "Proveedor",
    &[
        "name:Name:String",
        "email:String!",
        "matriz_id:ref:opt:Proveedor",
    ],
);

const SUPPLY_COMPRA: (&str, &[&str]) = (
    "Compra",
    &[
        "proveedor_id:ref:Proveedor",
        "approver_id:ref:opt:Proveedor",
        "total:i64",
        "origen_id:ref:opt:Compra",
        // Fase 32: sets.
        "proveedores:vec:ref:Proveedor",
        "relacionadas:vec:ref:Compra",
    ],
);

const SUPPLY_ENTREGA: (&str, &[&str]) = (
    "Entrega",
    &[
        "compra_id:ref:Compra!",
        "destinatario_id:ref:opt:Proveedor",
        "carrier:String",
    ],
);

/// Every column type, references, and a scheduled task read in a zone: without events, the first one
/// writes the worker, with neither relay nor consumers (Fase 40).
pub(super) const POSTGRES_EVERY_TYPE: Scenario = Scenario {
    name: "postgres_every_type",
    db: true,
    events: None,
    auth: None,
    access: &[],
    no_demo: false,
    no_web: false,
    shared_vos: &[
        ("Email", "String", Some("ana@ejemplo.es")),
        // Fase 31: a composite one, one column per field.
        (
            "Direccion",
            "calle:String ciudad:String cp:opt:String numero:i64",
            None,
        ),
    ],
    mails: &[],
    use_cases: &[("Producto", "archive_producto")],
    transitions: &[],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    contexts: &[],
    entities: &[
        (
            "Producto",
            &[
                "title:String",
                "sku:String!",
                "price:i64!",
                "rating:f64",
                "active:bool",
                "ref_id:Uuid",
                "published_at:DateTime",
                "summary:opt:String",
                "views:opt:i64",
                "expires_at:opt:DateTime",
                "tags:vec:String",
                "scores:vec:i64",
                "meta:map",
            ],
        ),
        (
            "Cliente",
            &[
                "email:Email",
                "name:Name:String",
                "code:Code:String!",
                // 27.16: a unique email, seeded fresh in the form its rule asks for.
                "alert:Alert:email!",
                "age:Age:i64",
                "joined:Joined:DateTime",
                "middle:MiddleName:opt:String",
                "labels:Label:vec:String",
                "address:Direccion",
                "status:Status:enum:Active/Inactive",
            ],
        ),
        ("Billete", &["state:State:enum:Open/Closed"]),
        SUPPLY_PROVEEDOR,
        SUPPLY_COMPRA,
        SUPPLY_ENTREGA,
        ("Recordatorio", &["texto:String", "vence_en:DateTime"]),
    ],
    // 27.17: a generated unique `String`, and defaults of a `bool` and an `f64`.
    shapes: &[(
        "Producto",
        &[],
        // 52.4: the rows without either go last, whichever way.
        &["-expires_at", "views"],
        &[],
        &["active=true", "rating=2"],
        &["sku"],
        None,
    )],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[(
        "avisar_vencidos",
        "*/15 * * * *",
        Some("Europe/Madrid"),
        &["listar_recordatorios"],
    )],
    blocks: &[],
    left_out: &[],
    tools: &[],
};

const EVENTS_PRODUCTO: (&str, &[&str]) = (
    "Producto",
    &[
        "name:Name:String",
        "sku:Sku:String!",
        "price:i64",
        "status:Status:enum:Draft/Published",
        "tags:vec:String",
        "released_at:opt:DateTime",
        "meta:map",
        "origin:Direccion",
    ],
);

pub(super) const EVENTS_DB: Scenario = Scenario {
    name: "events_db",
    db: true,
    events: Some("db"),
    auth: None,
    access: &[],
    no_demo: false,
    no_web: false,
    shared_vos: &[
        // Fase 31: a composite one, one column per field.
        (
            "Direccion",
            "calle:String ciudad:String cp:opt:String numero:i64",
            None,
        ),
    ],
    mails: &[],
    use_cases: &[("Producto", "publish_producto")],
    transitions: &[],
    entity_events: &[("Producto", "producto_published")],
    internal_use_cases: &[],
    // 27.14: it holds two use cases, built from `cableado` (with the caller in auth projects).
    consumers: &[(
        "notify_new_producto",
        &["producto_creado", "producto_published"],
        &["obtener_producto", "listar_productos"],
    )],
    contexts: &[],
    entities: &[EVENTS_PRODUCTO],
    shapes: &[],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[],
    tools: &[],
};

/// [`EVENTS_DB`] in an auth project (Phase 16.4): the unit-of-work writes take the caller too,
/// and the worker builds without one. With a transition that emits its own event and needs a role
/// (27.12), and an internal one (27.13).
pub(super) const AUTH_OIDC_EVENTS: Scenario = Scenario {
    name: "auth_oidc_events",
    auth: Some("oidc"),
    // 27.13: `agotar`, internal — the worker's.
    transitions: &[
        (
            "Producto",
            "cancelar",
            Some("producto_cancelado"),
            &["admin"],
            false,
            false,
        ),
        ("Producto", "agotar", None, &[], true, false),
    ],
    access: &[(
        "Producto",
        &["listar_productos"],
        &["borrar_producto=admin"],
    )],
    // Fase 42.1: to an owner and to a `ref:Usuario`, the second after two events; the first installs
    // the inbox, its bell in the frame and its page (Fase 41.4).
    notifications: &[
        ("encargo_recibido", &["encargo_creado"], "titular_id"),
        (
            "encargo_para_revisar",
            &["encargo_creado", "encargo_actualizado"],
            "revisor_id",
        ),
    ],
    // 44.3: the server sets every field of a Marca.
    entities: &[
        EVENTS_PRODUCTO,
        ("Marca", &["propietario_id:Uuid"]),
        (
            "Encargo",
            &[
                "referencia:String",
                "titular_id:Uuid",
                "revisor_id:ref:Usuario",
            ],
        ),
    ],
    shapes: &[
        ("Marca", &[], &[], &[], &[], &[], Some("propietario_id")),
        ("Encargo", &[], &[], &[], &[], &[], Some("titular_id")),
        // 50.3: its state only changes through its transitions.
        (
            "Producto",
            &[],
            &[],
            &[],
            &["status=Draft"],
            &["status"],
            None,
        ),
    ],
    ..EVENTS_DB
};

/// `events_db` on the `kafka` transport (Phase 13.5): the worker's registry wires `puerto-kafka`,
/// the outbox migration has no `entregas_eventos`, `docker-compose.yml` runs Redpanda.
pub(super) const EVENTS_KAFKA: Scenario = Scenario {
    name: "events_kafka",
    events: Some("kafka"),
    ..EVENTS_DB
};

/// `events_db` with mails the worker sends (Phase 14.4): one on two events of `Producto`, its fields
/// taken from the snapshot (VO, enum, `Option<DateTime>`; `Vec` and map left out), and one with
/// fields named after `--`. Plus a mail nothing sends, which the registry leaves out.
pub(super) const EVENTS_MAIL: Scenario = Scenario {
    name: "events_mail",
    mails: &[
        (
            "producto_live",
            &[],
            &["producto_creado", "producto_published"],
            Some("sku"),
        ),
        (
            "price_alert",
            &["name:String", "price:i64"],
            &["producto_published"],
            Some("name"),
        ),
        ("digest", &[], &[], None),
    ],
    ..EVENTS_DB
};

/// [`EVENTS_MAIL`] on the `kafka` transport: each mail is a consumer group of its own.
pub(super) const EVENTS_MAIL_KAFKA: Scenario = Scenario {
    name: "events_mail_kafka",
    events: Some("kafka"),
    ..EVENTS_MAIL
};

/// [`EVENTS_MAIL`] with references and files too: what the unit of work writes, each with its event.
/// And a transition with an event of its own, without auth.
pub(super) const EVENTS_ALL: Scenario = Scenario {
    name: "events_all",
    transitions: &[
        (
            "Producto",
            "cancelar",
            Some("producto_cancelado"),
            &[],
            false,
            false,
        ),
        ("Aviso", "leer", Some("aviso_leido"), &[], false, false),
    ],
    // 46.2: an entity only its own use case and its transition write, with the unit of work.
    use_cases: &[("Producto", "publish_producto"), ("Aviso", "enviar_aviso")],
    left_out: &[("Aviso", &["crear", "actualizar", "borrar"])],
    entities: &[
        EVENTS_PRODUCTO,
        SUPPLY_PROVEEDOR,
        SUPPLY_COMPRA,
        SUPPLY_ENTREGA,
        DOCUMENTO,
        ("Aviso", &["texto:String"]),
    ],
    ..EVENTS_MAIL
};

/// [`EVENTS_MAIL`] on the `kafka` transport — each mail is a consumer group of its own — and a
/// scheduled task read in a zone (Fase 40), its loop next to the relay and the consumers. Plus a
/// consumer and a task without `--usa`: a bare struct, their work still to write.
pub(super) const KAFKA_ALL: Scenario = Scenario {
    name: "kafka_all",
    events: Some("kafka"),
    consumers: &[
        (
            "notify_new_producto",
            &["producto_creado", "producto_published"],
            &["obtener_producto", "listar_productos"],
        ),
        ("auditar_producto", &["producto_borrado"], &[]),
        // 54.6: a consumer named as the use case it calls, and a task below: their structs and the
        // traits share the name.
        (
            "obtener_producto",
            &["producto_creado"],
            &["obtener_producto"],
        ),
    ],
    scheduled: &[
        ("listar_productos", "0 6 * * *", None, &["listar_productos"]),
        (
            "resumen_semanal",
            "0 9 * * 1",
            Some("Europe/Madrid"),
            &["obtener_producto"],
        ),
        ("cerrar_dia", "0 0 * * *", None, &[]),
    ],
    ..EVENTS_MAIL
};

/// `puerto nuevo --db --eventos db` and nothing else: the worker has to build before the first
/// scaffold (it named `infrastructure::db`, which only a scaffold declared). No `query!`, but its
/// worker's `limpiar_registros` test (Fase 40.3) is a `#[sqlx::test]` over the project's
/// migrations, and its API opens the pool at startup: it runs under `make test/db`.
pub(super) const EVENTS_FRESH: Scenario = Scenario {
    name: "events_fresh",
    // `--sin-web` regenerates `bootstrap.rs` as `puerto nuevo` leaves it: with en vivo on the pool
    // (0.34; the template's own `bootstrap.rs` has neither).
    no_web: true,
    use_cases: &[],
    transitions: &[],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    entities: &[],
    ..EVENTS_DB
};

/// Two mails in a project without a database (Phase 14.3): every field type a mail can carry, the
/// `mail` blocks of both `lib.rs` opened by the first and extended by the second, `puerto-correo`
/// and its fakes, and each mail's render tests.
pub(super) const MAIL: Scenario = Scenario {
    name: "mail",
    db: false,
    events: None,
    auth: None,
    access: &[],
    no_demo: false,
    no_web: true,
    shared_vos: &[],
    mails: &[
        (
            "welcome",
            &["name:String", "plan:opt:String", "seats:i64"],
            &[],
            None,
        ),
        (
            "receipt",
            &[
                "pedido_id:Uuid",
                "paid_at:DateTime",
                "total:f64",
                "gift:bool",
                "note:opt:String",
                "points:opt:i64",
                "express:opt:bool",
                "discount:opt:f64",
                "shipped_at:opt:DateTime",
            ],
            &[],
            None,
        ),
    ],
    use_cases: &[],
    transitions: &[],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    contexts: &[],
    entities: &[],
    shapes: &[],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[],
    tools: &[],
};

/// Fase 38: one file and a list of them.
const DOCUMENTO: (&str, &[&str]) = (
    "Documento",
    &["titulo:String", "portada:fichero", "anexos:vec:fichero"],
);

/// `puerto nuevo --auth oidc` (Phase 16.4): the `User` entity in memory, the provisioning
/// authenticator and its tests, `GET /me` in the spec the frontend is typed from, Keycloak in a
/// `docker-compose.yml` of its own. The Saludo demo is `public`. Two scaffolds: protected routes
/// (`BearerAuth`, `actor`, 401/403/503) and the route tests that prove them.
/// Fase 38: files on an entity — one (`portada`) and a list (`anexos`) — with their use cases, their
/// routes and the store from `FICHEROS_URL`.
pub(super) const FILES: Scenario = Scenario {
    name: "files",
    db: false,
    events: None,
    auth: None,
    access: &[],
    no_demo: true,
    no_web: false,
    shared_vos: &[],
    mails: &[],
    use_cases: &[],
    transitions: &[],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    contexts: &[],
    entities: &[DOCUMENTO],
    shapes: &[],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[],
    tools: &[],
};

const AUTH_PRODUCTO: (&str, &[&str]) = (
    "Producto",
    &[
        "name:Name:String",
        "sku:String!",
        "price:i64",
        "status:Status:enum:Draft/Live",
    ],
);

const AUTH_PEDIDO: (&str, &[&str]) = ("Pedido", &["total:i64", "comprador_id:Uuid"]);

pub(super) const AUTH_OIDC: Scenario = Scenario {
    name: "auth_oidc",
    db: false,
    events: None,
    auth: Some("oidc"),
    no_demo: false,
    no_web: false,
    shared_vos: &[],
    mails: &[],
    // Protected by default: its params carry the caller.
    use_cases: &[("Producto", "publish_producto")],
    // 27.12: a transition that needs two roles, and one any caller with a session can make.
    transitions: &[
        (
            "Producto",
            "retirar",
            None,
            &["admin", "owner"],
            false,
            false,
        ),
        // 28.2: Pedido is owned, so its buyer pays it; only `admin` refunds it.
        ("Pedido", "pagar", None, &[], false, false),
        ("Pedido", "reembolsar", None, &["admin"], false, true),
    ],
    entity_events: &[],
    // 27.13: a use case only the backend calls — no caller, no field in ApiPedido.
    internal_use_cases: &[("Pedido", "close_pedido")],
    consumers: &[],
    contexts: &[],
    entities: &[AUTH_PRODUCTO, AUTH_PEDIDO],
    // Producto: public reads, two roles on one route, a protected route with no role. Pedido: every
    // route protected, its list and its detail for `admin` only (27.8: the menu hides it, creating
    // goes to the panel).
    access: &[
        (
            "Producto",
            &["listar_productos", "obtener_producto"],
            &[
                "crear_producto=admin",
                "borrar_producto=admin",
                "borrar_producto=owner",
            ],
        ),
        (
            "Pedido",
            &[],
            &[
                "listar_pedidos=admin",
                "obtener_pedido=admin",
                "borrar_pedido=admin",
            ],
        ),
    ],
    // 28.2: its buyer does not delete it, only `admin` does.
    role_only: &[("Pedido", &["borrar_pedido"])],
    // 27.18: a Pedido is its buyer's — or admin's, the role of its detail.
    shapes: &[("Pedido", &[], &[], &[], &[], &[], Some("comprador_id"))],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[],
    tools: &[],
};

/// Phase 20.6: what canasta has — references on a web slice of an auth project. The detail screen
/// loads each reference's label through its target's repository, so its tests (the role ones
/// included) hand it the targets.
pub(super) const REFERENCES_AUTH: Scenario = Scenario {
    name: "references_auth",
    db: false,
    events: None,
    auth: Some("oidc"),
    no_demo: true,
    no_web: false,
    shared_vos: &[],
    mails: &[],
    use_cases: &[],
    transitions: &[
        (
            "PresupuestoReparacion",
            "reabrir",
            None,
            &["admin"],
            false,
            false,
        ),
        ("Anuncio", "archivar", None, &[], false, false),
    ],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    // Fase 30: a team's manager is a user, a player's scout may be one.
    contexts: &[],
    entities: &[
        (
            "Equipo",
            &[
                "nombre:String",
                "responsable_id:ref:Usuario",
                // Fase 32: a set of users.
                "miembros:vec:ref:Usuario",
            ],
        ),
        (
            "Jugador",
            &[
                "equipo_id:ref:Equipo",
                "dorsal:i64",
                "email:String",
                "ojeador_id:ref:opt:Usuario",
            ],
        ),
        // 44.3, 43.3: the server sets every field, and nothing is typed in its form.
        ("Marca", &["propietario_id:Uuid"]),
        ("Favorito", &["propietario_id:Uuid", "equipo_id:ref:Equipo"]),
        // A name so long that Biome splits every line of its screens that carries it.
        (
            "ReparacionElectrodomestico",
            &["titulo:String", "propietario_id:Uuid"],
        ),
        // The same for what an enum, a file, a long reference and a transition add to them.
        (
            "PresupuestoReparacion",
            &[
                "prioridad:Prioridad:enum:Alta/Baja",
                "reparacion_electrodomestico_id:ref:ReparacionElectrodomestico",
                "foto:fichero",
                "propietario_id:Uuid",
            ],
        ),
        // Shorter: its form's load is longer than its list's, which calls the targets `objetivos`.
        (
            "OrdenTrabajo",
            &[
                "titulo:String",
                "prioridad:Prioridad:enum:Alta/Baja",
                "origen_id:ref:opt:OrdenTrabajo",
                "fecha_prevista_de_entrega:opt:DateTime",
            ],
        ),
        DOCUMENTO,
        // 46.2: written once by its owner; only edited, by a role; and one only its transition writes.
        (
            "Valoracion",
            &[
                "equipo_id:ref:Equipo",
                "texto:String",
                "estado:Estado:enum:Publicada/Oculta",
                "autor_id:Uuid",
            ],
        ),
        (
            "AjusteEquipo",
            &[
                "equipo_id:ref:Equipo",
                "tema:String",
                "avisos:bool",
                "origen_id:ref:opt:AjusteEquipo",
            ],
        ),
        ("Anuncio", &["equipo_id:ref:Equipo", "titulo:String"]),
    ],
    // Equipo's detail for `admin` only (27.8): creating one goes to its list.
    access: &[
        (
            "Jugador",
            &["listar_jugadores", "obtener_jugador"],
            &["actualizar_jugador=admin", "borrar_jugador=admin"],
        ),
        ("Equipo", &[], &["obtener_equipo=admin"]),
        (
            "ReparacionElectrodomestico",
            &[],
            &["crear_reparacion_electrodomestico=admin"],
        ),
        (
            "PresupuestoReparacion",
            &[],
            &["actualizar_presupuesto_reparacion=admin"],
        ),
        // Fase 38: anyone downloads, only `editor` uploads and removes.
        (
            "Documento",
            &["listar_documentos", "obtener_documento"],
            &["actualizar_documento=editor"],
        ),
        ("AjusteEquipo", &[], &["actualizar_ajuste_equipo=admin"]),
    ],
    // canasta: one shirt number per team, listed by number; a player's email for signed-in callers.
    shapes: &[
        (
            "Jugador",
            &["equipo_id,dorsal"],
            &["-dorsal"],
            &["email"],
            &[],
            &[],
            None,
        ),
        ("Marca", &[], &[], &[], &[], &[], Some("propietario_id")),
        ("Favorito", &[], &[], &[], &[], &[], Some("propietario_id")),
        (
            "ReparacionElectrodomestico",
            &[],
            &[],
            &[],
            &[],
            &[],
            Some("propietario_id"),
        ),
        (
            "PresupuestoReparacion",
            &[],
            &[],
            &[],
            &[],
            &[],
            Some("propietario_id"),
        ),
        (
            "Valoracion",
            &[],
            &[],
            &[],
            &["estado=Publicada"],
            &[],
            Some("autor_id"),
        ),
        ("AjusteEquipo", &[], &[], &[], &["avisos=true"], &[], None),
    ],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[
        ("Valoracion", &["actualizar"]),
        ("AjusteEquipo", &["crear", "borrar"]),
        ("Anuncio", &["crear", "actualizar", "borrar"]),
    ],
    tools: &[],
};

/// [`AUTH_OIDC`] with a database: `PgUserRepository` over runtime-checked queries (no query cache
/// needed) and the `usuarios` migration; its `#[sqlx::test]`s run under `make test/db`. Without the
/// demo: the strip once undid auth's module declarations.
pub(super) const AUTH_OIDC_DB: Scenario = Scenario {
    name: "auth_oidc_db",
    db: true,
    no_demo: true,
    no_web: true,
    // 36.2: the whole list of Pedidos, only to `admin` — in [`AUTH_OIDC`], each buyer lists theirs.
    // [`AUTH_LOCAL`] inherits it: the menu hides the list from who lacks the role.
    role_only: &[("Pedido", &["borrar_pedido", "listar_pedidos"])],
    ..AUTH_OIDC
};

/// [`AUTH_OIDC_DB`]'s rules, [`REFERENCES_AUTH`]'s references and an owned Documento on Postgres: the
/// unique over a reference and a number is a partial index, and the owner (or `admin`) is who
/// uploads, downloads and removes the files.
pub(super) const AUTH_DB: Scenario = Scenario {
    name: "auth_db",
    entities: &[
        AUTH_PRODUCTO,
        AUTH_PEDIDO,
        (
            "Equipo",
            &[
                "nombre:String",
                "responsable_id:ref:Usuario",
                // Fase 32: a set of users.
                "miembros:vec:ref:Usuario",
            ],
        ),
        (
            "Jugador",
            &[
                "equipo_id:ref:Equipo",
                "dorsal:i64",
                "email:String",
                "ojeador_id:ref:opt:Usuario",
            ],
        ),
        ("Marca", &["propietario_id:Uuid"]),
        ("Favorito", &["propietario_id:Uuid", "equipo_id:ref:Equipo"]),
        (
            "Documento",
            &[
                "titulo:String",
                "autor_id:Uuid",
                "portada:fichero",
                "anexos:vec:fichero",
            ],
        ),
    ],
    access: &[
        (
            "Producto",
            &["listar_productos", "obtener_producto"],
            &[
                "crear_producto=admin",
                "borrar_producto=admin",
                "borrar_producto=owner",
            ],
        ),
        (
            "Pedido",
            &[],
            &[
                "listar_pedidos=admin",
                "obtener_pedido=admin",
                "borrar_pedido=admin",
            ],
        ),
        (
            "Jugador",
            &["listar_jugadores", "obtener_jugador"],
            &["actualizar_jugador=admin", "borrar_jugador=admin"],
        ),
        ("Equipo", &[], &["obtener_equipo=admin"]),
        ("Documento", &[], &["actualizar_documento=admin"]),
    ],
    shapes: &[
        ("Pedido", &[], &[], &[], &[], &[], Some("comprador_id")),
        (
            "Jugador",
            &["equipo_id,dorsal"],
            &["-dorsal"],
            &["email"],
            &[],
            &[],
            None,
        ),
        ("Marca", &[], &[], &[], &[], &[], Some("propietario_id")),
        ("Favorito", &[], &[], &[], &[], &[], Some("propietario_id")),
        ("Documento", &[], &[], &[], &[], &[], Some("autor_id")),
    ],
    ..AUTH_OIDC_DB
};

const ORDER_PEDIDO: (&str, &[&str]) = (
    "Pedido",
    &[
        "cliente_id:ref:Cliente",
        "estado:Estado:enum:Abierto/Cerrado",
        "albaran:fichero",
    ],
);

/// Two value objects named as Pedido's and its own reference: a module each keeps them apart.
const ORDER_LINEA: (&str, &[&str]) = (
    "LineaPedido",
    &[
        "pedido_id:ref:Pedido",
        "cantidad:Cantidad:i64",
        "estado:Estado:enum:Pendiente/Servida",
        "origen_id:ref:opt:LineaPedido",
        "foto:fichero",
    ],
);

const ORDER_FACTURA: (&str, &[&str]) = (
    "Factura",
    &[
        "pedido_id:ref:Pedido",
        "numero:String!",
        "lineas:vec:ref:LineaPedido",
        "emitida_en:opt:DateTime",
    ],
);

/// Fase 51: `pedido` with its entity and two more in a module each, and `ventas`, which has none of
/// its name; references inside a context, across two, and to itself. In memory, with screens.
pub(super) const CONTEXTS: Scenario = Scenario {
    name: "contexts",
    no_demo: true,
    contexts: &[
        ("LineaPedido", "pedido"),
        ("NotaPedido", "pedido"),
        ("Factura", "ventas"),
        ("Recibo", "ventas"),
    ],
    entities: &[
        ("Cliente", &["nombre:String"]),
        ORDER_PEDIDO,
        ORDER_LINEA,
        (
            "NotaPedido",
            &["linea_pedido_id:ref:LineaPedido", "texto:String"],
        ),
        ORDER_FACTURA,
        ("Recibo", &["factura_id:ref:Factura", "importe:i64"]),
    ],
    use_cases: &[
        ("LineaPedido", "duplicar_linea_pedido"),
        ("Factura", "enviar_factura"),
    ],
    transitions: &[
        ("LineaPedido", "servir", None, &[], false, false),
        ("Pedido", "cerrar", None, &[], false, false),
    ],
    ..FILES
};

/// [`CONTEXTS`] on Postgres with events and auth, and what the worker names of each: a consumer over
/// two entities of a context and one of another, a mail, a notification and a scheduled task.
pub(super) const CONTEXTS_DB: Scenario = Scenario {
    name: "contexts_db",
    db: true,
    events: Some("db"),
    auth: Some("oidc"),
    no_web: true,
    entities: &[
        ("Cliente", &["nombre:String"]),
        ORDER_PEDIDO,
        ORDER_LINEA,
        (
            "NotaPedido",
            &[
                "linea_pedido_id:ref:LineaPedido",
                "texto:String",
                "autor_id:Uuid",
            ],
        ),
        ORDER_FACTURA,
        (
            "Recibo",
            &[
                "factura_id:ref:Factura",
                "importe:i64",
                "pagador_id:ref:Usuario",
            ],
        ),
    ],
    access: &[("LineaPedido", &[], &["borrar_linea_pedido=admin"])],
    shapes: &[("NotaPedido", &[], &[], &[], &[], &[], Some("autor_id"))],
    transitions: &[
        (
            "LineaPedido",
            "servir",
            Some("linea_pedido_servida"),
            &["admin"],
            false,
            false,
        ),
        ("Factura", "anular", None, &[], true, false),
    ],
    entity_events: &[("Factura", "factura_reclamada")],
    internal_use_cases: &[("NotaPedido", "archivar_notas")],
    consumers: &[(
        "preparar_envio",
        &["linea_pedido_servida", "pedido_creado", "factura_creado"],
        &["obtener_linea_pedido", "listar_facturas"],
    )],
    mails: &[(
        "factura_lista",
        &[],
        &["factura_creado", "factura_reclamada"],
        Some("numero"),
    )],
    notifications: &[("recibo_nuevo", &["recibo_creado"], "pagador_id")],
    scheduled: &[(
        "reclamar_facturas",
        "0 9 * * 1",
        None,
        &["listar_facturas", "listar_lineas_pedido"],
    )],
    ..CONTEXTS
};

/// `puerto nuevo --db --auth local` (Phase 16.6, 16.7): accounts and sessions in Postgres — the
/// local use cases, `/auth/*`, `SesionesPostgres` as the authenticator, the users and auth migrations —
/// the same access rules on two scaffolds as [`AUTH_OIDC`], and the frontend that signs in with a
/// password.
pub(super) const AUTH_LOCAL: Scenario = Scenario {
    name: "auth_local",
    auth: Some("local"),
    no_web: false,
    // 43.1: `actualizar_perfil` and `logout` are also use cases of `usuario`.
    entities: &[AUTH_PRODUCTO, AUTH_PEDIDO, ("Perfil", &["apodo:String"])],
    use_cases: &[("Producto", "publish_producto"), ("Perfil", "logout")],
    // Fase 53: one of each effect. A public list, a tool named as its use case, two use cases of two
    // contexts, two roles, and a deletion only `admin` reaches.
    tools: &[
        ("ver_catalogo", &["listar_productos"], None),
        ("publish_producto", &["publish_producto"], None),
        (
            "pagar_mi_pedido",
            &["listar_pedidos", "pagar_pedido", "obtener_producto"],
            None,
        ),
        (
            "retirar_del_catalogo",
            &["retirar_producto"],
            Some(puerto_toml::Effect::Confirm),
        ),
        (
            "borrar_un_pedido",
            &["obtener_pedido", "borrar_pedido"],
            None,
        ),
    ],
    ..AUTH_OIDC_DB
};

/// `puerto nuevo --auth oidc --portada` with every block that is not a default one installed
/// (Fase 26, ADR-0028): each variant keeps its slot's contract, so the frontend still typechecks,
/// lints and passes the template's tests. Without a database: it runs in `make test/full`.
pub(super) const WEB_BLOCKS: Scenario = Scenario {
    name: "web_blocks",
    role_only: &[],
    portada: Some("/panel"),
    notifications: &[],
    scheduled: &[],
    blocks: &[
        "acceso/centrado",
        "marco/superior",
        "panel/resumen",
        "perfil/banda",
        "tema/miel",
        "portada/producto",
        "cabecera/dividida",
        // 27.20: the public list of Producto, on the portada.
        "escaparate/tarjetas Producto",
    ],
    ..AUTH_OIDC
};

/// Local accounts under a portada: `/login` and `/registro` beside it in `main.tsx`, the sign-in
/// going back to the app. Nothing generated yet, so no role either: `ROLES` is an empty list. Needs
/// Postgres (`make test/db`).
pub(super) const WEB_BLOCKS_LOCAL: Scenario = Scenario {
    name: "web_blocks_local",
    role_only: &[],
    portada: Some("/panel"),
    notifications: &[],
    scheduled: &[],
    blocks: &["acceso/centrado", "portada/producto"],
    entities: &[],
    use_cases: &[],
    internal_use_cases: &[],
    transitions: &[],
    access: &[],
    shapes: &[],
    tools: &[],
    ..AUTH_LOCAL
};

/// Generates the project, applies the scenario, and asserts the result compiles, **passes its own
/// `task lint`** and **its tests pass**. `cargo check` is not enough: T-01 only broke test targets,
/// and every generated project ships a `task lint` with `-D warnings` that a fresh `puerto nuevo`
/// used to fail.
fn assert_scenario_compiles(scenario: &Scenario) {
    assert_edited_scenario_compiles(scenario, |_| {});
}

/// [`assert_scenario_compiles`], with `edit` applied to the project before it builds.
fn assert_edited_scenario_compiles(scenario: &Scenario, edit: impl FnOnce(&Path)) {
    let dir = scenario_workspace(scenario.name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    let output = generate_project(&format!("compile-{}", scenario.name), &dir).unwrap();
    apply_scenario(scenario, &output);
    edit(&output);
    assert_generated_project_is_clean(&output, scenario.name, &[]);
    cleanup(&dir);
}

/// Applies the scenario's shared VOs, entities and custom use cases to a generated project.
pub(super) fn apply_scenario(scenario: &Scenario, output: &Path) {
    if scenario.db {
        crate::generators::project::apply_db_to_new_project(output).unwrap();
    }
    if let Some(transport) = scenario.events {
        scaffold::apply_events_to_new_project(output, transport).unwrap();
    }
    // `puerto nuevo`'s order: auth last, after the strips.
    if scenario.no_demo {
        scaffold::apply_no_demo(output).unwrap();
    }
    if scenario.no_web {
        scaffold::apply_no_web(output).unwrap();
    } else {
        crate::generators::project::keep_web_blocks(output).unwrap();
    }
    if let Some(path) = scenario.portada {
        crate::generators::project::apply_portada(output, path).unwrap();
    }
    if let Some(mode) = scenario.auth {
        crate::generators::auth::apply_auth_to_new_project(output, mode).unwrap();
    }
    crate::generators::project::write_journeys(output).unwrap();
    // `puerto nuevo`, and every later command that writes Rust, ends with `cargo fmt`: the next
    // step's patchers read formatted code, as they do for a user.
    let format = || crate::generators::format::format_project(output).unwrap();
    format();

    for (vo_name, inner, example) in scenario.shared_vos {
        if inner.contains(':') {
            let fields: Vec<String> = inner.split_whitespace().map(str::to_string).collect();
            scaffold::run_composite_value_object(vo_name, &fields, *example, output).unwrap();
        } else {
            scaffold::run_value_object(vo_name, inner, *example, output).unwrap();
        }
    }

    let shared_vos = puerto_toml::read(output).unwrap().value_object;

    for (entity, field_args) in scenario.entities {
        let parsed: Vec<puerto_toml::Field> = field_args
            .iter()
            .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
            .collect();
        let fields = puerto_toml::apply_shared_vo_inference(parsed, &shared_vos);
        crate::generators::types::validate_fields(&fields).unwrap();
        let access = scenario
            .access
            .iter()
            .find(|(name, _, _)| name == entity)
            .map(|(_, public, roles)| {
                let strings =
                    |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
                let role_only = scenario
                    .role_only
                    .iter()
                    .find(|(name, _)| name == entity)
                    .map(|(_, ucs)| strings(ucs))
                    .unwrap_or_default();
                scaffold::ScaffoldAccess::from_args(&strings(public), &strings(roles))
                    .unwrap()
                    .with_role_only(&role_only)
            })
            .unwrap_or_default();
        let shape = scenario
            .shapes
            .iter()
            .find(|(name, ..)| name == entity)
            .map(|(_, uniques, order, private, defaults, generated, owner)| {
                let strings =
                    |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
                scaffold::EntityShape::from_args(
                    &strings(uniques),
                    &strings(order),
                    &strings(private),
                )
                .with_server_set(&strings(defaults), &strings(generated))
                .with_owner(owner.map(str::to_string))
            })
            .unwrap_or_default()
            .with_context(
                scenario
                    .contexts
                    .iter()
                    .find(|(name, _)| name == entity)
                    .map(|(_, context)| context.to_string()),
            )
            .with_left_out(
                &scenario
                    .left_out
                    .iter()
                    .find(|(name, _)| name == entity)
                    .map(|(_, verbs)| verbs.iter().map(|v| v.to_string()).collect::<Vec<_>>())
                    .unwrap_or_default(),
            );
        scaffold::run_scaffold_with_options(
            entity,
            output,
            &fields,
            OverwritePolicy::Ask,
            &access,
            &shape,
        )
        .unwrap();
        format();
    }

    for (entity, action) in scenario.use_cases {
        scaffold::run_use_case(entity, action, output).unwrap();
        format();
    }

    for (entity, action) in scenario.internal_use_cases {
        scaffold::run_use_case_with(entity, action, true, output).unwrap();
        format();
    }

    for (entity, verb, event, roles, internal, role_only) in scenario.transitions {
        let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
        scaffold::run_generate_transition(
            entity, verb, *event, &roles, *internal, *role_only, output,
        )
        .unwrap();
        format();
    }

    for (entity, event) in scenario.entity_events {
        scaffold::run_generate_event(entity, event, output).unwrap();
        format();
    }

    for (name, events, uses) in scenario.consumers {
        let strings = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        scaffold::run_generate_consumer_with(name, &strings(events), &strings(uses), output)
            .unwrap();
        format();
    }

    for (name, field_args, on, to) in scenario.mails {
        let field_args: Vec<String> = field_args.iter().map(|f| f.to_string()).collect();
        let on: Vec<String> = on.iter().map(|e| e.to_string()).collect();
        scaffold::run_generate_mail_on(name, &field_args, &on, *to, output).unwrap();
        format();
    }

    for (name, on, to) in scenario.notifications {
        let on: Vec<String> = on.iter().map(|e| e.to_string()).collect();
        scaffold::run_generate_notification(name, &on, to, output).unwrap();
        format();
    }

    for (name, cron, zone, uses) in scenario.scheduled {
        let uses: Vec<String> = uses.iter().map(|u| u.to_string()).collect();
        scaffold::run_generate_scheduled_task(name, cron, *zone, &uses, output).unwrap();
        format();
    }

    for (name, uses, effect) in scenario.tools {
        let uses: Vec<String> = uses.iter().map(|u| u.to_string()).collect();
        scaffold::run_generate_tool(name, &uses, *effect, output).unwrap();
        format();
    }

    for block in scenario.blocks {
        // A block that shows an entity names it after a space: `escaparate/tarjetas Producto`.
        let (id, entity) = block
            .split_once(' ')
            .map_or((*block, None), |(id, entity)| (id, Some(entity)));
        crate::generators::blocks::run_install_for(id, entity, output, OverwritePolicy::Force)
            .unwrap();
    }
}

#[test]
#[ignore = "slow: compiles and tests a generated project"]
fn compiles_with_every_type_and_value_object() {
    assert_edited_scenario_compiles(&EVERY_TYPE, |output| {
        write_order_test(
            output,
            "Case",
            "due_at",
            "#[tokio::test]\nasync fn",
            "",
            "RepositorioCaseEnMemoria::new()",
            "",
        );
    });
}

/// 52.4: a test in the project of a list ordered by `-{descending}, views`: the rows without a value
/// go last both ways, though they are the newest. `uniques` tells its rows apart.
fn write_order_test(
    output: &Path,
    entity: &str,
    descending: &str,
    test: &str,
    args: &str,
    repository: &str,
    uniques: &str,
) {
    let snake = crate::generators::naming::pascal_to_snake(entity);
    let src = format!(
        r#"use chrono::{{Duration, Utc}};
use dominio_{snake}::pruebas::madres::Madre{entity};
use dominio_{snake}::repositorio::Repositorio{entity};
use infra_{snake}::repositorio::*;
use puerto_nucleo::PeticionPagina;

{test} deberia_dejar_al_final_lo_que_no_tiene_valor({args}) {{
    let repositorio = {repository};
    let hoy = Utc::now();
    let manana = hoy + Duration::days(1);
    let filas = [
        (Some(hoy), None),
        (Some(manana), Some(2)),
        (Some(manana), Some(1)),
        (Some(manana), None),
        (None, Some(1)),
    ];
    let mut ids = vec![];
    for (i, (fecha, views)) in filas.into_iter().enumerate() {{
        let mut fila = Madre{entity}::aleatorio();
        fila.creado_en = hoy + Duration::seconds(i as i64);
        fila.{descending} = fecha;
        fila.views = views;
        {uniques}
        repositorio.guardar(&fila).await.unwrap();
        ids.push(fila.id);
    }}

    let pagina = repositorio
        .buscar_todos(PeticionPagina::default())
        .await
        .unwrap();

    let listados: Vec<_> = pagina.elementos.iter().map(|fila| fila.id).collect();
    assert_eq!(listados, [ids[2], ids[1], ids[3], ids[0], ids[4]]);
}}
"#
    );
    let tests = output.join(format!("contextos/{snake}/infraestructura/tests"));
    fs::create_dir_all(&tests).unwrap();
    fs::write(tests.join("orden.rs"), src).unwrap();
    crate::generators::format::format_project(output).unwrap();
}

#[test]
#[ignore = "slow: compiles and tests a generated project"]
fn compiles_with_several_entities_in_a_context() {
    assert_scenario_compiles(&CONTEXTS);
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_several_entities_in_a_context_compile_lint_and_pass_integration_tests() {
    assert_postgres_scenario_is_clean(&CONTEXTS_DB, "puerto_matrix_contexts");
}

#[test]
#[ignore = "slow: compiles and tests a generated project"]
fn compiles_with_references_between_entities() {
    assert_scenario_compiles(&REFERENCES);
}

#[test]
#[ignore = "slow: compiles and tests a generated project"]
fn compiles_with_domain_first_layered_flow_and_fields() {
    // T-06: `generate domain -- fields` persists the fields, so the three later layered commands
    // read them back from puerto.toml. Before, every one of them was field-blind and this flow
    // could only ever produce the default `name: String`.
    let dir = scenario_workspace("layered_fields");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    let output = generate_project("compile-layered-fields", &dir).unwrap();

    let fields: Vec<puerto_toml::Field> = [
        "amount:i64",
        "reference:Reference:String",
        "note:opt:String",
    ]
    .iter()
    .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
    .collect();

    // Formatted after each step, like the CLI: `cargo fmt` fails if the workspace does not load.
    let format = || crate::generators::format::format_project(&output).unwrap();
    format();
    scaffold::run_generate_domain("Factura", &output, &fields).unwrap();
    format();
    scaffold::run_generate_application("Factura", &output, OverwritePolicy::Ask).unwrap();
    format();
    scaffold::run_generate_repository("Factura", &output, OverwritePolicy::Ask).unwrap();
    format();
    scaffold::run_generate_presentation("Factura", &output, OverwritePolicy::Ask).unwrap();
    format();
    // The flow's last step in a web project: `generado/*` routes Factura from here on.
    scaffold::run_generate_web("Factura", &output, OverwritePolicy::Ask).unwrap();
    // One left half way, with a use case of its own: the project compiles without it (47.1).
    scaffold::run_generate_domain("Albaran", &output, &fields).unwrap();
    scaffold::run_generate_application("Albaran", &output, OverwritePolicy::Ask).unwrap();
    scaffold::run_use_case("Albaran", "archivar_albaran", &output).unwrap();
    format();

    assert_generated_project_is_clean(&output, "layered_fields", &[]);

    cleanup(&dir);
}

// ── T-13: review fixes — matrix gaps ──────────────────────────────────────

#[test]
#[ignore = "slow: compiles and tests a generated project"]
fn compiles_with_mails_and_renders_their_templates() {
    assert_scenario_compiles(&MAIL);
}

// ── Phase 9: the web frontend ─────────────────────────────────────────────

#[test]
#[ignore = "slow: compiles a generated project, then installs, lints and tests its frontend"]
fn web_shell_passes_its_own_checks() {
    let dir = scenario_workspace("web_shell");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    let output = generate_project("compile-web-shell", &dir).unwrap();
    // What `puerto nuevo` does last.
    crate::generators::format::format_project(&output).unwrap();
    assert_generated_project_is_clean(&output, "web_shell", &[]);

    cleanup(&dir);
}

#[test]
#[ignore = "slow: compiles a generated project, then installs, lints and tests its frontend"]
fn every_block_passes_the_checks_of_its_slot() {
    assert_scenario_compiles(&WEB_BLOCKS);
}

#[test]
#[ignore = "slow: compiles a generated project, then installs, lints and tests its frontend"]
fn compiles_references_on_the_web_slice_of_an_auth_project() {
    assert_scenario_compiles(&REFERENCES_AUTH);
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_fresh_events_project_compiles_lints_and_passes_its_tests() {
    assert_postgres_scenario_is_clean(&EVENTS_FRESH, "puerto_matrix_events_fresh");
}

#[test]
#[ignore = "slow: compiles a generated project, then installs, lints and tests its frontend"]
fn compiles_with_files_on_an_entity() {
    assert_scenario_compiles(&FILES);
}

/// `PUERTO_TEST_DATABASE_URL` — a Postgres server URL **without** a database name, e.g.
/// `postgres://postgres:pg@localhost:25432`. `make test/db` starts one in Docker and sets it.
pub(super) fn test_database_server() -> Option<String> {
    std::env::var("PUERTO_TEST_DATABASE_URL")
        .ok()
        .map(|u| u.trim_end_matches('/').to_string())
        .filter(|u| !u.is_empty())
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_project_with_every_type_compiles_lints_and_passes_integration_tests() {
    // Nothing in the matrix generated a `--db` project, which is how `HashMap` columns, the Pg
    // repository test imports, timestamp round-trips and `unique` seeds all shipped broken.
    assert_edited_postgres_scenario_is_clean(&POSTGRES_EVERY_TYPE, "puerto_matrix", |output| {
        write_order_test(
            output,
            "Producto",
            "expires_at",
            "#[sqlx::test(migrator = \"migrador::MIGRADOR\")]\nasync fn",
            "pool: sqlx::PgPool",
            "RepositorioProductoPostgres::new(pool)",
            "fila.sku = i.to_string();\nfila.price = i as i64;",
        );
    });
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_oidc_auth_project_compiles_lints_and_passes_integration_tests() {
    assert_postgres_scenario_is_clean(&AUTH_DB, "puerto_matrix_auth_db");
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_local_auth_project_compiles_lints_and_passes_integration_tests() {
    assert_postgres_scenario_is_clean(&AUTH_LOCAL, "puerto_matrix_auth_local");
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_local_auth_under_a_portada_compiles_lints_and_passes_integration_tests() {
    assert_postgres_scenario_is_clean(&WEB_BLOCKS_LOCAL, "puerto_matrix_web_blocks_local");
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_oidc_auth_events_project_compiles_lints_and_passes_integration_tests() {
    assert_postgres_scenario_is_clean(&AUTH_OIDC_EVENTS, "puerto_matrix_auth_oidc_events");
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_events_project_with_mails_compiles_lints_and_passes_its_tests() {
    // Phases 13.3 and 14.4: the units of work, the outbox, the mail consumers and their registry
    // wiring — a taken `unique` writes neither the entity nor its event.
    assert_postgres_scenario_is_clean(&EVENTS_ALL, "puerto_matrix_events_all");
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/kafka`"]
fn kafka_events_project_with_mails_compiles_lints_and_passes_its_tests() {
    // The worker against `puerto-kafka`, and the outbox migration without `entregas_eventos`. No
    // broker is needed to build and test it.
    assert_postgres_scenario_is_clean(&KAFKA_ALL, "puerto_matrix_kafka_all");
}

/// A `--db` scenario against a real database: `query!` checks its SQL at compile time, so the
/// schema has to exist before the project builds.
fn assert_postgres_scenario_is_clean(scenario: &Scenario, database: &str) {
    assert_edited_postgres_scenario_is_clean(scenario, database, |_| {});
}

/// [`assert_postgres_scenario_is_clean`], with `edit` applied to the project before it builds —
/// what a user writes by hand after the generators.
pub(super) fn assert_edited_postgres_scenario_is_clean(
    scenario: &Scenario,
    database: &str,
    edit: impl FnOnce(&Path),
) {
    let Some(server) = test_database_server() else {
        eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)");
        return;
    };
    let dir = scenario_workspace(scenario.name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    let output = generate_project(
        &format!("compile-{}", scenario.name.replace('_', "-")),
        &dir,
    )
    .unwrap();
    apply_scenario(scenario, &output);
    edit(&output);

    let database_url = format!("{server}/{database}");
    for args in [
        &["database", "drop", "-y"][..],
        &["database", "create"][..],
        &["migrate", "run", "--source", "migraciones"][..],
    ] {
        let status = std::process::Command::new("sqlx")
            .args(args)
            .env("DATABASE_URL", &database_url)
            .current_dir(&output)
            .status()
            .expect("sqlx CLI not found — cargo install sqlx-cli");
        assert!(status.success(), "`sqlx {}` failed", args.join(" "));
    }

    assert_generated_project_is_clean(
        &output,
        scenario.name,
        &[("DATABASE_URL", &database_url), ("SQLX_OFFLINE", "false")],
    );

    cleanup(&dir);
}

/// Runs `command` to its end and returns its stderr, or kills it once `limit` passes (`None`). A
/// binary that serves instead of failing at startup would otherwise hang the gate: `make test/db`
/// waited 8 hours on one in 0.34.
pub(super) fn output_within(
    command: &mut std::process::Command,
    limit: std::time::Duration,
) -> Option<std::process::Output> {
    let mut child = command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("failed to start the binary");
    let started = std::time::Instant::now();
    while child
        .try_wait()
        .expect("failed to wait on the binary")
        .is_none()
    {
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Some(
        child
            .wait_with_output()
            .expect("failed to read the binary's stderr"),
    )
}

#[test]
fn output_within_stops_a_process_that_outlives_its_limit() {
    let started = std::time::Instant::now();

    let output = output_within(
        std::process::Command::new("sleep").arg("30"),
        std::time::Duration::from_millis(200),
    );

    assert!(output.is_none());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn output_within_returns_the_stderr_of_a_process_that_ends_in_time() {
    let output = output_within(
        std::process::Command::new("sh").args(["-c", "echo caida >&2; exit 1"]),
        std::time::Duration::from_secs(30),
    );

    let output = output.expect("the process ended in time");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stderr), "caida\n");
}

// ── Fase 33.3: `generar campo` over code written by hand ──────────────────

/// `Articulo`, with a custom use case: `generar campo` adds two fields after the hand edits. And
/// `Aviso`, which loses its `obtener` before gaining one (52.2).
pub(super) const ADDED_FIELDS: Scenario = Scenario {
    name: "added_fields",
    db: false,
    events: None,
    auth: None,
    access: &[],
    no_demo: false,
    no_web: false,
    shared_vos: &[],
    mails: &[],
    use_cases: &[("Articulo", "rebajar_articulo")],
    transitions: &[],
    entity_events: &[],
    internal_use_cases: &[],
    consumers: &[],
    contexts: &[],
    entities: &[
        ("Articulo", &["titulo:String", "precio:i64"]),
        ("Aviso", &["texto:String"]),
    ],
    shapes: &[],
    role_only: &[],
    portada: None,
    notifications: &[],
    scheduled: &[],
    blocks: &[],
    left_out: &[("Aviso", &["crear", "actualizar", "borrar"])],
    tools: &[],
};

/// `Lote` in Postgres, and `Almacen` for the optional reference `generar campo` adds.
pub(super) const ADDED_FIELDS_DB: Scenario = Scenario {
    name: "postgres_added_fields",
    db: true,
    no_web: true,
    use_cases: &[],
    entities: &[
        ("Almacen", &["nombre:String"]),
        ("Lote", &["codigo:String", "cantidad:i64"]),
    ],
    left_out: &[],
    ..ADDED_FIELDS
};

/// What a user does after the generators: a business rule in the model, a line at the end of the
/// repository — then `puerto generar campo`, and the `cargo fmt` that ends every command.
fn add_fields_over_hand_edits(output: &Path, entity: &str, args: &[&str]) {
    let snake = crate::generators::naming::pascal_to_snake(entity);
    let modelo = output.join(format!("contextos/{snake}/dominio/src/modelo.rs"));
    let src = fs::read_to_string(&modelo).unwrap();
    let at = src.find("#[cfg(test)]").unwrap();
    let rule = format!(
        "impl {entity} {{\n    pub fn sin_cambios(&self) -> bool {{\n        self.creado_en == self.actualizado_en\n    }}\n}}\n\n"
    );
    fs::write(&modelo, format!("{}{rule}{}", &src[..at], &src[at..])).unwrap();
    let repositorio = output.join(format!(
        "contextos/{snake}/infraestructura/src/repositorio.rs"
    ));
    let src = fs::read_to_string(&repositorio).unwrap();
    fs::write(&repositorio, format!("{src}// escrito a mano\n")).unwrap();

    let fields: Vec<puerto_toml::Field> = args
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    crate::generators::add_field::run_add_fields(
        entity,
        output,
        &fields,
        &scaffold::EntityShape::default(),
    )
    .unwrap();
    crate::generators::format::format_project(output).unwrap();
    assert!(
        fs::read_to_string(&modelo)
            .unwrap()
            .contains("pub fn sin_cambios")
    );
}

/// 36.4 (ADR-0029): a dependency more for `crear_<entidad>` — the field in its `Impl`, one line in
/// the `caso_de_uso` of its tests and one in `casos.rs` — and nothing else to change.
fn give_crear_a_second_dependency(output: &Path, entity: &str) {
    let snake = crate::generators::naming::pascal_to_snake(entity);
    let edit = |rel: String, from: &str, to: &str| {
        let path = output.join(&rel);
        let src = fs::read_to_string(&path).unwrap();
        assert_eq!(src.matches(from).count(), 1, "{rel}: {from}\n{src}");
        fs::write(&path, src.replace(from, to)).unwrap();
    };
    let use_case = format!("contextos/{snake}/aplicacion/src/crear_{snake}.rs");
    edit(
        use_case.clone(),
        &format!("    pub repositorio: Arc<dyn Repositorio{entity}>,\n}}"),
        &format!(
            "    pub repositorio: Arc<dyn Repositorio{entity}>,\n    pub catalogo: Arc<dyn Repositorio{entity}>,\n}}"
        ),
    );
    edit(
        use_case,
        "            repositorio: Arc::new(repositorio),\n",
        &format!(
            "            repositorio: Arc::new(repositorio),\n            catalogo: Arc::new(MockRepositorio{entity}::new()),\n"
        ),
    );
    edit(
        format!("presentacion/cableado/src/{snake}/casos.rs"),
        &format!(
            "Crear{entity}Impl {{\n        repositorio: Arc::clone(&dependencias.repositorio),\n"
        ),
        &format!(
            "Crear{entity}Impl {{\n        repositorio: Arc::clone(&dependencias.repositorio),\n        catalogo: Arc::clone(&dependencias.repositorio),\n"
        ),
    );
}

/// 52.2: `Aviso` loses its `obtener`, its screens and that route, and gains an error of its own, where
/// `generar campo` puts the one of an enum.
fn leave_crud_behind(output: &Path) {
    super::partial_crud::lose_obtener(output, "Aviso");
    let edit = |file: &str, cuts: &[(&str, &str, &str)]| {
        let path = output.join("contextos/aviso").join(file);
        let mut src = fs::read_to_string(&path).unwrap();
        for (from, to, new) in cuts {
            let start = src.find(from).unwrap_or_else(|| panic!("{file}: {from}"));
            let end = start
                + src[start..]
                    .find(to)
                    .unwrap_or_else(|| panic!("{file}: {to}"));
            src.replace_range(start..end, new);
        }
        fs::write(path, src).unwrap();
    };
    edit(
        "rest/src/rutas.rs",
        &[
            (
                "use aplicacion_aviso::{",
                "use poem_openapi",
                "use aplicacion_aviso::listar_avisos::{ListarAvisos, ParamsListarAvisos};\n",
            ),
            (
                "    param::{Path, Query}",
                "    payload",
                "    param::Query,\n",
            ),
            ("{ErrorListar, ErrorObtener}", ";", "ErrorListar"),
            ("{DtoAviso, DtoPaginaAviso}", ";", "DtoPaginaAviso"),
            ("use uuid::Uuid;\n", "\nuse crate", ""),
            ("    pub obtener_aviso", "    pub listar", ""),
            ("    /// Obtiene", "    /// Lista", ""),
            (
                "    use aplicacion_aviso::{",
                "    use dominio",
                "    use aplicacion_aviso::listar_avisos::dobles::MockListarAvisos;\n",
            ),
            ("        obtener: Mock", "        listar", ""),
            (
                "                obtener_aviso",
                "                listar",
                "",
            ),
            (
                "    fn ruta_elemento",
                "    #[tokio::test]\n    async fn deberia_responder_200_con",
                "",
            ),
        ],
    );
    edit(
        "dominio/src/errores.rs",
        &[(
            "    Desconocido,\n}",
            "\n\nimpl",
            "    Desconocido,\n    /// Escrito a mano.\n    #[error(\"aviso.caducado\")]\n    Caducado,\n}",
        )],
    );
    let test = "\n    #[test]\n    fn deberia_mapear_caducado_a_409_con_su_codigo() {\n        let (status, _) = a_respuesta_error(ErrorAviso::Caducado);\n        assert_eq!(status, StatusCode::CONFLICT);\n    }\n}\n";
    edit(
        "rest/src/errores.rs",
        &[(
            "        ErrorAviso::Desconocido =>",
            "    };",
            "        ErrorAviso::Desconocido => StatusCode::INTERNAL_SERVER_ERROR,\n        ErrorAviso::Caducado => StatusCode::CONFLICT,\n",
        )],
    );
    let errores = output.join("contextos/aviso/rest/src/errores.rs");
    let src = fs::read_to_string(&errores).unwrap();
    fs::write(
        &errores,
        format!("{}{test}", src.strip_suffix("}\n").unwrap()),
    )
    .unwrap();
    crate::generators::format::format_project(output).unwrap();
}

#[test]
#[ignore = "slow: compiles a generated project, then installs, lints and tests its frontend"]
fn compiles_after_generar_campo_over_hand_written_code() {
    let dir = scenario_workspace(ADDED_FIELDS.name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("compile-added-fields", &dir).unwrap();
    apply_scenario(&ADDED_FIELDS, &output);

    give_crear_a_second_dependency(&output, "Articulo");
    // Fase 38: a file too — its use cases, its routes and its screens, over the hand edits.
    add_fields_over_hand_edits(
        &output,
        "Articulo",
        &["stock:i64", "nota:opt:String", "foto:fichero"],
    );
    let crear =
        fs::read_to_string(output.join("contextos/articulo/aplicacion/src/crear_articulo.rs"))
            .unwrap();
    assert!(
        crear.contains("pub catalogo:")
            && crear.contains("catalogo: Arc::new(MockRepositorioArticulo::new())"),
        "{crear}"
    );

    leave_crud_behind(&output);
    add_fields_over_hand_edits(
        &output,
        "Aviso",
        &["nivel:Nivel:enum:Alto/Bajo", "caduca_en:opt:DateTime"],
    );

    assert_generated_project_is_clean(&output, ADDED_FIELDS.name, &[]);
    cleanup(&dir);
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_generar_campo_project_compiles_lints_and_passes_integration_tests() {
    // The `ALTER TABLE` migration runs after the `CREATE TABLE` one, and the repository's checked
    // queries agree with the table it leaves.
    assert_edited_postgres_scenario_is_clean(
        &ADDED_FIELDS_DB,
        "puerto_matrix_added_fields",
        |output| {
            add_fields_over_hand_edits(
                output,
                "Lote",
                &[
                    "peso:f64",
                    "nota:opt:String",
                    "almacen_id:ref:opt:Almacen",
                    "estado:Estado:enum:Abierto/Cerrado",
                    // Fase 38: the `ALTER TABLE` of a file and of a list of files.
                    "albaran:fichero",
                    "anexos:vec:fichero",
                ],
            );
            // 50.1: one more, on an entity that has files by now. 50.3: with its value for the rows
            // that exist, and `estado`, which was already there, out of the requests.
            let revisado = puerto_toml::parse_field_arg("revisado:bool").unwrap();
            crate::generators::add_field::run_add_fields(
                "Lote",
                output,
                &[revisado],
                &scaffold::EntityShape::default().with_server_set(
                    &["revisado=true".into(), "estado=Abierto".into()],
                    &["estado".into()],
                ),
            )
            .unwrap();
            crate::generators::format::format_project(output).unwrap();
        },
    );
}

// ── Fase 36.3: the rule of a transition, written by hand ──────────────────

/// `Producto` with a state and the transition `archivar`, in memory and without web.
pub(super) const TRANSITION_RULE: Scenario = Scenario {
    name: "transition_rule",
    no_web: true,
    use_cases: &[],
    transitions: &[("Producto", "archivar", None, &[], false, false)],
    entities: &[(
        "Producto",
        &["title:String", "estado:Estado:enum:Borrador/Publicado"],
    )],
    left_out: &[],
    ..ADDED_FIELDS
};

#[test]
#[ignore = "slow: compiles a generated project"]
fn passes_its_tests_after_writing_a_rule_that_rejects_the_default_state() {
    let dir = scenario_workspace(TRANSITION_RULE.name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("compile-transition-rule", &dir).unwrap();
    apply_scenario(&TRANSITION_RULE, &output);

    // What the hint says: the rule, the entity the tests start from, and no `#[ignore]`.
    let domain = output.join("contextos/producto/dominio/src/archivar.rs");
    let src = fs::read_to_string(&domain).unwrap();
    let rule = "        if self.estado != crate::valores::Estado::Publicado {\n            return \
                Err(ErrorProducto::Validacion(\"no_se_puede_archivar\".into()));\n        }\n";
    let src = src
        .replace(
            "        Ok(())\n    }\n\n    pub fn archivar",
            &format!("{rule}        Ok(())\n    }}\n\n    pub fn archivar"),
        )
        .replace(
            "    pub fn para_archivar() -> Producto {\n        Self::aleatorio()",
            "    pub fn para_archivar() -> Producto {\n        Self::new()\n            \
             .con_estado(crate::valores::Estado::Publicado)\n            .construir()",
        );
    assert!(
        src.contains(rule) && src.contains("Estado::Publicado)\n"),
        "{src}"
    );
    let use_case = output.join("contextos/producto/aplicacion/src/archivar_producto.rs");
    for path in [&domain, &use_case] {
        let text = if path == &domain {
            src.clone()
        } else {
            fs::read_to_string(path).unwrap()
        };
        assert!(
            text.contains("#[ignore = \"escribe la regla\"]\n"),
            "{}",
            path.display()
        );
        fs::write(
            path,
            text.replace("    #[ignore = \"escribe la regla\"]\n", ""),
        )
        .unwrap();
    }

    assert_generated_project_is_clean(&output, TRANSITION_RULE.name, &[]);
    cleanup(&dir);
}
