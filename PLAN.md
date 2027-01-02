# Puerto — Roadmap

Puerto is a Rust full-stack framework built around DDD + Clean Architecture (Hexagonal / Ports & Adapters), inspired by the developer experience of Laravel and Ruby on Rails.

**Core principles:**

1. Delightful coding experience
2. AI-ready — Rust compiler's tight feedback loop makes LLM-generated code immediately verifiable
3. Convention over configuration

---

## Current state ✅

`puerto new <name>` scaffolds a workspace with three crates mirroring DDD layers, plus a `puerto.toml` and auto-generated DI bootstrap:

```
<name>/
├── puerto.toml                    # Source of truth for entities + use cases
├── business/
│   └── src/
│       ├── domain/greeting/
│       │   ├── model.rs
│       │   ├── errors.rs
│       │   ├── repository.rs      # Trait (port) + mockall mock
│       │   └── use_cases/
│       │       └── get_greeting.rs
│       └── application/greeting/
│           └── get_greeting.rs    # Use case impl + unit tests
├── infrastructure/
│   └── src/greeting/
│       └── repository.rs          # InMemory implementation
└── presentation/
    └── src/
        ├── main.rs                # Config::from_env() + App::new(config).serve(…) — puerto-web
        ├── app.rs                 # The user's hook (middleware, routes) — never regenerated
        ├── generated.rs           # pub mod bootstrap; — never changes
        ├── generated/
        │   └── bootstrap.rs       # AUTO-GENERATED from puerto.toml
        └── api/greeting/
            ├── greeting.rs        # pub mod dto/routes/responses/error_mapper
            ├── routes.rs
            ├── dto.rs
            ├── responses.rs
            └── error_mapper.rs
```

`puerto generate scaffold <Name>` creates all DDD files, patches `lib.rs` files, updates `puerto.toml`, and regenerates `bootstrap.rs` — zero manual wiring.

Since Phase 12 the code identical in every project lives in runtime crates instead of the template
(ADR-0017): `puerto-core` (repository error, paged lists), `puerto-web` (server, config, health,
error body) and, in `--db` projects, `puerto-sqlx` (pool, migrations, ping, driver-error mapping).

Since Phase 13 `puerto new --db --events db|kafka` makes every CRUD write go through
a per-entity unit of work that saves the entity and records its event in an `outbox` table in one
transaction (ADR-0018): `events.rs` is generated from puerto.toml, the repository only reads, and
`puerto generate event` adds custom events. `puerto-core` holds the envelope, the delivery policy
and the transport ports; `puerto-sqlx` the Pg unit of work, outbox and `db` transport;
`puerto-events` the relay, the consume loops and the worker shell. `--events db` projects get a
`worker/` binary that relays the outbox and runs the consumers `puerto generate consumer` adds;
on `--events kafka` it publishes through `puerto-kafka` (one topic per aggregate, one consumer
group per consumer) instead of the `db` transport.

Since Phase 9 a project also gets `web/` — a React + daisyUI frontend on Bun (`--no-web` skips it)
— and, once `cargo test` runs, `docs/api/openapi.json`, the API contract the frontend is typed from
(`make web/sync`). `scaffold` writes each CRUD entity's screens (list, detail, form) for every field
type; `generate web <Name>` writes them alone.

---

## Phase 2 — Generators

### 2.0 `puerto new` — interactive project creation ✅ DONE

**Command signature:**

```
puerto new [--name <name>] [--db]
```

**Behavior:**

- If `--name` is not provided → prompt: `Project name:`
- If `--db` is not provided → prompt: `Include database support (SQLx + Postgres)? [y/N]`
- If both flags are provided → no prompts, fully scriptable (CI-friendly)
- Flags and prompts are independent: any combination works

**Examples:**

```bash
puerto new                          # prompts for both name and db
puerto new --name my-app            # prompts only for db
puerto new --db                     # prompts only for name
puerto new --name my-app --db       # no prompts, creates db project
```

**Test scenarios:**

- Non-interactive: `--name` flag passed to cargo-generate, project name appears in Cargo.toml
- Non-interactive: `--db` flag skips db prompt, db files created
- Non-interactive: both flags, fully silent (no stdin required)
- Interactive path is validated manually (`puerto new` with TTY)

---

### 2.1 `puerto generate scaffold <Name>` ✅ DONE

Creates all files for a new DDD entity across every layer:

```
business/src/domain/<name>/
  model.rs           # Entity struct + Props struct + new() + business rules
  errors.rs          # <Name>Error enum with thiserror
  repository.rs      # <Name>RepositoryTrait + mockall mock
  use_cases.rs       # pub mod <action>;
  use_cases/
    create_<name>.rs # Create use case trait + Params

business/src/application/<name>/
  create_<name>.rs   # UseCaseImpl + unit tests

infrastructure/src/<name>/
  repository.rs      # InMemory<Name>Repository

presentation/src/api/<name>.rs        # pub mod dto/routes/responses/error_mapper
presentation/src/api/<name>/
  routes.rs
  dto.rs
  responses.rs
  error_mapper.rs
```

Auto-patches: `business/src/lib.rs`, `infrastructure/src/lib.rs`, `presentation/src/api.rs`, `puerto.toml`, `presentation/src/generated/bootstrap.rs`.

---

### 2.2 `puerto generate use-case <Entity> <action>` ✅ DONE

Adds a single use case (trait + impl + unit tests) for an existing entity.

**Spec:**

**Files created:**

```
business/src/domain/<entity>/use_cases/<action>.rs   # Params struct + UseCaseTrait
business/src/application/<entity>/<action>.rs         # UseCaseImpl + unit tests
```

**Auto-patches:**

- `business/src/domain/<entity>/use_cases.rs` — append `pub mod <action>;`
- `puerto.toml` — append `<action>` to the entity's `use_cases` array
- `presentation/src/generated/bootstrap.rs` — regenerated

**Behavior:**

- `<Entity>` must be PascalCase; error if not found in `puerto.toml`
- `<action>` must be snake_case
- Generated `UseCaseImpl` struct has one field: `repository: Arc<dyn <Entity>RepositoryTrait>`
- Tests follow AAA pattern with `Mock<Entity>Repository`
- Running twice for same entity+action is a no-op (idempotent)

**Test scenarios to cover:**

- Creates both files with correct content
- Patches `use_cases.rs` without removing existing entries
- Updates `puerto.toml` entity's use_cases array
- Regenerates bootstrap with new use case wired
- PascalCase normalisation (`orderItem` → `OrderItem`)
- Error when entity not in puerto.toml

---

### 2.3 `puerto generate migration <name>` ✅ DONE

> **Superseded in Phase 8.5:** the file is now written directly (no `sqlx` CLI needed), versions
> are unique even within one second, and the command is refused in projects without `--db`.

Wraps `sqlx migrate add` with Puerto conventions.

**Command signature:**

```
puerto generate migration <name>
```

- `<name>` must be snake_case (validated; error + hint if not)

**Pre-flight checks:**

1. `sqlx` binary found in `$PATH` — if not, print:
   ```
   error: sqlx CLI not found
   install it with: cargo install sqlx-cli --no-default-features --features postgres
   ```
   Then exit non-zero.
2. `infrastructure/migrations/` directory is created automatically if it doesn't exist — no error, no manual step needed.

**Files created:**

```
infrastructure/migrations/<timestamp>_<name>.sql
```

- `<timestamp>` = output of `sqlx migrate add` (managed by sqlx)
- File body is created by `sqlx migrate add` — puerto adds a comment header after creation:
  ```sql
  -- Puerto migration: <name>
  -- Run `make sqlx/prepare` after editing this file.
  ```

**No lib.rs patches.** No puerto.toml changes.

**Behavior:**

- Creates `infrastructure/migrations/` if it doesn't exist
- Delegates to `sqlx migrate add <name> --source infrastructure/migrations`
- After creation, prepends comment header to the generated file
- `<name>` normalised: spaces → underscores, lowercased

**Test scenarios:**

- Errors with install instructions when sqlx CLI is absent
- Creates `infrastructure/migrations/` automatically when it doesn't exist
- Normalises name with spaces to underscores

---

### 2.5 `puerto generate scaffold <Name> --crud` ✅ DONE

Generates a complete CRUD entity across all layers instead of a single `create_<name>` use case.

**Command signature:**

```
puerto generate scaffold <Name> --crud
puerto generate scaffold <Name> --crud --db
```

Without `--crud` the command behaves as in 2.1 / 4.1. With `--crud`:

- Generates 5 use case traits + impls (create, get, list, update, delete)
- Repository trait includes `find_all` in addition to `find_by_id` + `save`
- Presentation layer has all 5 HTTP endpoints (POST, GET ×2, PUT, DELETE)
- Compatible with `--db`: generates `PgEntityRepository` with full CRUD SQL

**Files created (delta over base scaffold):**

```
business/src/domain/<entity>/use_cases/
  create_<entity>.rs    # Params + CreateUseCaseTrait
  get_<entity>.rs       # Params (id) + GetUseCaseTrait
  list_<entity>.rs      # Params (unit) + ListUseCaseTrait
  update_<entity>.rs    # Params (id + name) + UpdateUseCaseTrait
  delete_<entity>.rs    # Params (id) + DeleteUseCaseTrait

business/src/application/<entity>/
  create_<entity>.rs    # UseCaseImpl + unit tests (AAA)
  get_<entity>.rs
  list_<entity>.rs
  update_<entity>.rs
  delete_<entity>.rs

infrastructure/src/<entity>/
  repository.rs         # InMemory (--crud) or PgPool (--crud --db)
  entity.rs             # only with --db

presentation/src/api/<entity>/
  dto.rs                # <Entity>Dto + Create<Entity>Request + Update<Entity>Request
  responses.rs          # Create/Get/List/Update/Delete<Entity>Response
  error_mapper.rs
  routes.rs             # <Entity>Api with POST /entities, GET /entities, GET /entities/:id,
                        #   PUT /entities/:id, DELETE /entities/:id
```

**Repository trait (CRUD):**

```rust
async fn find_by_id(&self, id: Uuid) -> Result<Option<Entity>, EntityError>;
async fn find_all(&self) -> Result<Vec<Entity>, EntityError>;
async fn save(&self, entity: &Entity) -> Result<(), EntityError>;
```

**SQLx repository (`--crud --db`):**

- `find_all` → `SELECT ... WHERE deleted = false ORDER BY created_at DESC`
- `find_by_id` → `SELECT ... WHERE id = $1 AND deleted = false`
- `save` → upsert with `ON CONFLICT (id) DO UPDATE`
- Includes `#[cfg(test)] mod integration_tests` with three `#[sqlx::test]` tests

**Auto-patches (same as base scaffold):**

- `business/src/lib.rs` — all 5 use case modules declared inline
- `infrastructure/src/lib.rs`, `presentation/src/api.rs`, `puerto.toml`
- `presentation/src/generated/bootstrap.rs` — all 5 use case impls wired

**Test scenarios:**

- Creates all 5 domain use case files
- Creates all 5 application use case files
- Repository trait contains `find_all`, `find_by_id`, `save`
- Routes file contains POST, GET, PUT, DELETE methods and all 5 use case fields
- `business/src/lib.rs` patched with all 5 use case modules
- `bootstrap.rs` wires all 5 `UseCaseImpl` structs
- Without `--crud`: behaviour identical to 2.1 / 4.1 (no regression)

---

## Phase 3 — Auto-patching lib.rs ✅ DONE

`puerto generate scaffold` automatically updates:

- `business/src/lib.rs` — inline `domain { }` and `application { }` blocks
- `infrastructure/src/lib.rs` — appends new module block
- `presentation/src/api.rs` — appends `pub mod <name>;`
- `puerto.toml` — appends `[[entity]]` block
- `presentation/src/generated/bootstrap.rs` — full regeneration

---

## Phase 4 — Database layer (SQLx) ✅ DONE

### 4.0 `puerto new --db` — project template with database support ✅

Extends the base `puerto new` with database plumbing baked into the generated project.

**Additional files vs. base template:**

```
.env.example                          # DATABASE_URL=postgres://user:pass@localhost/dbname
.cargo/config.toml                    # SQLX_OFFLINE=true (compile without live DB)
infrastructure/migrations/            # Empty dir (sqlx migrate looks here)
infrastructure/src/db.rs              # create_postgres_pool() + run_migrations()
infrastructure/Cargo.toml             # adds sqlx = { ..., features = ["postgres","runtime-tokio-rustls","macros","migrate"] }
```

**`infrastructure/src/db.rs` template:**

```rust
use sqlx::{PgPool, postgres::PgPoolOptions};

pub async fn create_postgres_pool(database_url: &str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
        .expect("Failed to connect to database")
}

pub async fn run_migrations(pool: &PgPool) {
    sqlx::migrate!("../infrastructure/migrations")
        .run(pool)
        .await
        .expect("Failed to run migrations");
}
```

**Makefile additions (merged into generated Makefile):**

```makefile
db/up:
    docker compose up -d db

sqlx/migrate:
    sqlx migrate run --source infrastructure/migrations

sqlx/add-migration:
    @read -p "Migration name: " name; sqlx migrate add $$name --source infrastructure/migrations

sqlx/prepare:
    cargo sqlx prepare --workspace

sqlx/online:
    SQLX_OFFLINE=false cargo build

setup:
    cargo install sqlx-cli --no-default-features --features postgres --locked
```

**`presentation/src/generated/bootstrap.rs` template change:**

- When any entity has `db = true`: `pub async fn build_app() -> Route` — creates pool internally from `DATABASE_URL`
- When no db entities: `pub fn build_app() -> Route` (sync, unchanged)
- `main.rs` stays 5 lines in both cases; the `.await` difference is handled inside `build_app`

**Test scenarios:**

- `puerto new --db` generates all additional files
- `.cargo/config.toml` contains `SQLX_OFFLINE = "true"`
- `infrastructure/migrations/` directory exists
- `infrastructure/src/db.rs` exists with correct content
- `infrastructure/Cargo.toml` has sqlx dependency with postgres feature

---

### 4.1 `puerto generate scaffold <Name> --db` — entity with SQLx repository ✅

**Command signature:**

```
puerto generate scaffold <Name> --db
```

Without `--db` the command behaves as today (Phase 2.1). With `--db`:

- Instead of `InMemoryEntityRepository`, generates a `PgEntityRepository` backed by SQLx
- Adds `entity.rs` (DB row struct + conversions)
- Runs `puerto generate migration create_<snake>_table` automatically

**Files created (delta over base scaffold):**

```
business/src/domain/<entity>/use_cases/
  create_<entity>.rs          # unchanged — trait + Params (same as InMemory)

business/src/application/<entity>/
  create_<entity>.rs          # unchanged — use case impl (same as InMemory)

infrastructure/src/<entity>/
  entity.rs                   # <Entity>Db struct + TryFrom<EntityDb> for Entity + From<&Entity> for EntityDb
  repository.rs               # PgEntityRepository { pool: PgPool } + impl EntityRepositoryTrait

infrastructure/migrations/
  <timestamp>_create_<snake>_table.sql   # skeleton migration (created by sqlx migrate add)
```

**`infrastructure/src/<entity>/entity.rs` template:**

```rust
use sqlx::FromRow;
use uuid::Uuid;
use business::domain::{snake}::model::{pascal};

#[derive(FromRow)]
pub struct {pascal}Db {
    pub id: Uuid,
    pub name: String,
}

impl TryFrom<{pascal}Db> for {pascal} {
    type Error = business::domain::{snake}::errors::{pascal}Error;

    fn try_from(row: {pascal}Db) -> Result<Self, Self::Error> {
        Ok(Self::from_repository({pascal} {
            id: row.id,
            name: row.name,
        }))
    }
}

impl From<&{pascal}> for {pascal}Db {
    fn from(entity: &{pascal}) -> Self {
        Self {
            id: entity.id,
            name: entity.name.clone(),
        }
    }
}
```

**`infrastructure/src/<entity>/repository.rs` template (SQLx):**

```rust
use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;
use business::domain::{snake}::{
    errors::{pascal}Error,
    model::{pascal},
    repository::{pascal}RepositoryTrait,
};
use super::entity::{pascal}Db;

pub struct Pg{pascal}Repository {
    pub pool: PgPool,
}

#[async_trait]
impl {pascal}RepositoryTrait for Pg{pascal}Repository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<{pascal}>, {pascal}Error> {
        let row = sqlx::query_as!(
            {pascal}Db,
            "SELECT id, name FROM {snake}s WHERE id = $1",
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| {pascal}Error::RepositoryError)?;

        row.map(|r| r.try_into()).transpose()
    }

    async fn save(&self, entity: &{pascal}) -> Result<(), {pascal}Error> {
        let db: {pascal}Db = entity.into();
        sqlx::query!(
            "INSERT INTO {snake}s (id, name) VALUES ($1, $2)
             ON CONFLICT (id) DO UPDATE SET name = $2",
            db.id,
            db.name
        )
        .execute(&self.pool)
        .await
        .map_err(|_| {pascal}Error::RepositoryError)?;
        Ok(())
    }
}
```

**`presentation/src/generated/bootstrap.rs` regeneration change (with `--db` entities):**

- Imports `Pg{pascal}Repository` instead of `InMemory{pascal}Repository`
- `build_app(pool: PgPool)` receives pool, clones it per entity repo

**Auto-patches:**

- All patches from base scaffold (lib.rs files, api.rs, puerto.toml)
- `puerto.toml` entity block gets `db = true` flag
- Runs `sqlx migrate add create_{snake}_table --source infrastructure/migrations` as subprocess
- Regenerates `bootstrap.rs` with SQLx wiring

**`puerto.toml` schema addition:**

```toml
[[entity]]
name = "Product"
use_cases = ["create_product"]
db = true          # NEW: controls InMemory vs Pg repository in bootstrap
```

**Behavior:**

- Existing entities without `db = true` continue to use `InMemoryEntityRepository`
- `bootstrap.rs` mixes InMemory and Pg repos correctly (each entity independent)
- Error if `infrastructure/migrations/` does not exist — hint: use `puerto new --db` or create it manually
- Error if sqlx CLI not in `$PATH` — same install instructions as 2.3

**Test scenarios:**

- With `--db`: creates `entity.rs`, `repository.rs` contains `PgPool`, no `InMemory`
- Without `--db`: creates `repository.rs` contains `InMemoryProductRepository` (existing behaviour)
- `puerto.toml` gets `db = true` when `--db` passed
- `bootstrap.rs` uses `Pg{pascal}Repository` for db entities, `InMemory` for others
- Error when sqlx not installed and `--db` passed
- Error when `infrastructure/migrations/` not found and `--db` passed

---

### 4.2 `puerto generate use-case <Entity> <action>` with db entities — unchanged ✅

`puerto generate use-case` does not change in Phase 4. The use case trait + impl are database-agnostic. Bootstrap regeneration already handles the correct repo type via `db` flag in `puerto.toml`.

---

## Phase 5 — Logger abstraction ✅ DONE

Add a `LoggerTrait` domain port so every generated use case can log without coupling to a concrete logging library. Follows the same Ports & Adapters pattern as repositories.

### 5.0 — Logger trait + infrastructure impl ✅

**Goal:** every `puerto new` project ships with a working logger, wired automatically into every use case.

---

#### Domain port

**File:** `business/src/domain/logger.rs`

```rust
pub trait LoggerTrait: Send + Sync {
    fn info(&self, message: &str);
    fn warn(&self, message: &str);
    fn error(&self, message: &str);
    fn debug(&self, message: &str);
}

#[cfg(any(test, feature = "test-utils"))]
pub mod mocks {
    use mockall::mock;
    use super::*;

    mock! {
        pub Logger {}
        impl LoggerTrait for Logger {
            fn info(&self, message: &str);
            fn warn(&self, message: &str);
            fn error(&self, message: &str);
            fn debug(&self, message: &str);
        }
    }
}
```

`business/src/lib.rs` — add at top level:

```rust
pub mod logger;
```

---

#### Infrastructure adapter

**File:** `infrastructure/src/logger.rs`

```rust
use business::logger::LoggerTrait;

pub struct TracingLogger;

impl LoggerTrait for TracingLogger {
    fn info(&self, message: &str)  { tracing::info!("{}", message); }
    fn warn(&self, message: &str)  { tracing::warn!("{}", message); }
    fn error(&self, message: &str) { tracing::error!("{}", message); }
    fn debug(&self, message: &str) { tracing::debug!("{}", message); }
}
```

`infrastructure/src/lib.rs` — add:

```rust
pub mod logger;
```

`infrastructure/Cargo.toml` — add dependency:

```toml
tracing = "0.1"
```

---

#### Presentation / bootstrap

`presentation/Cargo.toml` — add:

```toml
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

`presentation/src/main.rs` — initialize tracing before `build_app()`:

```rust
tracing_subscriber::fmt()
    .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
    .init();
```

`presentation/src/generated/bootstrap.rs` — create logger once, clone into every use case:

```rust
use std::sync::Arc;
use infrastructure::logger::TracingLogger;

let logger = Arc::new(TracingLogger);

// use case wiring (example):
let greeting_use_case = Arc::new(GetGreetingUseCaseImpl {
    repository: Arc::new(InMemoryGreetingRepository::new()),
    logger: Arc::clone(&logger),
});
```

---

#### Greeting use case (template update)

`business/src/application/greeting/get_greeting.rs`:

```rust
pub struct GetGreetingUseCaseImpl {
    pub repository: Arc<dyn GreetingRepositoryTrait>,
    pub logger: Arc<dyn LoggerTrait>,
}

impl GetGreetingUseCaseTrait for GetGreetingUseCaseImpl {
    async fn execute(&self, params: GetGreetingParams) -> Result<Greeting, GreetingError> {
        self.logger.info(&format!("Getting greeting for: {}", params.name));
        // ...
        self.logger.info(&format!("Greeting created: {}", greeting.message));
        Ok(greeting)
    }
}
```

Tests use `MockLogger` from `business::logger::mocks`.

---

#### Scaffold generator update (`crates/cli/src/scaffold.rs`)

The `UC_IMPL` template constant must include the logger field and log calls. Generated use case impls follow this shape:

```rust
pub struct {uc_pascal}UseCaseImpl {
    pub repository: Arc<dyn {Pascal}RepositoryTrait>,
    pub logger: Arc<dyn LoggerTrait>,
}

impl {uc_pascal}UseCaseTrait for {uc_pascal}UseCaseImpl {
    async fn execute(&self, params: {uc_pascal}Params) -> Result<{Pascal}, {Pascal}Error> {
        self.logger.info(&format!("Executing {uc}: {:?}", params));
        // ...
        Ok(result)
    }
}
```

`generate_bootstrap_content()` must add:

- `use infrastructure::logger::TracingLogger;`
- `let logger = Arc::new(TracingLogger);`
- `logger: Arc::clone(&logger)` in every use case struct init

---

#### Files changed in template

| File                                                | Change                                         |
| --------------------------------------------------- | ---------------------------------------------- |
| `business/src/domain/logger.rs`                     | NEW — `LoggerTrait` + mockall mock             |
| `business/src/lib.rs`                               | Add `pub mod logger;`                          |
| `business/src/application/greeting/get_greeting.rs` | Add `logger` field + log calls + mock in tests |
| `infrastructure/src/logger.rs`                      | NEW — `TracingLogger`                          |
| `infrastructure/src/lib.rs`                         | Add `pub mod logger;`                          |
| `infrastructure/Cargo.toml`                         | Add `tracing = "0.1"`                          |
| `presentation/src/main.rs.liquid`                   | Add `tracing_subscriber` init                  |
| `presentation/Cargo.toml`                           | Add `tracing-subscriber`                       |
| `presentation/src/generated/bootstrap.rs`           | Wire `TracingLogger` into all use cases        |

#### Files changed in Puerto CLI

| File                         | Change                                               |
| ---------------------------- | ---------------------------------------------------- |
| `crates/cli/src/scaffold.rs` | `UC_IMPL` template: add `logger` field + log calls   |
| `crates/cli/src/scaffold.rs` | `generate_bootstrap_content()`: wire `TracingLogger` |

---

#### Test scenarios

- `puerto new` — generated project compiles with logger wired (`make test/full`)
- `puerto generate scaffold <Name>` — generated use case impl has `logger` field
- `puerto generate use-case <Entity> <action>` — generated impl has `logger` field
- `bootstrap.rs` contains `TracingLogger` import and `logger` wired into every use case
- Mock logger works in unit tests (no real tracing calls)

---

## Phase 6 — IDE Snippets ✅ DONE

Every `puerto new` project ships with snippet files for **Zed** and **VS Code** (VS Code format is also compatible with nvim+LuaSnip). Both files share the same JSON content — Zed and VS Code use the same TextMate snippet format.

### 6.0 Snippet files in `puerto new`

`puerto new` writes two files after cargo-generate completes:

```
.zed/snippets/rust.json           # Zed project-local snippets — auto-loaded by Zed
.vscode/puerto.code-snippets      # VS Code workspace snippets — auto-loaded; LuaSnip-compatible
```

Written by `snippets::apply(base, None)` called from `new_project()` after cargo-generate.

**Zed note:** project snippets at `.zed/snippets/` are loaded automatically — no copying needed.
**LuaSnip note:** add `require("luasnip.loaders.from_vscode").lazy_load({ paths = { "./.vscode" } })` to init.

---

### 6.1 `puerto generate snippets [--ide <ide>]`

Adds or regenerates snippet files in an existing Puerto project.

**Command signature:**

```
puerto generate snippets                 # writes both Zed + VS Code
puerto generate snippets --ide zed       # .zed/snippets/rust.json only
puerto generate snippets --ide vscode    # .vscode/puerto.code-snippets only
```

**Behavior:**

- Overwrites existing files (idempotent)
- `--ide` values: `zed`, `vscode` (error on unknown value)
- Prints file path(s) written + IDE-specific setup note

---

### Snippet inventory

| Prefix                    | Layer          | Description                                        |
| ------------------------- | -------------- | -------------------------------------------------- |
| `lib-domain-entity`       | lib.rs         | Inline domain entity block                         |
| `lib-application-entity`  | lib.rs         | Inline application entity block                    |
| `domain-model`            | domain         | Struct + Props + new(props) + from_repository()    |
| `domain-errors`           | domain         | thiserror enum with machine-readable codes         |
| `repository-trait`        | domain         | RepositoryTrait + Send+Sync + mockall mock         |
| `domain-use-case`         | domain         | Params + UseCaseTrait                              |
| `app-use-case`            | application    | UseCaseImpl + LoggerTrait + unit tests             |
| `lib-infra-entity`        | infra lib.rs   | Infrastructure entity block (InMemory)             |
| `lib-infra-entity-db`     | infra lib.rs   | Infrastructure entity block (SQLx)                 |
| `persistence-entity`      | infrastructure | EntityDb struct + TryFrom/From conversions         |
| `persistence-repo`        | infrastructure | PgEntityRepository + find_by_id + save             |
| `lib-presentation-entity` | api.rs         | Presentation entity module decls                   |
| `poem-dto`                | presentation   | EntityDto (Object) + from_domain()                 |
| `poem-request-dto`        | presentation   | Request DTO struct                                 |
| `poem-response-enum`      | presentation   | ApiResponse enum + from_status()                   |
| `poem-error-mapper`       | presentation   | IntoErrorResponse impl                             |
| `poem-api-struct`         | presentation   | EntityApi struct + POST endpoint                   |
| `poem-endpoint`           | presentation   | Single #[oai] endpoint handler                     |
| `cfg-test`                | test           | #[cfg(test)] mod tests block                       |
| `should-do-test`          | test           | #[tokio::test] with AAA pattern                    |
| `object-mother`           | test           | Object Mother builder pattern                      |
| `sqlx-test`               | test           | #[sqlx::test(migrations="migrations")] single test |
| `sqlx-repo-test-module`   | test           | Full #[cfg(test)] for PgEntityRepository           |

**Puerto adaptations vs ant_backend:**

- `LoggerTrait` (not `Logger`) — already has `Send + Sync`
- Mocks in `repository.rs pub mod mocks` (not separate file)
- `from_repository(data: Entity) -> Self` (not individual fields)
- No `SecurityService`/JWT, no events, no UoW, no SSE handlers
- `EntityError::RepositoryError` terminal (no `From<RepositoryError>`)
- SQL params escaped as `\$1` in snippet JSON to avoid tab-stop conflict

---

### 6.2 SQLx integration tests in `--db` scaffold (already implemented)

`puerto generate scaffold <Name> --db` generates `infrastructure/src/<entity>/repository.rs`
with a `#[cfg(test)] mod integration_tests` block containing three `#[sqlx::test]` tests:

- `should_persist_and_retrieve_by_id`
- `should_return_none_for_nonexistent_id`
- `should_update_entity_on_save_conflict`

Migrations path: `"migrations"` (relative to infrastructure crate root = `infrastructure/migrations/`).

---

### Test scenarios

- `puerto new` → `.zed/snippets/rust.json` exists with valid JSON
- `puerto new` → `.vscode/puerto.code-snippets` exists with valid JSON
- `puerto generate snippets` → overwrites both files (idempotent)
- `puerto generate snippets --ide zed` → only `.zed/snippets/rust.json` created
- `puerto generate snippets --ide vscode` → only `.vscode/puerto.code-snippets` created
- `puerto generate snippets --ide unknown` → error message

---

## Phase 7 — Project-level metadata & DX improvements

### 7.0 `[project] db = true` in puerto.toml ✅ DONE

Track project-level database support in `puerto.toml` so tools and future generators can read whether the project was created with `--db` without inspecting generated files.

**Schema addition:**

```toml
[project]
name = "my-app"
db = true          # present only when puerto new --db was used
```

**Rules:**

- `puerto new --db` sets `project.db = true` via `apply_db_to_new_project`
- `puerto new` (no db) omits the field entirely (serialised with `skip_serializing_if`)
- `puerto generate scaffold <Name>` can read this flag in the future to default `--db` behaviour
- `puerto generate scaffold <Name> --db` errors when `project.db` is absent (future enforcement)

**Files changed:**

- `crates/cli/src/puerto_toml.rs` — add `db: bool` to `Project` struct
- `crates/cli/src/scaffold.rs` — `apply_db_to_new_project` sets `project.db = true`

**Test scenarios:**

- `puerto new --db` → `puerto.toml` contains `db = true` under `[project]`
- `puerto new` (no db) → `puerto.toml` does not contain `db = true`

---

### 7.1 HTTP-level request logging via poem Tracing middleware ✅ DONE

Every generated project logs HTTP requests automatically via poem's built-in `Tracing` middleware — no user configuration needed.

**Invariant:** ALL generated code logs through `LoggerTrait` (never `tracing::` directly). The middleware is the only exception: it uses `tracing::` internally and is wired once in `bootstrap.rs`.

**Changes to `bootstrap.rs` generation (`generate_bootstrap_content`):**

- `build_app()` is always `pub async fn` (regardless of db flag)
- Return type is `impl poem::Endpoint` (not `Route`) — required for `.with(Tracing)` to type-check
- Route wiring ends with `.with(Tracing)`:
  ```rust
  Route::new().nest("/api", api_service).nest("/", ui).with(Tracing)
  ```
- Each repo binding is annotated as `Arc<dyn {Pascal}RepositoryTrait>` to satisfy trait-object coercion
- Imports `use poem::middleware::Tracing;`

**Changes to template `bootstrap.rs`:**

- Same as above for the initial `Greeting` entity

**Changes to generated use case impls (scaffold generator):**

- `CREATE_USE_CASE_IMPL`: `warn` on `ValidationError`, `error` on repo error
- `GET_USE_CASE_IMPL`: `warn` on `NotFound`, `error` on repo error
- `LIST_USE_CASE_IMPL`: `error` on repo error
- `UPDATE_USE_CASE_IMPL`: `warn` on `NotFound` + `ValidationError`, `error` on repo errors
- `DELETE_USE_CASE_IMPL`: `warn` on `NotFound`, `error` on repo errors (unused `model::` import removed)

**Changes to generated infrastructure repos:**

- `INFRA_REPOSITORY` / `CRUD_INFRA_REPOSITORY`: `debug` log on each operation
- `INFRA_DB_REPOSITORY` / `CRUD_INFRA_DB_REPOSITORY`: `error` log on DB errors via `map_err`

**Changes to generated routes (presentation):**

- `{Pascal}Api` struct gains `pub logger: Arc<dyn LoggerTrait>` field
- Each endpoint handler calls `self.logger.warn(...)` on error before returning

**`main.rs.liquid`:** calls `.run(generated::bootstrap::build_app().await)` (with `.await`)

**Cargo.toml changes:**

- `presentation/Cargo.toml.liquid`: `poem-openapi` gains `uuid` feature; adds `uuid = { version = "1", features = ["v4"] }`
- `infrastructure/Cargo.toml.liquid`: `uuid` gains `serde` feature; `chrono` gains `serde` feature

**What the logs look like at runtime (RUST_LOG=info):**

```
INFO request{remote_addr=127.0.0.1 method=POST uri=/api/products}: infrastructure::logger: Creating product: Widget
INFO request{remote_addr=127.0.0.1 method=POST uri=/api/products}: infrastructure::logger: Product created: Widget
INFO request{remote_addr=127.0.0.1 method=POST uri=/api/products}: poem::middleware::tracing_mw: response status=201 Created duration=56ms
```

App logs appear nested inside the request span — every log line automatically carries request context.

**Test scenarios:**

- `scaffold_bootstrap_wires_logger_for_all_entities` — verifies `Arc::clone(&logger)` count (3 per entity)
- `make test/full` — generated project compiles with middleware wired
- Demo project (`puerto-demo`) verified end-to-end: POST/GET products (SQLx), GET orders (InMemory)

---

### 7.2 Spring Boot-like startup banner ✅ DONE

Print a Puerto ASCII banner on startup, similar to Spring Boot's banner:

```
  _   _             _
 | | | | __ _ _ __| |__   ___  _ __
 | |_| |/ _` | '__| '_ \ / _ \| '__|
 |  _  | (_| | |  | |_) | (_) | |
 |_| |_|\__,_|_|  |_.__/ \___/|_|

 :: Puerto ::  (v0.3.0)
```

Printed to stdout before `build_app()` is called, controlled by `HARBOR_BANNER=false` env var to suppress in tests.

Options to evaluate:

- Static string in `main.rs.liquid` template
- Read version from `CARGO_PKG_VERSION` at compile time
- Optional: color via `colored` crate (adds dependency — may not be worth it)

---

### 7.3 `puerto new --no-demo` — skip the Greeting demo entity ✅ DONE

By default `puerto new` includes a `Greeting` entity to show the project structure in action. With `--no-demo` the project is created empty — no entities, no demo code.

**Command signature:**

```
puerto new                              # prompts for db + demo
puerto new --name my-app --no-demo
puerto new --name my-app --db --no-demo
```

**Behavior:**

- Without `--no-demo` and in a TTY → prompts: `Include Greeting demo entity? [Y/n]`
- Without `--no-demo` and non-interactive → includes demo (default)
- With `--no-demo`: project is minimal — no entity files, empty `puerto.toml` (just `[project]`), empty module declarations, minimal `bootstrap.rs`

**What changes when `--no-demo` is set:**

Files omitted:

```
business/src/domain/greeting/
business/src/application/greeting/
infrastructure/src/greeting/
presentation/src/api/greeting/
presentation/src/api/greeting.rs
```

Files generated differently:

- `puerto.toml` — no `[[entity]]` block
- `business/src/lib.rs` — empty `domain {}` and `application {}` blocks
- `infrastructure/src/lib.rs` — no entity module
- `presentation/src/api.rs` — empty (or just `// Add entities with: puerto generate scaffold <Name>`)
- `presentation/src/generated/bootstrap.rs` — minimal: empty OpenApiService, no use case wiring

**Implementation approach:**

- Add `--no-demo` flag to `NewArgs` in `main.rs`
- Pass `include_demo = !no_demo` as a cargo-generate template variable
- Use `[conditional.'!include_demo'] ignore = [...]` in `cargo-generate.toml` to skip greeting files
- Make `lib.rs`, `api.rs`, and `bootstrap.rs` liquid templates with `{% if include_demo %}` guards

**Test scenarios:**

- `puerto new --no-demo` → no greeting files exist
- `puerto new --no-demo` → `puerto.toml` has no `[[entity]]` block
- `puerto new --no-demo` → generated project compiles clean
- `puerto new` (no flag) → greeting files present (no regression)
- `puerto new --no-demo` followed by `puerto generate scaffold Player --crud` → compiles clean

---

### 7.4 `puerto generate scaffold <Name>` — infer db and crud from context ✅ DONE

**Problem:** the current CLI asks the user to declare things Puerto already knows.

- `--db` is redundant: `puerto.toml` already has `[project] db = true`
- `--crud` is redundant: `scaffold` semantically means full CRUD. Single use cases already have `puerto generate use-case`

**Redesign:**

```bash
# Before (noisy)
puerto generate scaffold Team --crud --db

# After (inferred)
puerto generate scaffold Team
```

**New behavior:**

- `db` → auto-detected from `puerto.toml` `[project] db`
  - `project.db = true` → generates `PgTeamRepository`
  - no db → generates `InMemoryTeamRepository`
- `crud` → always full CRUD (create, get, list, update, delete)
  - for a single use case, use `puerto generate use-case <Entity> <action>` (unchanged)

**Breaking change:** removes `--crud` and `--db` flags from `puerto generate scaffold`.

**Migration:** any existing scripts using `puerto generate scaffold <Name> --crud --db` should drop both flags. Behavior is identical.

**Also fix:** `puerto generate scaffold` with db should auto-create the migration (bug from Phase 4.1 — `run_migration()` was never called from `run()`).

**Updated command signature:**

```bash
puerto generate scaffold <Name>    # CRUD + db inferred from puerto.toml
```

**Test scenarios:**

- `puerto generate scaffold Team` in db project → `PgTeamRepository`, 5 use cases, migration created
- `puerto generate scaffold Team` in non-db project → `InMemoryTeamRepository`, 5 use cases
- `--crud` and `--db` flags removed — passing them is an error
- Migration auto-created when project has db

---

## Phase 8 — Layer-by-layer generators ✅ DONE

Four focused generators that let users (and AI agents) work on one DDD layer at a time. Keeps model context tight — instead of scaffolding all layers at once, each command has a single responsibility.

### Commands

```bash
puerto generate domain <Name>           # domain layer + Object Mother
puerto generate application <Name>      # application layer (validates entity in puerto.toml)
puerto generate repository <Name>       # infrastructure layer (validates entity in puerto.toml)
puerto generate presentation <Name>     # presentation layer + bootstrap regeneration
```

`puerto generate scaffold` remains the all-in-one shortcut.

### Files generated per command

**`puerto generate domain <Name>`**

```
business/src/domain/<snake>/model.rs
business/src/domain/<snake>/errors.rs
business/src/domain/<snake>/repository.rs        # CRUD trait + mockall mock
business/src/domain/<snake>/use_cases/create_<snake>.rs
business/src/domain/<snake>/use_cases/get_<snake>.rs
business/src/domain/<snake>/use_cases/list_<snake>.rs
business/src/domain/<snake>/use_cases/update_<snake>.rs
business/src/domain/<snake>/use_cases/delete_<snake>.rs
business/src/tests/mothers/<snake>_mother.rs     # Object Mother
```

Auto-patches: `business/src/lib.rs` (domain block + `tests::mothers` block), `puerto.toml`.

**`puerto generate application <Name>`**

```
business/src/application/<snake>/create_<snake>.rs
business/src/application/<snake>/get_<snake>.rs
business/src/application/<snake>/list_<snake>.rs
business/src/application/<snake>/update_<snake>.rs
business/src/application/<snake>/delete_<snake>.rs
```

Auto-patches: `business/src/lib.rs` (application block).

**`puerto generate repository <Name>`**

```
infrastructure/src/<snake>/repository.rs         # InMemory or Pg (reads project.db)
infrastructure/src/<snake>/entity.rs             # only when db = true
infrastructure/migrations/<ts>_create_<snake>_table.sql  # only when db = true
```

Auto-patches: `infrastructure/src/lib.rs`.

**`puerto generate presentation <Name>`**

```
presentation/src/api/<snake>.rs
presentation/src/api/<snake>/routes.rs
presentation/src/api/<snake>/dto.rs
presentation/src/api/<snake>/responses.rs
presentation/src/api/<snake>/error_mapper.rs
```

Auto-patches: `presentation/src/api.rs`. Regenerates `bootstrap.rs`.

### Object Mother (also added to `puerto generate scaffold`)

Every entity now gets `business/src/tests/mothers/<snake>_mother.rs`:

```rust
let w  = WidgetMother::random();
let ws = WidgetMother::random_vec(5);
let p  = WidgetMother::new().with_empty_name().build_props();
```

### Validation

- `generate application/repository/presentation`: error if entity not in `puerto.toml` — hint: run `puerto generate domain <Name>` first
- `generate domain`: error if entity already in `puerto.toml`
- After each command: print `Next: puerto generate <next-layer> <Name>` hint

### Idempotency

All patching functions (`patch_business_lib_domain_crud`, `patch_business_lib_application_crud`, `patch_infra_lib`, `patch_api_rs`, `patch_mothers_lib`) are now idempotent — safe to re-run.

---

## Phase 8.5 — Generated-project hardening (review fixes) ✅ DONE

An end-to-end review generated real projects with every option and found output that did not
compile, or did not pass the generated project's own `make lint`. Root cause: the compile matrix
never ran clippy, never generated a `--db` project, and never ran `generate use-case` after
`scaffold`.

### Behaviour

- **Generated code is clippy-clean** (`clippy --all-targets -D warnings`): `inspect_err` instead of
  pass-through `map_err`; shorthand init for VO props; no argument-less `format!`; enum VOs
  implement `std::str::FromStr` (`.parse::<Vo>()`) instead of an inherent `from_str`; test modules
  and Object Mothers import only what their literals name; Mothers implement `Default`; response
  enums allow `large_enum_variant` (documented in the template).
- **`generate use-case <Entity> <action>`**: `<action>` must be snake_case; refused when the action
  already exists (in puerto.toml or on disk — including the scaffolded CRUD ones) and nothing is
  written; adds `pub <action>: Arc<…UseCaseImpl>` to `{Entity}Api` in `routes.rs`. `scaffold
  --force` and `generate presentation` re-add the fields of custom use cases after rewriting
  `routes.rs`.
- **`generate value-object <Name> <type>`**: name PascalCase, type in the shared-VO list
  (`DateTime` shorthand), refused if already declared.
- **`generate migration`**: refused without `[project] db = true`; version = now, or one second
  past the newest existing migration.
- **Names**: duplicate field names rejected; in `--db` projects PostgreSQL reserved words are
  rejected as field names (CLI and `puerto validate`); `puerto new --name` must be
  `[a-z][a-z0-9_-]*`.
- **`--db` projects**: `HashMap<String, String>` columns go through `sqlx::types::Json` (sqlx `json`
  feature enabled); Pg repository tests import what their seed names, seed timestamps at whole
  seconds (Postgres stores µs) and vary `unique` fields per seed; unique indexes are partial
  (`WHERE deleted = false`); `.sqlx/` is no longer git-ignored (builds run with `SQLX_OFFLINE=true`).
- **Create use case** logs the value of its first field (`{:?}`), not the literal `params.x`.
- `puerto new` "next steps" prints `make run` (the package is `presentation`, not the project name).

### Test scenarios

- Matrix runs `cargo clippy --workspace --all-targets -- -D warnings` before `cargo test` in every
  generated project.
- New matrix scenarios: enum VO as the only String field; custom use case after scaffold;
  `postgres_project_with_every_type…` (every primitive, VO kind, shared VO, unique fields, custom
  use case) against Postgres via `make test/db`.
- Structural: use-case refusal / snake_case / routes field (+ survives `--force`); value-object
  validation; migration refusal without db and distinct versions within one second; SQL reserved
  words (db vs no-db, CLI and validate); duplicate fields; project name; create log; enum `as_str`
  assertion; partial unique index; JSONB mapping; sqlx `json` feature + `.gitignore`; Pg seed
  imports and unique variation.

---

## Phase 8.6 — document-api conventions (T-31 … T-38) ✅ DONE

Adopted from the comparison with `document-api` (`puerto_vs_document_api.md` §6). Every decision
has an ADR in `docs/adr/`.

- **Logger port removed** (ADR-0006): `tracing` macros directly in every layer; no `LoggerTrait`,
  `TracingLogger`, `logger` fields or `silent_logger()` mocks. Entity names `Tracing` and `Db` are
  rejected (module collisions).
- **T-37 Error contract** (ADR-0007): `ErrorResponse::from_code`, code in `name`, validation and
  invalid VOs → 422, exhaustive mappers with one generated test per arm.
- **T-38 Health** (ADR-0008): `/health`, `/health/ready` (pings the pool in `--db` projects),
  graceful shutdown on SIGTERM with an 8 s deadline.
- **T-35 Toolchain** (ADR-0009): `rust-toolchain.toml` (1.95.0) + edition 2024 + resolver 3 in
  generated projects; let-chains where clippy now asks for them.
- **T-31 / T-32 Agent rules** (ADR-0010): root `AGENTS.md` + `CLAUDE.md` in every project; the
  per-crate files rewritten (no `mod.rs`, real DI location, real error contract); tests that they
  never describe `mod.rs` or the logger port; the template's `bootstrap.rs` tested against the
  generator.
- **T-33 Risk tiers**: `.claude/rules/workflow.md` § Risk tiers (Puerto) and the root `AGENTS.md`
  (generated projects). One commit per piece, in both.
- **T-34 ADRs**: `docs/adr/` with 0001–0010.
- **T-36 Mutation testing**: `make test/mutation` (`.cargo/mutants.toml`, scoped to validation,
  migrations, types, naming, patchers; `TMPDIR` on disk — a tmpfs `/tmp` runs out mid-link).
  First run: 351 mutants, **50 survivors**. Fixed by deleting dead code hidden behind blanket
  `#[allow(dead_code)]` in `types.rs` (5 functions), a redundant guard in `field_vo_constructor`,
  extracting `timestamp_from_unix_secs` so the clock logic is testable, and exact-output tests for
  the patchers. Final run: 335 mutants, **332 caught, 0 survivors**, 3 unviable.

- **Snippets verified** (0.10.1): fixed to match the generated code, six added, and two compile
  scenarios build an entity from snippets alone (`snippets_compose_…`, `postgres_snippets_…`).

### Test scenarios

Structural: no logger in any generated file (CLI + `--no-demo`); mapper names the code, maps to
422, one test per arm; responses carry 422 and no 400; `ErrorResponse::from_code`; health routes
and graceful shutdown; readiness pings the pool in `--db`; toolchain pin + edition 2024 + resolver
3; agent rules free of `mod.rs` and the logger port; root `AGENTS.md`/`CLAUDE.md`; template
`bootstrap.rs` identical to the generator's. Compile matrix and `make test/db` unchanged in shape —
they now run on the pinned toolchain and edition 2024.

---

## Phase 8.7 — Breaking batch before the first users (T-26, T-13, T-20) ✅ DONE

Three changes to the shape of generated output, done together while no generated project exists
yet (no migration guide needed — see `puerto_arch_plan.md`). One commit each, `!` in the type.

### T-26 — Presentation holds ports, routes are tested

- `{Entity}Api` fields are `Arc<dyn {Uc}UseCaseTrait>`; `routes.rs` no longer imports
  `business::application::*` (only `bootstrap.rs`, the composition root, does). `bootstrap.rs`
  is unchanged: `Arc<{Uc}UseCaseImpl>` coerces at the struct literal.
- Every use case trait file (scaffolded CRUD, `generate use-case`, the template's `get_greeting`)
  ships a `mocks` module behind `#[cfg(any(test, feature = "test-utils"))]` with
  `Mock{Uc}UseCase` — same shape as the repository mocks.
- Object Mothers are compiled under `#[cfg(any(test, feature = "test-utils"))]` so other crates'
  tests can build entities.
- `presentation/Cargo.toml` dev-dependencies: `business` with `test-utils`, `poem` with `test`.
- `generate use-case` adds `pub {uc}: Arc<dyn {Uc}UseCaseTrait>` (and imports the trait).
- CRUD `routes.rs` gets a `#[cfg(test)]` module driving the real `OpenApiService` through
  `poem::test::TestClient` with mocked use cases, one test per status path: create 201 / 422,
  get 200 / 404, list 200 / 500, update 200 / 404, delete 204 / 404. The template's
  `GreetingApi` gets 200 / 422.

Test scenarios: structural — routes hold `Arc<dyn …UseCaseTrait>` and import no
`application::`; every trait template has `Mock{Uc}UseCase`; mothers block gated on
`test-utils`; presentation dev-dependencies; patched custom use case field is `dyn`; routes test
module present with each status. Compile matrix runs the route tests in every scenario.

### T-13 — Real plurals for tables and paths

- `naming::pluralize(snake)` pluralises the last word: `category` → `categories`, `box` →
  `boxes`, `person` → `people`, `order_item` → `order_items`, `status` → `statuses`; a few
  uncountables (`data`, `information`, `equipment`, `news`, `series`, `species`) stay as they are.
- Used for the SQL table (migration + Pg repository queries) and the REST paths (`/categories`,
  `/categories/:id`) and the list endpoint doc comment.

Test scenarios: unit tests for each rule; migration `CREATE TABLE categories`; Pg repository
queries `FROM categories`; routes path `/categories`.

### T-20 — `list_{plural}` use case

- The list use case is `list_{plural}` (`list_products`, `ListProductsUseCaseTrait`,
  `ListProductsParams`, `ListProductsUseCaseImpl`, `ProductApi.list_products`) — in puerto.toml,
  file names, lib.rs patches, conflict guard and every template. One helper
  (`naming::crud_use_cases`) is the single source of the five names.

Test scenarios: scaffold writes `list_products.rs` in domain and application; puerto.toml lists
`list_products`; lib.rs declares `pub mod list_products;`; routes/bootstrap name
`list_products`; `OrderItem` → `list_order_items`.

---

## Phase 9 — Full-stack (frontend) — `web/` ✅ DONE

**Status:** ✅ DONE — 9.0 (`33d4113`) · 9.1 (`4ea452e`) · 9.2 (`752dd04`) · 9.3. Next: Phase 10
(optional, triggered by the first non-trivial validation rule).

Rails-style: `scaffold` leaves a working CRUD screen per entity, and the project carries the
structure to grow the frontend by hand. Same Dependency Rule as the backend, but **no layer
without logic**: the generated CRUD has a domain (types + port), an HTTP adapter and the screens —
`application/` exists empty until a real use case appears. Why this stack, and why not WASM /
HTMX / openapi-generator: [ADR-0013](docs/adr/0013-web-frontend-react-daisyui-bun.md).

### Stack (pinned in the template's `package.json`, exact versions)

| Concern | Choice | Not |
|---|---|---|
| Runtime + package manager | **Bun** (`packageManager` field) | pnpm / Node |
| UI | **React 19** + **daisyUI 5** on Tailwind v4 (CSS classes, no JS) | shadcn |
| Routing | **wouter** (~2 KB, hooks) — route table generated | TanStack Router |
| Server state | `useAsync` hook in `presentation/core/hooks/` | TanStack Query |
| Forms | native `<form>` + controlled state | form libraries |
| Wire types | **openapi-typescript** (types only) + **openapi-fetch** (~6 KB client) | openapi-generator, Orval |
| Bundler / dev server | Vite (`/api` proxied to `:8080` — no CORS in dev) | — |
| Tests | `bun test` + happy-dom + `@testing-library/react` | Vitest |
| Lint / format | Biome | ESLint + Prettier |
| Dependency Rule | dependency-cruiser (`bun run lint:arch`), as in bitacora | — |

`bun test` with happy-dom and testing-library was verified in 9.0 (no Vitest). Tool scripts run as
`bun --bun <tool>`; TypeScript stays on 5.x — both explained in ADR-0013 § Verified in 9.0.

### Generated layout (entity `Product`)

**[G]** regenerated from puerto.toml on every scaffold / `generate bootstrap` — never hand-edit ·
**[S]** written once by scaffold, then the user's · **[T]** from the `puerto new` template.

```
docs/api/openapi.json                              [G] written by the Rust spec test
web/
  package.json · tsconfig.json · vite.config.ts · biome.json
  .dependency-cruiser.cjs · index.html             [T]
  src/
    main.tsx · index.css                           [T] @import "tailwindcss"; @plugin "daisyui";
    domain/product/
      model.ts                                     [S] Product, ProductDraft, enum VO unions
      errors.ts                                    [S] ProductError { code } — code = ErrorResponse.name
      repository.ts                                [S] ProductRepository (port): list/get/create/update/remove
    application/
      README.md                                    [T] where use cases go once there is logic
    infrastructure/
      http/client.ts                               [S] createApiClient() + apiErrorCode() — written
                                                       with the first slice, never overwritten
      http/schema.d.ts                             [G] openapi-typescript
      product/product-repository-http.ts (+ .test.ts)  [S] DTO ↔ model, ErrorResponse → ProductError
    presentation/
      core/generated/dependencies.ts               [G] composition root: Dependencies + createDependencies()
      core/generated/routes.tsx                    [G] AppRoutes (wouter <Switch>) + nav entries
      core/dependencies.tsx                        [T] DependenciesProvider + useDependencies()
      core/hooks/use-async.ts                      [T] AsyncState<T>: loading | error | ok
      shared/ui/                                   [T] layout · error-alert · empty-state · confirm-dialog
      pages/home.tsx                               [T] links to each entity and the Swagger UI
      features/product/
        containers/ product-list-container.tsx · product-detail-container.tsx
                    product-form-container.tsx (create + edit)  (+ tests)       [S]
        views/      product-list-view.tsx · product-detail-view.tsx · product-form-view.tsx  [S]
    test-support/product.ts                        [S] ProductMother + fakeProductRepository
    test-support/render.tsx                        [T] renderScreen(ui, deps, path) for screen tests
```

Routes: `/products` · `/products/new` · `/products/:id` · `/products/:id/edit`. `{plural}` comes
from `naming::entity_ctx`; TS file names are the kebab-case of the snake ones (`order-item`).

Dependency Rule (`.dependency-cruiser.cjs`): `domain` imports nothing (no npm, no other layer);
`application` → `domain`; `infrastructure` → `domain`; `presentation` → all; only
`presentation/core/generated/dependencies.ts` imports `infrastructure`. Containers and views reach
adapters only through `useDependencies()`.

**Containers call the repository port directly.** A use case class that only delegates is
ceremony; when real logic arrives (a rule, an orchestration of two repositories) the user writes
`application/<entity>/<action>.ts` and the container switches to it. Puerto never generates one.

### Behaviour

- **`puerto new` includes `web/` by default.** `--no-web` skips it; the interactive flow asks
  (default yes). puerto.toml gets `[project] web = true` — absent means `false`, so a project
  without it generates nothing on the frontend.
- **`scaffold <Name>`** in a `web = true` project also writes the entity's web slice and
  regenerates both `core/generated/*` files. `--force` and the conflict guard cover the [S] web
  files exactly like the Rust ones.
- **`generate web <Name>`** — layer command (Phase 8 family): the web slice only + regeneration.
  Refused for an entity that is not in puerto.toml.
- **`generate bootstrap`** regenerates `bootstrap.rs` **and** the two web [G] files.
- Only CRUD-scaffolded entities get a web slice (all five CRUD use cases in puerto.toml). The
  Greeting demo gets none.
- **`generate use-case`** writes nothing in `web/` — a custom use case has no endpoint (ADR-0012).
- **`puerto validate`** drift check: in a `web = true` project, a CRUD entity without
  `web/src/presentation/features/<kebab>/` is reported, like a missing Rust module.
- **Fields → TS types and form controls** — one decision per field in `types.rs` (ADR-0011):

  | Rust type | TS type | Control |
  |---|---|---|
  | `String`, `Uuid` | `string` | `input type=text`, `required` |
  | `i64`, `f64` | `number` | `input type=number` (`step=any` for `f64`) |
  | `bool` | `boolean` | `checkbox` |
  | `DateTime<Utc>` | `string` (ISO 8601) | `input type=datetime-local` |
  | `Option<T>` | `T \| null` | as `T`, not `required`; empty → `null` |
  | `Vec<String>`, `Vec<i64>` | `T[]` | text input, comma-separated |
  | `HashMap<String, String>` | `Record<string, string>` | textarea, `key=value` per line |
  | enum VO | union of the variants (`"Draft" \| "Paid"`) | `<select>` |

  Non-enum VOs are their inner primitive on the wire, so on the frontend too. Enum VOs are a
  plain `string` in the spec; the adapter narrows it to the union.
- **No client-side copy of domain validation.** The server is the authority: a 422's
  `ErrorResponse.name` (`product.validation_error.name_empty`) becomes `ProductError.code` and the
  form shows it. HTML `required` / `type` only. Sharing the real rules is Phase 10.
- **Spec export.** When `web = true`, `bootstrap.rs` carries a `#[cfg(test)]` test that builds
  every `{Entity}Api` from the `Mock{Uc}UseCase`s (ADR-0012) and compares `spec()` with
  `docs/api/openapi.json`; `UPDATE_OPENAPI=1` rewrites it. No server, no database. The
  `OpenApiService` construction is shared between `build_app()` and the test so they cannot
  differ.
- **Sync step.** Project `make web/sync` = `UPDATE_OPENAPI=1 cargo test openapi` + `bun run
  openapi:types` (writes `schema.d.ts`). Puerto never runs `cargo` or `bun` itself; after a
  scaffold it prints `make web/sync` as the next step. Until then `bun run typecheck` fails —
  that failure is the drift check.
- Project Makefile: `web/install`, `web/dev`, `web/test`, `web/lint`, `web/sync`; `make test` and
  `make lint` include `web/` when the directory exists.
- Generated `AGENTS.md` gets a frontend section (layers, [G] files, `make web/sync` after
  touching a DTO, where use cases go); its test (ADR-0010) covers it.

### Out of scope (v1)

Auth · i18n · pagination (the list endpoint has none) · serving `web/dist` from `presentation` in
production · theme switching beyond daisyUI's defaults · custom use cases on the frontend ·
generated `application/` use cases.

### Pieces (one commit each)

1. ✅ **9.0 Shell** — `[project] web`, `--no-web`, prompt, static `web/` template (no entity),
   `bun test` spike, Makefile targets, AGENTS.md section, compile-matrix scenario `web_shell`.
   As built: `web/` lives in `crates/cli/template/web/` and `--no-web` removes it (with the root
   `AGENTS.md` section), the way `--no-demo` removes Greeting — so the snapshot is `no_web`
   (what the flag deletes); `web_shell` is the matrix test. `web/AGENTS.md` holds the frontend
   rules. `make web/sync` moves to 9.1 (nothing to sync before the spec export). The two
   `core/generated/*` files are template copies until 9.2 generates them.
2. ✅ **9.1 Spec export** — the `bootstrap.rs` spec test + `docs/api/openapi.json`.
   As built: a **missing** `openapi.json` is written and the test passes — a fresh project's
   `make test` is green with nothing to sync; an existing one that differs fails. The compile
   matrix runs the test twice per web scenario (writes, then compares: the export is
   deterministic) and `web_shell` runs `openapi:types` before typecheck. `make web/sync` and the
   scaffold's "Next: make web/sync" hint land here. The `domain-use-case` IDE snippet now ships
   the `mocks` module too — the spec test needs a mock per use case. `client.ts` waits for 9.2,
   its first importer.
3. ✅ **9.2 CRUD slice** — all-primitive entity: domain, infrastructure, presentation, test-support,
   generated `dependencies.ts` / `routes.tsx`, `generate web`, conflict guard, validate drift.
   As built: "all-primitive" = `String`, `Uuid`, `i64`, `f64`, `bool`, and non-enum VOs over them
   (`types::web_supported`). A CRUD entity with any other field type gets **no slice** and no
   route — scaffold warns, `generate web` refuses, validate does not report it — so every
   intermediate project still typechecks. `client.ts` is written with the first slice, never
   overwritten. Tests render screens with `test-support/render.tsx` (`renderScreen(ui, partial
   deps, path)`, wouter memory location); two dependency-cruiser rules cover `test-support/`.
   `make web/sync` also runs `bun run format` (Biome, linter off). Decisions: ADR-0013 § Decided
   in 9.2.
4. ✅ **9.3 Every type** — Option / Vec / HashMap / DateTime / enum VO types and controls.
   As built: the 9.2 gate is gone — every CRUD entity gets a slice (`has_web_slice` = the five
   CRUD use cases). Each field's shape (`types::WebShape`) decides its expressions in
   `web_field_ctx`; conversions are helpers of a new template file
   `presentation/shared/forms.ts` (+ tests): `textOf` / `textOrNull` / `numberOrNull` /
   `booleanOrNull`, `splitList` / `splitNumbers`, `formatEntries` / `parseEntries`,
   `toDateTimeLocal` / `fromDateTimeLocal` / `dateTimeOrNull`, `formatDateTime`. Each file imports
   only the helpers its fields call. An `Option` is an optional property on the wire (poem omits
   `required`), `null` in the model: the adapter maps `dto.x ?? null` in, `draft.x ?? undefined`
   out. `Option<bool>` is a `<select>` (—/Yes/No), not a checkbox, so it can be `null`. An enum VO
   is a union with `statusValues` + `parseStatus()` in `model.ts`, rejecting with the backend's
   `{entity}.invalid_{vo}`; the adapter and the form narrow through it. Mothers hold present,
   non-empty values (`Option` set, `["example"]`, `{ key: "value" }`, a whole-minute instant) so
   the form round-trip tests convert every field. Snapshot + matrix scenario `web_every_type`
   (entity `Case`, every type — and a TypeScript keyword as its name).

### Test scenarios

- Structural: `puerto new` writes `web/` and `web = true`; `--no-web` writes neither; scaffold in a
  `web` project writes every [S] file of the layout and no `application/<entity>/`; in a non-`web`
  project writes nothing under `web/`; `dependencies.ts` / `routes.tsx` list every CRUD entity
  and skip Greeting; `generate use-case` leaves `web/` untouched; `generate web` refuses an
  undeclared entity; re-scaffold without `--force` refuses when web files exist; validate reports
  a missing feature dir; `OrderItem` → `order-item` files, `/order_items` routes,
  `orderItemRepository`.
- Snapshots: `no_web` (9.0 — the shell is template, so its snapshot is what `--no-web` deletes),
  `web_crud`, `web_every_type` (`make test/snapshots`).
- Compile matrix (`make test/full`, needs `bun` on `PATH`): generate, `cargo test` (writes the
  missing spec, then a second run compares — 9.1), `bun install`, `bun run openapi:types`, `bun run typecheck`,
  `bun run lint`, `bun run lint:arch`, `bun test`.
- Generated web tests (shipped in every project): the HTTP repository maps 2xx → model and an
  `ErrorResponse` → `ProductError(code)`, with `fetch` stubbed; list container renders rows /
  empty state / error alert; detail container renders the entity / 404 code; form container
  creates a draft, edits an existing one and shows a 422 code; delete asks for confirmation.
- CI: `oven-sh/setup-bun` in the `test/full` job and in `release.yml` (9.0 ✅).

---

## Phase 10 — Shared domain rules via WASM (optional, later)

**Not started. Trigger:** custom validation rules on value objects (`min` / `max` modifiers —
`value_objects.md` § Future scope) or hand-written invariants that the frontend would otherwise
duplicate. Until then the generated rules are trivial (non-empty string, enum variant) and
puerto.toml already keeps both sides consistent at generation time.

Idea: compile `business::domain` to WASM (`wasm-bindgen` + `tsify`) and expose the VO
constructors and enums to `web/src/domain/`, so a form validates with the **same** Rust code the
API runs. Repository traits, `async-trait` and `mockall` stay behind a feature the WASM build
leaves off.

To decide when it starts (an ADR): opt-in flag vs default; bundle cost (`chrono`, `uuid`);
wasm-pack in the toolchain and the compile matrix; how a VO error reaches the form (the same
`ErrorResponse.name` code the server would send).

---

## Phase 11 — Typed ids, one repository error, paged lists (T-24, T-28, T-27) ✅ DONE

**Status:** ✅ DONE. Backlog items from `puerto_vs_document_api.md` § 2.4, 2.6, 2.7. Each one
changes generated output (`feat!`); no project generated before this phase is in use, so there is
no migration guide beyond the changelog. One commit per piece, in this order — 11.1 changes the
repository's error type and 11.2 rewrites `find_all`, so `find_all` is written once, over
`RepositoryError`.

### 11.0 — Newtype ids (T-24) ✅

Every CRUD entity's id is its own type, so `find_by_id(company_id)` no longer compiles where a
`ProductId` is expected.

- `model.rs` declares, above the entity:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
  pub struct ProductId(Uuid);
  impl ProductId {
      pub fn generate() -> Self;          // Uuid::new_v4
      pub fn from_uuid(value: Uuid) -> Self;
      pub fn value(&self) -> Uuid;
  }
  impl std::fmt::Display for ProductId   // `%id` in the tracing calls keeps working
  ```
  Generated per entity, not a `macro_rules!`: the type is readable where it is defined, and the
  generator already is the macro. `Product::new` uses `ProductId::generate()`.
- `Product.id`, `Get/Update/DeleteProductParams.id`, `ProductRepositoryTrait::find_by_id(id)` and
  its mock take `ProductId`. The custom use case template is unchanged (no id).
- The edges convert: routes wrap `Path<Uuid>` with `ProductId::from_uuid`, `ProductDto.id` is
  `entity.id.value()` (the wire stays a `string(uuid)` — `web/` is untouched); `ProductDb.id` stays
  `Uuid` (`from_uuid` in `TryFrom`, `.value()` in `From`) and the Pg repository binds `id.value()`.
- Tests that need a missing id use `ProductId::generate()`, not `Uuid::new_v4()`. A `Uuid` import
  appears only where a `Uuid` *field* needs it.
- The non-CRUD path (`scaffold::run(…, crud = false, …)`, tests only) gets the same id.

Test scenarios: model declares `ProductId` and `pub id: ProductId`; get/update/delete params and
`find_by_id` take `ProductId`; routes convert with `ProductId::from_uuid`; DTO uses `.value()`;
Pg row conversion uses `from_uuid` / `.value()`; no generated file of a fieldless CRUD entity
imports `uuid::Uuid` without using it (compile matrix, `-D warnings`). Snapshots re-recorded.

### 11.1 — One repository error (T-28) ✅

Repositories speak one error, whatever the entity and the adapter; the entity's error converts
it. The `23505 → Duplicate` mapping moves out of each repository into one function.

- `business/src/domain/shared.rs` + `business/src/domain/shared/repository_error.rs` ship in the
  template (`pub mod shared;` in the `domain` block of `lib.rs`), with:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
  pub enum RepositoryError {
      #[error("repository.duplicate")]    Duplicate,    // a unique constraint rejected the write
      #[error("repository.invalid_data")] InvalidData,  // a stored row fails the domain's rules
      #[error("repository.unavailable")]  Unavailable,  // the store failed or is unreachable
  }
  ```
  Shared value objects (`generate value-object`) now land next to it: `shared/value_objects.rs`
  and `shared/errors.rs` are declared by appending to `shared.rs` — no more `shared/mod.rs` (the
  rule is no `mod.rs`); `shared.rs` is created if missing.
- Every repository trait (CRUD, non-CRUD, Greeting) returns `Result<_, RepositoryError>`; the
  mocks follow.
- `errors.rs` gains `impl From<RepositoryError> for ProductError`: `Duplicate → Duplicate`,
  `InvalidData | Unavailable → RepositoryError`, with one test per arm. The entity's error codes
  — the API contract — do not change. Use cases keep `?` (the `From` converts).
- `infrastructure/src/db.rs` gains `pub fn map_sqlx_error(err: &sqlx::Error) -> RepositoryError`
  (`23505` → `Duplicate`, anything else → `Unavailable`), unit-tested on non-database errors. Pg
  repositories log with context and convert with it; a row whose `TryFrom` fails becomes
  `InvalidData` (logged with the domain error).
- Pg integration test, when the entity has a `unique` field: saving a second entity with the same
  value returns `RepositoryError::Duplicate`.

Test scenarios: template ships `shared.rs` + `repository_error.rs` and `lib.rs` declares
`shared`; `generate value-object` + scaffold writes `shared/value_objects.rs` and `errors.rs`,
appends both to `shared.rs`, never writes `shared/mod.rs`, and is idempotent; repository traits
return `RepositoryError`; `errors.rs` has the `From` impl; `db.rs` has `map_sqlx_error` and the
Pg repositories call it, with no inline `23505`; the `--no-demo` project still declares `shared`.

### 11.2 — Paged lists (T-27) ✅

`list_*` reads one page — never the whole table.

- `business/src/domain/shared/pagination.rs` (template, declared in `shared.rs`):
  `DEFAULT_PAGE_LIMIT = 20`, `MAX_PAGE_LIMIT = 100`; `PageRequest` with private `limit: u32` /
  `offset: u32`, `PageRequest::new(limit: Option<u32>, offset: Option<u32>)` clamps the limit to
  `1..=MAX_PAGE_LIMIT` (absent → default, absent offset → 0) — no route can bypass the cap;
  `Default`; `Page<T> { items, total: u64, limit: u32, offset: u32 }` with `Page::new(items,
  total, request)` and `map`. Unit tests on the clamping.
- `find_all(&self, page: PageRequest) -> Result<Page<Product>, RepositoryError>`. Pg: `ORDER BY
  created_at DESC, id LIMIT $1 OFFSET $2` plus a `COUNT(*)` of the non-deleted rows. InMemory:
  an empty page. `ListProductsParams { page: PageRequest }`, the use case returns
  `Page<Product>`.
- `GET /products?limit=&offset=` (`Query<Option<u32>>` each) answers `ProductPageDto { items,
  total, limit, offset }` — `limit` is the one actually used, after the cap.
- `web/`: `src/domain/shared/page.ts` (template: `PageRequest`, `Page<T>`, `PAGE_SIZE = 20`);
  the port's `list(page)` returns `Page<Product>`; the HTTP adapter sends `limit` / `offset` as
  the query; the fake repository slices; the list container keeps the offset and renders a new
  static `shared/ui/pagination.tsx` ("1–20 of 45", Previous / Next, nothing when everything fits
  on one page). Empty state when `total` is 0.

Test scenarios: domain — the limit is clamped to the max, a zero limit becomes 1, absent values
take the defaults; application — the use case passes the page to the repository and returns its
`Page`; routes — `?limit=5&offset=10` reaches the use case as that page, the body carries
`items` and `total`; Pg — a page of a larger table has `limit` items and the full `total`; web —
the HTTP adapter sends the query and maps the items, the list container shows the next page when
Next is pressed, `Pagination` disables Previous on the first page and Next on the last.

---

## Phase 12 — Runtime crates (ADR-0017)

**Status:** done — 12.0, 12.1 and 12.2. Decision: [ADR-0017](docs/adr/0017-runtime-crates-next-to-the-generator.md).
Every piece is a **move**: code that is identical in every generated project leaves the template
and becomes a crate in Puerto's workspace. No new behaviour, no error code or HTTP status changes
(ADR-0007, 0008, 0015, 0016 hold) — the generated projects' tests prove it, unchanged in intent.
Each piece changes generated output (`feat!`); no project generated before it is in use, so the
changelog is the migration guide. One commit per piece, in this order (12.1 and 12.2 depend on
12.0's workspace and `[patch]` plumbing).

### 12.0 — Workspace, release plumbing and `puerto-core` ✅

As built, two refinements of the spec below: the requirement is rendered **once**, in the root
`Cargo.toml`'s `[workspace.dependencies]` (`puerto-core = "0.13"`), and `business`,
`infrastructure` and `presentation` each inherit it with `{ workspace = true }` — the Pg/InMemory
repositories, routes and DTOs import `puerto_core` too, and 12.1/12.2 add their crates in the same
place. The version is substituted when the embedded template is extracted
(`runtime::render_manifest`), so `new` and the test harness get the same manifest. A shared value
object's first scaffold creates `shared.rs` and `pub mod shared;` (what `generate value-object`
alone never did: it only writes puerto.toml).

- Puerto's workspace gains `crates/core` (`puerto-core`). Same version as `crates/cli`; the
  workspace sets `version.workspace = true` for both so they cannot drift. `publish = true`,
  `description`, `license`, `repository`, `rust-version` as `puerto` has.
- `puerto-core` dependencies: `thiserror` only (`async-trait` arrives with the first port). It
  holds, moved verbatim with their tests:
  - `pagination.rs` — `PageRequest`, `Page<T>`, `DEFAULT_PAGE_LIMIT`, `MAX_PAGE_LIMIT`;
  - `repository_error.rs` — `RepositoryError` (`repository.*` codes unchanged).
  Re-exported at the root: `puerto_core::{Page, PageRequest, RepositoryError}`. `RepositoryError`
  becomes `#[non_exhaustive]`; generated `From<RepositoryError>` impls gain no `_` arm — they live
  outside the crate, so the compiler would demand one: the arm maps to `RepositoryError` (500) and
  the per-arm tests stay one per *named* variant.
- Template: `business/src/domain/shared/{pagination,repository_error}.rs` are deleted;
  `shared.rs` no longer declares them (it is deleted when empty, and `pub mod shared;` with it —
  `generate value-object` recreates both, as it already handles a missing `shared.rs`).
  `business/Cargo.toml` gains `puerto-core = "<cli minor>"`, rendered from the CLI's own
  `CARGO_PKG_VERSION` (`"0.14"` for `0.14.x`), never hard-coded in the template.
- Generators import `puerto_core::{…}` instead of `crate::domain::shared::…` (`errors.tera`,
  repository traits and mocks, `list_*` use case, Pg/InMemory repositories, routes, DTOs).
- Compile matrix (`make test/full`, `make test/db`): every generated project gets
  ```toml
  [patch.crates-io]
  puerto-core = { path = "<puerto>/crates/core" }
  ```
  appended to its root `Cargo.toml` by the test harness (not by `puerto new`), so templates and
  the unreleased runtime are tested together.
- `release.yml`: publish runtime crates first, in dependency order, each skipped when its version
  is already on crates.io (same check as `puerto`), then `puerto`. The tag check covers every
  crate's version. `release.md` lists the order and the hand-publish fallback.
- `puerto validate` warns (does not fail) when a runtime crate in the project's `Cargo.toml`
  is on a different minor than the CLI: `warning: puerto-core 0.13 but puerto 0.14 — see the
  CHANGELOG migration guide`.
- Docs: `architecture.md` (domain may depend on `puerto-core`), `AGENTS.md` of Puerto and the
  generated root `AGENTS.md` (which runtime crate owns what — ADR-0010's test checks it names
  them), `puerto-toml.md` where it names the moved paths.

Test scenarios: `puerto new` writes `puerto-core = "<minor>"` in `business/Cargo.toml` and no
`domain/shared/{pagination,repository_error}.rs`; `--no-demo` project still compiles; scaffold
imports `puerto_core::RepositoryError` / `PageRequest` / `Page` and never `domain::shared::
repository_error`; `generate value-object` on a project without `shared.rs` creates it and
declares `pub mod shared;`; the rendered version follows `CARGO_PKG_VERSION` (unit test on the
render function); `validate` warns on a minor mismatch and is silent on a patch difference;
`puerto-core` unit tests (clamping, codes) pass in Puerto's workspace; `make test/mutation`
covers `crates/core`. Snapshots re-recorded — the `.snap` diff is deletions plus import changes.

### 12.1 — `puerto-web` ✅

As built, where it departs from the spec below:

- **`IntoErrorResponse` stays in the project** (`presentation/src/api/error.rs`, the trait alone);
  only `ErrorResponse` moved. Each `error_mapper.rs` implements the trait for an error of
  `business`: with the trait in `puerto-web` both would be foreign to `presentation`, which the
  orphan rule (E0117) forbids. `api.rs` keeps `pub mod error;`.
- **Health is two functions, not a `HealthApi`**: `puerto_web::health::{probe, always_ready}` build
  the `ReadinessProbe`, `health::mount(route, probe)` adds `/health` + `/health/ready` (still plain
  poem routes outside the OpenAPI spec, as before). `puerto_web::routes(api, &config, probe)` puts
  them next to `/api` and the Swagger UI.
- **`App::serve(build)` adds tracing and CORS around what `build` returns**, so `bootstrap.rs`
  names neither: `build_app(config: Config) -> impl Endpoint` ends with
  `crate::app::configure(puerto_web::routes(openapi_service(…), &config, ready))`.
- **`app::configure(routes: Route) -> impl Endpoint`**, not `-> Route`: a `Route` cannot carry
  middleware (`.with` returns another type). An adapter swap is not possible there — the
  repositories are built before it — so the hook is documented for middleware and routes only.
- `puerto-web` does not depend on `puerto-core` yet: nothing in it uses it.
- `Config` is built by `from_env`, `from_vars(lookup)` (tests) or `Config::default().with_*`.
  `PUERTO_BANNER` accepts `true`/`false`/`1`/`0`; an empty value counts as unset. The banner says
  `PUERTO` and the runtime's version. `puerto_web::Error`'s `Debug` is its message, so `main`
  returning it prints `SERVICE_PORT="abc" is not valid: …`.
- `presentation/Cargo.toml` drops `tracing-subscriber`, `dotenvy` and tokio's `signal` feature.

- `crates/web` (`puerto-web`), depends on `puerto-core`, `poem`, `poem-openapi`, `tokio`,
  `tracing`, `tracing-subscriber`, `dotenvy`. Moved, with tests:
  - `ErrorResponse`, `ErrorResponse::from_code`, `IntoErrorResponse` (from `api/error.rs`);
  - health: `puerto_web::health::HealthApi` taking a readiness probe
    (`Arc<dyn Fn() -> BoxFuture<'static, bool> + Send + Sync>`; `--db` passes
    `puerto_sqlx::ping` in 12.2, otherwise always ready);
  - `Config::from_env()` — `SERVICE_PORT` (default 8080), `CORS_ALLOWED_ORIGINS`,
    `PUERTO_BANNER` (replaces `HARBOR_BANNER`); reads `.env` via `dotenvy`; an invalid value is an
    error at startup, not a silent default (today `SERVICE_PORT=abc` silently falls back to 8080);
    `#[non_exhaustive]`, built only through `from_env` / a builder;
  - `App::new(config).serve(build_app)` — tracing subscriber, banner, listener, graceful
    shutdown with `SHUTDOWN_DEADLINE` (ADR-0008), CORS from the config;
  - `openapi_service(apis)` setup now in `bootstrap.rs` (title, version, Swagger UI path).
- Template: `main.rs` shrinks to `Config::from_env()` + `App::new(config).serve(…)`;
  `health.rs` and `api/error.rs` are deleted; `api.rs` stops declaring `error`. Generated error
  mappers and routes import `puerto_web::{ErrorResponse, IntoErrorResponse}`.
- New hand-written hook, created once by `puerto new`, never touched by any generator:
  `presentation/src/app.rs` with `pub fn configure(route: Route) -> Route { route }` — called by
  `bootstrap.rs` last, the one place for extra middleware or an adapter swap. `conflict` guards
  it like any user file.
- `bootstrap.rs` calls `puerto_web` for the service and CORS; its shape is otherwise unchanged
  (still generated, still the composition root — ADR-0017 § 3).
- `[patch.crates-io]` in the matrix gains `puerto-web`.

Test scenarios: generated `main.rs` has no server/shutdown code and names `puerto_web::App`;
no `health.rs` / `api/error.rs`; `app.rs` exists after `new`, survives `scaffold --force` and
`generate bootstrap` byte for byte; `bootstrap.rs` calls `app::configure`; route tests (ADR-0012)
still assert the same statuses and `name` codes; in `crates/web`: `/health` 200, `/health/ready`
503 when the probe is false, `Config::from_env` rejects a non-numeric port, CORS answers a
preflight from an allowed origin and not from another. Snapshots re-recorded.

### 12.2 — `puerto-sqlx` ✅

As built, where it departs from the spec below:

- `bootstrap.tera` changes too: `run_migrations` takes the migrator, so the generated call is
  `infrastructure::db::run_migrations(&pool, &infrastructure::db::MIGRATOR)`. The repository
  templates are untouched (`crate::db::map_sqlx_error` resolves through the re-export).
- `puerto-sqlx` is a `--db` dependency only: `new --db` adds `puerto-sqlx = "<cli minor>"` to the
  root `[workspace.dependencies]` and `{ workspace = true }` to `infrastructure` (which keeps
  `sqlx` for its queries and `migrate!`). A project without a database never names it.
- The matrix's `[patch.crates-io]` lists only the runtime crates the project's manifest names — an
  unused patch is a cargo warning in every build.
- `DatabaseError` becomes `#[non_exhaustive]`; `map_sqlx_error` drops the let-chain (the
  published crate's `rust-version` is 1.85). Puerto's root manifest gains
  `[workspace.dependencies] puerto-core = { version, path }`, bumped with the workspace version.
- Tests in `crates/sqlx`: the non-database mapping, the error codes, `ping` false on an unreachable
  server, an invalid URL refused; under `make test/db` a real `23505` → `Duplicate` and `ping` true.
  `/health/ready` 503 itself is `puerto-web`'s test (a false probe).

- `crates/sqlx` (`puerto-sqlx`), depends on `puerto-core`, `sqlx` (postgres, runtime-tokio).
  Moved from `templates/infrastructure/db.tera`, with tests: `create_postgres_pool`, `ping`,
  `map_sqlx_error`, `DatabaseError`.
- `run_migrations` cannot move as is: `sqlx::migrate!("./migrations")` embeds the *project's*
  directory at compile time. It becomes `puerto_sqlx::run_migrations(pool, &MIGRATOR)`, and the
  project keeps one line: `pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");` in
  `infrastructure/src/db.rs`, which otherwise re-exports `puerto_sqlx::*` — so generated
  repositories keep `crate::db::map_sqlx_error` and no `.tera` beyond `db.tera` changes.
- `--db` template `infrastructure/Cargo.toml` gains `puerto-sqlx`; `/health/ready` gets
  `puerto_sqlx::ping` through 12.1's probe.
- `[patch.crates-io]` in `make test/db` gains `puerto-sqlx`.

Test scenarios: `--db` project's `db.rs` is the `MIGRATOR` line plus the re-export; Pg
repositories compile unchanged; `make test/db` — a duplicate `unique` value still returns
`RepositoryError::Duplicate`, `/health/ready` 503 with Postgres stopped; in `crates/sqlx`:
`map_sqlx_error` maps a non-database error to `Unavailable` (Postgres-backed `23505` test runs
under `make test/db`). Snapshots re-recorded.

### After Phase 12

New infrastructure lands in the runtime, split per ADR-0017 § 1: ports in `puerto-core`,
adapters in their own crate, domain-facing parts (the `User` entity, login use cases) generated.
Candidates, in roadmap order: `UnitOfWork` (T-23), auth, jobs (T-29), mailer, storage.
T-23 (with T-29's second binary) is Phase 13; the mailer, Phase 14, is the first consumer built on it;
auth is Phase 16.
`puerto eject <component>` once a runtime crate has something worth ejecting.

---

## Phase 13 — Domain events: unit of work, outbox, worker (T-23, T-29)

**Status:** done — 13.0 (`7b83e3f`) · 13.1 (`9947162`) · 13.2 (`789a0ed`) · 13.3
(`02578b8`, with `960e01f`) · 13.4 (`31f6200`, `ea1c46f`, `2ad0263`) · 13.5 (`5441eeb`,
`7db138a`, `a798b26`, with `372596d`). Decision:
[ADR-0018](docs/adr/0018-domain-events-outbox-pluggable-transport.md).
Every write in an `events` project saves the aggregate and its event in one transaction (outbox).
A second binary, `worker/`, relays the outbox to a transport and runs the consumers. The transport
is an adapter: `db` (Postgres, no broker) and `kafka` in this phase. A project without `events`
is generated exactly as today: no snapshot of the existing matrix scenarios changes, except where
a piece says otherwise. One commit per piece, in this order.

Glossary used below, for entity `Product`:

| Name | Where | Generated |
|---|---|---|
| `ProductSnapshot`, `ProductEvent` | `business/src/domain/product/events.rs` | always regenerated from puerto.toml |
| `ProductUnitOfWork`, `ProductUnitOfWorkFactory` | `business/src/domain/product/unit_of_work.rs` | once, by scaffold |
| `PgProductUnitOfWorkFactory` | `infrastructure/src/product/unit_of_work.rs` | once, by scaffold |
| `EventEnvelope`, `DomainEvent`, `EventHandler`, `HandlerOutcome` | `puerto-core` | runtime |
| `<consumer>` handler | `worker/src/consumers/<consumer>.rs` | once, by `generate consumer` |
| consumer registry | `worker/src/generated/registry.rs` | always regenerated from puerto.toml |

### puerto.toml additions

```toml
[project]
name = "shop"
db = true
events = "db"                       # "db" | "kafka"; absent = no events. Requires db = true

[[entity]]
name = "Product"
use_cases = ["create_product", "get_product", "list_products", "update_product", "delete_product"]
events = ["product_published"]      # optional: custom events beyond created/updated/deleted

[[consumer]]
name = "notify_new_product"         # snake_case, unique; file worker/src/consumers/notify_new_product.rs
events = ["product_created", "product_published"]   # event types it subscribes to
```

Additive (a minor bump). `puerto validate` adds these checks: `events` is `db` or `kafka`; `events`
without `db = true` is an error; custom event names are snake_case, unique per entity and do not
collide with the CRUD ones; a consumer's `events` are all declared by some entity (CRUD or
custom); consumer names are snake_case and unique, and every declared consumer has its file on
disk (the same drift check as entities).

### 13.0 — ADR-0018 + this spec ✅

### 13.1 — `puerto-core`: events, ports and delivery policy ✅

Settled ports (`puerto_core::events::transport`): `Outbox` (`try_lead`, `fetch_unpublished`,
`mark_published` — the relay's input, so `puerto-events` names no Postgres), `EventPublisher`
(`publish(&EventEnvelope)`, one event at a time so the relay stops at the first failure),
`EventSubscription` (`consumer()`, `next_batch(max) -> Vec<Claimed>`, `settle(&Claimed,
&Delivery)`; `Claimed { envelope, attempt }`), `DeadLetterSink::record(&DeadLetterRecord)`
(`for_event` / `unreadable`, payload trimmed to 4000 chars) and `TransportError::{Unavailable,
InvalidData}`. Envelopes read back from a store are built with `EventEnvelope::from_parts`.

No generated output changes. `crates/core` gains an `events` module and the dependencies
`async-trait`, `serde`, `serde_json`, `uuid`, `chrono` (ADR-0018 extends ADR-0017's table).

- `trait DomainEvent`: `event_type() -> &'static str`, `aggregate_type() -> &'static str`,
  `aggregate_id() -> Uuid`, `schema_version() -> u16`, `payload() -> serde_json::Value`.
- `EventEnvelope`, `#[non_exhaustive]`: `id: Uuid`, `event_type`, `aggregate_type`,
  `aggregate_id`, `schema_version`, `occurred_at: DateTime<Utc>`, `payload: Value`,
  `headers: BTreeMap<String, String>`. `EventEnvelope::new(&impl DomainEvent)` assigns the id
  (v7, which sorts by time) and `occurred_at`. `with_header(k, v)`. `decode::<T: DeserializeOwned>()`
  returns `Result<T, DecodeError>`.
- `trait EventHandler: Send + Sync { async fn handle(&self, event: &EventEnvelope) -> HandlerOutcome }`;
  `HandlerOutcome::{Ack, Retry, DeadLetter { reason: &'static str, detail: String }}`,
  `#[non_exhaustive]`. The reason constants are `REASON_PAYLOAD_INVALID`,
  `REASON_MAX_DELIVERIES_EXCEEDED` and `REASON_PERMANENT_ERROR`.
- `delivery::{decide, backoff_for, Delivery, DEFAULT_MAX_DELIVERIES}`, the same policy as
  document-api: `Ack → Ack`, `DeadLetter → DeadLetter`, `Retry` at or above the cap →
  `DeadLetter(max_deliveries_exceeded)`, otherwise `Retry { delay }`. Backoff 1/5/15/60/300 s,
  the last value repeating.
- The transport ports the worker drives (`EventPublisher` for the relay's output,
  `EventSubscription` for a consumer's input) and `DeadLetterRecord` / `DeadLetterSink`. Their
  exact signatures are settled here, with a fake of each in the tests.

Test scenarios: an envelope built from a test event exposes the event's metadata; its `id` is
unique per call; `decode` round-trips the payload and rejects a payload of another shape with
`DecodeError`; `decide` covers every arm plus the `>=` boundary (attempt 4 of 5 retries, attempt 5
dead-letters); backoff grows and is capped; reason codes are stable strings. `make test/mutation`
covers `events` with zero survivors.

### 13.2 — `puerto-sqlx`: Pg unit of work, outbox, delivery store ✅

Done as specified, plus what the code settled: `dead_letters` gets
`UNIQUE (event_id, consumer)` (`dead_letters_event_consumer`) so the sink is
`ON CONFLICT DO NOTHING` — a message with no `event_id` never conflicts. A claim **counts as a
delivery**: `next_batch` increments `attempts` and hides the row for a lease
(`DEFAULT_CLAIM_LEASE`, 60 s, `with_lease`), so a worker that dies mid-handle neither loses the
event nor gets unlimited tries; `settle(Retry)` only moves `next_attempt_at`. Claims come in
outbox `seq` order. `PgDeliveries::route(consumer, &[event_type])` is what the worker's registry
will call per `[[consumer]]`; an event nobody subscribed to is still marked published.
`PgOutbox::try_lead` keeps the advisory-lock connection detached from the pool;
`with_lock_key` exists for two projects sharing one database. Tests:
`crates/sqlx/tests/events_postgres.rs` (`make test/db`).

No generated output changes. Runtime only, tested under `make test/db`.

- Outbox schema, one migration. The CLI embeds it as a template, and a structural test checks it
  byte for byte against `crates/sqlx/migrations/outbox.sql`, the copy the crate's tests run:
  ```sql
  CREATE TABLE outbox (
      id             UUID        PRIMARY KEY,
      seq            BIGSERIAL   NOT NULL,          -- relay order
      aggregate_type TEXT        NOT NULL,
      aggregate_id   UUID        NOT NULL,
      event_type     TEXT        NOT NULL,
      schema_version INT         NOT NULL,
      payload        JSONB       NOT NULL,
      headers        JSONB       NOT NULL DEFAULT '{}',
      occurred_at    TIMESTAMPTZ NOT NULL,
      published_at   TIMESTAMPTZ
  );
  CREATE INDEX outbox_unpublished ON outbox (seq) WHERE published_at IS NULL;

  CREATE TABLE event_deliveries (                  -- db transport only
      event_id        UUID        NOT NULL REFERENCES outbox (id),
      consumer        TEXT        NOT NULL,
      status          TEXT        NOT NULL DEFAULT 'pending',   -- pending | done | dead
      attempts        INT         NOT NULL DEFAULT 0,
      next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
      last_error      TEXT,
      PRIMARY KEY (event_id, consumer)
  );
  CREATE INDEX event_deliveries_due ON event_deliveries (consumer, next_attempt_at) WHERE status = 'pending';

  CREATE TABLE dead_letters (                      -- every transport
      id           UUID        PRIMARY KEY,
      event_id     UUID,
      consumer     TEXT        NOT NULL,
      event_type   TEXT,
      attempts     INT         NOT NULL,
      reason       TEXT        NOT NULL,
      detail       TEXT        NOT NULL,
      payload      TEXT        NOT NULL,           -- trimmed to 4000 chars
      recorded_at  TIMESTAMPTZ NOT NULL DEFAULT now()
  );
  ```
- `puerto_sqlx::uow::PgTransaction`: `begin(&PgPool)`, `tx()` for the generated `save`,
  `record(&impl DomainEvent)` (builds the envelope, inserts the outbox row) and `commit()`.
  Dropping it rolls back. Generated UoWs wrap it, so they only write their entity's upsert.
- `puerto_sqlx::events::PgOutbox`: `fetch_unpublished(limit)` (by `seq`) and `mark_published(ids)`.
  The relay's advisory lock is `pg_try_advisory_lock(<constant>)`.
- `puerto_sqlx::events::PgDeliveries`, the `db` transport: the publisher (fan out to the
  registered consumers and mark the row published, in one transaction) and the subscription
  (claim due rows with `FOR UPDATE SKIP LOCKED`, settle them as done, retry or dead).
- `puerto_sqlx::events::PgDeadLetters`, the `DeadLetterSink`. It is idempotent on
  `(event_id, consumer)`.

Test scenarios (`make test/db`): a committed `PgTransaction` leaves the entity and its outbox row
written; a dropped one leaves neither; unpublished rows come back in `seq` order and marked ones
do not; fan-out writes one delivery per consumer and marks the row published atomically; two
concurrent claims never return the same delivery; `Retry` moves `next_attempt_at` forward and
increments `attempts`; `dead` writes a dead letter, and recording the same one twice writes one row.

### 13.3 — Generated domain events and UoW (`puerto new --events db`) ✅

Done as specified. What the code settled:
- An entity uses a unit of work when the project has `events`, the entity is `db` and it has the
  five CRUD use cases (`bootstrap::uses_unit_of_work`). `create` gets `uow_factory` only, `get` /
  `list` `repository` only, everything else both.
- `{Entity}Snapshot` is the DTO's shape (`id` + fields, value objects unwrapped,
  `serde(rename_all = "camelCase")`); `events.rs` also exports `pub const {ENTITY}_CREATED…`
  for consumers to match on. A custom event's variant drops the entity prefix
  (`product_published` → `Published`), and `generate event` / `validate` refuse a second name for
  the same variant.
- `RecordingUnitOfWorkFactory::failing_at(FailAt::{Begin, Save, Commit}, RepositoryError)`.
- `infrastructure` needs no `serde_json`: its tests read the outbox with sqlx. The "POST
  `/products` → one row + one `product_created`; a duplicate `unique` → neither" check is the Pg
  unit of work's `#[sqlx::test]`s, run by `make test/db` through the new
  `postgres_events_project_compiles_lints_and_passes_integration_tests` (scenario `events_db`).
- Found on the way: the web generator sorted import specifiers case-insensitively, Biome puts the
  same letter in upper case first (`type Product` before `parseStatus`) — fixed in its own commit.

Tier 1. New matrix scenario `events_db` (`--db --events db`, CRUD entity with VO fields plus a
custom event). Its snapshot is new; the existing scenarios' snapshots do not change.

- `puerto new --db --events db|kafka`. Interactively, once db is chosen, Puerto asks
  "Domain events? none / db / kafka". `--events` without `--db` is refused with a message naming
  `--db`. `[project] events` is written. The outbox migration is written to
  `infrastructure/migrations/<ts>_outbox.sql`. `business` gains `serde`/`serde_json`, and
  `infrastructure` gains `serde_json` for the snapshot round-trip test.
- `scaffold` in an `events` project, per CRUD entity:
  - `business/src/domain/<e>/events.rs` (regenerated on every scaffold and on
    `generate bootstrap`; header `// AUTO-GENERATED`): `{E}Snapshot` (DTO-shaped primitives,
    serde, `from_entity(&E)`), `{E}Event::{Created, Updated, Deleted, <Custom>…}(Snapshot)`, and
    `impl puerto_core::DomainEvent`. Tests: metadata per variant, and a snapshot round-trip that
    pins the JSON contract.
  - `business/src/domain/<e>/unit_of_work.rs`: the two ports (ADR-0018 § 2) and, behind the
    `test-utils` gate, `mocks::RecordingUnitOfWorkFactory`: it records saved entities, recorded
    events and whether `commit` ran, and can be scripted to fail at `begin`, `save` or `commit`.
  - The repository port loses `save` (and so do its mock, the Pg repository and the InMemory
    repository's trait impl). Reads are unchanged.
  - `create`: `uow_factory` only. `update`/`delete`: `repository` (to read) and `uow_factory`. Each
    one: `begin` → `save` → `record({E}Event::X(Snapshot::from_entity(&e)))` → `commit`, with the
    existing `tracing` lines (ADR-0006).
  - `infrastructure/src/<e>/unit_of_work.rs`: `Pg{E}UnitOfWorkFactory { pool }` over
    `puerto_sqlx::uow::PgTransaction`. `save` is an upsert keyed by `id` (the insert and update
    SQL the Pg repository has today, moved here).
  - `lib.rs` patches: `pub mod events; pub mod unit_of_work;` in the entity block. The
    infrastructure entity module gains `pub mod unit_of_work;`.
  - `bootstrap.rs` builds one `Pg{E}UnitOfWorkFactory` per entity and passes it to the write use
    cases.
- `generate use-case` in an `events` project: the impl gets both `repository` and `uow_factory`,
  `bootstrap.rs` wires both, and the stub's comment says writes go through the UoW.
- `generate event <Entity> <name>`: appends to `[[entity]] events`, regenerates `events.rs`, and
  refuses a duplicate, a CRUD name or a non-snake_case name. It does not touch any use case.
- Simple (non-CRUD) entities keep their repository unchanged. Events are a CRUD-write concern
  until a custom use case records one.
- Docs: `architecture.md` (UoW, events.rs, repository without `save`), `puerto-toml.md`
  (`events`, `[[entity]] events`), and the generated root `AGENTS.md`, which ADR-0010's test
  makes name `events.rs` as never hand-edited.

Test scenarios: `new --events db` without `--db` fails, and with it writes `events = "db"` and the
outbox migration; scaffold in an events project writes `events.rs` and `unit_of_work.rs`, a
repository trait with no `save`, and `create`/`update`/`delete` that name `uow_factory` and
`record(`; scaffold in a non-events project is byte-identical to before (the existing snapshots);
`events.rs` is regenerated after `generate event`; `generate event` refuses `product_created` and
duplicates; `validate` rejects `events` without `db`; generated use case tests:
`should_record_product_created_when_fields_are_valid`,
`should_not_commit_when_the_store_rejects_a_duplicate` and
`should_return_not_found_and_record_nothing_when_the_product_does_not_exist`, using the recording
factory. The compile matrix: `events_db` passes clippy and its tests. `make test/db`: POST
`/products` leaves one row in `products` and one `product_created` row in `outbox`, and a
duplicate `unique` leaves neither.

### 13.4 — `puerto-events` + the `db` transport + the `worker/` binary ✅

Tier 1. The `events_db` snapshot grows a `worker/` crate.

Done as specified. What the code settled — the runtime crate `crates/events` (`31f6200`):
- `Relay<O: Outbox, P: EventPublisher>::relay_once` and `Consumer<S>::consume_once` are one pass
  each, answering `Progress::{More, Idle}` (`More` = a full batch: run again at once). The worker
  drives them (`driver::drive`); a pass in flight at SIGTERM is finished, bounded by
  `puerto_web::app::SHUTDOWN_DEADLINE`.
- `Worker::new(config).run(build)`, where `build(WorkerConfig) -> Loops` and
  `Loops::new(&config).relay(outbox, publisher).consumer(subscription, handler, dead_letters)`
  applies the config. `puerto_events::Error` is `puerto_web::Error`.
- Readiness: every loop finished a pass **that did not fail** within its interval plus
  `STALL_GRACE` (30 s): a database that is down shows up as not ready. Before the first pass:
  not ready.
- A consumer claims `DEFAULT_CONSUMER_BATCH_SIZE` (10) per pass. One more variable:
  `RETRY_MAX_DELAY_MS` caps the policy's backoff (unset: the policy's), which is how
  `make test/db` reaches the dead letter in seconds. `RELAY_BATCH_SIZE` / `MAX_DELIVERIES` of 0
  are rejected.
- `puerto-web` exposes `app::{init_tracing, shutdown_signal}` and `config::load_dotenv`, so the
  worker shares them. `puerto-web` joins `[workspace.dependencies]`; release order is
  core → web → sqlx → events → puerto.

The `worker/` template and `generate consumer` (`ea1c46f`):
- Only `--events db` writes `worker/`; `--events kafka` gets it in 13.5, with its own registry.
- `registry.rs` routes and imports the events by their `{ENTITY}_{VERB}` constants, so an event
  removed from puerto.toml is a compile error in the worker. It runs the migrations too (as
  `bootstrap.rs` does), so the worker starts on its own.
- `generate consumer` also refuses a name whose type the worker already uses (`loops` → `Loops`,
  `product_event` → `ProductEvent`) and a handler file already on disk. `consumers.rs` keeps its
  `pub mod`s sorted, as rustfmt would.
- A `[[consumer]]` whose file is missing is drift: `validate` fails and `generate bootstrap`
  refuses, like an entity's.
- The consumer stub's tests build the envelope from the first subscribed event and the entity's
  Object Mother (`business` `test-utils`).
- End to end (`2ad0263`, `tests/worker_e2e.rs`, `make test/db`): the generated API and worker run as real
  processes; delivery, the dead letter after 4 retries + 1 (`RETRY_MAX_DELAY_MS=0`) and delivery
  after a worker restart are read from the worker's log.

Starting point (what 13.1–13.3 left to build on):
- Ports: `puerto_core::events::transport::{Outbox (try_lead / fetch_unpublished /
  mark_published), EventPublisher::publish, EventSubscription (consumer / next_batch /
  settle), Claimed { envelope, attempt }, DeadLetterSink, DeadLetterRecord::{for_event,
  unreadable}, TransportError}`; policy `puerto_core::events::delivery::{decide, backoff_for}`.
  The relay and consume loops in `crates/events` are generic over these and test against fakes
  like the ones in `crates/core/src/events/transport.rs`.
- `db` adapters: `puerto_sqlx::events::{PgOutbox, PgDeliveries (.route(consumer, &[types])),
  PgSubscription (.with_lease), PgDeadLetters}` — `PgDeliveries::publish` already marks the row
  published in its transaction; the relay's `mark_published` after it is a no-op.
- Generator: `[project] events` / `[[entity]] events` in `puerto_toml.rs`;
  `generators/events.rs` (`regenerate_events`, `run_generate_event`);
  `bootstrap::uses_unit_of_work`; `pub const {ENTITY}_{VERB}` event types in each `events.rs`
  for the consumer stubs to match on. `[[consumer]]` is not in the schema yet.
- Tests: scenario `EVENTS_DB` (`compile_matrix.rs`, fields `events` / `entity_events`),
  `tests/domain_events.rs`, and `postgres_events_project_compiles_lints_and_passes_integration_tests`
  under `make test/db`. `release.yml`, `RUNTIME_CRATES` (`runtime.rs`) and
  `patch_runtime_crates` must learn `puerto-events`.

- New runtime crate `crates/events` (`puerto-events`), depending on `puerto-core`, `puerto-web`
  (health only), `tokio` and `tracing`:
  - `Relay<P: EventPublisher>`: holds the advisory lock, fetches unpublished rows in batches,
    publishes in order, stops at the first failure (order preserved) and marks only what was
    confirmed. It drains back-to-back while rows remain and sleeps `poll_interval` otherwise.
  - `Consumer<S: EventSubscription>`: hands each delivery to its `EventHandler`, applies
    `decide`, and records a dead letter before retiring. A failed dead-letter write → retry. A
    payload that does not decode → `DeadLetter(payload_invalid)`. A handler panic is caught and
    treated as `Retry`.
  - `Worker::new(WorkerConfig::from_env()?)` with `.run(build)`: spawns the relay and the
    consumers, serves `/health` and `/health/ready` on `WORKER_PORT` (default 8081; ready while
    every loop has ticked within its interval) and drains on SIGTERM (ADR-0008).
    `WorkerConfig`: `WORKER_PORT`, `RELAY_BATCH_SIZE` (100), `RELAY_POLL_INTERVAL_MS` (500),
    `CONSUMER_POLL_INTERVAL_MS` (500), `MAX_DELIVERIES` (5).
- Template, for `events` projects only: a `worker/` member (`Cargo.toml`, `src/main.rs` written
  once, `src/generated.rs`, `src/generated/registry.rs` regenerated, and `src/consumers.rs`
  declaring the consumer modules), `make worker` (run it) and `make events/dead-letters` (list
  recent dead letters with `psql`), and `.env` gains `WORKER_PORT`.
- `puerto generate consumer <name> --on <event_type>[,<event_type>…]`: appends `[[consumer]]`,
  writes `worker/src/consumers/<name>.rs`, patches `consumers.rs` and regenerates `registry.rs`.
  It refuses an existing name or an undeclared event type. The stub is an `EventHandler`: it
  matches `event.event_type`, decodes the snapshot (a decode error dead-letters), logs, returns
  `Ack`, and carries a comment that it must be idempotent. Its tests: it acks a valid envelope,
  it acks the same envelope delivered twice, and it dead-letters a malformed payload.
- `generate bootstrap` also regenerates `registry.rs` in `events` projects.

Test scenarios: in `crates/events`, the relay against fake ports publishes in order and marks
everything, stops at the first failure and marks only the confirmed prefix, and does nothing on
an empty outbox; the consumer applies every `decide` arm, records the dead letter before
retiring, retries when the sink fails, and treats a panic as a retry; `WorkerConfig` rejects a
non-numeric port. Structural: `new --events db` writes `worker/` and adds it to the workspace;
`generate consumer` writes the stub, the toml entry and the registry line, and refuses an unknown
event. `make test/db` end to end: start the worker, POST `/products`, and the generated consumer
sees `product_created` within a bounded wait; a consumer that always retries ends up in
`dead_letters` after 5 attempts (with the backoff shortened through config); with the worker
stopped, the outbox keeps the row and the worker delivers it after a restart.

### 13.5 — `puerto-kafka` (`puerto new --events kafka`) ✅

Done as specified. What the code settled — the runtime crate `crates/kafka`:
- The retry question: `KafkaSubscription::settle(Retry)` does not commit; it keeps the record and
  hands it out again once the backoff has passed, as `attempt + 1`. So that a `Retry` holds back
  the records behind it instead of letting the handler see them first, the subscription hands out
  **one record per batch**: `EventSubscription` gained `max_batch()` (default `u32::MAX`, Kafka 1)
  and `Consumer` never asks for more — a batch of 1 is "full", so the loop does not sleep between
  records. While a retry waits nothing is read (the whole subscription stalls, not only the
  partition), hence `max.poll.interval.ms` = 600 s, above the 300 s backoff. The attempt count is
  in memory: a restart starts it over.
- The group id is `<prefix>.<consumer>`, like topics `<prefix>.<aggregate>`, so two projects on
  one cluster never share a group. Topics are created by `KafkaConfig::ensure_topics` with the
  broker's default partitions and replication (`-1`); the registry calls it for every aggregate
  that records events, before the relay starts.
- Wire format: the value is the JSON payload, the key the aggregate id, the envelope fields
  (`event_id`, `event_type`, `aggregate_type`, `aggregate_id`, `schema_version`, `occurred_at`)
  headers, then the envelope's own headers (one named like a field is left out). A record that
  does not read back as an envelope is dead-lettered by the subscription itself
  (`DeadLetterRecord::unreadable`, `payload_invalid`) and committed; if the sink fails it is kept
  and retried first on the next batch. A record of a type the consumer did not subscribe to is
  committed and skipped. Commits are synchronous, off the async threads (`spawn_blocking`).
- Building librdkafka (`cmake-build`) needs the libcurl headers as well as `cmake`: librdkafka
  2.12 guards `#include <curl/curl.h>` with `#ifdef WITH_OAUTHBEARER_OIDC`, which its
  `config.h` always defines (as 0). CI installs `libcurl4-openssl-dev`; the README says so.
- The producer: `acks=all`, idempotent, `message.timeout.ms` 30 s — a publish that times out is a
  relay pass that failed, so the worker shows not ready while the broker is down.

The generator:
- Redpanda is a service added to the project's `docker-compose.yml` (with its volume), not a
  separate `compose.yaml`: Compose prefers `compose.yaml` and would stop starting Postgres.
- The `kafka` outbox migration is the template with its `event_deliveries` block cut out
  (`project::without_event_deliveries`), so `templates/infrastructure/outbox.sql` stays the byte
  copy of `puerto-sqlx`'s.
- `make test/kafka` runs `-E 'test(/(^|::)kafka_/)'` against Redpanda and a Postgres of its own
  (:55433): the crate's broker tests, the `events_kafka` scenario (it needs Postgres to compile,
  not a broker) and the generated worker end to end (`worker_e2e.rs`). Puerto's CLI gains an
  `rdkafka` dev-dependency for the poisoned record.

Tier 1. New matrix scenario `events_kafka`. A new `make test/kafka` brings up a Redpanda
container, which is lighter than Kafka and speaks the same protocol.

Starting point (what 13.4 left to build on):
- `puerto-events` is transport-neutral: `Loops::new(&config).relay(outbox, publisher)
  .consumer(subscription, handler, dead_letters)` takes any `Outbox` / `EventPublisher` /
  `EventSubscription` / `DeadLetterSink`. Kafka needs `KafkaPublisher: EventPublisher` and
  `KafkaSubscription: EventSubscription`; the outbox (`PgOutbox`) and the dead letters
  (`PgDeadLetters`) stay Postgres. The in-process retry means `KafkaSubscription::settle(Retry)`
  must not commit, or the consume loop needs a kafka-specific path — decide it in the code.
- Generator: `generators/worker.rs` — `WORKER_TRANSPORT = "db"` and `has_worker` gate the worker
  to `--events db`; `apply_worker_to_new_project`, `generate_registry` (`templates/worker/
  registry.tera`) and `run_generate_consumer` (refuses non-`db` projects) need a kafka branch.
  `apply_events_to_new_project` (`generators/project.rs`) writes the outbox migration from
  `templates/infrastructure/outbox.sql`, which has `event_deliveries`: kafka needs a variant
  without it (and `crates/sqlx/migrations/outbox.sql` stays the byte-for-byte `db` copy).
- Tests: `tests/worker.rs` (`new_with_kafka_events_writes_no_worker_yet`,
  `generate_consumer_is_refused_outside_a_db_events_project` change meaning), the `EVENTS_DB`
  scenario as the model for `EVENTS_KAFKA`, `tests/worker_e2e.rs` as the model for
  `make test/kafka`. `RUNTIME_CRATES`, `release.yml`, `.cargo/mutants.toml` learn `puerto-kafka`.

- New runtime crate `crates/kafka` (`puerto-kafka`) on `rdkafka` (`cmake-build`):
  `KafkaPublisher` (topic `<project>.<aggregate_type>`, key `aggregate_id`, the envelope fields
  in headers, `acks=all`, idempotent producer; topics created at startup if missing) and
  `KafkaSubscription` (group id = the consumer name, subscribed to the topics of its event types,
  filtering by the `event_type` header, auto-commit off, commit after the outcome). `Retry` is
  retried in-process with `backoff_for`, then dead-lettered, so a partition stalls instead of
  reordering. Config: `KAFKA_BROKERS`, `KAFKA_TOPIC_PREFIX` (default: the project name).
- `--events kafka` projects: the worker's registry wires `KafkaPublisher` and
  `KafkaSubscription`, dead letters stay in Postgres, `event_deliveries` is not created, and a
  `compose.yaml` with Redpanda is added (the db transport needs none).
- CI: the `test/full` job installs `cmake`. Puerto's `make test/kafka` lives next to
  `make test/db`.

Test scenarios: structural (`new --events kafka` writes the kafka registry, the compose file, and
no `event_deliveries` in the migration). `make test/kafka` end to end: POST `/products` → the
consumer sees `product_created`; two events of one aggregate arrive in order; a poisoned message
ends up in `dead_letters` and the next one is still consumed; a worker restart does not
re-deliver committed offsets.

### Out of scope (Phase 13)

Cross-aggregate transactions (hand-written UoW); backfilling a consumer registered late on the
`db` transport; `LISTEN/NOTIFY` to cut the `db` transport's latency below the poll interval;
RabbitMQ and NATS adapters (one crate each, same ports); enabling events on an existing project
(`puerto add events`); event schema evolution beyond `schema_version`; the web frontend (events
are backend-only).

---

## Phase 14 — Mailer: a port per mail, sent from the worker

**Status:** done — 14.0 (`06f57cc`) · 14.1 (`8f6710e`) · 14.2 (`c06bb71`) · 14.3 (`0c7887f`) ·
14.4 (`03a6f2a`) · 14.5. Decision:
[ADR-0020](docs/adr/0020-mail-port-per-mail-sent-from-the-worker.md). One commit per piece, in
this order. A project with no mail is generated exactly as today: no existing snapshot changes.

Glossary, for a mail `welcome` sent on `customer_created`:

| Name | Where | Generated |
|---|---|---|
| `WelcomeMail`, `WelcomeMailer` (+ `mocks::MockWelcomeMailer`) | `business/src/domain/mail/welcome.rs` | once, by `generate mail` |
| `TemplateWelcomeMailer` | `infrastructure/src/mail/welcome.rs` | once |
| `subject.txt`, `body.html`, `body.txt` | `infrastructure/mail/welcome/` | once |
| `SendWelcomeMail` (an `EventHandler`) | `worker/src/mails/welcome.rs` | once, with `--on` |
| `Email`, `Mailer`, `MailError`, `SentMails` | `puerto-core` | runtime |
| `SmtpMailer`, `MailConfig`, `Templates`, `send_once`, `RecordingMailer` | `puerto-mail` | runtime |
| `PgSentMails` | `puerto-sqlx` | runtime |

### puerto.toml additions

```toml
[[mail]]
name = "welcome"              # snake_case, unique → domain/mail/welcome.rs, mail/welcome/
on = ["customer_created"]     # optional, events projects: the worker sends it on these events
```

Additive (minor bump). The entry is wiring only: the mail's data, text and recipient live in its
files. `puerto validate`: `name` snake_case and unique and not a Rust keyword; its three code
files and `subject.txt` + `body.html` exist (drift, like an entity's); `on` only in `events`
projects, each a declared event; `mail_<name>` does not collide with a `[[consumer]]`.

### 14.0 — ADR-0020 + this spec

### 14.1 — `puerto-core` mail ports + `puerto-mail` ✅

Done as specified. What the code settled:
- `Email` is `#[non_exhaustive]` with `Email::new(to, subject, html).with_text(…)`, like
  `EventEnvelope`; `Templates` is a `const` (`Templates::new(subject, html).with_text(text)`) and
  `render(to, context)` returns the `Email`. The HTML body escapes `/` too (`&#x2f;`).
- `send_once`: a mark that fails **after** the send answers `Ack` (logged as an error) — a retry
  would send the mail again; ADR-0020 § 4 says so.
- `MailConfigError::{Missing, Invalid}` is `puerto-mail`'s own: neither it nor `Debug` ever
  shows `SMTP_URL` (it may carry a password). `puerto-mail` depends on `puerto-core` only.
- `SmtpMailer::new` opens no connection, but its pool lives on the tokio runtime: build it inside
  `build_worker`. lettre with `tokio1-rustls-tls` (ring), no OpenSSL.
- `make test/mail`: Mailpit `v1.31.1` with `MP_SMTP_ALLOWED_RECIPIENTS`, so a 5xx is tested for
  real. Released after `puerto-kafka`: core → web → sqlx → events → kafka → mail → puerto.


- `puerto_core::mail`: `Email { to, subject, html, text: Option<String> }`, `#[async_trait]
  Mailer { send(&self, &Email) -> Result<(), MailError> }`, `MailError::{Transient(String),
  Permanent(String)}` (`#[non_exhaustive]`), `SentMails { was_sent(event_id, mail) -> Result<bool,
  RepositoryError>, mark_sent(event_id, mail) -> Result<(), RepositoryError> }`.
- New runtime crate `crates/mail` (`puerto-mail`; `lettre` with `tokio1-rustls-tls` + `builder` +
  `smtp-transport`, `minijinja`), released after `puerto-events`:
  - `MailConfig::from_env`: `SMTP_URL`, `MAIL_FROM`, both required; an invalid value is an error
    for `try_run`.
  - `SmtpMailer::new(&config)`: `AsyncSmtpTransport::from_url`, `from` = `MAIL_FROM`.
    `is_permanent()` → `Permanent`; any other error → `Transient`.
  - `Templates { subject, html, text: Option }` (`&'static str`), `render(&self, context) ->
    Result<Rendered, MailError>`: strict undefined behaviour, subject trimmed to one line, a render
    error is `Permanent`.
  - `send_once(sent: &dyn SentMails, event_id, mail, send: impl Future) -> HandlerOutcome`: the
    table of ADR-0020 § 4 (check → send → mark).
  - `RecordingMailer` (feature `test-utils`): records every `Email`; `failing_with(MailError)`.

Tests against fakes: every row of ADR-0020 § 4 that `send_once` owns; a mail already sent is not
sent again; the mark lands only after a successful send; `render` rejects an unknown variable and
a multi-line subject is trimmed; `MailConfig` rejects a missing `SMTP_URL`. One `#[ignore]` test
sends through `SmtpMailer` to a Mailpit (`make test/mail`).

### 14.2 — `puerto-sqlx`: `PgSentMails` ✅

Done as specified: `puerto_sqlx::{mail::PgSentMails, SENT_MAILS_MIGRATION}`, errors through
`map_sqlx_error` after logging. `crates/sqlx/tests/mail_postgres.rs` (`postgres_*`, `make test/db`)
also checks a missing table answers `Unavailable`.


`puerto_sqlx::mail::PgSentMails` and `migrations/sent_mails.sql` (`event_id UUID NOT NULL, mail
TEXT NOT NULL, sent_at TIMESTAMPTZ NOT NULL DEFAULT now(), PRIMARY KEY (event_id, mail)`;
`mark_sent` is `ON CONFLICT DO NOTHING`). The CLI's `templates/infrastructure/sent_mails.sql` must
match byte for byte (tested, like `outbox.sql`). `#[sqlx::test]`: not sent → mark → sent; marking
twice is not an error.

### 14.3 — `puerto generate mail <name> [-- field:Type …]` (every project) ✅

Done as specified. What the code settled:
- An entity named `Mail` is refused (`mail` joins the reserved module names): mails own the
  `mail` modules of both crates.
- The starter templates wrap an `Option` in `{% if x is not none %}` (an `Option<bool>` set to
  `false` still shows); the render test samples every `Option` as `Some(…)`, so that branch
  renders too. The subject holds the first `String` field when there is one.
- `MAIL_FROM` is `no-reply@<project, `_` → `-`>.localhost`: a host name has no `_`.
- Mailpit has no volume (mails in development are disposable) and no `--db` dependency; a project
  without `--db` gets `docker-compose/up|down` with it. Snippets: none — nothing earned one yet.
- Matrix scenario `MAIL` (no db, no web, two mails covering every allowed type); no existing
  snapshot changed.


Tier 1. New matrix scenarios: `MAIL` (no db, one mail) — `EVENTS_MAIL` comes with 14.4.
- Fields use the scaffold syntax, primitives only (`String`, `i64`, `bool`, `f64`, `Uuid`,
  `DateTime`, `opt:`); none given → `name:String`. `to: String` is always there and cannot be
  declared. Refuses an existing mail, a reserved or non-snake_case name, a VO field.
- Writes the glossary's first three rows. `WelcomeMail` derives `Debug, Clone, PartialEq`;
  `TemplateWelcomeMailer { mailer: Arc<dyn Mailer> }` builds the context from the mail's fields
  under their own names and maps `to`. Its tests: renders all three templates from a sample
  `WelcomeMail`; sends one `Email` to `to` through `RecordingMailer`; a `Permanent` from the client
  comes back unchanged. The starter templates use every field once.
- Patches `business/src/lib.rs` (`pub mod mail { pub mod welcome; }` inside `domain`) and
  `infrastructure/src/lib.rs` (`pub mod mail { pub mod welcome; }`), sorted, idempotent.
- The first mail of a project also: `puerto-mail` in `[workspace.dependencies]` and
  `infrastructure` (`test-utils` for its dev-dependencies), `mockall` already in `business`;
  `mailpit` in `docker-compose.yml` (creating the file when the project has none — `axllent/mailpit`
  pinned to a release tag, 1025 + 8025); `SMTP_URL` / `MAIL_FROM` in `.env` and `.env.example`;
  `make mail/ui` (prints `http://localhost:8025`); `make docker-compose/up` for non-db projects; a
  "Mail" section in the root `AGENTS.md` (tested, ADR-0010).
- `puerto list` shows the mails; `generate snippets` gains `mail-template-var` only if it earns it.

Structural tests: the files, the lib.rs patches, the toml entry; the compose service and the env
vars only on the first mail; a non-db project gets a compose file with Mailpit alone; the refusals.

### 14.4 — `--on <event_type>[,…] --to <field>`: sent from the worker (`events` projects) ✅

Done as specified, except where noted. What the code settled:
- The handler is `worker/src/consumers/mail_<name>.rs` (`Send{Name}Mail`), declared in
  `consumers.rs` next to the hand-written consumers — the file is named after the consumer it is,
  and `main.rs` (written once) needs no `mod mails;`.
- With fields named after `--`, each must be a field of **every** event's snapshot, of the same
  type: the handler builds the mail from the snapshot alone, so it always compiles. Without, the
  mail takes the first snapshot's fields a template prints (no `Vec`, no map), present in all of
  them, but the recipient. A mail may then have no field at all.
- `--to` is a `String` field of every snapshot (a VO over a `String` is one there). An empty
  recipient is `Ack`, logged. The `Mail` key in `sent_mails` is the mail's name, a `const` in the
  handler.
- `generate consumer mail_<mail>` is refused, and so is a mail whose `mail_<name>` a consumer has.
  A missing handler is drift for `validate` and `generate bootstrap`.
- The registry builds one `SmtpMailer` (`MailConfig::from_env`) and one `PgSentMails` for all mail
  consumers; a project with no mail sent on events gets the registry it had.
- Matrix: new `EVENTS_MAIL` (`make test/db`) and `EVENTS_MAIL_KAFKA` (`make test/kafka`) — two mails
  on `Product` events and one sent by nothing. `EVENTS_KAFKA` stays as it was: its worker e2e
  would need `SMTP_URL`, which is 14.5's. No existing snapshot changed.

### 14.5 — End to end against Mailpit ✅

`make test/db` and `make test/kafka` start Mailpit next to Postgres (and Redpanda);
`tests/mail_e2e.rs` runs the generated API and worker of `EVENTS_MAIL` / `EVENTS_MAIL_KAFKA` as real
processes. What the code settled:
- The worker reaches Mailpit through a TCP proxy in the test (`SmtpSwitch`): `down()` refuses new
  connections and cuts the open ones the mailer's pool keeps, `up()` lets them through. Stopping
  the container would lose what Mailpit holds and race its restart.
- A POST sends one mail to the product's address, with the rendered subject; with the server down
  the delivery is retried (`mail: not sent, retrying`) and arrives once it is back; a restarted
  worker sends what was written while it was down and nothing it sent before.
- Redelivery (`db` only): the test hands the consumer's `event_deliveries` rows back to `pending`,
  as a lost acknowledgement would — the worker skips them (`mail already sent for this event`) and
  Mailpit still holds one message. The CLI gains `sqlx` / `tokio` dev-dependencies for that, both
  already in the lock through `puerto-sqlx`. On Kafka the offset says what was delivered; the
  restart covers it.
- `MAX_DELIVERIES=100`, `RETRY_MAX_DELAY_MS=100` for these workers: a retry every 100 ms, never a
  dead letter while the server is down for a few seconds.

### Out of scope (Phase 14)

Sending from a use case (`deliver_now`) — next, with how a use case's extra dependencies are wired
into `bootstrap.rs`; attachments; i18n; providers' HTTP APIs (SES, Postmark…) as `Mailer` adapters;
pruning `sent_mails`; browser previews of a mail (Mailpit covers development).

---

## Phase 15 — Developer experience: what the 2026-10-12 walkthrough found

**Status:** done. Source: a manual run of every command and option on five generated
projects (in-memory, `--db`, `--events db`, `--events kafka`, `--no-demo`), the apps driven in a
browser. Already fixed outside this phase, one commit each: generated code is formatted
(ADR-0019); a forced re-scaffold that drops every local value object removes `value_objects.rs`;
`generate presentation` before the other layers no longer rewrites `bootstrap.rs`; the `--db`
Makefile waits for Postgres, defines each target once, prints colors, and the web targets ask for
`make web/install`; the migration hint adds `make sqlx/prepare` and `generate consumer --help`
says `--events`. One commit per piece below, in this order.

### 15.0 — An in-memory repository that keeps what it is given ✅

**Problem.** Without `--db`, `InMemory{Entity}Repository` stores nothing ("a stand-in"): `POST`
answers 201, then `GET /…/:id` answers 404 and the list is empty. With the web frontend, which is
on by default, *create → detail* always lands on "not found": the default project's first screen
flow looks broken.

**Behaviour.**
- `InMemory{Entity}Repository { rows: RwLock<HashMap<{Entity}Id, {Entity}>> }` (std `RwLock`, no
  new dependency), `Default` + `new()` unchanged, so `bootstrap.rs` does not change.
- `save` upserts by id. `find_by_id` and `find_all` skip `deleted` rows, like the Pg adapter.
  `find_all` orders by `created_at` desc, then id; `total` counts live rows; `limit`/`offset` from
  the `PageRequest`.
- `unique` fields: `save` answers `RepositoryError::Duplicate` when another live row has the same
  value — the same 409 the Pg adapter gives.
- Process memory only: lost on restart, said in the file's doc comment and in `make run`'s banner
  line for non-db projects.
- The `inmemory-repo` snippet follows.

**Test scenarios.** Structural: the file holds the map, the unique check exists only for `unique`
fields. Generated unit tests in the adapter: save then find; find skips a deleted row; `find_all`
pages and counts; a duplicate unique value → `Duplicate`. The matrix runs them.

### 15.1 — Snippets for what the generators now write ✅

**Problem.** The 32 Rust snippets describe a project without events: `repository-trait` has `save`
and `app-use-case` calls `self.repository.save`, which do not compile in an `events` project. The
endpoint for a custom use case — what `generate use-case` asks the user to write — has no snippet,
nor does a route test. The frontend has none at all.

**Rust, added** (`.zed/snippets/rust.json`, `.vscode/puerto.code-snippets`):

| Prefix | Body |
|---|---|
| `uow-write` | `begin` → `save` → `record({Entity}Event::X(…Snapshot::from_entity(&e)))` → `commit`, with the `inspect_err` logs |
| `app-use-case-uow` | A use case impl holding `repository` + `uow_factory`, its test with `RecordingUnitOfWorkFactory` |
| `consumer-arm` | One `match event.event_type` arm: decode the snapshot, dead-letter `REASON_PAYLOAD_INVALID` |
| `poem-endpoint-action` | `POST /entities/:id/<action>`: `Path<Uuid>` → `{Entity}Id` → use case → mapped response |
| `poem-route-test` | `TestClient` over the real `OpenApiService`, one mocked use case, one status assertion |

**Frontend, new** (`.zed/snippets/typescript.json` + `tsx.json`, `.vscode/puerto.ts.code-snippets`):
`web-container` (container + view pair, `useAsync`), `web-repo-method` (an openapi-fetch call in
the HTTP repository, error code to `Error`), `web-container-test` (render with the in-memory fake,
assert on text), `web-form-field` (label + daisyUI input bound to the form state), `web-route`
(a route in `routes.tsx` — not `core/generated`, which is regenerated).

`web-route` needs a route table the user owns: the template gains `web/src/presentation/core/routes.tsx`
(`customRoutes: ReactElement[]`, written once by `new`), which the generated `<Switch>` renders right
after `/`. `generate use-case` puts the custom use case's mock in the route tests' `Mocks`
(`mocks.<action>`), where `poem-route-test` sets its expectation.

**Test scenarios.** The existing snippet test builds an entity from snippets alone; extend it to an
`events` project (`uow-write`, `app-use-case-uow`, `consumer-arm`) and to a custom endpoint with its
route test, all through clippy and the tests. Frontend snippets: the web scenario pastes each one
into a generated slice and runs typecheck, Biome and `bun test`.

### 15.2 — A startup failure is an error message, not a panic ✅

**Problem.** `bootstrap.rs` and `registry.rs` `expect` on `DATABASE_URL`, the pool and the
migrations — `make run` with the database down prints a panic and `ConnectionError`, with no
cause (refused? wrong password?) and no hint. It also breaks the generated rule "no `expect`
outside tests".

**Behaviour.**
- `puerto-web`'s `App::serve` and `puerto-events`' `Worker::run` accept a `build` whose future
  returns `Result<_, E: Display>`; an `Err` is logged and the process exits 1. The infallible form
  keeps working (minor release, ADR-0017's runtime contract).
- `puerto_sqlx::DatabaseError` keeps the driver's message (`ConnectionError { cause }`), and its
  `Display` names the host of `DATABASE_URL` (never the password).
- The generated `build_app` / `build_worker` use `?`; a missing `DATABASE_URL` says "set it in
  `.env`", a refused connection says "is the database up? `make docker-compose/up`".

Done as `App::try_serve` / `Worker::try_run` next to `serve` / `run` (one method cannot take both:
a blanket impl over `IntoEndpoint` and one over `Result` overlap), `Error::Startup`. The pool's own
`connect` retries a refused connection for its whole acquire timeout and then reports only
"pool timed out": `create_postgres_pool` opens one connection first, so the cause shows at once.

**Test scenarios.** Runtime unit tests: an `Err` from `build` exits non-zero with the message.
Matrix: a `--db` scenario starts the binary with `DATABASE_URL` pointing at a closed port and
asserts the exit code and the hint, no `panicked` in stderr.

### 15.3 — The frontend says what went wrong, next to the field ✅

**Problem.** A 409 or 422 shows the raw code in the alert (`product.invalid_email`) and no field is
marked.

**Behaviour.** Each entity's web slice gets `domain/<entity>/messages.ts`, generated from the same
error list as `errors.rs`: `product.duplicate` → "A product with these values already exists",
`validation_error.<field>_empty` → "<Field> is required", `invalid_<vo>` → "<Field> is not valid".
The form maps a code to its field when it names one (`<field>_empty`, the VO's field) and shows the
message under that input; other codes go to the alert. Unknown codes fall back to the code itself.
English only; the file is the place to translate.

Done as `toProblem(code) → { field, text }` and a shared `FieldError`, placed after the input's
`<label>`: inside it, the message became part of the input's accessible name.

**Test scenarios.** `bun test`: a 422 `name_empty` marks the name input, a 409 shows the duplicate
message, an unknown code shows the code.

### 15.4 — Smaller things ✅

- The list's page in the URL (`?page=2`): reload and back keep it.
- `puerto list` shows each entity's custom events, the consumers and the shared value objects.
- `generate use-case`: the impl logs `id`, not `?params` (the payload is user data —
  `architecture.md`), and the generated test is `#[ignore = "write this test"]` instead of an
  empty body that passes.

---

## Phase 16 — Auth: one `Authenticator` port, OIDC (Auth0, Keycloak) or local sessions

**Status:** in progress — 16.0 (`dca85c8`) · 16.1 (`cad3877`) · 16.2 (`20e7ed9`) · 16.3 (`4c149da`) · 16.4 (`47a5611`, `b1f8267`, `322a997`) · 16.5 · 16.6 · 16.7 · 16.8 — done. Decision:
[ADR-0021](docs/adr/0021-auth-one-authenticator-port-oidc-or-local.md). One commit per piece, in
this order. A project without `--auth` is generated exactly as today: no existing snapshot changes.

Glossary:

| Name | Where | Generated |
|---|---|---|
| `Principal`, `Authenticator`, `AuthError` | `puerto-core::auth` | runtime |
| `BearerAuth`, `#[require_role]`, `auth.*` error codes | `puerto-web` (+ `puerto-macros`) | runtime |
| `OidcAuthenticator`, `OidcConfig`, `RolesClaim` (feature `oidc`) | `puerto-auth` | runtime |
| `hash_password`, `verify_password`, `SessionToken` (feature `local`) | `puerto-auth` | runtime |
| `PgSessions`, `PgCredentials`, `migrations/auth.sql` | `puerto-sqlx::auth` | runtime |
| `User`, `UserId`, `UserRepositoryTrait` (+ mock) | `business/src/domain/user/` | once, by `new --auth` |
| `ProvisioningAuthenticator` (oidc) | `infrastructure/src/user/provisioning.rs` | once |
| `register` / `login` / `logout` use cases (local) | `business/src/{domain,application}/user/` | once |
| `MeApi` (`GET /me`), `AuthApi` (`/auth/*`, local) | `presentation/src/api/{me,auth}/` | once |
| `AuthGateway`, `CurrentUser` | `web/src/domain/auth/session.ts` | once |
| `OidcAuthGateway` / `LocalAuthGateway` | `web/src/infrastructure/auth/` | once |
| `AuthProvider`, `useAuth`, `RequireAuth` | `web/src/presentation/core/auth.tsx` | once |

### puerto.toml additions

```toml
[project]
auth = "oidc"                 # "oidc" | "local"; absent = no auth. "local" requires db = true

[[entity]]
name = "Product"
public = ["list_products", "get_product"]          # routes without BearerAuth
roles = { create_product = ["admin"], delete_product = ["admin"] }   # #[require_role] per route
```

Additive (minor bump). `public` and `roles` are what scaffold wrote, like `fields`: after it,
`routes.rs` is the user's. `puerto validate`: `auth` is `oidc`/`local`, `local` needs `db`;
`public` and `roles` keys name use cases of the entity, not both for one use case; role names
match `[a-z][a-z0-9_:-]*`; drift: every declared role appears as `require_role("<role>")` in the
entity's `routes.rs`, and every `public` handler has no `BearerAuth` (textual check). `User` is a
reserved entity name in auth projects.

### 16.0 — ADR-0021 + this spec

### 16.1 — Spike: `#[require_role]` inside `#[OpenApi] impl` ✅

Works; ADR-0021 § 4 records what it relies on. A throwaway workspace (not committed): no token →
401, a principal without the role → 403 `auth.forbidden`, with it → 204, in both attribute orders;
a `BearerAuth`-only route has no role check; the spec lists both routes with the bearer scheme;
clippy `-D warnings` clean. 16.2 ships the macro, emitting the method unchanged next to its
compile error.


A throwaway proc-macro in a test crate, applied to a handler of a `#[OpenApi] impl` in a
`puerto-web` test: does poem-openapi pass the attribute through, does the method still register,
does the spec still list it, does the check run before the body. Result written into ADR-0021 § 4
(kept, or the explicit-check fallback). Nothing ships; no snapshot changes.

### 16.2 — `puerto-core::auth` + `BearerAuth` in `puerto-web` ✅

Done. The checker question below is settled by not using the derive's checker: `BearerAuth`
implements `ApiExtractor` by hand (ADR-0021 § 4), so a missing header is an `ErrorResponse` too;
no `Authenticator` registered → 500 `auth.not_configured`. `Principal` gained `with_user_id` for
provisioning (16.4). The macro also rejects a role name outside `[a-z][a-z0-9_:-]*` and a
destructured `BearerAuth(p)` parameter. `crates/web/tests/auth.rs` covers every status over a real
`#[OpenApi] impl` and the spec.

- `puerto_core::auth`: `Principal` (`#[non_exhaustive]`, `Principal::new(user_id, subject)
  .with_email(…).with_name(…).with_roles(…)`, `has_role`), `#[async_trait] Authenticator`,
  `AuthError::{Invalid, Expired, Unavailable}`; `mocks::MockAuthenticator` behind `test-utils`.
- `puerto-web`: `BearerAuth(pub Principal)` — `#[derive(SecurityScheme)]`, `ty = "bearer"`,
  `bearer_format = "opaque or JWT"`, checker reads `Arc<dyn Authenticator>` from the request data.
  Missing/`Invalid`/`Expired` → 401 `auth.unauthenticated`; `Unavailable` → 503
  `auth.unavailable` (the provider or the database is down — not the caller's fault).
  `puerto_web::auth::forbidden()` → `(403, ErrorResponse auth.forbidden)`.
- `puerto-macros` (or the fallback from 16.1): `#[require_role("admin")]` → at the top of the
  handler, `if !auth.0.has_role("admin") { let (s, e) = puerto_web::auth::forbidden(); return
  <Ret>::from_status(s, e); }`. Compile error when the handler has no `BearerAuth` parameter.

Tests: each `AuthError` → its status and code; a route with `BearerAuth` answers 401 without the
header, 401 for a token the mock rejects, 200 with a principal; `#[require_role]` 403 without the
role, 200 with it; the spec lists the bearer security scheme on the route.

Handoff notes from 16.1 (what is verified, what is not):
- **Verified** (poem-openapi 5.1.16): `#[derive(SecurityScheme)] #[oai(ty = "bearer", checker =
  "check")] struct BearerAuth(Principal)` with `async fn check(req: &poem::Request, bearer:
  poem_openapi::auth::Bearer) -> Option<Principal>`; the spec names the scheme after the struct
  (`security: [{"BearerAuth": []}]`). The macro: `#[proc_macro_attribute]`, parse the item as
  `syn::ImplItemFn` (syn 2, `full`), find the `FnArg::Typed` whose `Pat::Ident`'s type path ends in
  `BearerAuth`, take the `ReturnType::Type`, and wrap the block with `syn::parse_quote!` in
  `if !#auth.0.has_role(#role) { let (status, error) = …forbidden(); return <#ret>::from_status(
  status, error); } #body`. The generated path must be absolute (`::puerto_web::auth::forbidden`),
  and users reach the macro as `puerto_web::require_role` (re-export).
- **Not verified**: with `Option`, a rejected token gets poem's default 401, **not** an
  `ErrorResponse` JSON body, and there is no way to answer 503. The spec needs the checker to return
  `poem::Result<Principal>` with a `poem::Error` carrying status + `ErrorResponse` JSON. Check that
  the body really reaches the client (a `TestClient` test for each status), and how the checker
  gets `Arc<dyn Authenticator>` (`req.data::<Arc<dyn Authenticator>>()`; no data → 500 with a
  message saying `bootstrap.rs` did not register it).
- `puerto-core` already has `uuid` and `async-trait`; `mockall` for `MockAuthenticator` is new
  there (optional, feature `test-utils`).
- Release plumbing for the new crate `crates/macros` (`puerto-macros`, `proc-macro = true`): root
  `Cargo.toml` `members` + `[workspace.dependencies]`, `.github/workflows/release.yml` crate loop,
  `.claude/rules/release.md` order and checklist, `AGENTS.md` § Puerto's Own Structure. Order:
  core → macros → web → sqlx → events → kafka → mail → puerto (web depends on macros).
  `puerto-auth` (16.3) goes after `puerto-mail`.

### 16.3 — `puerto-auth`, feature `oidc` + `make test/auth` ✅

Done. `jsonwebtoken` 10 (`rust_crypto`: no C toolchain) and `reqwest` 0.12 (rustls on ring).
Beyond the spec: an issuer that differs from `AUTH_ISSUER` only by a trailing slash is the same
issuer (Auth0 publishes `https://<tenant>.auth0.com/`), the token's `iss` is checked against the
*discovered* one; a token without `kid`, a JWK marked `use: enc` and a JWK whose `alg` is not the
token's are refused; a refetch attempt counts against the minute even when it fails (a flood of
made-up `kid`s while the provider is down stays one request a minute). `discover` fails with
`OidcError` (`Unreachable`, `Invalid`, `IssuerMismatch`, `NoSigningKey`) — the message 16.4's
bootstrap hands to `try_serve`. `puerto-auth` is already in `RUNTIME_CRATES`, so the compile
matrix patches it as soon as a project names it. Keycloak pinned at `26.8.0`; its realms are
`crates/auth/tests/fixtures/keycloak/` (16.4's `realm.json` can start from them).

- `OidcConfig::from_env`: `AUTH_ISSUER`, `AUTH_AUDIENCE` (required), `AUTH_ROLES_CLAIM` (default
  `realm_access.roles`). A claim name that exists at the top level is used as is (Auth0's
  `https://example.com/roles`), otherwise it is a dotted path.
- `OidcAuthenticator::discover(config)` — reads `/.well-known/openid-configuration`, fetches the
  JWKS; verifies RS256/ES256 (never `none`, never HS* with a public key), `iss`, `aud`, `exp`,
  `nbf` with 60 s leeway. An unknown `kid` refetches the JWKS at most once per minute. Discovery
  or JWKS unreachable → `Unavailable`. The `Principal` it builds has a nil `user_id`: provisioning
  (16.4) fills it.
- Tests over tokens signed in the test with a static JWKS: valid → principal with the roles;
  wrong `iss`, wrong `aud`, expired, `alg: none`, unknown `kid` after a refetch → the right error;
  Keycloak's nested roles and Auth0's namespaced claim both read. `#[ignore]` tests against a
  Keycloak container (pinned release tag, realm imported from a fixture): a password-grant token
  of the test client is accepted, a token of another realm is not (`make test/auth`).

### 16.4 — `puerto new --auth oidc` (backend) ✅

Done in three commits: the schema and `validate` (1/3), `new --auth oidc` (2/3), `scaffold` and
`generate use-case` in an auth project (3/3). Beyond or apart from the spec:
- `--auth local` is parsed and refused ("not available yet") until 16.6.
- `PgUserRepository` uses runtime-checked queries (`query_as`, not `query_as!`): `puerto new`
  writes it before any database exists, and a fresh `--db --auth` project must build offline.
- The CRUD response enums already had `Unauthorized`/`Forbidden`; protected routes gain only the
  503 `Unavailable` (constructed in `from_status`, so it is no dead code).
- Two roles on one route are two `#[require_role]`s: the caller needs **both** (as stacked
  `[Authorize]` in ASP.NET). "Any of" would need a macro form of its own — kept as is (confirmed
  2026-10-13).
- The drift check also flags a protected use case whose handler takes no `BearerAuth` — the
  dangerous direction of drift.
- The Greeting demo is `public`; `User`, `Me` and `Auth` are reserved entity names.
- Route tests sign in through a `MockAuthenticator`: `caller` (every role the API requires) by
  default, `nobody` for the 403s, no header for the 401s.
- Matrix: `AUTH_OIDC` (two entities, the access branches, a custom use case), `AUTH_OIDC_DB`
  and `AUTH_OIDC_EVENTS` (unit-of-work writes with an actor) under `make test/db`.
- Verified by hand against the generated Keycloak: `make docker-compose/up` gets healthy, a token
  of the `web` client gets `/api/me` with the provisioned user (once), another audience is 401.
  The `web` client has no password grant: 16.8 adds a dev-only client for it (see 16.8).

Tier 1. New matrix scenarios `AUTH_OIDC` (no db, web) and `AUTH_OIDC_DB` (`make test/db`).
- `--auth oidc|local` on `new`; interactive flow asks (default none). `[project] auth`.
- Writes once: the `User` entity (domain model, errors, `UserRepositoryTrait { find_by_subject,
  find_by_id, save }`, in-memory or Pg repository, migration `users` with
  `UNIQUE (issuer, subject)` in `--db`), `ProvisioningAuthenticator` (lookup → create on miss;
  a `Mutex<HashMap>` cache with a 60 s TTL, no cache crate in v1), `MeApi` (`GET /me` →
  `MeDto { id, email, name, roles }`).
- `bootstrap.rs`: builds `OidcAuthenticator::discover` (a startup error with a hint if the issuer
  is unreachable: `make docker-compose/up`), wraps it in `ProvisioningAuthenticator`, hands the
  `Arc<dyn Authenticator>` to the routes with `.data(…)`.
- `scaffold` in an auth project: every CRUD handler takes `auth: BearerAuth` except `--public
  <uc>[,…]`; `--role <uc>=<role>[,…]` adds `#[require_role]`; both recorded in puerto.toml.
  Protected use cases' params gain `actor: Principal` (the handler passes `auth.0`); response
  enums gain `Unauthorized` (401), `Forbidden` (403), `Unavailable` (503) on protected routes;
  `{Entity}Error::Forbidden` (`{snake}.forbidden`, 403) with its mapper test. Route tests: 401
  without a token, 403 without the role, the existing happy paths with a `PrincipalMother`.
- `generate use-case` in an auth project: the new use case's params take `actor` (protected by
  default, as the routes).
- `docker-compose.yml`: Keycloak with `infrastructure/keycloak/realm.json` (client `web`, public,
  PKCE, redirect `http://localhost:5173/*`; audience mapper `api`; user `admin@<project>.localhost`
  with role `admin`, password in `.env.example`). `.env`: `AUTH_ISSUER`, `AUTH_AUDIENCE`,
  `AUTH_ROLES_CLAIM`. `make auth/ui` prints the Keycloak console. Root `AGENTS.md` gains an "Auth"
  section (tested, ADR-0010): `public`/`roles`, `actor`, roles from the token only.

### 16.5 — The frontend, OIDC ✅

Done. Beyond or apart from the spec:
- `AuthGateway` gained `completeLogin()` (the `/auth/callback` page redeems the provider's answer
  through the port; it answers the path `login(returnTo)` started from). The local adapter (16.7)
  makes it a no-op.
- The bearer middleware is `infrastructure/auth/bearer-middleware.ts`, attached in the generated
  `dependencies.ts` (`api.use(bearerMiddleware(auth))`), not a `createApiClient(auth)` parameter:
  `client.ts` stays the same in every project, and a fresh auth project (no `client.ts`, no
  `schema.d.ts` yet) still typechecks. For the same reason the gateway reads `GET /api/me` with
  `fetch`, not the typed client.
- `AuthProvider` renders nothing but a spinner until the first `currentUser()` answers: no button
  flickers in, and the screen tests see the user from the first render. A `/me` the API refuses
  shows its code instead of signing in again — a token the provider issues and the API rejects
  (wrong audience) would otherwise loop through the provider forever.
- `renderScreen(ui, deps, path, { user })` signs in `CurrentUserMother.caller()` by default: a
  user holding every role of `core/generated/roles.ts` (AUTO-GENERATED, auth projects only), like
  the route tests' `caller`. The existing screen tests run unchanged; `{ user }` picks another.
- Screens hide an action only when its use case has a role: `can("a") && can("b")` (both, as the
  API). An action that is protected without a role stays visible, and `<RequireAuth>` signs in
  when it is followed. The edit screen is guarded when `get` or `update` is protected.
- `new --auth` now runs after the demo and frontend strips: the demo strip used to undo auth's
  module declarations (`9fdff50`), and auth writes `web/` only when it stays.
- Verified by hand against the generated Keycloak: the public list without signing in, Sign in →
  Keycloak (PKCE `S256`) → back to the same page, `New` shown for `admin`, a create carries the
  token (no 401), `Delete` hidden without `owner`, a reload re-enters through the provider's session
  and keeps the query string, Sign out returns home.

Tier 1 (web template + slices).
- `web/` gains `oidc-client-ts` (exact version); `web/.env`: `VITE_AUTH_ISSUER`,
  `VITE_AUTH_CLIENT_ID`, `VITE_AUTH_AUDIENCE` (empty for Keycloak; Auth0 needs it).
- Writes the glossary's web rows: `OidcAuthGateway` (in-memory user store, `signinRedirect`,
  `/auth/callback` page), `createApiClient(auth)` middleware (bearer + 401 → `login()`),
  `AuthProvider` / `useAuth` / `RequireAuth`, a user menu in `layout.tsx`.
- `core/generated/routes.tsx`: non-public routes wrapped in `<RequireAuth>`; generated list/detail
  views hide New/Edit/Delete when `can(role)` is false (from `roles`). dependency-cruiser:
  `oidc-client-ts` only in `infrastructure/auth/`.
- `test-support/auth.ts`: `fakeAuthGateway({ user })`; `renderScreen(…, { user })`. Tests: a
  protected route without a user starts login; a user without the role sees no Delete button; a
  403 shows `auth.forbidden` in the alert; the middleware sets the header.

### 16.6 — `puerto new --auth local` (backend) ✅

Done in three commits: the ports and argon2id (1/3), `puerto-sqlx::auth` (2/3), the generator
(3/3). Beyond the design below:
- `puerto_web::auth::bearer_token(&Request)`: the logout handler reads the token it revokes with it.
- The request DTOs carrying a password derive no `Debug` and mark it `write_only`.
- Matrix: `AUTH_LOCAL` (`AUTH_OIDC_DB`'s entities and access rules, no demo, no web) under
  `make test/db`.
- Verified by hand against a generated project and its Postgres: register (422 short password,
  201, 409 again), login (the same 401 `auth.invalid_credentials` for a wrong password and an
  unknown email, in the same time), `/me`, a public list without a token, 401 on a protected create
  without one, 403 on a role-guarded delete, `make auth/grant` taking effect on the next request,
  logout and then 401. `credentials` holds `$argon2id$` hashes only.

Design, settled when starting it (2026-10-13) — where it differs from the list below, this wins:
- **Ports in `puerto-core::auth`** (as mail's are in `puerto_core::mail`), with mocks behind
  `test-utils`: `PasswordHasher` (`async hash`, `async verify(password, Option<String>)` — the hash `CredentialStore` answered; `None`
  runs the same work against a fixed hash and answers `false`, so an unknown email costs what a
  wrong password costs), `CredentialStore` (`set_password_hash`, `password_hash` by user id),
  `SessionStore` (`open(user_id) -> Session { token, expires_at }`, `revoke(token)`). The
  generated use cases depend on these, never on argon2 or sqlx.
- **`puerto-auth`, feature `local`**: `Argon2Hasher` (argon2id, crate defaults, on
  `spawn_blocking`) implements `PasswordHasher`; `hash_password` / `verify_password` underneath.
- **`puerto-sqlx::auth`** owns the session token (32 random bytes, base64url; the row keeps its
  SHA-256), not `puerto-auth`: `PgSessions` hashes the presented token on every request, and a
  `puerto-sqlx → puerto-auth` dependency would reorder the release for nothing. `PgSessions`
  implements `SessionStore` and `Authenticator` (a join on `users`; unknown → `Invalid`, past
  `expires_at` → `Expired`, store down → `Unavailable`); `PgCredentials` implements
  `CredentialStore`. `session_ttl_from_env()`: `AUTH_SESSION_TTL` as `<n>d|h|m`, default `30d`.
- **`users.sql` moves into `puerto-sqlx`** (`USERS_MIGRATION`): `PgSessions` reads the table, so
  its schema is a runtime contract now. The CLI's copy stays byte for byte (tested, like
  `outbox.sql`); `AUTH_MIGRATION` (`credentials`, `sessions`, both referencing `users`) after it.
- **A local user** is `User::register(email, name)`: issuer `local`, subject the email trimmed and
  lowercased, so `UNIQUE (issuer, subject)` makes the email unique. `register_user` writes the user,
  then its credentials; a user left without credentials (the second write failed) is taken over by
  the next registration with that email instead of answering `user.duplicate` forever.
- `UserError` (local) adds `ValidationError` (`email_invalid`, `password_too_short`),
  `InvalidCredentials` (`auth.invalid_credentials`, 401) and `Unknown` (a hasher failure, 500).
  `POST /auth/register` answers `201` with the `MeDto` of the new user; `POST /auth/logout` takes
  `BearerAuth` and revokes the presented token (read from the request).
- **`--auth local` needs `--db`** (refused before anything is written). Until 16.7 it also needed
  `--no-web`; 16.7 lifted that, and `AUTH_LOCAL` has its frontend.

Tier 1. New matrix scenario `AUTH_LOCAL` (db, web; `make test/db`).
- `puerto-auth`, feature `local`: `hash_password` / `verify_password` (argon2id, crate defaults),
  `SessionToken::generate()` (32 random bytes, base64url) and `SessionToken::hash()` (SHA-256).
- `puerto-sqlx::auth`: `PgSessions` (`Authenticator`: hash → session → user → `Principal` with the
  `roles` column; expired → `Expired`), `create`, `revoke`; `PgCredentials`;
  `migrations/auth.sql` (`credentials`, `sessions (token_hash PK, user_id, expires_at)`), copied
  byte for byte by the CLI (tested, like `outbox.sql`). `AUTH_SESSION_TTL` (default 30 days).
- Generated: `register_user` (email unique → `user.duplicate`, password length ≥ 12 →
  `user.validation_error.password_too_short`), `login` (unknown email and wrong password are the
  same `auth.invalid_credentials` 401, and both run argon2 — no timing difference), `logout`
  (revokes the presented session); `AuthApi`: `POST /auth/register`, `POST /auth/login` →
  `{ token, expiresAt }`, `POST /auth/logout`. Registration is open in v1.
- `make auth/grant EMAIL=… ROLE=…` (SQL on the `roles` column). Same `scaffold` / `public` /
  `roles` behaviour as 16.4.

### 16.7 — The frontend, local ✅

Done. Beyond or apart from the spec:
- Signing in with a password is a port of its own, `Accounts` (`register`, `signIn`;
  `domain/auth/accounts.ts`), next to `AuthGateway`: an OIDC project has no use for it. One
  `localAuthGateway()` implements both, and `dependencies.ts` hands it out as `auth` and `accounts`.
- `login(returnTo)` drops the stored token and goes to `/login?next=<returnTo>` (a page load): the
  same call is what `RequireAuth`, Sign in and the bearer middleware's 401 make. `/login` and
  `/register` go back to `next` only when it is a path of this app (`nextPath`, tested).
- A `GET /me` answered 401 means a session that expired or was revoked: signed out, not an error.
  `logout()` revokes on the API and forgets the token even when the API cannot be reached.
- `/register` signs the new account in and goes back to `next`. The API's codes reach the forms
  through `domain/auth/messages.ts` (email taken or invalid → under Email, password too short →
  under Password, the rest → the alert). The password input also says `minLength=12`.
- `AuthProvider` gained `refresh()` (the pages call it after `signIn`) and its `logout` now clears
  the user — an OIDC project's `auth.tsx` changes with it.
- Verified by hand with a generated project, its API and Postgres: a protected screen sends to
  `/login?next=…`; register → signed in → back on that screen; a reload stays signed in; Delete
  hidden without `admin`, shown after `make auth/grant` and a reload, and deleting works; a taken
  email (other case) shows under Email; a wrong password shows in the alert; sessions deleted in the
  database → the next save lands on `/login?next=%2Fproducts%2Fnew`; Sign out.


- `LocalAuthGateway` (token in `localStorage`, `GET /me` on start, `login(email, password)`,
  `logout()` calls the API then clears), `/login` and `/register` pages (forms with `FieldError`,
  codes from the API). Same `RequireAuth` / `can` as 16.5. Tests: login stores the token and loads
  the user; a 401 on any call clears it and goes to `/login`; register shows a duplicate email
  next to the field.

### 16.8 — End to end ✅

Done. Beyond or apart from the spec:
- `make auth/token` reads `AUTH_ISSUER` from `.env` (overridable on the command line, which is how
  the e2e test points it at the throwaway Keycloak) and has no `docker-compose/up` prerequisite: it
  only asks, and says to start Keycloak when nothing answers. `EMAIL` counts only when given on the
  command line — a shell's own `EMAIL` (Debian sets one) is not taken for a realm user.
- The OIDC e2e imports the project's own `realm.json` through Keycloak's admin API (the test
  container gets `KC_BOOTSTRAP_ADMIN_*`), so `make test/auth` also starts a Postgres (`:55434`) for
  `AUTH_OIDC_DB`, and needs `sqlx-cli`. Tokens come from running the generated `make -s auth/token`.
- "Provisions once" is checked across a restart too: within one process the 60 s cache would pass
  it without touching the table.
- The local e2e also covers a taken email (409) and a wrong password (401
  `auth.invalid_credentials`). It is named `postgres_…`, so `make test/db` runs it.
- `worker_e2e::build_project` became `build_scenario_project` (+ a hook) and `http` gained
  `http_as` (a bearer token), shared by `auth_e2e.rs`.


Getting a token (decided 2026-10-13: whatever makes e2e simplest, on the realm users get). The
generated `realm.json` gains a dev-only client `dev-cli` — public, password grant only
(`directAccessGrantsEnabled`, no standard flow, no redirect URIs), the same `api` audience mapper
as `web` — and a second user `user@<project>.localhost` with no realm role, same dev password.
`make auth/token [EMAIL=…]` prints an access token from it (`curl` to the token endpoint), so a
developer can `curl -H "Authorization: Bearer $(make -s auth/token)" …` the API too. The e2e tests
use the same client against the generated realm, not a fixture of their own: `admin@` is the
caller with the role, `user@` the one without (403). The password grant is a dev-realm
convenience only: the `AGENTS.md` Auth section says `dev-cli` is not to be created in a real
provider.

`make test/auth` (Keycloak) and `make test/db` (local) run a generated project's API as a real
process: no token → 401; a token without the role → 403 on a protected route, 200 on a public
one; the first call provisions one `users` row and a second call does not add another (OIDC);
register → login → `/me` → logout → the old token is 401 (local).

### Out of scope (Phase 16)

Password reset and address verification (need `deliver_now` — sending a mail from a use case);
MFA; social login in local mode; an admin UI for users and roles; login rate limiting; auth in the
worker and an actor on events; machine-to-machine tokens (client credentials: a token without a
person would be provisioned as a user); a cookie / backend-for-frontend mode; refreshing a
provisioned user's email and name from later tokens.

---

## Phase 17 — The generated agent instructions, checked against what Puerto writes

**Status:** done. Source: a review on 2026-10-13 of every `AGENTS.md` a project gets (root,
`business/`, `infrastructure/`, `presentation/`, `web/`, `worker/`, the events / auth / mail
sections), read against projects generated by the CLI. What they say is right; what they leave out
is how to work *with* Puerto: what `generate use-case` leaves to fill in, the field syntax, the
commands of a feature not used yet, which files a generator rewrites, how an entity's fields
change. One commit per piece below, in this order.

### 17.0 — A forced re-scaffold does not write a second `CREATE TABLE` ✅

**Problem.** In a `--db` project, `puerto generate scaffold <Name> --force` (and
`puerto generate repository <Name>` on an entity that has one) writes another
`<version>_create_<snake>_table.sql`. `sqlx migrate run` then fails on the existing table.

**Behaviour.** Both commands write `create_<snake>_table` only when no
`*_create_<snake>_table.sql` exists in `infrastructure/migrations/`. Otherwise they write none and
print that the existing file creates the table: not applied anywhere yet → edit it; applied → a new
`puerto generate migration <name>` with the `ALTER TABLE`, then `make sqlx/migrate && make
sqlx/prepare`.

**Test scenarios.** A forced re-scaffold of a `--db` entity leaves exactly one
`create_<snake>_table` migration, with its first body; `generate repository` after a scaffold
writes none; a first scaffold still writes one (existing tests).

### 17.1 — `make lint` lints the tests too ✅

**Problem.** The generated Makefile runs `cargo clippy --workspace -- -D warnings`: test code is
never linted in the project, though the compile matrix lints it with `--all-targets`.

**Behaviour.** `lint` runs `cargo clippy --workspace --all-targets -- -D warnings`.

**Test scenarios.** The generated Makefile's `lint` target has `--all-targets`.

### 17.2 — `business/AGENTS.md` says what the files hold ✅

**Behaviour.** A use case file is `Params` + the trait + `mocks::Mock{Uc}UseCase` (not "exactly
Params + Trait"); the tree shows `events.rs` / `unit_of_work.rs` (`events` projects), `domain/mail/`
and `domain/user/` where they exist.

### 17.3 — The root `AGENTS.md` says how to work with Puerto ✅

**Behaviour.** The root file gains, before *Conventions*:

- **Working with Puerto** — the loop: generator first (never wire by hand), then TDD on what it
  wrote, endpoint, `make web/sync`, checks. What `generate use-case` leaves: `todo!()`, placeholder
  `Params`, a test `#[ignore = "write this test"]`, a field on `{Entity}Api` and no endpoint.
- **Every command**, `generate domain/application/repository/presentation/web/event/consumer/mail/
  snippets` included, each with when it applies (`--db`, `events`, `web/`, auth).
- **The field syntax** (`opt:`, `vec:`, `!`, `DateTime`, `map`, value objects, enums, shared VOs).
- **Generated vs yours** — one table: rewritten on every run, written once.
- **Changing an entity's fields** — the `puerto.toml` block + `scaffold --force` while the code is
  still the generator's, a migration of its own once the table exists (17.0).
- **Check before you are done** — `puerto validate`; with `web/`, `make web/sync`; in a `--db`
  project, `make docker-compose/up` before `make test` and `make sqlx/prepare` before committing.

### 17.4 — The commands an agent is told about follow the CLI ✅

**Behaviour.** A structural test walks `puerto generate`'s subcommands (clap) and fails when the
template's root `AGENTS.md` does not name one, and another checks the field-syntax forms.

---

## Phase 18 — References between entities (ADR-0022)

**Status:** done (v0.20.0) — 18.0 (`e50649c`) · 18.1 (`2cb748b`) · 18.2 (`838b259`) · 18.3 (`b174d02`) · 18.4 (`af97ace`) · 18.5 (`bfb0bdb`). Decision: [ADR-0022](docs/adr/0022-references-are-typed-ids-checked-by-foreign-keys.md).
An entity refers to another by holding its typed id; in `--db` projects a foreign key checks that
the target exists, and a write that names a missing one answers 422 on the field. One commit per
piece, in this order: 18.1 is a runtime change the generated code of 18.3 calls.

### puerto.toml additions

```toml
[[entity.fields]]
name = "customer_id"
type = "Uuid"                 # "Option<Uuid>" for ref:opt:
references = "Customer"       # a declared CRUD [[entity]], not this one
```

CLI: `customer_id:ref:Customer`, `reviewer_id:ref:opt:Customer`; `!` (unique, one-to-one) is
allowed on `ref:`, not on `ref:opt:`.

### 18.0 — ADR-0022 + this spec ✅

### 18.1 — `puerto-core` + `puerto-sqlx`: a missing reference is its own failure ✅

- `RepositoryError::MissingReference(&'static str)` — the field the store could not resolve
  (`#[error("repository.missing_reference.{0}")]`); the enum stays `Copy` and `#[non_exhaustive]`.
- `puerto_sqlx::ForeignKey { constraint: &'static str, field: &'static str }` and
  `map_sqlx_error_with(err, &[ForeignKey]) -> RepositoryError`: `23505` → `Duplicate`, `23503` on a
  listed constraint → `MissingReference(field)`, anything else (an unlisted constraint included)
  → `Unavailable`. `map_sqlx_error(err)` is `map_sqlx_error_with(err, &[])`.

Test scenarios: the new code string; `23503` on a listed constraint → its field; `23503` on an
unlisted one → `Unavailable`; `23505` still `Duplicate`; a non-database error `Unavailable`. Pg
(`make test/db`): inserting a row whose foreign key names no row → `MissingReference`.

### 18.2 — The manifest: `ref:` fields ✅

- `parse_field_arg`: `name:ref:Target` → `type = "Uuid"`, `references = "Target"`;
  `name:ref:opt:Target` → `"Option<Uuid>"`; a trailing `!` → `unique` (refused on `ref:opt:`).
  `Target` must be PascalCase.
- `Field.references: Option<String>` (`skip_serializing_if = "Option::is_none"`).
- `puerto validate` and `scaffold` refuse: a `references` that names no declared `[[entity]]`, the
  entity itself (self references are later), a non-CRUD target (the Greeting demo), `User` / `Me`
  / `Auth` in auth projects (ownership is a later spec), a type other than `Uuid` /
  `Option<Uuid>`, and `references` together with `value_object`.
- `scaffold` (and `generate domain`) additionally refuse when the target has no code on disk —
  in `--db` projects its `create_<snake>_table` migration must already exist, so the foreign key
  resolves when migrations run in order — naming the command that scaffolds it.

Test scenarios: each parse form, `!` on both; each refusal, by `validate` and by `scaffold`; a
valid `ref:` round-trips through `puerto.toml`.

### 18.3 — Generated backend ✅

`Option<Uuid>` joined the type registry for `ref:opt:` (so `opt:Uuid` is a primitive too). Pg
repositories split their test `seed` into `build` (unstored) + `seed`, both reachable as
`crate::<target>::repository::integration_tests::*` (`pub(crate)`): a reference seeds its target
through the target's own `seed`, transitively.

For `Order` with `customer_id:ref:Customer` (and the `opt` form where it differs):

- **Domain.** `model.rs` imports `crate::domain::customer::model::CustomerId`; Props / entity hold
  `customer_id: CustomerId` (`Option<CustomerId>`). No domain validation: existence is the store's.
  The Object Mother stores `Option<CustomerId>`, `with_customer_id(CustomerId)`, defaults to
  `CustomerId::generate()` (`None` for `opt`).
- **Errors.** `errors.rs` of an entity with references maps
  `RepositoryError::MissingReference(field) => Self::ValidationError(format!("{field}_not_found"))`,
  with its test (`order.validation_error.customer_id_not_found`). Entities without references are
  generated as today.
- **Application.** Create / update params hold `CustomerId` and pass it through; tests use
  `CustomerId::generate()`. A use case test: the repository (or unit of work) failing with
  `MissingReference("customer_id")` returns that validation error.
- **Infrastructure.** `OrderDb.customer_id: Uuid` (`Option<Uuid>`), `CustomerId::from_uuid` in
  `TryFrom`, `.value()` in `From`. The Pg repository — and in `events` projects the unit of work,
  which is where writes happen — declares
  `const REFERENCES: &[ForeignKey] = &[ForeignKey { constraint: "orders_customer_id_fkey", field: "customer_id" }];`
  and converts with `map_sqlx_error_with(&err, REFERENCES)`. In memory: no check.
- **Migration.** `customer_id UUID NOT NULL CONSTRAINT orders_customer_id_fkey REFERENCES
  customers (id)` (nullable for `opt`) and `CREATE INDEX orders_customer_id_idx ON orders
  (customer_id);` (the unique index replaces it when the field is `unique`).
- **Pg tests.** `seed` first seeds each target through the target's own repository (or unit of
  work), transitively for the target's own references, and uses its id. One more test per
  reference: saving with `CustomerId::generate()` → `RepositoryError::MissingReference("customer_id")`.
- **Presentation.** Request and response DTOs hold `customer_id: Uuid` (`customerId`, a
  `string(uuid)`); routes wrap it with `CustomerId::from_uuid`, `from_domain` reads `.value()`. A
  route test: a create whose use case fails with the missing-reference validation error → 422.
- **Events.** The snapshot holds `customer_id: Uuid` — a public contract a consumer decodes.

Test scenarios: structural tests for each bullet; a compile-matrix scenario `references` (in
memory: `Customer`, then `Order` with `ref:`, `ref:opt:` and a second `ref:` to the same target)
and `references_db` (the same with `--db --events db`, `clippy -D warnings` + tests);
`make test/db` runs the Pg tests above and an API e2e: creating an order for an unknown customer
answers 422 `order.validation_error.customer_id_not_found`. Snapshots re-recorded.

### 18.4 — List by reference ✅

- `ListOrdersParams { page, customer_id: Option<CustomerId> }` — one optional filter per
  reference; `find_all(page, filter: OrderFilter)` with `OrderFilter { customer_id:
  Option<CustomerId> }` — only for entities with references, the others keep today's port.
- Pg: `WHERE deleted = false AND ($3::uuid IS NULL OR customer_id = $3)` on both the page and the
  `COUNT(*)` — one static query, the index serves it.
- `GET /orders?customerId=&limit=&offset=` (`Query<Option<Uuid>>`).

Test scenarios: route — the query reaches the use case as the filter; application — the filter
reaches the repository; Pg — a filtered page holds only that customer's orders and their total.

### 18.5 — The frontend ✅

- The form's input for a reference is a `<select>` labelled after the field without its `_id`
  (`Customer`, `Reviewer`), filled from the target's repository (`list` of the first
  `MAX_PAGE_LIMIT` = 100 items, `domain/shared/page.ts`), each option labelled by the target's first
  required `String` field (enum VOs aside), else its id. A required reference's empty option is
  `Choose a customer` (`required`), an optional one's `None`. The inner form loads the targets
  itself, once per target entity: the select is empty while they load, an error shows in the
  alert. `dependencies.ts` is unchanged: `useDependencies()` already holds every repository.
- `presentation/shared/forms.ts` gains `ReferenceOption` and `referenceOptions(loaded, label)`; the
  form view takes `options: {Entity}FormOptions` (one `ReferenceOption[]` per reference).
- The detail view shows a reference as `<ReferenceLink path="/customers" id={order.customerId} />`
  (`presentation/shared/ui/reference-link.tsx`): a link to the target's page, `—` for `null`.
- `messages.ts` maps `order.validation_error.customer_id_not_found` to `customerId`, "Customer
  does not exist".

Test scenarios: the form offers the targets (one option per target in each of its selects) and
submits the chosen id (the create and edit tests seed the targets their draft names); the
missing-reference code shows under the field; the detail links to the target; `referenceOptions`
and `ReferenceLink` have their own tests. `make test/full` runs the web scenario.

### Out of scope (Phase 18)

Self references (`parent_id:ref:opt:Category` — the table must exist before its own foreign key),
many-to-many (`vec:ref:`, a join table), expanding a reference in a response, an owner filled from
the caller's `Principal` (`ref:User`), refusing or cascading the soft delete of a referenced row,
an existence check in memory.

---

## Fase 19 — Un crate por contexto y capa, y lo generado en castellano (ADR-0023, ADR-0024)

**Estado:** especificada. Decisiones: [ADR-0023](docs/adr/0023-crates-por-contexto-y-capa.md), [ADR-0024](docs/adr/0024-lo-generado-en-castellano.md) y
[`docs/glosario.md`](docs/glosario.md).
Todo sale en una sola versión incompatible, la 0.21. Entre medias no se publica nada, porque los
estados intermedios mezclan los dos idiomas. Va un commit por pieza y en este orden: cada pieza
deja `make test`, `make test/full` y `make lint` en verde. Lo marcado **pendiente** en el glosario
se decide con Sergio al empezar la pieza que lo usa.

### 19.0 — ADR-0023, ADR-0024, glosario y esta especificación ✅ (`c108a82`)

### 19.1 — Piloto medido en canasta ✅

Hecho el 2026-11-14: nada empeora y el bucle baja a ~0,3 s. Las cifras y el hallazgo de los
helpers de siembra, en la ADR-0023 § Piloto y § 5. Está en la rama `piloto/crates-por-contexto` de
canasta.

En una rama de `~/dev/canasta` (`--db --events db --auth local`, 6 entidades, referencias, un
consumidor y un correo): los crates de la ADR-0023. Los nombres de dentro de cada crate se quedan
como están, y `bootstrap.rs` sigue construyéndolo todo, sin `cableado`: el piloto mide dónde están
las fronteras, no cómo se llaman (en `ant_backend`, sacar el cableado a su crate no cambió los
tiempos de `api`). Cada medida es la mediana de 3 ejecuciones tras una de calentamiento, después de un
`touch`, con la misma máquina y la misma sesión para el antes y el después:

- un caso de uso → `cargo test -p aplicacion_<c> --no-run` (antes, `-p business`);
- un `modelo.rs` → los tests de su dominio y su aplicación;
- un repositorio de Postgres → sus tests de integración;
- un caso de uso → `cargo check -p api`;
- desde cero: `cargo test --workspace --no-run` y `make test`;
- el pico de RAM de cada una.

También se comprueba que `cargo test -p 'dominio_*' -p 'aplicacion_*'` acepta globs con la
toolchain fijada. Las cifras se añaden a la ADR-0023, que pasa a aceptada o se vuelve a discutir
con ellas.

### 19.2 — El migrador compartido en los tests de Postgres (antes de mover nada) ✅

Los 18 `#[sqlx::test(migrations = "./migrations")]` de las plantillas pasan a
`#[sqlx::test(migrator = "crate::db::MIGRATOR")]`: el `MIGRATOR` ya existe en `db.rs`. Así cada
test deja de llevar su propia copia de las migraciones. Tests: estructurales sobre las plantillas;
`make test/db` en verde.

### 19.3 — Las rutas de lo generado, en un solo módulo (refactor sin cambio de salida) ✅

Un módulo de layout en `crates/cli/src/generators/` dice dónde va cada cosa: carpetas, nombres de
crate, ficheros fijos. Los 102 literales (`"business/src/…"`) pasan a llamarlo. **Los snapshots no
cambian:** es la prueba de que el refactor no toca la salida. Así, 19.6 y 19.7 cambian rutas y
nombres en un solo sitio. Tier 2.

### 19.4 — El runtime en castellano ✅

En seis piezas, un commit cada una: 19.4a `puerto-nucleo`, 19.4b `puerto-web` + la macro
(`{ codigo, mensaje }`), 19.4c `puerto-sqlx` (tablas de eventos y correos), 19.4d `puerto-eventos` +
`puerto-kafka`, 19.4e `puerto-correo` + `puerto-auth` (tablas de auth), 19.4f los mensajes del runtime.
Cada una con `make test/full` en verde; `test/db`, `kafka`, `mail` y `auth`, al final.

`puerto-core` → `puerto-nucleo`, `puerto-events` → `puerto-eventos`, `puerto-mail` →
`puerto-correo`, y la API pública de todos según el glosario (antes se cierran sus pendientes). Las
migraciones del runtime y sus copias en las plantillas cambian juntas y siguen coincidiendo byte a
byte. Las plantillas solo cambian las llamadas, en el mismo commit. `release.yml`, el orden de
publicación y `release.md` cambian a los nombres nuevos. Tests: los de cada crate;
`make test/db`, `test/kafka`, `test/mail` y `test/auth` en verde.

### 19.5 — `puerto.toml` y la CLI en castellano ✅

- El esquema del glosario (`[proyecto]`, `[[entidad]]`, `[[entidad.campos]]`…) y los comandos y
  flags (`puerto nuevo`, `generar …`, `validar`, `--forzar`…). La sintaxis de los campos no cambia.
  Sin compatibilidad con el esquema antiguo: no hay proyectos que mantener.

Tests: cada clave de ida y vuelta por `puerto.toml`; cada comando y cada flag nuevos.

### 19.6 — La estructura por contexto (ADR-0023) ✅

Con los nombres de estructura del glosario y los identificadores todavía en inglés. Se hizo en un
solo commit: la estructura entera se mueve a la vez para que un escenario compile. Lo que la
implementación fijó está en la ADR-0023 § Implementación; dos desvíos de este plan: el contexto del
demo es `contextos/greeting` (el nombre sale de la entidad, que es `Saludo` en la 19.7) y
`registro.rs` no usa `cableado` (los consumidores no reciben casos de uso). Las piezas:

- **19.6a — La plantilla y `nuevo`:** `nucleo`, `migraciones/` + `migrador` (con `build.rs`),
  `contextos/saludo/…` (el demo, aún `Greeting` por dentro), `presentacion/{cableado,api}` (`api`
  con `lib.rs`), `members` por glob, los crates internos en `[workspace.dependencies]`, y el
  `Makefile` (`test/dominio` = `-p 'dominio_*'`… y un objetivo para limpiar las cachés
  incrementales).
- **19.6b — `scaffold` y los generadores de capa:** los cuatro crates de un contexto con su
  `Cargo.toml` y su `lib.rs` plano; el caso de uso entero en aplicación, con su doble; madres y
  dobles en `pruebas`; `cableado` y `bootstrap.rs` regenerados; `rest_<c>/errores.rs` con la
  función libre; `#[sqlx::test(migrator = "migrador::MIGRADOR")]`. `generar caso-de-uso` escribe un
  solo fichero y añade su `pub mod`. Se borra el parcheador del árbol de módulos de
  `business/src/lib.rs`.
- **19.6c — Referencias:** `dominio_<c>` depende de `dominio_<objetivo>`; `scaffold` y `validar`
  rechazan una referencia que cierra un ciclo, nombrándolo.
- **19.6d — Eventos y worker:** `eventos.rs` y `unit_of_work.rs` en el dominio de cada contexto;
  `worker/generado/registro.rs` sobre `cableado`.
- **19.6e — Correo y auth:** los contextos `correo` y `usuario`.
- **19.6f — `validar`, la deriva entre manifiesto y disco, `snippets` y el `AGENTS.md` generado**
  (estructura).

Escenarios de test: los estructurales de hoy, con las rutas nuevas; uno por regla de dependencia (el
`Cargo.toml` de cada crate solo nombra lo que la ADR-0023 § 3 permite); el ciclo de referencias
rechazado; el compile matrix entero (`make test/full`, `test/db`, `test/auth`); snapshots
regrabados, y su diff leído entero (Tier 1).

### 19.7 — El vocabulario generado en castellano (ADR-0024) ✅

Hecho por concepto y no por capa (un nombre cruza capas): identificadores; campos de sistema,
errores, códigos y eventos; plural y paginación; nombres locales, prosa (tests, logs, comentarios) y
los `AGENTS.md` generados; `Saludo`, `Usuario`, correo y Makefile. Las decisiones que el glosario no
tenía, en su sección «Lo que la Fase 19.7 decidió por el camino». El campo por defecto de una
entidad sin campos pasa a `nombre: String`.


Tipos, funciones, campos de sistema, errores y sus códigos, eventos, verbos CRUD, rutas,
paginación, `RespuestaError { codigo, mensaje }`, tests (`deberia_…_cuando_…`, `// Preparar`…),
logs, comentarios de las plantillas, el demo `Saludo`, `Usuario` y el `AGENTS.md`/`CLAUDE.md`
generados, según el glosario. `naming::pluralize` en castellano, con su tabla de excepciones y un
test por regla. Por capas, un commit cada una: dominio, aplicación, infraestructura (con el SQL),
rest, eventos y worker, correo, auth.

Escenarios de test: los de hoy, traducidos; la pluralización (vocal, `z`, consonante, `y`, excepciones
e invariables); el compile matrix entero; snapshots regrabados y leídos (Tier 1);
`make test/mutation` sobre `naming.rs`.

### 19.8 — Las reglas de Puerto y el changelog ✅

`AGENTS.md` y `.claude/rules/` de Puerto, sobre la estructura y los nombres nuevos y en
castellano. `CHANGELOG.md` con `### Breaking`, sin guía de migración: no hay proyectos que migrar
(la excepción a `release.md`, decidida el 2026-11-14).

### Fuera de alcance (Fase 19)

El frontend (`web/`: estructura y vocabulario en castellano, en su propia fase); agrupar varias
entidades en un contexto; los dobles escritos a mano en vez de `mockall`; traducir el código
fuente de Puerto; la web, el README y los mensajes de la CLI (pasada aparte, ADR-0024).

---

## Fase 20 — Lo que encontró canasta

**Estado:** hecha (2026-11-17), sin publicar. Canasta (`~/dev/canasta`, una liga de baloncesto hecha con
la 0.20) dejó una lista de huecos; las decisiones las tomó Sergio el 2026-11-17 y los nombres están
en `docs/glosario.md` § Fase 20. Un commit por pieza, en este orden; cada una deja `make test` y
`make lint` en verde, y `make test/full` (+ `make test/db` las que tocan `--db`) se pasa por grupos.
Va en la 0.22: rompe los consumidores escritos con la 0.21 (20.3), con su guía de migración.

### 20.1 — `--sin-demo` escribe `[proyecto]` primero ✅

`puerto nuevo --sin-demo` dejaba `entidad = []` encima de `[proyecto]`. Un `puerto.toml` sin
entidades no escribe la clave. Test: el `puerto.toml` de un proyecto `--sin-demo` empieza por
`[proyecto]` y no tiene `entidad = []`.

### 20.2 — El `AGENTS.md` raíz dice que la API va bajo `/api` ✅

`puerto_web::rutas` sirve la API bajo `/api` y la Swagger UI en `/`; el `AGENTS.md` no lo decía y
un agente probaba `GET /productos`. Test: el `AGENTS.md` de un proyecto nuevo nombra `/api`.

### 20.3 — Un consumidor recibe sus dependencias ✅

`registro.rs` construía cada consumidor como un struct unidad, sin nada: canasta abría su propio
pool en un `OnceCell`. El fichero del consumidor (del usuario) trae
`impl <Consumidor> { pub fn construir(pool: &PgPool) -> Self }` y `registro.rs` (db y kafka) lo
llama con su pool; `cableado::<c>::construir(pool)` (con `cableado` añadido al worker) da los
casos de uso de un contexto. El consumidor sigue siendo un struct unidad hasta que el usuario le
añade campos. Los consumidores de correo no cambian. Tests: el fichero del consumidor trae
`construir`; `registro.rs` llama `<Consumidor>::construir(&pool)` en los dos transportes; el
`Cargo.toml` del worker depende de `sqlx` y no de `cableado` (una dependencia sin usar es un aviso
de Cargo: la añade quien la usa).

### 20.4 — `actualizar` pasa por las reglas de `new` ✅

`actualizar_<e>` repetía la comprobación de vacío y asignaba los campos sin pasar por el modelo:
una regla nueva había que escribirla dos veces (canasta: `ensure_invariants`). El modelo gana
`fn validar(props: &Props<E>)` (privada, las reglas de los campos propios), que llaman `new` y
`pub fn actualizar(&mut self, props: Props<E>) -> Result<(), Error<E>>` (valida, asigna y pone
`actualizado_en`). `actualizar_<e>` (con y sin eventos) construye los objetos valor y llama
`entidad.actualizar(Props…)`. Tests: el modelo rechaza en `actualizar` lo que rechaza `new`; los
tests del caso de uso siguen igual.

### 20.5 — Los tests sacan sus valores de la madre ✅

Los tests generados escribían `42` y `"example"` en cada literal: una regla de rango en un `i64`
rompía decenas de tests. Los valores válidos de un test salen de `Madre<E>` (sus valores por
defecto): los tests del modelo, de crear y de actualizar construyen sus props con
`Madre<E>::new().construir_props()` y sus params desde esos props. Cambiar el valor por defecto en
la madre arregla todos. Tests: el escenario con todos los tipos compila y pasa; ningún test de
modelo, crear o actualizar escribe un literal numérico propio.

### 20.6 — El detalle de una referencia muestra su etiqueta ✅

El detalle web mostraba el UUID del objetivo. El contenedor del detalle carga el objetivo por su
id (su repositorio, `get`) y `<ReferenceLink>` muestra su etiqueta — la misma que el `<select>`
del formulario (el primer campo `String` obligatorio o, si no hay, el id). Si la carga falla,
muestra el id. Tests del detalle: la etiqueta del objetivo aparece.

### 20.7 — Un único que cubre varios campos ✅

`[[entidad]] unicos = [["jugador_id", "partido_id"]]`; en la CLI, `--unico jugador_id,partido_id`
(se puede repetir) en `scaffold` y `dominio`. `--db`: `CREATE UNIQUE INDEX
<tabla>_<a>_<b>_key ON <tabla> (a, b) WHERE borrado = false` en la migración de la tabla; en
memoria, el repositorio devuelve `Duplicado` si una fila viva tiene los mismos valores en todos.
`puerto validar` y la CLI rechazan: menos de dos campos, un campo que no existe o se repite, un
campo `Option`, `Vec` o `HashMap`. Un re-scaffold sin `--unico` conserva los del bloque. Tests: el
parser, la validación, el SQL, el repositorio en memoria (y un `#[sqlx::test]` en Postgres).

### 20.8 — El orden de una lista ✅

`[[entidad]] orden = ["-puntos", "nombre"]` (un `-` delante: descendente); en la CLI,
`--orden=-puntos,nombre` en `scaffold` y `dominio`. Postgres: `ORDER BY puntos DESC, nombre,
creado_en DESC, id`; en memoria, el mismo orden. Sin `orden`, como hasta ahora (`creado_en DESC,
id`). `puerto validar` y la CLI rechazan un campo que no existe o se repite, y uno `Option`, `Vec`
o `HashMap`. Un re-scaffold sin `--orden` conserva el del bloque. Tests: el parser, la validación,
el SQL y el repositorio en memoria.

### 20.9 — Un campo privado ✅

Proyectos con auth. `[[entidad.campos]] privado = true`; en la CLI, `--privado email[,…]` en
`scaffold` y `dominio`. El campo va como `Option` en `Dto<E>` (sin serializar si es `None`);
`Dto<E>::from_dominio_publico(&entidad)` lo deja en `None`. Las rutas protegidas devuelven
`from_dominio`; las rutas de `publicos` que devuelven la entidad reciben
`auth: BearerAuthOpcional` (`puerto-web`: sin token, o con uno que el `Autenticador` no acepta,
`None`, nunca un 401; en la especificación OpenAPI, la seguridad con alternativa anónima) y
devuelven `from_dominio` a quien tiene sesión y `from_dominio_publico` a un anónimo. La web lo
trata como opcional. `puerto validar` rechaza `privado` fuera de un proyecto con auth. Tests: el
runtime (`BearerAuthOpcional` con y sin token), el DTO, las rutas (un anónimo no ve el campo, quien
tiene sesión sí).

### Fuera de alcance (Fase 20)

Un orden elegido por quien llama (`?orden=`); campos privados por rol; añadir un único o un orden a
una tabla que ya existe (la migración la escribe el usuario: `puerto generar migracion`).

---

## Fase 21 — El frontend, solo presentación (ADR-0025)

**Estado:** hecha (2026-11-17), sin publicar. Decidida por Sergio el 2026-11-17: las capas `domain/`, `application/` e
`infrastructure/` del frontend son abstracciones de un solo uso. El frontend queda como capa de
presentación —contenedores que llaman al cliente tipado, vistas que solo reciben props— sobre
`openapi-typescript` + `openapi-fetch`, que ya estaban. Los nombres siguen en inglés: las pantallas
en castellano son la fase siguiente. Rompe la forma del frontend generado (`feat!`, 0.23).

### La estructura de `web/src/`

```
main.tsx · index.css
routes.tsx              customRoutes (del usuario; antes presentation/core/routes.tsx)
dependencies.tsx        DependenciesProvider + useDependencies
generated/              dependencies.ts · routes.tsx · roles.ts (auth)          GENERADO
api/
  client.ts             createApiClient, ApiClient, Schemas — con la primera entidad, nunca se reescribe
  schema.d.ts           openapi-typescript (make web/sync)                        GENERADO
  http.ts               ApiError, apiErrorCode, unwrap, PAGE_SIZE, MAX_PAGE_LIMIT (plantilla)
features/<entidad>/
  messages.ts           código → texto + campo
  containers/           list · detail · form (+ tests): useDependencies().api + useAsync
  views/                list · detail · form: solo props, tipadas con Schemas
pages/                  home · not-found (+ login, register, auth-callback)
shared/                 forms.ts · use-async.ts · ui/
auth/                   (proyectos con auth) session, accounts, messages, el gateway, bearer-middleware, auth.tsx
test-support/           render.tsx · fake-api.ts (con la primera entidad) · <entidad>.ts · auth.ts
```

Desaparecen `domain/`, `application/`, `infrastructure/`, `presentation/` y `core/`.

### 21.1 — Las pantallas sobre el cliente tipado ✅

- **Por entidad, 11 ficheros** (antes 16): `features/<k>/messages.ts`, las tres vistas, los tres
  contenedores y sus tests, `test-support/<k>.ts`. Sin `model.ts`, `errors.ts`, `repository.ts`
  ni el adaptador HTTP y su test.
- **Tipos:** `Schemas["Dto<E>"]` en las vistas y los contenedores; el formulario produce un
  `Schemas["PeticionCrear<E>"]` (`to<E>Request`), que vale también para `PUT` (los dos tienen los
  mismos campos). Un `Option` es una propiedad opcional que puede llegar `null`: las expresiones
  usan `??` y `== null`; el formulario manda `undefined` para un campo vacío (`optionalText`,
  `optionalNumber`, `optionalBoolean`, `optionalDateTime` en `shared/forms.ts`, antes
  `…OrNull`). Un enum es un `string`: sin `parse<Vo>`, el `<select>` ofrece las variantes de
  `puerto.toml`. Un campo privado se lee con `?? ""`.
- **Errores:** `unwrap(call)` devuelve `data` o rechaza con `ApiError(code)` (`code` = el
  `RespuestaError.codigo`, o `http.<status>`). Un solo error para todas las entidades.
- **Referencias:** el formulario carga cada objetivo con `api.GET("/<plural>", { limite:
  MAX_PAGE_LIMIT })`; el detalle recibe del contenedor un `<objetivo>Label(id)` por objetivo y se
  lo pasa a `<ReferenceLink load>`. La vista no toca el cliente.
- **Tests:** `fakeApi(collections, failures)` responde como la API generada sobre colecciones en
  memoria (`collection(path, entidad, seed)`): la página por `limite`/`desplazamiento`, un 404 con
  `<entidad>.no_encontrado`, 201/200/204; `failures` (`{ "POST /productos": "producto.duplicado" }`)
  responde ese código. `test-support/<k>.ts` trae `<E>Mother.request()` / `.random()` y
  `<camel>Collection(seed)`. Los tests dicen lo mismo que antes; los de borrado miran la colección,
  no un doble.
- **dependency-cruiser:** una vista no importa el cliente, `api/http`, `dependencies`,
  `generated/` ni `use-async` (los tipos sí); solo `generated/dependencies.ts` y `test-support/`
  importan `createApiClient`; `test-support/` solo lo importan los tests; sin ciclos.
- **Auth:** los mismos ficheros, en `auth/`, `pages/` y `shared/ui/`; el puerto `AuthGateway` se
  queda. El nombre opcional del registro local se deja fuera si está vacío (`optionalText`).
- **Snippets:** `web-container` y `web-container-test` usan el cliente y la API falsa; el snippet
  de método del repositorio HTTP (el único de `.ts`) desaparece con el repositorio.
- Tests de la CLI: las rutas de `web_entity_files` / `web_required_files`; ningún fichero bajo
  `domain/`, `infrastructure/` o `presentation/`; la deriva de `validar` con las rutas nuevas; los
  snapshots; el compile matrix (`bun run typecheck`, `lint`, `lint:arch`, `bun test`, `build`) en
  todos los escenarios con web.

### Fuera de alcance (Fase 21)

Las pantallas en castellano (la fase siguiente); pantallas para los casos de uso propios; declarar
los enums en la especificación OpenAPI; TanStack Query.

---

## Fase 22 — El frontend en castellano (ADR-0024)

**Estado:** hecha (2026-11-17), sin publicar. La ADR-0024 dejó el frontend para su propia fase; el vocabulario lo decidió
Sergio el 2026-11-17 (`docs/glosario.md` § Fase 22): estructura, nombres, rutas, textos y tests en
castellano, con frases neutras donde el género de la entidad importaría, y las pantallas de una
entidad en `web/src/contextos/<e>/` (el mismo nombre que el backend). Va en la 0.23, con la Fase 21.

### 22.1 — Todo `web/` en castellano ✅

- `web/src/`: `api/` (`cliente.ts`, `esquema.d.ts`, `http.ts`), `contextos/<e>/` (`contenedores/`,
  `vistas/`, `mensajes.ts`), `paginas/`, `compartido/` (`formularios.ts`, `use-carga.ts`, `ui/`),
  `auth/`, `generado/`, `pruebas/`, `rutas.tsx`, `dependencias.tsx`. Por entidad:
  `contenedores/{lista,detalle,formulario}-<k>.tsx` (+ tests), `vistas/{lista,detalle,formulario}-<k>.tsx`,
  `pruebas/<k>.ts`.
- Los nombres del glosario en el código (`ContenedorListaProducto`, `useDependencias().api`,
  `desenvolver`, `apiFalsa`, `MadreProducto.peticion()`…), los comentarios, las reglas de
  dependency-cruiser y los tests (`debería …`, `// Preparar` / `// Actuar` / `// Comprobar`).
- Rutas: `/<plural>/nuevo`, `/<plural>/:id/editar`, `?pagina=`, `/registro`, `/login?siguiente=`.
  `/auth/callback` no cambia: es la URI que tiene registrada el realm de Keycloak.
- Textos de la interfaz en castellano y neutros (`Crear producto`, `¿Borrar producto?`,
  `Título: obligatorio`, `Estos valores ya están en uso`); `<html lang="es">`.
- Los snippets del frontend, `web/AGENTS.md` y la sección Frontend del `AGENTS.md` raíz.
- Tests de la CLI: las rutas y los nombres nuevos; ningún fichero ni identificador del frontend en
  inglés salvo los que el glosario deja igual; los snapshots; el compile matrix.

### Fuera de alcance (Fase 22)

La internacionalización (un catálogo de textos, varios idiomas); el género de una entidad en
`puerto.toml`.

---

## Fase 23 — La CLI, el README y la web en castellano (ADR-0024)

**Estado:** hecha (2026-11-18), sin publicar. La ADR-0024 dejó para una pasada aparte "la documentación de
Puerto, la web, el README y los mensajes de la CLI". Decidido por Sergio el 2026-11-18: los
mensajes de la CLI, el README y la web pasan al castellano; `PLAN.md`, el `CHANGELOG.md` y las ADR
anteriores a la 0023 se quedan como están (son historia: el changelog sale de los commits).

### 23.1 — Los mensajes de la CLI ✅

- Todo lo que `puerto` escribe: la ayuda de clap (`about`, cada argumento, los nombres de los
  valores: `<NOMBRE>`, `<CAMPOS>`, `<ENTIDAD>`…), las preguntas de `puerto nuevo` (también el
  nombre del proyecto, que ya no pregunta cargo-generate), lo que imprime cada generador, los
  errores y avisos de `puerto validar`, y `puerto listar`.
- Las piezas fijas de clap (`Usage:`, `Options:`, `Print help`, `unexpected argument`, `tip:`…) se
  sustituyen en el texto que renderiza antes de imprimirlo; lo que no conoce la tabla se queda
  como está.
- Los nombres de los subcomandos y de los flags no cambian (`completions`, `help`, `--help`,
  `--version`).
- Tests: los que comparaban con un mensaje lo hacen con el castellano; uno nuevo comprueba que la
  ayuda de la raíz y de `generar scaffold` y dos errores de clap no dejan ninguna pieza en inglés.

### 23.2 — El README ✅

- `README.md` y `crates/cli/README.md` (el de crates.io) en castellano, y la `description` de cada
  crate publicado.

### 23.3 — La web (`landing/`) ✅

- Las páginas de `landing/src/content/docs/` que no se copian del repo, la portada, la cabecera,
  el pie y el 404; Starlight con `lang: 'es'` (sus propios textos: buscar, en esta página…).
- `make site/data` vuelve a cosechar la ayuda de la CLI; los tests e2e de `landing/` buscan los
  textos nuevos.
- El lema pasa a «Genera. Ordena. Zarpa.» (la home, `og.png`, la marca del repositorio).

### Fuera de alcance (Fase 23)

Traducir `PLAN.md`, el `CHANGELOG.md`, las ADR 0001–0022 o el código fuente de Puerto; renombrar
subcomandos o flags.

---

## Fase 24 — Casos de uso de escritura sin fontanería (ADR-0026)

**Estado:** hecha (2026-11-18), sin publicar. Decidido por Sergio el 2026-11-18, tras comparar eShop
(MediatR + EF Core), Wolverine y `cqrs-es`: sin bus ni middleware. La entidad emite sus eventos,
la factoría de unidades de trabajo los guarda en una llamada y `tracing::instrument` hace los logs.
Un `actualizar_<e>` con eventos pasa de ~25 líneas a 5:

```rust
#[tracing::instrument(name = "actualizar_producto", skip_all, fields(id = %params.id), err(level = "warn"))]
async fn ejecutar(&self, params: ParamsActualizarProducto) -> Result<Producto, ErrorProducto> {
    let mut entidad = self.repositorio.buscar_por_id(params.id).await?.ok_or(ErrorProducto::NoEncontrado)?;
    let evento = entidad.actualizar(PropsProducto { nombre: params.nombre })?;
    self.uow_factory.guardar(&entidad, evento).await?;
    Ok(entidad)
}
```

Prototipo (toolchain 1.95.0): `#[instrument]` funciona sobre un método de `#[async_trait]` (el
span lleva el nombre y el `id`; `err` registra el código en `warn`); `entidad.actualizar(p)?;` con
`#[must_use]` en el evento da `unused_must_use`; un método por defecto de un trait
`#[async_trait]` se llama sobre un `Arc<dyn …>`.

### 24.1 — Los logs, con `#[tracing::instrument]` ✅

- Todo `ejecutar` generado lleva
  `#[tracing::instrument(name = "<caso>", skip_all, err(level = "warn"))]`, con
  `fields(id = %params.id)` cuando los params tienen `id` (`obtener`, `actualizar`, `borrar`). Son
  los CRUD (con y sin eventos), el esqueleto de `generar caso-de-uso`, el demo `obtener_saludo` y
  los de auth local (`registrar_usuario`, `login`, `logout`).
- Fuera: las líneas `<caso>: inicio`, `fin`, `rechazado` y `fallo del repositorio`, los cierres
  `fallido`, los `inspect_err` y los `ok_or_else` que solo registraban (`.ok_or(Error<E>::NoEncontrado)?`).
- Por qué basta: un fallo de infraestructura ya lo registra su adaptador en `error`, con la causa
  del driver (`repository_pg_crud`, `unit_of_work_pg`, `TransaccionPostgres`), y ahora dentro del
  span del caso de uso; el `Err` que devuelve `ejecutar` se registra una vez en `warn` con su
  código; poem registra cada respuesta con su estado y su duración. Un caso de uso que acaba bien
  no escribe línea propia.
- `skip_all` mantiene la regla de no registrar los datos de la petición (el demo registraba
  `nombre`).
- Snippets (`app-use-case`, `uow-write`, `app-use-case-uow`), el `AGENTS.md` raíz, el de
  `contextos/` y `.claude/rules/architecture.md` dicen lo mismo.
- Tests: el `crear_<e>` generado lleva el `instrument` con su nombre; ningún `.rs` del escenario
  de `--db --eventos db` contiene `: inicio"` ni `: fin"`; los que comparaban con `inicio` lo hacen
  con el atributo.

### 24.2 — `guardar` en la factoría de unidades de trabajo (proyectos con eventos) ✅

- `UnitOfWorkFactory<E>` gana un método por defecto:
  `async fn guardar(&self, entidad: &<E>, evento: Evento<E>) -> Result<(), ErrorRepositorio>`
  — `begin`, `guardar`, `registrar`, `commit`. `begin`/`commit` siguen para un caso de uso propio
  que escribe más de una vez.
- `crear`, `actualizar` y `borrar` lo usan. `UnitOfWorkFactoryGrabadora` no cambia: el método pasa
  por sus `begin`/`guardar`/`registrar`/`commit`, así que los tests de los casos de uso siguen
  viendo `grabado()` igual.
- Tests: `unit_of_work.rs` declara `guardar`; los tres casos de uso CRUD de escritura lo llaman y
  no contienen `begin()`; el compile matrix ejecuta sus tests contra la grabadora.

### 24.3 — La entidad emite sus eventos ✅

- Proyectos con eventos, entidades CRUD: los métodos de dominio devuelven el evento que provocan.
  - `Producto::crear(props) -> Result<(Producto, EventoProducto), ErrorProducto>`: `new` + `Creado`.
    `new` se queda (la madre y los tests construyen sin emitir nada; `from_repositorio` tampoco).
  - `Producto::actualizar(&mut self, props) -> Result<EventoProducto, ErrorProducto>`.
  - `Producto::borrar(&mut self) -> EventoProducto`.
- `Evento<E>` lleva `#[must_use]`: un evento que nadie guarda es un aviso, y el `make lint` del
  proyecto (`-D warnings`) lo rechaza.
- Todas las entidades CRUD: el borrado lógico (`borrado`, `borrado_en`, `actualizado_en`) pasa del
  caso de uso `borrar_<e>` a `Producto::borrar(&mut self)` (sin eventos, no devuelve nada).
- Un evento propio (`generar evento`) lo emite un método de la entidad que escribe el usuario:
  `pub fn publicar(&mut self) -> EventoProducto`. El mensaje de `generar evento` y la sección de
  eventos del `AGENTS.md` raíz lo dicen así.
- Tests (del proyecto generado, en `modelo.rs`): `crear` emite `Creado` con el id de la entidad,
  `actualizar` emite `Actualizado`, `borrar` marca la entidad y emite `Borrado`; sin eventos,
  `borrar` la marca. Tests de Puerto: el `modelo.rs` de un proyecto con eventos tiene `crear` y
  `borrar` con sus firmas, `eventos.rs` tiene `#[must_use`, `borrar_<e>.rs` ya no contiene
  `borrado = true`.

### Fuera de alcance (Fase 24)

Un bus de comandos o middleware (ADR-0026); varios eventos por llamada a `guardar` (se usa
`begin`/`commit`); eventos que se despachan en el mismo proceso antes del commit (los de eShop);
event sourcing; las proyecciones (`generar proyeccion`) y las sagas, cada una en su fase.

---

## Fase 25 — La marca y las pantallas base del frontend (ADR-0027)

**Estado:** hecha (2026-11-18), sin publicar. Decidido por Sergio el 2026-11-18: el valor de `web/`
no es solo el CRUD; un proyecto nuevo debe verse como un producto (un login, un panel, un perfil) y
llevar su marca en un solo sitio. La marca es del producto y la pone quien lo desarrolla, en sus
ficheros; los ajustes en ejecución (un admin que cambia el logo, una marca por cliente) quedan
fuera: piden subir ficheros y separar datos por cliente, que Puerto no tiene. Un solo diseño: los
temas de daisyUI ya dan la variedad. Prototipado en dos proyectos desechables (sin auth y con
`--auth local`), con `bun run typecheck`, `lint`, `lint:arch`, `bun test` y `build` en verde y
revisado en el navegador.

### 25.1 — La marca, el tema y el logo (todo proyecto con web) ✅

Ficheros nuevos de la plantilla, escritos una vez (del usuario):

- `web/src/marca/marca.ts`: `export const marca = { nombre, eslogan, logo }`. `nombre` es el del
  proyecto (`{{project-name}}`: el fichero entra en el `include` de `cargo-generate.toml`), el
  eslogan una frase neutra («Todo lo que gestionas, en un solo sitio.») y `logo` `"/logo.svg"`.
  `main.tsx` pone `document.title = marca.nombre`.
- `web/src/marca/tema.css`: `@plugin "daisyui";` y dos `@plugin "daisyui/theme"` que sobrescriben
  los temas `light` (`default`) y `dark` (`prefersdark`) con los colores de la marca (primario,
  acento) y los radios; lo que no se sobrescribe sale del tema de daisyUI. `index.css` pasa a
  `@import "tailwindcss"; @import "./marca/tema.css";`. (Un `@import` tras el `@plugin` lo rechaza
  Biome, y antes del `@plugin` los temas de daisyUI lo pisan: por eso el plugin vive en `tema.css`.)
- `web/public/logo.svg`: un logo de ejemplo propio (con `<title>`: Biome lo exige). `index.html`
  lo usa de icono (`<link rel="icon" type="image/svg+xml" href="/logo.svg" />`).

### 25.2 — El marco lateral y el panel (todo proyecto con web) ✅

- `compartido/ui/marco.tsx`: `Marco({ menu, children })` (sin `titulo`: lo da la marca). Un
  `drawer lg:drawer-open` de daisyUI: en el lateral el logo y el nombre (enlazan a `/`) y el menú
  (`Panel` y una entrada por sección, la actual con `menu-active` y `aria-current="page"`); en una
  pantalla estrecha, una barra con el botón «Abrir el menú», y el lateral se cierra al elegir una
  entrada. Con auth, la barra se ve siempre y lleva `MenuUsuario` a la derecha.
- `EntradaMenu` gana `total: (dependencias: Dependencias) => Promise<number>`: lo que enseña el
  panel. `generado/rutas.tsx` escribe cada entrada expandida (Biome conserva un objeto expandido):

  ```ts
  export const entradasMenu: EntradaMenu[] = [
    {
      etiqueta: "Productos",
      href: "/productos",
      total: ({ api }) => contarTotal(api.GET("/productos", PAGINA_DE_UNO)),
    },
  ];
  ```

  con la línea de `total` partida tras `=>` cuando no cabe en 100 columnas.
- `api/http.ts` (plantilla): `PAGINA_DE_UNO` (`{ params: { query: { limite: 1 } } }`) y
  `contarTotal(llamada)`, que desenvuelve la página y responde su `total`. Sin cambios en el backend:
  la lista ya responde `total`.
- `paginas/panel.tsx` (`PaginaPanel`, sustituye a `paginas/inicio.tsx` / `PaginaInicio`): el título
  «Panel», el eslogan y una tarjeta (`stats` de daisyUI) por sección, que enlaza su lista y muestra
  su total (un spinner mientras carga, «—» si falla); sin secciones, el `SinElementos` de siempre.
  Mantiene el enlace a la Swagger UI.
- Con auth, `generado/rutas.tsx` envuelve el panel en `<RequiereAuth>` cuando alguna de las listas
  que resume la pide: su `401` mandaría a iniciar sesión de todos modos.
- Tests (de la plantilla): el panel muestra el total y enlaza la lista; «—» cuando no se puede
  contar; el texto de `puerto generar scaffold` sin secciones. Tests de Puerto: `marca.ts`, `tema.css`
  y `logo.svg` existen y `marca.ts` lleva el nombre del proyecto; `inicio.tsx` ya no existe;
  `rutas.tsx` importa `PaginaPanel` y da a cada entrada su `total` con la ruta de su lista; el panel
  va en `RequiereAuth` solo si una lista está protegida; la copia de `generado/rutas.tsx` de la
  plantilla sigue siendo la del generador; snapshots.

### 25.3 — El acceso, el menú de usuario y el perfil (proyectos con auth y web) ✅

- `compartido/ui/marco-acceso.tsx` (`MarcoAcceso`): sin el menú de la app; en pantallas anchas, la
  marca y el eslogan sobre el color primario a un lado y el formulario en una tarjeta al otro; en
  estrechas, la tarjeta con el logo encima.
- `main.tsx` (auth) monta un `Switch`: `/login` y `/registro` (local) o `/auth/callback` (OIDC) en
  `MarcoAcceso`, y todo lo demás en `Marco` con `RutasApp`. `generado/rutas.tsx` deja de tener esas
  rutas. `login.tsx` y `registro.tsx` pierden su ancho propio (lo da la tarjeta) y el botón ocupa
  la tarjeta entera.
- `compartido/ui/avatar.tsx`: `iniciales(usuario)` (la primera letra de las dos primeras palabras
  del nombre; si no hay, la del email; si tampoco, «?») y `Avatar({ usuario, className })`, un
  círculo con ellas (sin los `div` del `avatar` de daisyUI: va dentro de un `<button>`).
- `MenuUsuario`: un `dropdown` de daisyUI con el avatar y el nombre que abre «Perfil» (`/perfil`) y
  «Cerrar sesión»; sin sesión, el botón «Iniciar sesión».
- `paginas/perfil.tsx` (`PaginaPerfil`), en `/perfil` con `<RequiereAuth>` (en
  `generado/rutas.tsx`): solo lectura, de `useAuth().usuario` (`GET /me`, sin llamadas nuevas): el
  avatar, el nombre, el email, los roles (`badge`, o «Sin roles») y «Cerrar sesión».
- Tests (de la plantilla): `iniciales` con nombre, solo con email y sin ninguno; el menú enlaza el
  perfil y muestra las iniciales; el perfil muestra nombre, email y roles, «Sin roles» y cierra la
  sesión. Tests de Puerto: los ficheros de auth nuevos existen (y los de OIDC/local en su modo);
  `main.tsx` monta `MarcoAcceso`; `rutas.tsx` lleva `/perfil` y no `/login`; snapshots; el compile
  matrix en todos los escenarios con web.

### Fuera de alcance (Fase 25)

Ajustes de marca en ejecución y una marca por cliente; editar el perfil o cambiar la contraseña
(casos de uso nuevos en `usuario`); un selector de tema claro/oscuro (se usa el del sistema);
gráficas en el panel (pedirían endpoints de agregación); varias plantillas a elegir; la etiqueta de
una referencia en las listas (hoy muestran su id; el detalle ya la muestra).

## Fase 26 — Los bloques web: un escaparate de pantallas, secciones y temas (ADR-0028)

**Estado:** hecha y publicada en la 0.27.0 (2026-11-19). Decidido por Sergio el 2026-11-19: además de la marca, un
escaparate al estilo de shadcnblocks en la web de Puerto, del que cada proyecto elige lo que quiere.
Tres clases de bloques en la primera tanda: pantallas de la app, secciones de marketing para una
portada pública y temas. Se instalan con la CLI (`puerto generar web-bloque`), no con un registro de
shadcn ni copiando y pegando: la CLI sabe si el proyecto tiene auth o portada, y los bloques viajan
con su versión. La portada se pregunta en `puerto nuevo` (si es un SaaS con portada pública, y en qué
ruta va la app; por defecto `/panel`), con una bienvenida básica en `/`. Sustituye al «un solo
diseño» de la ADR-0027.

Un **bloque** es una variante de un **hueco**: un fichero con un export y unas props fijos
(`paginas/panel.tsx` → `PaginaPanel({ entradas })`). Todas las variantes de un hueco cumplen su
contrato y los textos que buscan los tests de la plantilla, así que instalar una no toca lo generado
ni los tests. La primera variante de cada hueco es la que escribe `puerto nuevo`, y su fuente es el
fichero de la plantilla: no hay copia que se desfase.

### 26.1 — `puerto generar web-bloque` y las pantallas de la app ✅

- `puerto generar web-bloque [<hueco>/<variante>] [--forzar]`:
  - Sin argumento: el catálogo, una línea por bloque con su descripción; `(auth)` o `(portada)`
    cuando lo piden. Funciona fuera de un proyecto.
  - Con uno: pide un proyecto con `[proyecto] web = true`. Rechaza un bloque desconocido (y lista
    las variantes del hueco, o los huecos), uno de auth en un proyecto sin auth y uno de la portada
    en un proyecto sin portada.
  - Escribe sus ficheros (rutas de `generators/layout.rs`). Uno que existe con otro contenido está
    protegido: pregunta en una terminal y, si no, se niega, salvo con `--forzar` (la misma guarda
    que `scaffold`). Uno con el mismo contenido no se toca. Lista todos los ficheros del bloque:
    `✓` los que escribió, `=` los que ya tenían su contenido (lo lee `landing/scripts/bloques.mjs`).
- Huecos y variantes:
  - `acceso` (auth) → `compartido/ui/marco-acceso.tsx`: `dividido` (el de hoy), `centrado` (la
    tarjeta en el centro, el logo y el nombre encima, el eslogan debajo).
  - `marco` → `compartido/ui/marco.tsx`: `lateral` (el de hoy), `superior` (una barra con la marca y
    el menú en horizontal; en una pantalla estrecha, un desplegable). Con auth, con `MenuUsuario`.
  - `panel` → `paginas/panel.tsx`: `tarjetas` (el de hoy), `resumen` (una banda con el título y el
    eslogan sobre el color primario y los totales en una fila de `stats`).
  - `perfil` (auth) → `paginas/perfil.tsx`: `tarjeta` (el de hoy), `banda` (una banda de color
    sobre la tarjeta, con el avatar montado encima).
- Tests: el catálogo; un bloque desconocido; uno de auth sin auth; sin web; la variante por defecto
  en un proyecto nuevo no cambia nada; otra variante se niega sin `--forzar` (sin terminal) y con él
  escribe solo el fichero de su hueco; el `marco` lleva `MenuUsuario` solo con auth.
- Compile matrix: `web_blocks` (`--auth oidc --portada`, sin base de datos: corre en `make
  test/full`) con todas las variantes que no son la de por defecto, `web_blocks_plain` (sin auth,
  la app en `/app`) y `web_blocks_local` (`--db --auth local --portada`, en `make test/db`: el login
  y el registro junto a la portada). Con sus snapshots.

### 26.2 — Los temas ✅

- `tema` → `marca/tema.css`: `puerto` (el de hoy), `bosque`, `ciruela`, `coral`, `pizarra`,
  `miel`. Cada uno es `@plugin "daisyui";` y los temas `light` (`default`) y `dark` (`prefersdark`),
  solo con variables (colores, radios).
- Tests: cada tema lleva el plugin, un `light` por defecto y un `dark` del sistema; `tema/puerto` es
  el `tema.css` de la plantilla.

### 26.3 — La portada (proyectos con web) ✅

- `puerto nuevo`, con web: «¿Es un SaaS con portada pública?» (no por defecto) y, si lo es, «¿En qué
  ruta va la app?» (`/panel` por defecto). `--portada`, `--sin-portada`, `--ruta-app <ruta>`
  (implica la portada). Sin terminal ni flags, sin portada: como hoy.
- `puerto.toml`: `[proyecto] portada = true`, `ruta_app = "/panel"`. `puerto validar`: la portada
  pide web; `ruta_app` pide la portada y es `/` seguido de segmentos `[a-z0-9-]+` (no `/` a secas);
  `web/src/paginas/portada.tsx` existe.
- `generado/rutas.tsx` exporta `rutaApp` (`"/"` sin portada). `main.tsx` con portada: un `Switch`
  con `/` → `PaginaPortada`, las páginas de acceso (auth), `<Route path={rutaApp} nest>` → `Marco` con
  `RutasApp` y, al final, `PaginaNoEncontrada`. Dentro de la app, wouter resuelve las rutas respecto
  a `rutaApp`: los enlaces de las pantallas no cambian. Sin portada, `main.tsx` es el de hoy.
- El login y el registro vuelven a `rutaApp` cuando no hay `?siguiente=`.
- `portada/bienvenida` → `paginas/portada.tsx` (`PaginaPortada`): el logo, el nombre, el eslogan y
  «Entrar» (a `rutaApp`). `paginas/portada.test.tsx`: muestra la marca y «Entrar» lleva a la app.
- Tests de Puerto: los flags y el manifiesto; `rutaApp` en `rutas.tsx`; `main.tsx` con y sin
  portada; `validar`; snapshots.

### 26.4 — Las secciones de marketing (proyectos con portada) ✅

- `portada/producto` → `paginas/portada.tsx` y `web/src/portada/{cabecera,caracteristicas,precios,
  preguntas,llamada,pie}.tsx`: una barra (logo, nombre, «Características», «Precios», «Preguntas
  frecuentes», «Entrar») y las secciones (`SeccionCabecera`, `SeccionCaracteristicas`,
  `SeccionPrecios`, `SeccionPreguntas`, `SeccionLlamada`, `SeccionPie`), cada una su variante por
  defecto. Sigue pasando `portada.test.tsx`.
- Variantes de cada sección: `cabecera/centrada`, `cabecera/dividida` (el texto a un lado y un
  `mockup-browser` con un panel al otro), `caracteristicas/rejilla`, `precios/planes`,
  `preguntas/acordeon` (`details` con `collapse`), `llamada/banda`, `pie/columnas`.
- Los textos son de ejemplo, para cambiarlos en el fichero; usan `marca.nombre` y `marca.eslogan`.

### 26.5 — El escaparate (`landing/`, `/bloques`) ✅

- `make site/bloques` (dentro de `make site/data`) genera con la CLI un proyecto (`--db --auth local
  --portada`, dos entidades), instala cada bloque con `puerto generar web-bloque --forzar` y copia
  cada variante junto a su hueco con un sufijo (`panel--resumen.tsx`: mismo directorio, mismos
  imports relativos). Construye con ellas una app de vista previa (`?bloque=<id>&tema=light|dark`,
  sobre `api-falsa` y la sesión de las pruebas) en `landing/public/bloques/vista/`, y escribe
  `landing/src/data/bloques.json` (id, hueco, descripción, si pide auth o portada, el código de cada
  fichero). Los temas entran en la vista como variables bajo `[data-tema=…][data-theme=…]`, fuera
  de las capas de daisyUI: con `data-theme` puesto, el `light` de serie de daisyUI pisa al de la
  marca (su selector pesa más), así que la vista da siempre un `data-tema`. `vercel.json` deja
  enmarcar `/bloques/vista/` desde la propia web (y no la indexa).
- `/bloques`: los huecos, cada uno con sus variantes (una miniatura en vivo, `loading="lazy"`).
  `/bloques/<hueco>/<variante>`: la vista previa (claro/oscuro, escritorio/móvil), el comando, el
  código de cada fichero y «Para tu agente» (el bloque en markdown, con el comando y su contrato).
- Tests e2e de las dos páginas.

### Fuera de alcance (Fase 26)

Secciones con datos de la API (blog, testimonios); elegir bloques en `puerto nuevo` (`--bloques`);
variantes de las pantallas CRUD de una entidad (lista, detalle, formulario); el SEO de la portada (es
una SPA: si importa, la portada va en una web estática aparte); un registro compatible con shadcn.
Un selector de claro/oscuro tendrá que contar con que el `light` de serie de daisyUI pisa al de la
marca cuando se pone `data-theme="light"` (ver 26.5).

---

## Fase 27 — Lo que encontró Aforo

**Estado:** hecha ✅ (2026-11-20), en la v0.28.0. Decidido por Sergio el 2026-11-19: todo lo que encontró Aforo
(`~/dev/aforo`, venta de entradas para salas pequeñas, hecha con la 0.27.0 para enseñar todo
Puerto: `--db --eventos db --auth local --portada`, cuatro entidades con referencias, eventos y
casos de uso propios, dos consumidores, dos correos y bloques web) entra en Puerto. Los nombres
nuevos (§ Por decidir) se le preguntan a Sergio y van a `docs/glosario.md` **antes** de su pieza.
Un commit por pieza, en este orden. Cada una deja en verde `make test` y `make lint`; `make test/full`
(y `make test/db` si toca `--db`) se pasa por grupos. El grupo A arregla lo que ya se genera; el B
genera lo que en Aforo se escribió a mano.

Lo que Aforo arregló a mano sirve de referencia: los commits de `~/dev/aforo` y sus ficheros
(`docker-compose.yml`, `web/vite.config.ts`, `infraestructura/src/pruebas/siembra.rs` de
`entrada`, `web/src/pruebas/api-falsa.ts`, `web/src/compartido/{formularios,formato}.ts`,
`compartido/ui/dialogo-confirmar.tsx`, `contextos/concierto/contenedores/cartelera.tsx`,
`presentacion/worker/src/consumidores/`, `scripts/demo.sh`).

### Grupo A — Arreglos de lo que ya se genera

### 27.1 — Los puertos, todos en `.env` ✅

- `docker-compose.yml`: Mailpit escribe `"${SMTP_HOST_PORT:-1025}:1025"` y
  `"${MAILPIT_UI_PORT:-8025}:8025"` (hoy van fijos en `generators/mail.rs`). Dos proyectos con
  correo chocaban, y Postgres ya lee `DB_HOST_PORT`. `.env` y `.env.example` ganan las dos
  variables, y `SMTP_URL` usa la misma. `make correo/ui` lee `.env` antes de imprimir la URL.
- `web/vite.config.ts`: el proxy de `/api` lee `SERVICE_PORT` del `.env` raíz
  (`loadEnv(mode, "..", "")`, 8080 si no está). Hoy va fijo a `:8080`, así que cambiar el puerto de
  la API dejaba la web sin API.
- `puerto nuevo` termina avisando de cada puerto ocupado (`DB_HOST_PORT`, `SERVICE_PORT`,
  `WORKER_PORT` con eventos, 5173 con web, los de Mailpit si hay correo) y nombra la variable de
  `.env` que lo cambia. `generar correo` hace lo mismo con los de Mailpit. Solo avisa.
- Tests: el compose y el `.env` de un proyecto con correo (cambia la aserción de
  `src/tests/mail.rs`); `vite.config.ts` lee `SERVICE_PORT`; el aviso, con un `TcpListener` ocupando
  un puerto y otro libre.

### 27.2 — La siembra respeta las reglas de los objetos valor ✅

`siembra.tera` da a cada campo único `Uuid::new_v4().to_string()`: 36 caracteres. En cuanto el objeto
valor tiene una regla de longitud o de formato, fallan todos los tests de Postgres de la entidad (en
Aforo, `CodigoEntrada` de 4 a 16 caracteres). La madre gana `pub fn <campo>_unico() -> <primitivo>`
por cada campo único (es del usuario, como el resto de la madre): por defecto, 12 hexadecimales de un
uuid. `siembra.rs` lo llama. El `AGENTS.md` dice que, si una regla lo rechaza, se cambia en la madre.
Tests: la madre lo trae, la siembra lo usa, y el escenario de Postgres pasa.

### 27.3 — Los tests web sacan los textos de `mensajes.ts` ✅

Los tests del formulario comparan con el texto literal («Estos valores ya están en uso»): cambiar un
mensaje rompía 5 tests en Aforo. Comparan con `aProblema(codigo).texto`. Test: ningún test generado
de formulario escribe un texto de `mensajes.ts`; `bun test` pasa con un mensaje cambiado.

### 27.4 — La API falsa entiende las acciones ✅

`coleccion(ruta, entidad, semilla, acciones = {})`: `POST <ruta>/{id}/<accion>` mezcla en el
elemento los campos de esa acción (`{ cancelar: { estado: "Cancelado" } }`) y responde 200. `fallos`
sigue funcionando con `POST <ruta>`. Lo usa 27.12. Test: una acción cambia el elemento; una acción
desconocida responde 404.

### 27.5 — Las etiquetas, con tildes ✅

`naming::etiqueta(campo)` (hoy «Titulo», «Direccion», «Genero», «Codigo», y «anio» sale tal cual):
palabras separadas, la primera en mayúscula, y un diccionario de las palabras habituales que llevan
tilde (título, dirección, código, género, descripción, teléfono, número, categoría, país, día,
año ← `anio`, línea, último, público, música…). `[[entidad.campos]] etiqueta = "…"` lo sustituye.
Se usa en las vistas, los formularios y sus tests, `mensajes.ts` y las plantillas de correo. El
«`<Etiqueta>`: obligatorio» de `mensajes.ts` concuerda mal («Ciudad: obligatorio»): pasa a una frase
neutra (por decidir). Tests: `naming` (cada palabra del diccionario, una sin tilde, una compuesta,
la de `puerto.toml`), el parser y `validar` de `etiqueta`, snapshots.

### 27.6 — Las fechas, en castellano ✅

`formatearFechaHora` usa `toLocaleString()`, que en un navegador en inglés da
«12/5/2026, 9:00:00 PM». Pasa a
`toLocaleString("es-ES", { dateStyle: "medium", timeStyle: "short" })` («5 dic 2026, 21:00»), en
la zona horaria de quien lee. Test (`formularios.test.ts`): la fecha sale en castellano aunque
`navigator.language` sea `en-US`.

### 27.7 — Las listas muestran la etiqueta de cada referencia ✅

La lista pinta el UUID; el detalle ya pinta la etiqueta (20.6). El contenedor de la lista carga cada
objetivo una vez (`LIMITE_PAGINA_MAXIMO`, como `opcionesReferencia` del formulario) y la vista
pinta `<EnlaceReferencia>` con la etiqueta, o el id si no la encuentra o la carga falla. Tests: la
lista muestra la etiqueta, y el id cuando falla.

### 27.8 — La web respeta los roles de las rutas ✅

- El menú (`entradasMenu`) y el panel solo enseñan una entidad cuyo `listar` tiene rol a quien
  `puede(rol)`. En Aforo, alguien sin el rol veía «Entradas», una lista que le daba 403, y la
  tarjeta del panel salía como «—». `rutas.tsx` ya sabe los roles: genera la condición.
- Al crear, el formulario lleva al detalle solo si `obtener` es público o quien crea `puede` su rol.
  Si no, va a la lista si la puede ver, y si tampoco, a `/` con un aviso de que se guardó. En
  Aforo, quien compraba sin ser admin acababa en `auth.prohibido` con la compra ya guardada.
- Tests: el menú y el panel con y sin el rol; crear sin el rol de `obtener` no termina en un 403.

### 27.9 — Los enums se leen como texto ✅

- Una variante se muestra con su texto en la lista, el detalle y el `<select>` («AlaVenta» →
  «A la venta»). Por defecto, el nombre partido en palabras; `[[entidad.campos]]` puede darle el
  suyo (clave por decidir: `{ AlaVenta = "A la venta" }`). El `value` del `<select>` sigue siendo la
  variante.
- El formulario de crear trae elegida la primera variante de un enum obligatorio: hoy pide
  «Elige una opción».
- Tests: el texto partido y el de `puerto.toml`; la lista, el detalle y el select; el valor por
  defecto.

### 27.10 — Un conflicto de quien llama no es un error del servidor ✅

`unit_of_work_pg.tera`, `repository_pg_crud.tera` y `user_repository_pg.tera` registran como
`ERROR` («guardar falló») un `Duplicado` o una `ReferenciaInexistente`, que acaban en 409 o 422:
harían saltar las alertas en producción. Estos van con `warn!`; el resto (`NoDisponible`,
`DatosInvalidos`) sigue con `error!`. Tests: la plantilla registra cada variante con su nivel;
snapshots.

### 27.11 — El duplicado dice qué choca ✅

`mensajes.ts` responde lo mismo a todos los `<e>.duplicado`. Con un campo único, el mensaje lo nombra
y va bajo su input («Nombre: ya está en uso»). Con `unicos`, nombra la combinación («Sala y fecha:
ya están en uso»), en la alerta. Sin ninguno, el de hoy. Tests: los tres casos.

### Grupo B — Lo que Aforo escribió a mano

### 27.12 — Una transición de estado, de punta a punta ✅

Aforo escribió a mano tres casos de uso casi iguales (`cancelar_concierto`, `agotar_concierto`,
`anular_entrada`: buscar por id → método de la entidad → `uow_factory.guardar(&entidad, evento)`),
dos rutas con su enum de respuesta y cinco tests cada una, y dos botones web con diálogo y tres
tests. El comando (nombre por decidir; p. ej. `puerto generar transicion Concierto cancelar
[--evento concierto_cancelado] [--rol admin] [--interno]`) escribe:

- **Dominio:** `contextos/<c>/dominio/src/<verbo>.rs` con
  `impl <E> { pub fn <verbo>(&mut self) -> Result<Evento<E>, Error<E>> }`, un `impl` aparte para no
  parchear `modelo.rs`. Pone `actualizado_en`, emite el evento (el propio, declarado como en
  `generar evento`, o `Actualizado`) y deja la regla al usuario: un comentario donde va la guarda,
  que rechaza con `Validacion("<código por decidir>")`, y un test `#[ignore = "escribe la regla"]`
  del rechazo. Sin eventos, devuelve `()`.
- **Aplicación:** el caso de uso entero con sus tests (lo hace, no existe, la regla lo rechaza sin
  registrar nada).
- **REST** (salvo `--interno`): `POST /<plural>/{id}/<verbo>`, su `Respuesta…` con `from_status`, y
  un test por estado (200, 404, 422 y, con auth, 401 y 403 con `--rol`).
- **Web** (salvo `--interno`): el botón en el contenedor del detalle (oculto sin `puede(rol)`), un
  `DialogoConfirmar` (gana `textoCancelar`: «Cancelar / Cancelar concierto» confundía), la recarga,
  el mensaje del código en `mensajes.ts`, la acción en `pruebas/<e>.ts` (27.4) y tres tests (lo
  hace, explica el rechazo y no lo ofrece sin el rol).
- `puerto.toml` lo guarda (forma por decidir) para que `bootstrap` y `validar` lo conozcan.
- Tests: cada fichero; el compile matrix con una transición en un escenario con eventos y auth y en
  otro sin ninguno de los dos.

**Decidido (2026-11-19, con Sergio).** `puerto generar transicion <Entidad> <verbo> [--evento
<tipo>] [--rol <rol>[,…]]`, solo en una entidad CRUD. `--interno` pasa a 27.13, que lo da a la vez a
`caso-de-uso` y a `transicion`. Ningún fichero del usuario se parchea por dentro: cada capa gana
un fichero suyo, y el que ya existía solo gana una línea.

- **`puerto.toml`:** `[[entidad]] transiciones = ["cancelar"]` (los verbos). El caso de uso
  `cancelar_concierto` también entra en `casos_de_uso` (así lo construye `cableado`), el evento en
  `eventos` (si no estaba) y los roles en `roles`. `--evento` necesita un proyecto con eventos
  y `--rol` uno con auth.
- **Dominio:** `dominio/src/<verbo>.rs` (`pub mod <verbo>;`), como arriba; el código es
  `<entidad>.validacion.no_se_puede_<verbo>`. Con eventos devuelve el evento: el de `--evento` o
  `Actualizado`.
- **Aplicación:** `aplicacion/src/<verbo>_<entidad>.rs`. `Params<Caso> { actor (con auth), id }`:
  busca la entidad, llama al método y guarda (`uow_factory.guardar(&entidad, evento)` con eventos,
  `repositorio.guardar` sin ellos). Tests: lo hace (con el evento), no existe, y la regla lo rechaza
  sin guardar nada (`#[ignore = "escribe la regla"]`).
- **REST:** `rest/src/<caso>.rs` con su propio `Api<Caso>` (`ApiCancelarConcierto { pub
  cancelar_concierto }`), su `Respuesta<Caso>` (las variantes de `RespuestaActualizar…`) y sus
  tests (200, 404, 422 y, con auth, 401 y 403 por rol). Tiene su propio `ApiTags` con la etiqueta
  de la entidad, que poem-openapi fusiona por nombre. `rutas.rs` y `respuestas.rs` no se tocan, y
  `Api<Entidad>` no gana el campo. `bootstrap.rs` monta `(api_<c>, api_<caso>, …)` como un solo
  elemento de la tupla de `servicio_openapi`, también en el test que exporta la spec. La deriva de
  auth de `validar` mira el handler en este fichero.
- **Web** (si la entidad tiene pantallas): `contenedores/<caso-kebab>.tsx` exporta
  `Boton<Caso>({ id, alTerminar })`: el botón «Cancelar concierto» (oculto sin `puede(rol)`, o sin
  sesión en una ruta protegida), un `DialogoConfirmar` («¿Cancelar concierto?», «Volver» /
  «Cancelar concierto»). Si se rechaza, el diálogo se queda abierto y enseña el texto de
  `aProblema(código)`; si sale bien, se cierra y llama a `alTerminar`. `DialogoConfirmar` gana
  `textoCancelar` y `children`, que se pintan entre el mensaje y los botones. El detalle gana
  `<Boton<Caso> id={id} alTerminar={<ident>.recargar} />` como primer hijo de
  `card-actions` y su import: dos inserciones con ancla, y si no la encuentra se dice qué
  línea añadir. `mensajes.ts` gana «No se puede cancelar». Los tests van en
  `<caso-kebab>.test.tsx` y crean su colección con la acción (`coleccion(ruta, entidad, [sembrado],
  { cancelar: {} })`): `pruebas/<e>.ts` no cambia. Son tres: lo hace, explica el rechazo y, con rol,
  no lo ofrece sin él. La plantilla del detalle, `mensajes.ts` y el slice pintan las transiciones del
  manifiesto, así que `generar web --forzar` y `scaffold --forzar` las conservan.
- **`validar`:** cada verbo va en snake_case, una vez, no es un verbo CRUD, ni `validar`/`new`, ni
  un módulo del dominio (`modelo`, `errores`, `repositorio`, `valores`, `eventos`, `unit_of_work`,
  `pruebas`), ni una palabra clave. Su caso de uso está en `casos_de_uso`, y su fichero de dominio
  y el de REST, en disco.
- **Tests (`src/tests/transitions.rs`):** el fichero de cada capa con y sin eventos/auth; los
  `lib.rs`; el manifiesto; `bootstrap.rs`; `rutas.rs` sin el campo; la web (el contenedor, su
  test, la línea del detalle, `mensajes.ts`, el detalle de un `generar web --forzar`); cada
  rechazo del comando; `validar`; la deriva de auth; `scaffold --forzar` conserva la transición. El
  compile matrix: `cancelar` (`--evento producto_cancelado --rol admin`) en `auth_oidc_events`, y
  `archivar` en `custom_use_case`.

### 27.13 — Casos de uso internos ✅

`generar caso-de-uso … --interno`: sin `actor`, sin campo en `Api<Entidad>` y sin ruta (hoy lleva
`actor` y un campo con `#[allow(dead_code)]`, aunque solo lo llame el worker). `cableado` lo
construye igual. Queda en `[[entidad]]` (clave por decidir). Tests: los params, `rutas.rs` sin el
campo, `cableado`, `validar`.

**Decidido (2026-11-19):** `[[entidad]] internos = ["agotar_concierto"]`, los casos de uso que no
tienen ruta. `generar caso-de-uso <Entidad> <accion> --interno` y `generar transicion <Entidad>
<verbo> --interno` (de 27.12): los `Params` sin `actor` (también en un proyecto con auth); ningún
campo en `Api<Entidad>` (ni con `patch_routes`, ni con `scaffold --forzar`), y ni `Api<Caso>` ni
botón para una transición. `cableado` los construye igual. `--interno` no se combina con
`--rol`. `validar`: cada interno es un caso de uso de la entidad que no es CRUD, ni `publicos`
ni `roles`, y la deriva de auth no busca su handler. Tests: los params, `rutas.rs` sin el campo,
`bootstrap.rs` sin él, `cableado` con él, `validar`, `scaffold --forzar`, y la transición sin ruta
ni botón. Compile matrix: un caso de uso interno en `auth_oidc` y una transición interna
(`agotar`) en `auth_oidc_events`.

### 27.14 — Lo que necesita un consumidor ✅

- `puerto-nucleo`: `Principal::sistema(nombre)` (id nil, sujeto `sistema:<nombre>`) para que el worker
  llame a casos de uso protegidos. Aforo se lo inventó con `Principal::new(Uuid::nil(), …)`.
- `puerto-nucleo`: un helper que recorre todas las páginas de un `listar` (Aforo escribió el bucle).
- `generar consumidor … --usa concierto,entrada`: añade al `Cargo.toml` del worker `cableado`, cada
  `aplicacion_<c>` (y en dev, con `pruebas`) y lo que haga falta. `construir` sale de
  `cableado::<c>::construir(pool)`.
- Un sitio para el código que comparten varios consumidores (hoy acaba dentro de uno; por decidir:
  `consumidores/comun.rs`, que `validar` no confunda con un consumidor).
- Tests: el runtime (`sistema`, el helper con 0, 1 y varias páginas); el `Cargo.toml` y el fichero
  del consumidor con `--usa`.

**Decidido (2026-11-19, con Sergio).**

- `Principal::sistema(nombre)`: `id_usuario` nil, `sujeto` `sistema:<nombre>`, sin roles (los
  roles los comprueba la ruta, y el worker no pasa por ninguna).
- `puerto_nucleo::todas_las_paginas(leer)`: `leer` es un `FnMut(PeticionPagina) -> impl
  Future<Output = Result<Pagina<T>, E>>` (`|pagina| self.listar.ejecutar(…)`); pide páginas de
  `LIMITE_PAGINA_MAXIMO` hasta que una viene corta o se llega a `total`, y devuelve todos los
  elementos. No un cierre `async`: rustc aún no prueba `Send` su futuro dentro de un método
  `async_trait` como `ManejadorEvento::manejar` (lifetimes de rango superior); este sí lo es.
- `--usa` nombra **casos de uso**, no contextos: `--usa obtener_concierto,listar_entradas`. Cada uno
  es un campo `Arc<dyn …>` del consumidor; `construir(pool)` los saca de
  `cableado::<c>::construir(pool)` (sin `pool` para una entidad en memoria), y los tests generados
  le dan un doble a cada uno. El `Cargo.toml` del worker gana `cableado` y cada `aplicacion_<c>`
  (en dev, con `pruebas`). Rechaza un caso de uso que no declara ninguna entidad; los internos
  (27.13) valen, son justo para esto. No se guarda en `puerto.toml`: el consumidor
  es del usuario desde que se escribe, y las dependencias no se quitan nunca. Un proyecto con auth
  dice en el comentario de `construir` que el `actor` es `Principal::sistema("<consumidor>")`.
- `consumidores/comun.rs`: lo escribe `puerto nuevo --eventos` (y `generar consumidor` si falta),
  con su `pub mod comun;`. Ningún consumidor puede llamarse `comun`, y `validar` no lo toma por uno.

### 27.15 — Un ejemplo por objeto valor compartido ✅

Añadir una regla de formato al `Email` rompió las madres de dos entidades, que usaban `"example"`.
`[[objeto_valor]] ejemplo = "ana@ejemplo.es"` (`generar objeto-valor Email String --ejemplo …`) da
el valor a todas las madres, a los tests de rutas, a la siembra y a las madres de la web. Tests: el
parser, `validar`, y una madre y una siembra con el ejemplo.

**Decidido (2026-11-19):** `[[objeto_valor]] ejemplo` y `--ejemplo`. Solo en los tipos `String`
(no vacío), `i64`, `f64` y `bool`, y tiene que leerse como su tipo; lo comprueban `generar
objeto-valor` y `validar`. Un campo cuyo `objeto_valor` es ese compartido lo lleva (no se escribe en
el campo: `puerto_toml::read` y `apply_shared_vo_inference` se lo dan) a la madre (`Email::new(
"ana@ejemplo.es".to_string())`), a los cuerpos de los tests de rutas y de los casos de uso, a la
siembra de un campo no único (uno único sigue en `<campo>_unico()` de la madre, 27.2) y a la madre de
la web. Un `f64` sin punto se escribe con `.0`. Tests: el manifiesto, cada rechazo, `validar`, y la
madre, una ruta, la siembra y la web de una entidad con el ejemplo.

### 27.16 — Clases de objeto valor con regla: email y dinero ✅

- `email`: la forma `usuario@dominio.tld` sin espacios (la regla de Aforo) y un ejemplo por defecto.
- `dinero`: un `i64` en céntimos, `>= 0`. La web lo enseña con `euros()` (`compartido/formato.ts`,
  que Aforo escribió a mano). Por decidir cómo se escribe en el formulario (euros con coma o céntimos).
- Sintaxis por decidir (`clase_objeto_valor = "email"`; en la CLI, `email:Email:email`).
- Tests: cada regla, la madre, la web y `validar`.

**Decidido (2026-11-19, con Sergio).** La clase va donde va `enum`, y el tipo es implícito.

- **CLI y manifiesto:** `contacto:Email:email` (`String`, `clase_objeto_valor = "email"`, admite
  `!`) y `precio:Precio:dinero` (`i64`, `"dinero"`). Compartidos: `puerto generar objeto-valor Email
  email` → `[[objeto_valor]] tipo = "String"`, `clase = "email"`; `Precio dinero` → `tipo = "i64"`.
  Un campo de un compartido con clase la recibe al leerse, como el `ejemplo` (27.15).
- **Dominio:** `Email::new` recorta y exige `usuario@dominio.tld` sin espacios (una `@`, usuario
  no vacío, un dominio con punto y sin partes vacías); `Precio::new` exige `>= 0` (céntimos de
  euro). El error es el `<Vo>Invalido` de siempre (422), o `Error<Vo>::Invalido` en un compartido.
  `valores.rs` (y `nucleo/src/valores.rs`) gana un `mod tests` con las reglas de cada uno.
- **Ejemplo:** sin `ejemplo`, un `email` usa `ana@ejemplo.es`; el `<campo>_unico()` de uno único
  da `<12 hexadecimales>@ejemplo.es`. El `42` de `dinero` ya es válido.
- **Web:** `email` es un `<input type="email">`; `dinero`, un texto en euros con coma: `aImporte` /
  `deImporte` en el formulario, `euros()` en las vistas y la madre en `1250`. Los tres en
  `compartido/formularios.ts`, con sus tests.
- **`validar`:** `clase_objeto_valor` es `enum`, `email` o `dinero`; `email` va con `tipo =
  "String"` y `dinero` con `"i64"`, también en `[[objeto_valor]] clase`.
- **Tests:** el parser, `validar`, el objeto valor de cada clase (local y compartido), la madre,
  `_unico()` y la web. Compile matrix: los dos en `vo_kitchen_sink`, un compartido `dinero` en
  `shared_vo` y un `email` único en `postgres_every_type`.

### 27.17 — Campos que pone el servidor ✅

En Aforo, el comprador elegía el `estado` y se inventaba el `codigo`.

- `por_defecto = "<valor>"` en `[[entidad.campos]]`: el campo no va en la petición, los params ni el
  formulario de crear, y `crear` lo pone. Se puede cambiar al actualizar.
- `generado = true` en un `String` único (o su objeto valor): `crear` lo pide a una función del
  dominio que es del usuario (`<E>::generar_<campo>()`; por defecto, 8 caracteres `A-Z0-9`). Tampoco
  va en la petición ni en el formulario.
- Sintaxis en la CLI por decidir.
- Tests: el parser, `validar` (`por_defecto` tiene que ser una variante o un literal válido;
  `generado` solo en `String` único), la petición, los params, el formulario, el caso de uso y
  snapshots.

**Decidido (2026-11-19, con Sergio).** `por_defecto` / `generado`, como flags del scaffold:
`--por-defecto estado=Pendiente[,…]` y `--generado codigo[,…]` (se guardan en el campo; un
re-scaffold sin ellos conserva los del bloque, como `--privado`).

- **`por_defecto`:** una variante de un enum, o un literal de un `String` (no vacío), `i64`, `f64` o
  `bool` (también envueltos en su objeto valor). Fuera de `PeticionCrear`, `ParamsCrear` y los
  tests de crear; `crear` lo pone (`EstadoEntrada::Pendiente`). Sigue en actualizar.
- **`generado`:** solo en un `String` único o en su objeto valor (no enum). Fuera de las dos
  peticiones y de los dos `Params`; `crear` lo pide a `<Entidad>::generar_<campo>()` y `actualizar`
  conserva el que tenía. `dominio/src/generados.rs` (`pub mod generados;`, escrito una vez, del
  usuario) trae cada `generar_<campo>`: 8 caracteres `A-Z0-9` de un uuid, con su test.
- **Web:** un `generado` no está en el formulario; un `por_defecto` solo al editar
  (`VistaFormulario` gana `creando`), y `aPeticion` da entonces una `PeticionActualizar`. La madre
  de la web (`peticion`) no los lleva; `aleatorio` sí.
- **`validar`:** lo de arriba, y que un campo no tenga los dos ni sea una referencia.
- **Tests:** el parser de los flags, `validar`, la petición, los params, crear y actualizar, el
  fichero de `generados.rs`, la web; compile matrix con los dos en un escenario con web y otro en
  Postgres.

### 27.18 — El propietario de una fila ✅

La regla «solo lo mío» es el caso típico de auth, y en Aforo faltaba «Mis entradas».
`[[entidad]] propietario = "<campo>"` (un `Uuid` que se rellena con `actor.id_usuario`, sin ir en la
petición):

- `GET /mis-<plural>`: la lista filtrada por quien llama.
- `obtener`, `actualizar` y `borrar` dejan pasar al propietario o a quien tiene el rol de la ruta;
  a cualquier otro, `Prohibido`.
- En la web, «Mis <plural>» en el menú para quien tiene sesión, y crear lleva a su detalle.
- Comprobar antes cómo llega `id_usuario` con OIDC: el aprovisionamiento lo pone; el
  `AutenticadorOidc` solo, no.
- Tests: el caso de uso (propietario, otro, rol), las rutas y la web.

**Decidido (2026-11-20, con Sergio).** `scaffold --propietario <campo>` →
`[[entidad]] propietario = "<campo>"`; el campo lo declara el scaffold (`comprador_id:Uuid`).
Proyectos con auth, y ni crear, ni obtener, ni actualizar, ni borrar son `publicos`. Con OIDC el
`AutenticadorAprovisionador` del proyecto pone `id_usuario` (busca o crea el `Usuario`), así que
vale en los dos modos.

- **(a) Crear y la comprobación.** El campo no va en ninguna petición ni en los `Params` de crear
  y actualizar: `crear` lo pone (`params.actor.id_usuario`) y `actualizar` lo conserva.
  `obtener`, `actualizar` y `borrar` comprueban, tras encontrar la fila, que quien llama es su
  propietario o tiene **todos** los roles de esa ruta; si no, `Prohibido` (403). Sin rol, solo el
  propietario. Esos roles se comprueban en el caso de uso, no en la ruta (sin `#[requiere_rol]`,
  que dejaría fuera al propietario), y la deriva de auth de `validar` lo sabe.
- **(b) `GET /mis_<plural>`.** El caso de uso `listar_mis_<plural>` (`ParamsListarMis… { actor,
  pagina }`) y su ruta en `rutas.rs`, protegida y sin rol. El filtro del repositorio gana el
  propietario (`Filtro<Entidad> { <campo>: Option<Uuid> }`, en memoria y en Postgres).
- **(c) Web.** «Mis <plural>» en el menú para quien tiene sesión (`/mis_<plural>`, la vista de la
  lista sobre `GET /mis_<plural>`); Editar y Borrar se ven para el propietario o con el rol; crear
  lleva siempre al detalle (quien crea es el propietario).
- **Tests:** el caso de uso (propietario, otro, rol), las rutas, el filtro y la web; compile
  matrix en un escenario con auth y web, y en otro de Postgres.

### 27.19 — Una referencia elegida desde la URL ✅

El formulario de crear lee `?<campoCamel>=<id>` y deja elegida esa referencia. Así un «Comprar»
lleva a `…/entradas/nuevo?conciertoId=…`. Test: el select llega con el valor.

### 27.20 — Una lista pública en la portada ✅

Aforo hizo a mano la cartelera: contenedor, vista y tests sobre `GET /conciertos`, que es pública. Un
bloque de la portada (hueco por decidir) instala esa sección para una entidad con `listar` público:
los primeros elementos, la etiqueta de cada referencia (27.7), los textos de los enums (27.9) y el
dinero (27.16). El comando lleva la entidad como argumento. Tests: rechaza una entidad sin `listar`
público; la sección y su test; el escaparate (`landing/`).

**Decidido (2026-11-20, con Sergio):** el hueco `escaparate`, la variante `escaparate/tarjetas`
(`puerto generar web-bloque escaparate/tarjetas <Entidad>`, de la portada de producto): los 6
primeros de la lista pública (`[[entidad]] orden`) en tarjetas — el primer `String` como título,
los demás campos salvo privados, `Uuid` sueltos y referencias opcionales —, y su detalle en la app.
Rechaza una entidad sin pantallas o cuya lista está protegida. Parchea `paginas/portada.tsx` (tras
`<SeccionCabecera />`) y el test de la portada (`{ api: apiFalsa([]) }`).

### 27.21 — Datos de ejemplo ✅

`puerto nuevo` escribe una vez `scripts/sembrar.sh` (del usuario), con los helpers de
`scripts/demo.sh` de Aforo: una petición, crear y devolver el id, iniciar sesión y conceder un rol.
`make sembrar` lo ejecuta con el `.env` cargado. Por decidir si `scaffold` añade un ejemplo por
entidad. Tests: el fichero (ejecutable) y la regla de make.

**Decidido (2026-11-20, con Sergio):** `scripts/sembrar.sh` y `make sembrar`. Lo escribe `puerto
nuevo` una vez, ejecutable, con `peticion` y `crear` (curl + jq) y, según el auth, `sesion` y
`conceder` (local: registro + login, `make auth/conceder`) o `sesion` (OIDC, `make -s
auth/token`), y un ejemplo comentado. `make sembrar` carga el `.env` si lo hay. `scaffold` no lo
toca (sin ejemplo por entidad).

### 27.22 — `make db/reiniciar` sin preguntar ✅

`CONFIRM=DESTRUIR make db/reiniciar` (decidido el 2026-11-19: en inglés, ADR-0024) se salta la pregunta (para scripts y agentes; hoy solo con
`echo DESTRUIR |`). Test: la regla del Makefile.

### Por decidir (antes de su pieza, con Sergio)

- ~~**El género de los eventos CRUD y de los códigos de objeto valor:**~~ decidido el 2026-11-19: se
  queda como está y se documenta en el glosario (§ Fase 27). `entrada_creado` frente a
  `entrada_anulada` (propio), `sala.capacidad_invalido`. Cambiarlo rompe el contrato de los
  snapshots y de los consumidores, así que iría con guía de migración. Si no se cambia, se documenta
  en el glosario.
- **Palabras nuevas:**
  - ~~`etiqueta` de un campo, la clave de los textos de las variantes y la frase neutra de
    «obligatorio»~~: decidido el 2026-11-19, `etiqueta`, `textos` y «`<Etiqueta>`: campo
    obligatorio» (`docs/glosario.md` § Fase 27);
  - ~~el comando y la clave de la transición, y su código de rechazo~~: `transicion`,
    `transiciones`, `no_se_puede_<verbo>` (2026-11-19);
  - ~~`interno`, `Principal::sistema`, el helper de páginas, `--usa` y el módulo compartido del
    worker~~: `--interno` / `internos`, `Principal::sistema`, `todas_las_paginas`, `--usa`,
    `consumidores/comun.rs` (2026-11-19);
  - ~~`ejemplo`, las clases `email` y `dinero`~~: `[[objeto_valor]] ejemplo`, `email:Email:email`,
    `precio:Precio:dinero` (`dinero` se escribe en euros con coma), 2026-11-19;
  - ~~`por_defecto`, `generado`, `propietario` y la ruta `mis-<plural>`~~: `--por-defecto`,
    `--generado`, `--propietario`, `GET /mis_<plural>` (2026-11-20);
  - ~~el hueco de la lista pública y `sembrar`~~: `escaparate/tarjetas <Entidad>`,
    `scripts/sembrar.sh` y `make sembrar` (2026-11-20; `CONFIRM`, 2026-11-19).

  Todo en `docs/glosario.md` § Fase 27.

### Comprobado y descartado

- Un campo `privado` sin sesión: Aforo creyó ver `"contacto": null`. Era `jq`, que pinta `null` para
  una clave ausente: el JSON no la lleva, como dice 20.9.

### Fuera de alcance (Fase 27)

Kafka en Aforo; revisar el tema claro y el móvil; una pantalla de compra con pago; lo propio de Aforo
(la regla del aforo por orden de compra y la compensación son del dominio, no de Puerto).

## Fase 28 — Lo que encontró la Aforo de la 0.28

**Estado:** hecha ✅ (2026-11-26), en la v0.30.0 con la Fase 33. Decidida con Sergio el mismo día
(las opciones de abajo, § Decidido). Aforo rehecha desde cero el 2026-11-20 con el CLI de la 0.28
(`~/dev/aforo`; la de la 0.27 queda en `~/dev/aforo-0.27`): `puerto nuevo --db --eventos db --auth
local --portada --sin-demo`, las cuatro entidades con lo de la Fase 27 (`transicion`, `--interno`,
`--usa`, `--propietario`, `--por-defecto`, `--generado`, `email`, `dinero`, `escaparate/tarjetas`,
`sembrar.sh`). Lo escrito a mano: las reglas (capacidad, aforo, 1–10 entradas, las tres
transiciones), los dos consumidores, las plantillas de los correos, la marca y los textos de la
portada, y un «Comprar». Pasa clippy, 390 tests de Rust, 163 de la web y `make sembrar` de punta a
punta contra la API y el worker. Lo que Puerto no cubrió:

- **El propietario siempre actualiza.** Con `--propietario`, `actualizar` deja pasar al dueño
  aunque la ruta tenga rol: un comprador podía revivir una entrada anulada (`estado`) o pedir más
  de las que cupieron. Aforo cambió la comprobación a mano. Falta poder decir «esto, solo el rol».
- **Las transiciones no saben del propietario.** `anular_entrada` sin `--rol` dejaría a cualquier
  usuario con sesión anular la entrada de otro.
- **Un objeto valor local no tiene `ejemplo`.** La regla `Cantidad` 1–10 rompió la madre (`42`); se
  cambió a mano (27.15 solo cubre los compartidos).
- **`textos` no tiene flag.** Se edita `puerto.toml` y después `generar web <E> --forzar` y
  `web-bloque escaparate/tarjetas <E> --forzar`, que guarda su propia copia. Y `AlaVenta` se lee
  «Ala venta» sin ellos.
- **Ningún enlace a «crear un hijo».** 27.19 lee `?conciertoId=`, pero nada genera el «Comprar» del
  detalle del concierto ni de la tarjeta del escaparate.
- **El botón de una transición sale aunque la regla la rechace** (Cancelar en un concierto ya
  cancelado: el diálogo y luego «No se puede cancelar»).
- **Cada rechazo sale dos veces en el log** (`WARN` de la ruta, «… falló», y el `err` del caso de
  uso de ADR-0026).
- **El `Makefile` dice `:8080` y `:8081`** en la ayuda de `run` y `worker`, aunque los puertos ya
  están en `.env` (27.1).
- **`make sembrar` mezcla la salida de `docker compose`** (el `docker-compose/up` de
  `auth/conceder`) con la de la demo.
- **`portada/producto` pide `--forzar` en un proyecto recién creado**, porque `paginas/portada.tsx`
  ya es la bienvenida.

### Decidido (2026-11-26, con Sergio)

Una pieza y un commit cada una, en este orden.

### 28.1 — Arreglos sin diseño ✅

- **Un rechazo, una línea de log.** Las rutas (`rutas.rs` CRUD, la de una transición, la del
  Saludo) dejan de escribir su `tracing::warn!/error!(codigo, "… falló")`: ya lo registra el
  `err(level = "warn")` del `#[tracing::instrument]` del caso de uso (ADR-0026), y la causa, el
  adaptador. `presentacion/AGENTS.md` deja de enseñarlo.
- **La ayuda del `Makefile`** de `run` y `worker` nombra `SERVICE_PORT` y `WORKER_PORT` (`.env`) en
  vez de `:8080` y `:8081`.
- **`make sembrar` sin la salida de `docker compose`:** el `conceder` de `scripts/sembrar.sh` guarda
  la salida de `make auth/conceder` y solo la enseña (en stderr) si falla.
- **`portada/producto` sobre la bienvenida intacta:** `web-bloque` no protege un fichero cuyo
  contenido es el de otra variante del mismo hueco tal cual la escribe Puerto: no es tuyo. Uno
  cambiado a mano sigue pidiendo `--forzar`.

Escenarios: las rutas generadas no llevan `falló`; la ayuda de `run`/`worker` no lleva puertos;
`conceder` no escribe en stdout ni stderr si va bien; `portada/producto` en un proyecto recién creado
con portada se instala sin `--forzar`, y sobre una bienvenida cambiada se niega.

### 28.2 — El propietario y el rol: `solo_rol`, y las transiciones ✅

- `[[entidad]] solo_rol = ["actualizar_entrada"]`, `scaffold --solo-rol <caso>[,…]`: en una entidad
  con `propietario`, esos casos de uso los alcanza solo quien tiene sus roles; el propietario no
  pasa. La ruta lleva su `#[requiere_rol]` y el caso de uso no compara el propietario. Cada uno
  tiene que ser `obtener`/`actualizar`/`borrar` o una transición no interna, y tener roles en
  `roles`. Un re-scaffold sin `--solo-rol` conserva los del bloque.
- Las transiciones de una entidad con `propietario` (protegidas, no internas) comprueban al
  propietario como `obtener`/`actualizar`/`borrar`: el propietario o quien tiene todos los roles de
  la ruta (sin roles, solo el propietario); los roles los comprueba el caso de uso, no la ruta.
  Tests: el propietario pasa, otro recibe `Prohibido` sin guardar nada, el rol pasa.
  `generar transicion <Entidad> <verbo> --rol <rol> --solo-rol` la añade a `solo_rol`.
- Web: `Boton<Caso>` recibe la entidad (`Boton<Caso>({ <entidad>, alTerminar })`, en el detalle
  `<entidad>={<entidad>.datos}`) en vez del id, y se oculta salvo `propio || puede(…)` en una
  entidad con propietario; con `solo_rol`, `puede(…)`, también en Editar y Borrar.
- `validar`: `solo_rol` solo con `propietario`, con casos de uso que lo comprueban y tienen roles;
  la deriva de `rutas.rs` espera su `#[requiere_rol]`.

Escenarios: `--solo-rol` sin `--propietario`, con un caso sin roles o que no es de los que comprueban
al propietario → error; con él, la ruta lleva `#[requiere_rol]` y el caso de uso no compara al
propietario; una transición de una entidad con propietario lo compara, y con `--solo-rol` no; el
botón recibe la entidad. Compile matrix: el escenario de propietario, con una transición y un
`solo_rol`.

### 28.3 — El ejemplo de un objeto valor local ✅

- `scaffold --ejemplo <campo>=<valor>[,…]` → `[[entidad.campos]] ejemplo`: el valor válido que usan
  los tests de un campo con objeto valor local (como `[[objeto_valor]] ejemplo` en los compartidos,
  27.15): la madre, los cuerpos de los tests, la siembra, la madre de la web. Las mismas reglas: un
  `String` no vacío, un `i64`, un `f64` o un `bool`, leído como su tipo; no en un enum, ni en un
  `Option`/`Vec`, ni en un compartido (`generar objeto-valor … --ejemplo`). Un re-scaffold sin él lo
  conserva.

Escenarios: `cantidad:Cantidad:i64` con `--ejemplo cantidad=3` → la madre usa `3`; los rechazos.

### 28.4 — Los textos de los enums: `--textos` y `generado/textos.ts` ✅

- `scaffold --textos '<campo>.<Variante>=<texto>'` (repetible) → `[[entidad.campos]] textos`. Se
  rechaza un campo que no es un enum, una variante que no tiene, y un texto vacío o con comillas,
  `\` o saltos de línea (las reglas de `etiqueta`). Un re-scaffold sin él conserva los del bloque.
- `web/src/generado/textos.ts`, GENERADO desde `puerto.toml` (lo reescriben `scaffold`,
  `generar web` y `generar bootstrap`): `TEXTOS_<ENTIDAD>_<CAMPO>` por cada enum de cada entidad con
  pantallas. Las vistas de lista y de detalle, las opciones del formulario y el escaparate lo
  importan en vez de llevar su copia: cambiar un texto es `puerto.toml` y `puerto generar
  bootstrap`. dependency-cruiser deja a las vistas importar `generado/textos.ts`, y nada más de
  `generado/`.

Escenarios: el flag y sus rechazos; `textos.ts` con cada enum; las vistas lo importan; cambiar
`textos` y `generar bootstrap` cambia `textos.ts` y nada más.

### 28.5 — El botón de una transición, solo cuando se puede: `puede_<verbo>` ✅

- `dominio/src/<verbo>.rs`: la regla pasa a `pub fn puede_<verbo>(&self) -> Result<(), Error<E>>`
  (`Ok(())` hasta que la escribes) y `<verbo>` la llama primero. Su test ignorado comprueba las dos.
- `Dto<Entidad>` gana `puede_<verbo>: bool` (`puede<Verbo>` en el JSON) por cada transición no
  interna, `entidad.puede_<verbo>().is_ok()`. `scaffold --forzar` y `generar presentacion` los
  escriben desde `transiciones`; `generar transicion` los añade al `dto.rs` que hay (el campo y su
  línea en `from_dominio`) y a la madre de la web (`puede<Verbo>: true`), y avisa si no encuentra
  dónde.
- Web: `Boton<Caso>` no se pinta si `!<entidad>.puede<Verbo>`. Test: con `puede<Verbo>: false`, no
  hay botón.

Escenarios: el dominio con `puede_<verbo>`; el DTO con el campo tras `scaffold` y tras
`generar transicion`; la madre web; el botón oculto. Compile matrix: los escenarios de transiciones.

### 28.6 — Crear un hijo desde su objetivo: `EnlaceCrear<Entidad>` ✅

- Las pantallas de una entidad con una referencia obligatoria u opcional a otra entidad con
  pantallas (no `vec:ref`, no `Usuario`, no a sí misma) escriben
  `contenedores/enlace-crear-<entidad>.tsx`: `EnlaceCrear<Entidad>({ campo, id, base })`, un enlace
  «Crear <entidad>» a `<base>/<plural>/nuevo?<campo>=<id>` (27.19; `campo`, el camelCase de una de
  sus referencias; `base`, `rutaApp` fuera de la app), oculto a quien tiene sesión y no tiene el rol
  de `crear`. Sin sesión sí se ve: crear pide entrar, y el escaparate es público (decidido por el
  camino, 2026-11-26). Uno por entidad hija; con dos referencias al mismo objetivo, la primera.
- Se añade, con su import, a las acciones del detalle del objetivo (como el botón de una
  transición), al escribir las pantallas del hijo y al escribir las del objetivo si el hijo ya
  existe; si no encuentra el sitio, avisa.
- `web-bloque escaparate/tarjetas <Entidad>` lo pone en cada tarjeta, para cada hijo que ya tiene
  pantallas, bajo `rutaApp`.
- El texto es tuyo: se cambia en su fichero («Comprar»).

Escenarios: el enlace y su test; el detalle del objetivo lo lleva con su import (scaffold del hijo
después, y antes); el escaparate; sin enlace para `vec:ref`, `Usuario` o una autorreferencia.
Compile matrix: los escenarios de referencias con web.

### Fuera de alcance (Fase 28)

Que el texto por defecto de una variante adivine las palabras cortas («AlaVenta» → «Ala venta»; con
`textos` se dice); un enlace por cada referencia al mismo objetivo.

---

## Fase 29 — Autorreferencias (ADR-0022)

**Estado:** hecha. Una entidad apunta a otra fila suya: `padre_id:ref:opt:Categoria`. Hasta ahora
la rechazaba una sola comprobación de `validation.rs`; Cargo no se queja, porque es el mismo crate.

- **Opcional siempre.** `validar` y `scaffold` rechazan `padre_id:ref:Categoria` (sin `opt`): la
  primera fila no tiene a quién apuntar. No cuenta como ciclo entre contextos, y `scaffold` no
  pide código del objetivo, que es la entidad que escribe.
- **Ningún crate depende de sí mismo.** Los `Cargo.toml` del contexto no se nombran (ni
  `dominio_<c>`, ni el `infra_<c>` de las siembras). El id es el propio: `modelo.rs` lo declara;
  `repositorio.rs`, `fila.rs` y `rutas.rs` ya lo importan; la madre lo toma de `crate::modelo`.
- **La migración** lleva la clave foránea a su propia tabla dentro del `CREATE TABLE`
  (`padre_id UUID CONSTRAINT categorias_padre_id_fkey REFERENCES categorias (id)` + su índice):
  Postgres la admite ahí.
- **La siembra** de los tests no se llama a sí misma: solo siembra las referencias obligatorias,
  y una autorreferencia no lo es. El test de filtro por referencia siembra el destino con su propia
  `sembrar`.
- **Web.** El formulario carga su propia lista y su `<select>` quita la fila que se edita
  (`opcionesReferencia(…).filter((opcion) => opcion.id !== existente?.id)`); la lista carga sus
  objetivos como `objetivos`, porque su plural es la página. La madre de la web deja vacía la
  autorreferencia (la primera fila), y los tests ponen el destino en la colección de la entidad.

Fuera: las consultas de árbol (hijos, ancestros) y los ciclos en los datos (A → B → A): una regla
de dominio que escribe el proyecto.

Escenarios de test: `validar` acepta la opcional y rechaza la obligatoria nombrando
`ref:opt:<Entidad>`; `scaffold` en `--db` la escribe sin dependencias sobre sí mismo, con la clave
foránea a su tabla y una siembra que no se llama; la web quita la fila editada, carga `objetivos`,
importa su madre una vez y siembra el destino junto a la fila. Compile matrix: `Cliente` con
`padre_id:ref:opt:Cliente` y `Pedido` con `origen_id:ref:opt:Pedido` (junto a otra referencia) en
`references` y `references_db`; `Proveedor` y `Compra`, igual, en `references_events`.

## Fase 30 — Referencias al usuario: `responsable_id:ref:Usuario` (ADR-0022)

**Estado:** hecha. Un agregado apunta a un usuario que no es quien lo crea (el responsable de
una tarea): `--propietario` (27.18) ya cubre «el usuario que lo crea». Decidido con Sergio el
2026-11-20:

- **Con OIDC, sin usuario no hay fila.** La fila `Usuario` nace en el primer login: referenciar a
  quien nunca ha entrado lo rechaza la clave foránea, como cualquier referencia (422
  `<entidad>.validacion.<campo>_no_encontrado`). En memoria no se comprueba nada.
- **`GET /usuarios`, con sesión.** El `<select>` necesita la lista: cualquiera con sesión la lee
  (`auth: BearerAuth`, sin rol), con `id`, `email` y `nombre`. Lo escribe `puerto nuevo --auth`
  una vez, en el contexto `usuario` (es del proyecto): quien la quiera cerrar le pone un
  `#[requiere_rol]`.

### `puerto nuevo --auth` (los dos modos)

- `RepositorioUsuario::buscar_todos(pagina) -> Pagina<Usuario>` (puerto, doble, en memoria y
  Postgres), ordenada por `email` (sin email al final) y después `id`.
- `aplicacion_usuario::listar_usuarios`: `ListarUsuarios`, `ParamsListarUsuarios { pagina }`,
  `ListarUsuariosImpl { usuarios }`, `dobles::MockListarUsuarios`. Un proyecto OIDC gana así el
  crate `aplicacion_usuario`.
- `rest_usuario::{dto, rutas}`: `ApiUsuario { listar_usuarios }`, `GET /usuarios?limite=&desplazamiento=`
  → `DtoPaginaUsuario { elementos: [DtoUsuario { id, email, nombre }], total, limite,
  desplazamiento }`; un fallo, 500 con su código. Tests de rutas: 200, 401, 500.
- `bootstrap.rs`: un solo `usuarios` (el repositorio) para el autenticador y `listar_usuarios`;
  `api_usuario` en `servicio_openapi(…)` y en el test de la especificación.
- `--db`: `infra_usuario::pruebas::siembra::sembrar(pool) -> Usuario` (feature `pruebas`), lo que
  siembran los tests de Postgres de quien lo referencia.

### `scaffold` con `ref:Usuario` / `ref:opt:Usuario` (proyectos con auth)

- `validar` y `scaffold` lo aceptan; `Me` y `Auth` siguen rechazados. `scaffold` no pide código
  de `Usuario` (lo escribió `puerto nuevo`). Sin auth, `Usuario` es una entidad cualquiera.
- Lo demás es lo de la ADR-0022: `IdUsuario` (de `dominio_usuario::modelo`) en el dominio, `Uuid`
  en las filas y los DTO, `REFERENCES usuarios (id)` + su índice, el filtro `?responsableId=`.
- `--propietario` no va en una referencia (su tipo es `Uuid`, el de `actor.id_usuario`).
- Web: la primera pantalla que referencia a un usuario escribe, si falta, `src/pruebas/usuario.ts`
  (`MadreUsuario.aleatorio`, `coleccionUsuario`): importa `api-falsa.ts` y el esquema, que no hay
  antes del primer slice. El `<select>` lista la primera página de `/usuarios` etiquetada por su
  `email` (o su id);
  la lista y el detalle muestran la etiqueta como texto, sin enlace: no hay página de usuario
  (`EnlaceReferencia` sin `ruta`). El detalle la busca en esa misma página.

Fuera: un usuario más allá de los primeros `LIMITE_PAGINA_MAXIMO` sale con su id; buscar en el
`<select>`; `vec:ref:Usuario`.

Escenarios de test: `validar` acepta `ref:Usuario` con auth y rechaza `ref:Me`; `nuevo --auth`
escribe `listar_usuarios`, `GET /usuarios` y la siembra (`--db`);
`scaffold` con `responsable_id:ref:Usuario` importa `IdUsuario`, depende de `dominio_usuario`
(e `infra_usuario` en las siembras), crea la clave foránea a `usuarios`, y la web etiqueta por
email sin enlace. Compile matrix: `Equipo` con `responsable_id:ref:Usuario` en `references_auth`
y `references_auth_db`.

## Fase 31 — Objetos valor compuestos: `Direccion { calle, ciudad, cp }`

**Estado:** hecha. Un campo con varios campos interiores. Decidido con Sergio el 2026-11-21:

- **En columnas, no en JSONB.** `direccion_calle`, `direccion_ciudad`, `direccion_cp`: se pueden
  indexar y filtrar (filtrar por ellas queda fuera de esta fase).
- **Un objeto valor compartido**, en `nucleo`: lo reutilizan varias entidades.
- **Solo obligatorio.** `opt:Direccion`, `vec:` y `!` se rechazan; un campo interior sí puede ser
  `opt:`.
- **Un código por campo interior**: `cliente.validacion.direccion_calle_vacio` (422), bajo su
  input.

### Declararlo

`puerto generar objeto-valor Direccion -- calle:String ciudad:String cp:String`:

```toml
[[objeto_valor]]
nombre = "Direccion"

[[objeto_valor.campos]]
nombre = "calle"
tipo = "String"
```

Sin `tipo`, sin `--ejemplo` y sin clase. Los campos interiores: al menos uno, snake_case, sin
repetir, sin palabras clave de Rust ni `new`; `String`, `i64`, `bool`, `f64` y sus `opt:` (lo que
`nucleo` nombra sin más dependencia que `thiserror`); ni `!`, ni objetos valor, ni `vec:`/`map`, ni
`ref:`. `etiqueta` (27.5) vale.

Un campo lo usa como cualquier compartido, `direccion:Direccion` → `tipo = "Direccion"`,
`objeto_valor = "Direccion"`. Ni `--unico`, ni `--orden`, ni `--por-defecto`, ni `--generado`, ni
`--privado`, ni `--propietario`. Con `--db`, ninguna columna `<campo>_<interior>` es una palabra
reservada de PostgreSQL ni repite el nombre de otro campo. `validar` comprueba lo mismo.

### Lo generado

- **`nucleo`.** `valores.rs`: `pub struct Direccion { calle: String, … }` (privados),
  `Direccion::new(calle, ciudad, cp) -> Result<Self, ErrorDireccion>`, que recorta los `String`
  obligatorios y los rechaza vacíos, y un getter por campo (`calle() -> &str`, `Option<&str>`, el
  primitivo por valor). `errores.rs`: `ErrorDireccion::Vacio(&'static str)`
  (`nucleo.direccion.<campo>_vacio`). Sus tests, en `valores.rs`.
- **Dominio.** Los props y la entidad llevan `Direccion`; `validar` no lo mira. Sin variante nueva
  en `Error<Entidad>`: `Direccion::new(…).map_err(|ErrorDireccion::Vacio(campo)|
  ErrorCliente::Validacion(format!("direccion_{campo}_vacio")))?`. La madre: `con_direccion(Direccion)`;
  por defecto, los valores del registro.
- **Aplicación.** Los Params, planos y con los nombres de las columnas:
  `direccion_calle: String, direccion_ciudad: String, direccion_cp: String`.
- **Infraestructura.** `Fila<Entidad>`, la migración, el repositorio Postgres y la unidad de
  trabajo: una columna por campo interior (`direccion_calle TEXT NOT NULL`; nullable la de un
  `opt:`). La siembra, con la madre.
- **REST.** `Dto<Vo><Entidad>` (`DtoDireccionCliente`, camelCase) en `dto.rs`, en `Dto<Entidad>` y
  en las dos peticiones: `"direccion": { "calle": … }`. Un nombre por entidad: poem-openapi rechaza
  dos tipos con el mismo nombre en una especificación. El 422 es el de `Validacion`.
- **Eventos.** `Snapshot<Entidad>` lo lleva anidado, en `Snapshot<Vo><Entidad>` (serde camelCase).
  `generar correo --tras` no lo cuenta entre los campos imprimibles.
- **Web.** El formulario, un `<fieldset>` con la etiqueta del campo como `<legend>` y un input por
  campo interior (`valores.direccionCalle`); `mensajes.ts` pone `direccion_calle_vacio` bajo el
  suyo. La lista y el detalle lo muestran en una celda, los campos interiores separados por comas
  (`unirCampos`, en `compartido/formularios.ts`, sin los que faltan).
  La madre de la web, el objeto anidado.

Fuera: `opt:` y `vec:` de un compuesto, un compuesto dentro de otro, objetos valor dentro, filtrar
la lista por un campo interior, un índice sobre ellos, un compuesto local (en el contexto).

Escenarios de test: `objeto-valor` con `--` escribe `[[objeto_valor.campos]]` y rechaza `tipo` y
campos a la vez, sin campos, repetidos, `!`, `vec:`, un objeto valor dentro y `--ejemplo`; `validar`
rechaza un campo `opt:Direccion` o `unico`, y una columna `<campo>_<interior>` que choca;
`scaffold` escribe el struct y su error en `nucleo`, el `map_err` en crear y actualizar, los Params
planos, las columnas en la fila y en la migración, `DtoDireccionCliente` y el fieldset. Compile
matrix: `Direccion` en `shared_vo` (en memoria, web), `postgres_every_type` y `events_db`.

## Fase 32 — Muchos a muchos: `etiquetas:vec:ref:Etiqueta` (ADR-0022)

**Estado:** hecha. Un agregado guarda los ids de varias filas de
otra entidad: un `Pedido` con sus `Etiqueta`. Hoy se hace con una entidad intermedia
(`PedidoEtiqueta`), que sigue siendo lo que toca cuando el enlace lleva datos propios (una cantidad,
una fecha). Decidido con Sergio el 2026-11-25:

- **Una tabla intermedia, no un `UUID[]`.** Postgres no pone claves foráneas en los elementos de un
  array; la tabla sí, y un id que no existe es el 422 de siempre
  (`<entidad>.validacion.<campo>_no_encontrado`).
- **Un conjunto.** Sin orden ni repetidos: un id repetido es
  `<entidad>.validacion.<campo>_repetido` (422). Se lee ordenado por id, para que dos lecturas den
  lo mismo.
- **El campo, en plural y sin `_id`:** `etiquetas:vec:ref:Etiqueta` → `"etiquetas": [uuid, …]` en el
  JSON, `?etiquetas=` en la lista, la tabla `pedidos_etiquetas`. Es la convención de los ejemplos y
  de la documentación, no una regla: el nombre lo elige quien escribe el campo, como en una
  referencia.
- **Como mucho `LIMITE_PAGINA_MAXIMO` (100) ids** por campo: más es
  `<entidad>.validacion.<campo>_demasiados` (422). Es una frontera de confianza (sin tope, el array
  llega entero al `INSERT`) y lo que el formulario puede ofrecer.
- **Entran el filtro de la lista, `vec:ref:Usuario` (sobre la Fase 30) y la autorreferencia (sobre
  la 29).**

### `puerto.toml` y la CLI

```toml
[[entidad.campos]]
nombre = "etiquetas"
tipo = "Vec<Uuid>"
referencia = "Etiqueta"
```

- `etiquetas:vec:ref:Etiqueta` en `scaffold` y `dominio`. `Vec<Uuid>` solo existe con
  `referencia`: no entra en el registro de tipos como primitivo.
- Las reglas de la ADR-0022: otra entidad CRUD con código, la propia o, con auth, `Usuario`; sin
  `objeto_valor`; un `vec:ref` cuenta para los ciclos entre contextos. Se rechazan `!`,
  `vec:ref:opt:` y el campo en `--unico`, `--orden`, `--por-defecto`, `--generado`, `--privado` y
  `--propietario`.
- Con `--db`, los nombres que salen del campo (la tabla `<tabla>_<campo>`, sus restricciones y su
  índice) no pasan de 63 bytes: Postgres trunca en silencio un identificador más largo, y la
  restricción truncada ya no casaría con su `ClaveForanea`. La tabla tampoco choca con otra del
  proyecto. `validar` comprueba lo mismo.

### Lo generado

- **Dominio.** Los props y la entidad: `etiquetas: Vec<IdEtiqueta>`. `new` y `actualizar` rechazan
  un repetido y más de `LIMITE_PAGINA_MAXIMO` (`Validacion("etiquetas_repetido")`,
  `Validacion("etiquetas_demasiados")`), con un test cada uno. Cargo, la madre
  (`con_etiquetas(Vec<IdEtiqueta>)`, por defecto `vec![]`) y el import del id, como una referencia;
  la autorreferencia, como en la Fase 29. `Filtro<Entidad>` gana `etiquetas: Option<IdEtiqueta>`.
- **Aplicación.** Los Params de crear y actualizar, `etiquetas: Vec<IdEtiqueta>`; los de listar,
  `etiquetas: Option<IdEtiqueta>`.
- **Migración.** En la de la entidad, tras su `CREATE TABLE`:

  ```sql
  CREATE TABLE pedidos_etiquetas (
      pedido_id UUID NOT NULL CONSTRAINT pedidos_etiquetas_pedido_id_fkey REFERENCES pedidos (id),
      etiqueta_id UUID NOT NULL CONSTRAINT pedidos_etiquetas_etiqueta_id_fkey REFERENCES etiquetas (id),
      PRIMARY KEY (pedido_id, etiqueta_id)
  );
  CREATE INDEX pedidos_etiquetas_etiqueta_id_idx ON pedidos_etiquetas (etiqueta_id);
  ```

  Las columnas son `<entidad>_id` y `<objetivo>_id` (`usuario_id` con `vec:ref:Usuario`). En una
  autorreferencia serían la misma: son `origen_id` y `destino_id` (decidido el 2026-11-25), que no
  necesitan el singular del campo (Puerto no sabe sacarlo).
- **Infraestructura.** `Fila<Entidad>` lleva `etiquetas: Vec<Uuid>`, que los `SELECT` leen con
  `ARRAY(SELECT etiqueta_id FROM pedidos_etiquetas WHERE pedido_id = pedidos.id ORDER BY
  etiqueta_id) AS "etiquetas!"`. Escribir es una transacción: el upsert de la fila, el `DELETE` de
  sus enlaces y un `INSERT … SELECT $1, unnest($2::uuid[])`. El repositorio Postgres sin eventos
  abre la suya; con eventos, la unidad de trabajo lo hace dentro de la suya. Las `REFERENCES` del
  repositorio (o de la unidad de trabajo) ganan la restricción del objetivo
  (`pedidos_etiquetas_etiqueta_id_fkey` → `"etiquetas"`). El filtro, en la página y en su `COUNT`:
  `AND ($n::uuid IS NULL OR EXISTS (SELECT 1 FROM pedidos_etiquetas WHERE pedido_id = pedidos.id
  AND etiqueta_id = $n))`. En memoria, `contains`, sin comprobar que existen. La siembra no siembra
  nada: un `vec:ref` vacío vale.
- **REST.** Las peticiones, el DTO y el snapshot de los eventos: `etiquetas: Vec<Uuid>`, como un
  `Vec<String>`. `GET /pedidos?etiquetas=<uuid>`. `errores.rs` y los tests de rutas cubren los
  tres códigos (`_no_encontrado`, `_repetido`, `_demasiados`).
- **Web.** El formulario, un `<fieldset>` con la etiqueta del campo como `<legend>` y una casilla
  (`checkbox`) por opción de `opcionesReferencia`: los primeros `LIMITE_PAGINA_MAXIMO`, cargados una
  vez por objetivo como los del `<select>`; la autorreferencia quita la fila que se edita, y
  `Usuario` sale de `/usuarios` por su email. `mensajes.ts` pone los tres códigos bajo el fieldset.
  El detalle y la lista, un `<EnlaceReferencia>` por id (sin `ruta` para `Usuario`). La madre de
  la web, `[]`; `?etiquetas=` en la URL de crear (27.19) llega marcado (`getAll`).
- **Correo.** `generar correo --tras` no lo cuenta entre los campos imprimibles.

Fuera: el orden y los datos propios del enlace (para eso, una entidad intermedia); filtrar por
varios ids a la vez; ver o buscar más de `LIMITE_PAGINA_MAXIMO` opciones en el formulario; expandir
los objetivos en la respuesta; un `vec:ref` en un objeto valor compuesto o en un correo.

Escenarios de test: `parse_field_arg` lee `vec:ref:` y rechaza `vec:ref:opt:` y `!`; `validar`
acepta `vec:ref:` a otra entidad, a la propia y a `Usuario` (con auth), y rechaza el que cierra un
ciclo, un nombre de más de 63 bytes y el campo en `--unico`/`--orden`/`--privado`/`--propietario`;
`scaffold` escribe la tabla intermedia con sus dos claves foráneas y su índice, el `ARRAY(…)` en los
`SELECT`, el `DELETE` + `INSERT` en la misma transacción (repositorio y unidad de trabajo), la
`ClaveForanea` del objetivo, las dos reglas en `new` y `actualizar`, el filtro en memoria y en
Postgres, y las casillas (marcar y desmarcar envían los ids; un código, bajo el fieldset).
`make test/db`: guardar y releer, reemplazar el conjunto al actualizar, un id inexistente →
`ReferenciaInexistente("etiquetas")`, el filtro. Compile matrix: `Etiqueta` y `Pedido` con
`etiquetas:vec:ref:Etiqueta` y `relacionados:vec:ref:Pedido` en `references` y `references_db`;
lo mismo en `Compra` en `references_events`; `Equipo` con `miembros:vec:ref:Usuario` en
`references_auth` y `references_auth_db`. La ADR-0022 deja de listar `vec:ref:` como pendiente.

## Fase 33 — Extender lo generado sin perderlo

**Estado:** hecha (2026-11-26). Al comparar Puerto con Rails 8.1 y Laravel 13, y al tocar a mano
un proyecto generado (`~/dev/puerto-qa/extension`), salieron tres cosas:

1. Los comandos por capa (`generar aplicacion|repositorio|presentacion`) reescriben los ficheros de
   una entidad que ya existe sin `--forzar` ni pregunta: se pierde lo escrito a mano. Y `validar`,
   ante un caso de uso borrado, sugiere justo `generar aplicacion`.
2. `cableado` construye cada caso de uso con un struct literal (`<Caso>Impl { repositorio }`): darle
   a un caso de uso una dependencia más es un E0063 en un fichero generado, que no se puede editar.
3. Añadir un campo a una entidad con código propio obliga a elegir entre `scaffold --forzar` (que
   pisa lo tuyo en ~14 ficheros) y hacerlo a mano, migración incluida.

Decidido con Sergio el 2026-11-26: las tres, una pieza y un commit cada una, en este orden; la 33.3
con una fusión a tres bandas, no separando lo mecánico en ficheros generados; las filas que ya
existen reciben un valor por tipo; los nombres `casos.rs`, `Dependencias` y `generar campo`.

### 33.1 — Los comandos por capa no pisan sin `--forzar` ✅

- `puerto generar aplicacion|repositorio|presentacion <Entidad> [--forzar]`: antes de escribir, la
  guarda de `scaffold` (`conflict::guard_files_overwrite`) con los ficheros de esa capa que lista
  `conflict::entity_files`: con terminal pregunta, sin ella se niega sin escribir nada; `--forzar`
  sobrescribe. Una capa que aún no está en disco (el flujo dominio → aplicación → …) se escribe sin
  preguntar. `generar dominio` ya se niega con la entidad en `puerto.toml`.
- `validar` y `generar bootstrap`: si falta un fichero de una capa que sí está en disco (alguien lo
  borró), la pista ya no es el comando que reescribe la capa: «recupéralo, o quítalo de
  `casos_de_uso` y ejecuta `puerto generar bootstrap`». Si falta la capa entera, la de siempre.

Escenarios: `aplicacion`, `repositorio` y `presentacion` sobre una entidad con un fichero cambiado
a mano → error, nada escrito y el fichero intacto; con `--forzar` → reescrito; sobre una capa que
no existe → escrita; la pista de un caso de uso borrado no sugiere `generar aplicacion`.

### 33.2 — Cómo se construye cada caso de uso es tuyo (ADR-0029) ✅

- `presentacion/cableado/src/<contexto>/casos.rs`, del usuario: una función por caso de uso,
  `pub fn <caso>(dependencias: &Dependencias) -> Arc<dyn <Caso>>`, que construye su `<Caso>Impl`.
  Lo escribe la regeneración del cableado (`generar bootstrap`, y `scaffold`, `caso-de-uso`,
  `transicion`, `presentacion`, que la llaman) cuando no existe; si existe, solo añade al final la
  función de un caso de uso que aún no la tiene (busca `fn <caso>(`). Nunca la reescribe, tampoco
  `scaffold --forzar`.
- `cableado/src/lib.rs` sigue GENERADO. Por contexto con casos de uso: `pub mod casos;`,
  `pub struct Dependencias` (lo que Puerto sabe construir: `repositorio`, `uow_factory` en proyectos
  con eventos, `pool` con `--db`), `CasosDeUso` y `construir(pool)`, que arma las `Dependencias` y
  llama a `casos::<caso>(&dependencias)` por caso de uso. La firma de `construir` no cambia:
  `bootstrap.rs` y los consumidores siguen igual.
- Dar una dependencia más a un caso de uso: un campo en su `Impl`, el adaptador (en `infra_<c>`) y
  una línea en su función de `casos.rs`, que es donde cae el E0063. Borrar un caso de uso: su función
  se queda en `casos.rs` y deja de compilar sin su `Impl`; se borra a mano.
- La plantilla lleva `presentacion/cableado/src/saludo/casos.rs`, igual byte a byte que lo que escribe
  el generador (como ya pasa con `lib.rs`). Un proyecto de una versión anterior: `puerto generar
  bootstrap` escribe los `casos.rs` que faltan con lo que había.

Fuera: un `construir` que falla (`Result`), también el de los consumidores; las dependencias de
`rest_<c>` (`Api<Entidad>` la sigue montando `bootstrap.rs`).

Escenarios: `casos.rs` con una función por caso de uso (CRUD, propio, transición, interno; con y sin
eventos; con y sin `--db`) y `lib.rs` llamándolas; `generar caso-de-uso` añade su función y conserva
lo demás; `scaffold --forzar` no lo toca; un contexto sin casos de uso no tiene `casos.rs`; la
plantilla coincide con el generador. Compile matrix: los escenarios de siempre, con `casos.rs`.

### 33.3 — Añadir un campo sin pisar lo tuyo: `puerto generar campo` (ADR-0030) ✅

- `puerto generar campo <Entidad> -- <campo:Tipo> [<campo:Tipo>…]`, la sintaxis de `scaffold`, a
  una entidad CRUD que ya tiene código. Se comprueba lo mismo que en `scaffold` (tipos, nombres,
  reservados, palabras de PostgreSQL, referencias y ciclos) y que ningún campo nuevo choca con uno
  que ya tiene, antes de escribir nada.
- Cómo: en dos copias temporales del proyecto, la entidad se regenera como la describe
  `puerto.toml` y con los campos nuevos; cada fichero que cambia entre las dos se fusiona en el del
  proyecto (a tres bandas, la crate `diffy`): sin cambios a mano queda igual que tras un `scaffold`;
  con cambios, se conservan. Si la diferencia cae sobre líneas cambiadas a mano, el fichero queda con
  marcas de conflicto (`<<<<<<<`, como git) y el comando los lista y termina con error. `puerto.toml`
  se fusiona igual.
- `--db`: la migración `anadir_<campo>_a_<tabla>` (`_y_` entre varios) con `ALTER TABLE … ADD
  COLUMN`. Una columna obligatoria se añade con un `DEFAULT` que la misma migración quita después:
  las filas que ya existen reciben un valor por tipo (`''`, `0`, `FALSE`, `NOW()`, `'{}'`, el uuid
  nulo; un objeto valor, el valor válido de sus tests — una fila que su `new` rechaza no se podría
  leer —; un enum, su primera variante), y un comentario arriba lo dice para cambiarlo antes de
  aplicarla. Un `opt:` es `NULL`. Una referencia opcional, su restricción y su índice. Un
  `vec:ref`, su tabla intermedia.
- Se rechazan, con su pista: un campo `!` (todas las filas tendrían el mismo valor) y, con `--db`,
  una referencia obligatoria (el uuid nulo no existe).

Fuera: quitar o renombrar un campo, cambiar su tipo; `--unico`, `--orden`, `--privado`,
`--por-defecto`, `--generado` o `--propietario` sobre el campo nuevo (después, con un
`scaffold --forzar`); fusionar en `scaffold --forzar`.

Escenarios: la fusión (sin cambios a mano, con un cambio lejos, con un conflicto); el valor inicial
de cada tipo y la migración de cada clase de campo; los rechazos; sobre un `scaffold` con una regla
escrita a mano en `modelo.rs` y una línea en `repositorio.rs`, `generar campo` deja las dos y los
ficheros de la entidad iguales que un `scaffold` con el campo; un conflicto deja marcas y falla.
Compile matrix (y `make test/db` para `--db`): `scaffold`, una regla a mano y `generar campo` con un
campo obligatorio y uno `opt:`.

## Fase 34 — Las herramientas con devenv y las tareas con Taskfile

**Estado:** hecha (2026-11-27). Decidido con Sergio el 2026-11-27: los proyectos generados
siguen lo que ya hace `~/digitalia-dev` — devenv da las herramientas y Taskfile las tareas. El
`Makefile` desaparece; los servicios (Postgres, Mailpit, Keycloak, Redpanda) siguen en
`docker-compose.yml`. El repositorio de Puerto no cambia (su `Makefile` se queda).

### 34.1 — `Taskfile.yml` en vez del `Makefile` (ADR-0031) ✅

- La plantilla lleva `Taskfile.yml` (`version: "3"`, `dotenv: [".env"]`) y no `Makefile`; `task`
  sin argumentos lista las tareas (`task --list`). Cada target pasa a una tarea con el mismo nombre
  y `:` en vez de `/` (`test/dominio` → `test:dominio`, `web/sync` → `web:sync`,
  `docker-compose/up` → `docker-compose:up`, `generar/caso-de-uso` → `generar:caso-de-uso`), su
  texto de ayuda en `desc`. `setup` desaparece (las herramientas son de devenv, 34.2).
- Los parámetros: `task generar:entidad NOMBRE=Producto`, `task generar:caso-de-uso ENTIDAD=…
  ACCION=…`, `task generar:migracion NOMBRE=…` y `task auth:conceder EMAIL=… ROL=…` con
  `requires: vars`; `task auth:token -- user@<proyecto>.localhost` (`CLI_ARGS`, por defecto el admin:
  un `EMAIL` de la shell no se toma por uno; `silent`, así que `$(task auth:token)` es solo el
  token). `db:reiniciar` pregunta con `prompt:` y `task --yes db:reiniciar` no pregunta (sustituye a
  `CONFIRM=DESTRUIR`); sin terminal y sin `--yes`, no hace nada.
- Las tareas de `web/` las llevan los proyectos con web; `--sin-web` las quita, con las líneas de
  `test` y `lint` que las llaman (los mismos marcadores que el `AGENTS.md`). sin `web/node_modules`, las
  `web:*` se niegan y dicen `task web:install`.
- Los generadores añaden sus tareas al final de `tasks:` donde antes añadían targets: `--db`
  (`docker-compose:*`, `db:*`, `sqlx:*`, `generar:migracion`), el primer correo (`correo:ui`, y
  `docker-compose:*` si faltan), auth (`auth:ui`, `auth:token` / `auth:conceder`), el worker
  (`worker`, `eventos:descartados`). Donde un target ganaba un requisito (`run`,
  `test:infraestructura` → `docker-compose:up`), la tarea gana `deps: [docker-compose:up]`, una
  sola vez aunque lo pidan `--db` y auth.
- Todo lo que dice `make <target>` en lo generado y en los crates del runtime (los `AGENTS.md`, las
  pistas de arranque, los mensajes de la CLI, `sembrar.sh`, los comentarios de las plantillas) pasa
  a `task <tarea>`.

Escenarios: el Taskfile de cada combinación (`--db`, `--eventos db|kafka`, `--auth oidc|local`, un
correo, `--sin-web`) lo lee `task --list-all` sin error y tiene cada tarea una vez; `--sin-web` no
deja tareas `web:*`; `run` con `--db` y auth tiene un solo `deps`; `task --yes db:reiniciar` corre
sin preguntar y sin terminal ni `--yes` no corre; `task auth:token` sin argumentos pide el token del
admin; ningún fichero generado dice `make `. `make test/auth` pide el token con `task auth:token`.

### 34.2 — devenv: la toolchain del proyecto (ADR-0031) ✅

- La plantilla lleva `devenv.nix`, `devenv.yaml` (el input `rust-overlay`) y `.envrc`
  (`use devenv`, para direnv), y un `.gitignore` raíz con `/target`, `.devenv*` y `.direnv/`.
  `devenv.nix`: `languages.rust.toolchainFile = ./rust-toolchain.toml` (la versión fijada, ADR-0009,
  en un solo sitio) y `packages` con `go-task`, `cargo-nextest`, `cargo-audit` y, con web, `bun`.
- Los generadores añaden lo que piden: `--db` → `sqlx-cli`; `--eventos kafka` → `cmake`, `curl` y
  `pkg-config` (librdkafka); `--sin-web` quita `bun`.
- El `AGENTS.md` raíz dice cómo se entra (`devenv shell`, o `direnv allow`) y que `task` lista las
  tareas.

Escenarios: `devenv.nix` con y sin web, con `--db` y con kafka; cada paquete una vez; el
`.gitignore` raíz con `.devenv*` (y `.env` con `--db`).

## Fase 35 — Una TUI: `puerto` a secas

**Estado:** hecha (2026-11-27). Decidido con Sergio el 2026-11-27: `puerto` sin argumentos,
en una terminal y dentro de un proyecto (hay `puerto.toml`), abre una TUI (ratatui); fuera de un
proyecto o sin terminal, la ayuda de siempre. Los subcomandos no cambian. Primero el explorador,
luego los generadores.

### 35.1 — El explorador: contextos y relaciones ✅

- Lee `puerto.toml` (`puerto_toml::read`) y no escribe nada. Dos pestañas (`1`/`2`, `Tab`), `q` o
  `Esc` sale, `↑`/`↓` (o `k`/`j`) mueven la selección, que comparten las dos:
  - **Contextos**: la lista de entidades a la izquierda; a la derecha, la elegida — sus campos (tipo,
    `!` único, la referencia `→ Cliente`, `⇉` en un `vec:ref`, `↺` en una autorreferencia, objeto
    valor, privado, por defecto, generado), sus casos de uso (público, rol, interno, solo rol), sus
    transiciones, sus eventos propios, propietario, únicos y orden; y quién escucha sus eventos (los
    consumidores y los correos con `tras`).
  - **Relaciones**: el mapa de contextos — cada uno en una capa por debajo de los que lo referencian
    (los que no referencian a nadie, abajo), una línea por referencia y las de la elegida resaltadas;
    debajo, sus referencias salientes y entrantes. `Usuario` aparece cuando alguien lo referencia.
- Un `puerto.toml` con un ciclo (que `validar` rechaza) no cuelga el mapa.

Escenarios: el modelo de una referencia obligatoria, una opcional, un `vec:ref`, una autorreferencia
y `ref:Usuario`; las capas de una cadena y de un rombo; un ciclo; los oyentes de un evento; lo que
pinta cada pestaña (con el `TestBackend` de ratatui).

### 35.2 — Generar desde la TUI ✅

- Una tercera pestaña (`3`), **Generar**: la lista de generadores — `scaffold`, `campo`,
  `caso-de-uso`, `transicion`, `objeto-valor`, `correo`, `bootstrap`, `validar` y, según el
  proyecto, `evento` y `consumidor` (eventos), `migracion` (`--db`), `web-bloque` (web). Cada uno, un
  formulario: textos, la entidad (se elige entre las de `puerto.toml` con `←`/`→`; empieza en la elegida en Contextos), casillas
  (`Espacio`) y una línea de opciones libres (admite comillas); debajo, siempre, el comando que va a
  ejecutar.
- `Intro` lo ejecuta: la TUI deja la terminal, lanza la propia CLI (`std::env::current_exe()`) con
  esos argumentos en el directorio del proyecto — su salida y sus preguntas, las de siempre — espera
  `Intro` y vuelve, con `puerto.toml` releído y el resultado en la barra de estado. Ningún generador
  se duplica: la TUI solo construye argumentos.

Escenarios: los argumentos de cada formulario (posicionales, `--flag valor`, casillas, `--` y los
campos, opciones con comillas, vacíos fuera); qué generadores salen en cada proyecto; un campo
obligatorio vacío no ejecuta.

### 35.3 — Todas las opciones, y el manual ✅

Pedido por Sergio el 2026-11-27: en el formulario de `scaffold` (y de todos) faltaban opciones, y
cada una debía decir qué hace; y una sección de manual.

- Los formularios **salen de la definición de la CLI** (`Cli::command()`, clap), no de una lista
  escrita a mano: cada comando de `generar` (y `validar`, `listar`) con todos sus argumentos — los
  posicionales, cada opción con valor, cada casilla, los campos tras `--` — y, del que tiene el
  cursor, su descripción (el doc comment de la opción, el mismo texto que `--help` y que la
  referencia de la CLI de la web). Una línea de «más opciones» libre sigue para lo que se repite
  (`--unico` dos veces). Un valor con espacios es un argumento: sin comillas.
- Una entidad se elige con `←`/`→` en el argumento que la nombra (su ayuda dice «Nombre de la
  entidad», o se llama `ENTIDAD`); el formulario empieza en la elegida en Contextos, salvo en los
  que crean una (`scaffold`, `dominio`). Las opciones con valores fijos (`--ide`) también se eligen.
- Una cuarta pestaña (`4`), **Manual**: todos los comandos de `puerto` con su ayuda larga (la de
  `--help`), `↑`/`↓` el comando, `RePág`/`AvPág` el texto.

Escenarios: el formulario de `scaffold` tiene todas sus opciones, cada una con su descripción; un
valor con espacios va entero; la entidad se elige y empieza en la elegida; un obligatorio vacío no
ejecuta; el manual enseña el uso y las opciones de cada comando.

## Fase 36 — Lo que encontró Taller (la 0.31) ✅

**Estado:** ✅ hecha (2026-11-28). Taller (`~/dev/taller`, 2026-11-27) es un taller de bicicletas hecho con la
`puerto 0.31.0` de crates.io, para usar en un proyecto de verdad lo de las Fases 33–35: `puerto nuevo
--db --eventos db --auth local --portada --sin-demo`; Cliente (`email:Email!`, `direccion:Direccion`
compuesto), Categoria (autorreferencia), Pieza (`dinero`, lista pública), Bicicleta, Reparacion (enum
con `empezar`/`terminar`/`entregar`, `piezas:vec:ref:Pieza`, `mecanico_id:ref:opt:Usuario`,
`--generado codigo`, `--por-defecto estado=Recibida`) y Cita (`--propietario solicitante_id`,
`confirmar` con rol y `anular` sin él). Lo escrito a mano: las reglas de las cinco transiciones,
`crear_reparacion` con el `RepositorioBicicleta` (por `casos.rs`, ADR-0029), `generar campo
Reparacion -- horas:i64 nota:opt:String` sobre todo eso, el caso de uso interno
`descontar_stock_pieza` (generado desde la TUI), el consumidor `descontar_stock` y el correo
`bienvenida --tras cliente_creado`. Pasa `task lint`, 533 tests de Rust, 216 de la web y `task
sembrar` de punta a punta (API 8092, worker 8093, Postgres 5434, Mailpit 1025/8025).

Funcionó sin tocar nada: la instalación desde crates.io, `devenv shell` (~10 s), la fusión a tres
bandas de `generar campo` (conservó cada cambio a mano; el test escrito a mano no recibe los campos
y lo dice el compilador, como debe), `casos.rs` intacto tras cada regeneración, el formulario de la
TUI y su ejecución, el `ALTER TABLE` con el valor de las filas que ya existen, y el worker (el stock
baja, el correo llega a Mailpit una vez).

Una pieza y un commit cada una. 36.1 es un arreglo sin cambio de forma: puede salir sola como
0.31.1. Las demás cambian lo generado.

### 36.1 — `generar campo` en un proyecto con devenv ✅

Tras `devenv shell` (lo que recomienda la Fase 34), `generar campo` se cae con el error en inglés de
`std::fs::copy`: «the source path is neither a regular file nor a symlink to a regular file».
`add_field::copy_project` sigue los enlaces simbólicos (`.devenv/profile`, `.devenv/gc/*` apuntan a
directorios del store de nix) y `NOT_COPIED` no tiene `.devenv` ni `.direnv`.

- `copy_project` no copia los enlaces simbólicos (nunca son ficheros de una entidad) y salta
  `.devenv` y `.direnv`, como `target` y `node_modules`.
- Un error de E/S al copiar dice qué ruta y en castellano.

Escenarios: `generar campo` en un proyecto con un `.devenv/` con un enlace a un directorio (y otro a
un fichero) funciona; la copia no lleva `.devenv`.

### 36.2 — El propietario y la lista entera ✅

Con `--propietario`, `obtener_cita` responde 403 a quien no es el dueño, pero `listar_citas` sin
`--rol` da **todas** las filas a cualquiera con sesión (comprobado: Luis lee el motivo de la cita de
Ana, con su dirección). Lo propio está en `GET /mis_citas`; `GET /citas` es para quien gestiona.
`scaffold` no avisa.

Decidido (2026-11-28): **`listar_<plural>` comprueba al propietario como `obtener`**. Pasa a
`auth::owner_checked_use_cases` (salvo si es público o está en `solo_rol`):

- Sin rol, cada uno recibe solo lo suyo: el caso de uso pone `Filtro<Entidad>.<propietario> =
  Some(actor.id_usuario)`, como `listar_mis_<plural>`.
- Con `--rol listar_<plural>=<rol>`, quien tiene todos sus roles recibe todo; el resto, lo suyo.
  Como en `obtener`, el rol sale de la ruta (`Access::route_roles`) y lo comprueba el caso de uso.
- Con `--solo-rol listar_<plural>`, solo el rol: la ruta conserva su `#[requiere_rol]` y el caso de
  uso devuelve todo.
- La web: la lista de una entidad con propietario ya no se esconde del menú ni del panel a quien
  no tiene el rol (`ROLES_LISTA`), salvo con `solo_rol`.
- `obtener`/`actualizar`/`borrar` sin rol siguen dejando pasar solo al dueño: es seguro, y el
  personal pide su `--rol`.
- El worker actúa como `Principal::sistema`, sin filas ni roles: `generar consumidor --usa
  listar_<plural>` de una entidad con propietario se niega y propone un caso de uso interno o
  `--solo-rol` (si no, la lista le llegaría vacía sin avisar).

Escenarios: sin rol, `listar_<plural>` pide al repositorio solo las filas de quien llama; con rol,
quien lo tiene recibe todas y quien no, las suyas; con `solo_rol`, la ruta conserva el
`#[requiere_rol]` y el caso de uso no filtra; un test de rutas de la lista sin rol responde 200 a
quien no tiene ninguno; `ROLES_LISTA` no lista una lista con propietario salvo con `solo_rol`.

### 36.3 — Los tests de una transición, desde un estado que la regla admite ✅

`generar transicion` escribe dos tests del camino feliz que parten de `Madre<E>::aleatorio()` (la
primera variante del enum): el del dominio (`<verbo>.rs`) y el del caso de uso
(`<verbo>_<entidad>.rs`). Al escribir la regla, el aviso («quita el `#[ignore]`») solo nombra el
primero, y el segundo falla con `left: None`, porque compara `resultado.map(|e| e.id).ok()` y se
pierde el código del error.

- Decidido (2026-11-28): la entidad de partida es `Madre<Entidad>::para_<verbo>()`
  (`MadreReparacion::para_terminar()`), un `impl Madre<Entidad>` tras `pruebas` en el propio
  `dominio/src/<verbo>.rs` (el mismo crate: `madres.rs` no se parchea). Devuelve
  `Self::aleatorio()` hasta que la regla pida otra cosa; los dos tests del camino feliz la usan y
  el aviso de `generar transicion` la nombra.
- Las aserciones de los tests generados enseñan el error (`map_err(|e| e.to_string())` contra
  `Ok(id)`, o un `match` con `panic!("{e}")`), aquí y en los demás casos de uso que usen `.ok()`.

Escenarios: tras escribir una regla que rechaza el estado por defecto y cambiar solo
`para_<verbo>`, pasan los dos tests; un fallo del caso de uso enseña su código.

### 36.4 — Los tests de un caso de uso construyen su `Impl` en un sitio ✅

Darle una dependencia a un caso de uso (ADR-0029) obliga a cambiar `<Caso>Impl { … }` en cada uno de
sus tests (siete en `crear_reparacion`). Los tests generados lo construyen con un helper
(`fn caso_de_uso(…) -> <Caso>Impl`), como ya hacen con `repositorio(…)`; así una dependencia nueva es
una línea. `generar campo` tiene que seguir fusionándolos.

Escenarios: el `Impl` aparece una vez por fichero de test; añadir un campo al `Impl` y al helper
compila.

### 36.5 — Un consumidor que escribe, una vez por evento ✅

El correo tiene `puerto_correo::enviar_una_vez` y `correos_enviados`; un consumidor que escribe
(`descontar_stock`) no tiene nada, y una reentrega descuenta dos veces (en Taller queda un
`shortcut:`).

Decidido (2026-11-28): **el mismo compromiso que el correo**. Comprobar, hacer y marcar, sin
transacción común con la escritura: si el worker cae entre la escritura y la marca, una reentrega
repite (lo dice su doc, como `enviar_una_vez`). Cerrar esa ventana pediría que el caso de uso
reciba el id del evento: queda fuera.

- `puerto-nucleo`: el puerto `eventos::EventosProcesados` (`fue_procesado(consumidor, id_evento)`,
  `marcar_procesado(consumidor, id_evento)`; marcar dos veces no es un error) y su doble
  `EventosProcesadosEnMemoria` tras `pruebas`.
- `puerto-eventos`: `procesar_una_vez(procesados, consumidor, id_evento, trabajo) ->
  ResultadoManejo`: ya procesado → `Ack` sin ejecutarlo; el registro no se lee → `Reintentar`;
  el trabajo devuelve su `ResultadoManejo` y, si es `Ack`, se marca (si la marca falla, `Ack` y un
  `error!`: reintentar repetiría la escritura).
- `puerto-sqlx`: `EventosProcesadosPostgres` y `MIGRACION_EVENTOS_PROCESADOS`
  (`eventos_procesados (consumidor, id_evento, procesado_en)`, clave `(consumidor, id_evento)`).
- `generar consumidor --usa …` (los que llaman a casos de uso, los que escriben): la migración la
  primera vez, el campo `procesados: Arc<dyn EventosProcesados>` (de `construir(pool)`), el cuerpo
  dentro de `procesar_una_vez(…, NOMBRE, evento.id, async { … })` y un test de que un evento ya
  procesado no llama a sus casos de uso. Sin `--usa`, como hoy.

Escenarios: `procesar_una_vez` no ejecuta un trabajo ya marcado, marca tras un `Ack`, no marca
tras un `Reintentar` ni un `Descartar`, reintenta si no puede leer; Postgres guarda y lee la marca
y marcar dos veces no falla (`make test/db`); `generar consumidor --usa` escribe la migración una
vez y el consumidor compila y pasa sus tests (compile matrix).

### 36.6 — Menores ✅

- La TUI enseña un campo con objeto valor compuesto como `Direccion Direccion` (el objeto valor y el
  tipo, que coinciden).
- `task test` y `task lint` se paran en la precondición de `web:test`/`web:lint` («Falta
  web/node_modules») en vez de llevar `web:install` como dependencia.
- «Esquema ya escrito; ejecuta: task sqlx:migrate && task sqlx:prepare» sale una vez por migración:
  tres veces en `puerto nuevo` (donde aún no hay base de datos) y seis en el modelo de Taller. Una
  vez por comando, y en `nuevo` va en los siguientes pasos.
- `scaffold` imprime «✓ Hecho. Sin cablear nada a mano.» antes de la línea de su migración.
- Un caso de uso con parámetros además del id (`descontar(cantidad)`) no cabe en `transicion`: se
  hace con `caso-de-uso` y el método del dominio a mano. Anotado, sin pieza: ver si se repite.

### Fuera de alcance (Fase 36)

La web en el navegador (solo sus tests con bun), Kafka y OIDC: Taller no los usa.

## Fase 37 — La CLI acompaña: ayuda en orden, errores como los de rustc, simular, deshacer y actualizar ✅

**Estado:** ✅ hecha (2026-11-28). Sale de una revisión de la CLI (2026-11-28): los errores de un
campo hablan Rust (`Option<i46>`, `DateTime<Utc>`) en vez de la sintaxis que se escribe, un nombre
mal escrito no sugiere el bueno, `generar --help` lista los subcomandos sin orden, no se puede ver lo
que haría un comando antes de ejecutarlo, todo es aditivo (no hay vuelta atrás) y subir de versión
es leer el CHANGELOG a mano. Decisiones de Sergio: **Puerto no hace commits** (se revisa lo local
con `git diff`, y un commit ejecutaría los hooks); actualizar lo hace el agente, con lo que le
prepara la CLI.

Una pieza y un commit cada una.

### 37.1 — `puerto nuevo` deja un repositorio git ✅

Ya lo hace cargo-generate (`git init`, sin commit; dentro de otro repositorio, no). Un test lo fija
para que no se pierda en una subida de cargo-generate.

Escenario: tras `puerto nuevo`, el proyecto tiene `.git/` y ningún commit.

### 37.2 — `generar --help` en orden, con ejemplos ✅

- Los subcomandos de `generar`, por lo que se hace con ellos: `scaffold`, `campo`, `caso-de-uso`,
  `transicion`, `objeto-valor`, `evento`, `consumidor`, `correo`; las capas sueltas (`dominio`,
  `aplicacion`, `repositorio`, `presentacion`, `web`, `web-bloque`); y el mantenimiento
  (`migracion`, `bootstrap`, `snippets`). Los de `puerto`: `nuevo`, `generar`, `deshacer`,
  `validar`, `listar`, `actualizar`, `completions`. La TUI los lee de clap: sale en el mismo orden.
- Un `Ejemplos:` al final de la ayuda de `puerto`, de `generar` y de `scaffold`, `campo`,
  `transicion` y `objeto-valor`; en `scaffold`, `dominio` y `campo`, la tabla de la sintaxis de los
  campos (la de `value_objects.md`).

Escenarios: `generar --help` lista `scaffold` antes que `campo`, `campo` antes que `caso-de-uso` y
`snippets` el último; `generar scaffold --help` lleva `Ejemplos:` y `opt:`.

### 37.3 — Los errores, como los de rustc ✅

Un error de lo que se escribió en la línea de comandos se dice como lo dice rustc: qué falla, dónde
(el argumento, con `^^^` bajo la parte mala), una `ayuda:` con el arreglo cuando lo hay y una
`nota:` con lo que vale. Con colores solo en una terminal y sin `NO_COLOR`.

```
error: tipo desconocido `i46` en el campo `precio`
  --> precio:opt:i46
                 ^^^
  = ayuda: ¿querías decir `i64`?
  = nota: los tipos: String, i64, bool, f64, Uuid, DateTime, map; delante, opt: o vec:
          (nota:opt:String); un objeto valor, Nombre:String, Estado:enum:A/B, Precio:dinero;
          una referencia, ref:Cliente
```

- Los campos tras `--` (`scaffold`, `dominio`, `campo`): sin tipo, un modificador desconocido
  (`otp` → `opt`), un tipo desconocido (en la sintaxis de la CLI, nunca `Option<…>`), un nombre que
  no es snake_case (`Precio` → `precio`).
- Una entidad que no está en `puerto.toml` (todo comando que nombra una que existe): la parecida
  (`Salud` → `Saludo`), o la lista de las que hay, y cómo se crea.
- Un nombre de entidad que no es PascalCase (`producto` → `Producto`) y una acción que no es
  snake_case (`PublicarProducto` → `publicar_producto`).
- `puerto validar`: un tipo desconocido de `puerto.toml` sugiere el parecido del registro
  (`Option<i46>` → `Option<i64>`); y la lista de errores sale una vez (hoy sale dos: la imprime y la
  devuelve).
- El parecido, con Damerau-Levenshtein normalizado ≥ 0,6 (`strsim`, que clap ya compila). No el
  Jaro de las sugerencias de clap: en una palabra de tres letras no mira a los vecinos, e `i46` es
  `i64` con dos cambiadas de sitio.

Escenarios: los cinco de arriba, cada uno con su `ayuda:`; sin parecido, sin `ayuda:` y con la
`nota:`; `validar` sobre un tipo `Option<i46>` sugiere `Option<i64>`; sin terminal, sin códigos de
color.

### 37.4 — `puerto validar --json` ✅

Para un agente: `{"valido": bool, "entidades": n, "errores": […], "avisos": […]}` en stdout, nada
más; sale con error si hay errores.

Escenarios: un proyecto válido da `valido: true` y listas vacías; uno con un tipo desconocido,
`valido: false` y el error en `errores`; un aviso de versión va en `avisos`.

### 37.5 — `puerto generar --simular` ✅

`puerto generar --simular <subcomando> …` (o detrás del subcomando, antes de `--`) copia el
proyecto a un directorio temporal (con las exclusiones de `generar campo`), ejecuta allí el mismo
comando y lista lo que cambiaría: `+ ruta` (nuevo), `~ ruta (+3 −1)` y `- ruta` (borrado). No
escribe nada en el proyecto (tampoco `.puerto/`). La salida del comando solo se ve si falla; sus
preguntas, sí.

Escenarios: simular un `scaffold` deja el proyecto igual y lista `modelo.rs` como nuevo y
`puerto.toml` como cambiado; un comando que falla da su error y no escribe nada; el listado de dos
árboles (nuevo, cambiado con sus líneas, borrado, igual).

### 37.6 — `.puerto/` y `puerto deshacer` (ADR-0032) ✅

Sin commits. Cada `puerto generar …` que cambia algo (también si falla a medias) deja una ficha en
`.puerto/historial/<nnnn>/`: `operacion.toml` (`comando`, `version`) y el antes y el después de cada
fichero que tocó (`antes/<ruta>`, `despues/<ruta>`; un fichero nuevo no tiene `antes`, uno borrado
no tiene `despues`). `.puerto/` lleva su propio `.gitignore` (`*`): es local, como `target/`, y vale
también en un proyecto de antes de esta fase.

`puerto deshacer` revierte la última ficha y la borra; otra vez, la anterior. Por fichero:

- sigue como lo dejó el comando → vuelve a su `antes` (o se borra si lo creó);
- lo cambiaste después → fusión a tres bandas (diffy, como `generar campo`; base: el `despues`):
  tus cambios se quedan y se quita lo del comando;
- no se puede fusionar (un fichero que creó y cambiaste, uno binario, una fusión con conflicto) →
  **no se toca nada** y se dice qué ficheros y por qué. `--forzar` deshace el resto, deja las marcas
  de conflicto en los fusionados y no borra los que creó y cambiaste (lo dice).

Los directorios que quedan vacíos se borran. Si deshace una migración, avisa: la base de datos no se
toca. Sin ficha, «no hay nada que deshacer».

Escenarios: `scaffold` + `deshacer` deja el proyecto como estaba (sin `.puerto/historial/0001`); un
cambio tuyo posterior en un fichero que el comando modificó se conserva; uno en un fichero que creó
hace que se niegue sin escribir nada, y con `--forzar` deshace el resto y lo deja; dos comandos y
dos `deshacer` vuelven al principio en orden inverso; un comando que no cambia nada no deja ficha;
`.puerto/.gitignore` es `*`; deshacer una migración avisa.

### 37.7 — `puerto actualizar`, a través del agente (ADR-0033) ✅

`puerto actualizar` no toca código: lee la versión del runtime del `Cargo.toml` raíz, la compara con
la de la CLI e imprime los pasos y, en orden, las secciones `Breaking` y `Migration Guide` del
CHANGELOG (embebido en la CLI) de cada versión posterior a la del proyecto. Al día, lo dice; un
proyecto más nuevo que la CLI, que se actualice la CLI.

El proyecto generado trae la skill `.claude/skills/actualizar-puerto/SKILL.md`: cuándo se usa (la
pide el usuario o `puerto validar` avisa de la versión) y los pasos (actualizar la CLI, `puerto
actualizar`, aplicar cada guía, subir los `puerto-*`, `puerto generar bootstrap`, `puerto validar`,
`task test`, `task lint`, y que el usuario revise con `git diff`). Su `AGENTS.md` la nombra, para
cualquier agente.

Escenarios: un proyecto de la 0.30 con la CLI 0.32 imprime la 0.31 y la 0.32 (en ese orden) y no la
0.30; al día, ninguna; más nuevo, el aviso; una versión sin `Breaking` ni guía sale como «sin
cambios incompatibles»; `puerto nuevo` escribe la skill.

### 37.8 — La TUI ejecuta las tareas del Taskfile ✅

Una pestaña `Tareas` (entre `Generar` y `Manual`; `1`–`5`): las tareas de `task --list --json`
(nombre y descripción), que se leen al abrirla y tras cada ejecución.

- `↑`/`↓` (`j`/`k`) eligen e `Intro` ejecuta `task <nombre>`.
- `/` abre una línea de comando: filtra por nombre, `Tab` la completa con la elegida, `Intro`
  ejecuta lo escrito si empieza por una tarea (con sus argumentos: `test:dominio -- --nocapture`) y
  si no, la elegida; `Esc` la cierra. Mientras se escribe, las teclas no cambian de pestaña.
- Se ejecuta como un generador: la terminal para la tarea, `Intro` para volver. **`Ctrl+C` para la
  tarea, no la TUI** (`task run` es un servidor): la TUI atiende `SIGINT` mientras vive, y el hijo
  lo recibe con su comportamiento de siempre. Vale también para los generadores.
- Sin `task` en el `PATH`: lo dice (`devenv shell`).

Escenarios: el JSON de `task --list --json` da nombre y descripción; el filtro; `Intro` da la
ejecución de la elegida y la de la línea escrita con sus argumentos; con la línea abierta, `1` se
escribe y no cambia de pestaña; sin `task`, el mensaje.

### Fuera de alcance (Fase 37)

Deshacer una ficha que no es la última; rehacer; un `--json` en `listar` (un agente lee
`puerto.toml`); la posición en `puerto.toml` (`--> puerto.toml:12:5`) de los errores de `validar`;
que `actualizar` ejecute al agente; cuántas fichas se guardan (todas).

## Fase 38 — Los ficheros: `foto:fichero` y `anexos:vec:fichero` (ADR-0034) ✅

**Estado:** ✅ hecha (2026-11-30). Una entidad con una foto, un PDF o unos anexos.
Inspirada en Active Storage (Rails), Storage (Laravel) y `storage` (loco.rs); la comparación, en la
ADR-0034. Decidido con Sergio el 2026-11-30:

- **Un campo, no una entidad.** `foto:fichero` → `Option<Fichero>`, `anexos:vec:fichero` →
  `Vec<Fichero>`. Siempre opcional: la entidad existe antes que su fichero.
- **Una ruta por campo, después de crear la entidad.** Crear y editar siguen siendo JSON y no
  llevan el campo; los ficheros se suben, descargan y quitan por su ruta, con los permisos de la
  entidad.
- **Disco y S3**, elegidos por `FICHEROS_URL`, con `object_store`; S3 tras una feature.

Una pieza y un commit cada una.

### 38.1 — El runtime: `puerto_nucleo::ficheros` y `puerto-ficheros` ✅

- `puerto_nucleo::ficheros`:
  - `Fichero { id: Uuid, nombre: String, tipo_contenido: String, tamano: u64 }` (`Serialize`,
    `Deserialize`, `Clone`, `PartialEq`), y `Fichero::nuevo(nombre, tipo_contenido, tamano)`, que
    le da un id v7, limpia el nombre (el último componente de la ruta, sin caracteres de control,
    255 bytes como mucho, `fichero` si queda vacío) y pone `application/octet-stream` a un tipo
    vacío. `fichero.clave(contexto, campo)` → `"<contexto>/<campo>/<id>"`.
  - `#[async_trait] trait AlmacenFicheros { guardar(&self, clave, contenido: Vec<u8>),
    leer(&self, clave) -> Vec<u8>, borrar(&self, clave) }` (el tipo vive en el `Fichero`, no en el
    almacén) y
    `ErrorFicheros::{NoEncontrado, NoDisponible(String)}`. Borrar una clave que no existe no es un
    error (lo que hace S3).
  - `TIPOS_EN_LINEA` (`image/png`, `image/jpeg`, `image/gif`, `image/webp`, `application/pdf`),
    `fichero.tipo_en_linea()` (el de la lista, nunca la cadena del cliente) y `fichero.en_linea()`.
  - Tras `pruebas`: `dobles::AlmacenFicherosEnMemoria` (con `claves()` para los tests),
    `dobles::MockAlmacenFicheros` y `dobles::MadreFichero` (`foto.png`, `image/png`, 4 bytes).
- El crate nuevo `puerto-ficheros` (`object_store`): `ConfigFicheros::from_env` (`FICHEROS_URL`,
  obligatoria; `FICHEROS_TAMANO_MAXIMO` en bytes, por defecto 10 MiB) con `ErrorConfigFicheros`, y
  `AlmacenFicherosObjectStore::new(&config)`. `file://` admite una ruta relativa (al directorio de
  trabajo) y crea el directorio; `memory://` para probar a mano; `s3://<bucket>` lee las `AWS_*`
  del entorno (`AWS_ENDPOINT` para R2 o MinIO) y solo existe con la feature `s3`. Un esquema
  desconocido, o `s3://` sin la feature, es un error de arranque que dice cuál y qué esquemas hay.
  `s3` firma con ring, no con aws-lc-rs: ring ya está en el árbol de un proyecto (lettre) y no pide
  cmake; reqwest va sin proveedor y el adaptador instala el de ring.
- `runtime.rs` y la release: `puerto-ficheros` entra en la lista de los crates del runtime, tras
  `puerto-nucleo`; el compile matrix lo parchea como a los demás.
- `make test/ficheros` (Docker): el adaptador contra un S3 desechable (S3Mock: MinIO ya no publica
  imágenes).

Escenarios: `Fichero::nuevo` limpia `../../etc/passwd` a `passwd`, un nombre con `\n` y uno de 300
bytes, da `fichero` a un nombre vacío y `application/octet-stream` a un tipo vacío; `clave()`;
`en_linea()` con `image/png` sí y con `image/svg+xml` y `text/html` no; el doble guarda, lee, borra
y da `NoEncontrado`; `ConfigFicheros` sin `FICHEROS_URL`, con un tamaño que no es un número y con un
esquema desconocido. Con `file://` sobre un directorio temporal: guardar, leer, borrar,
`NoEncontrado`, borrar dos veces. `make test/ficheros`: lo mismo contra S3Mock.

### 38.2 — `puerto.toml` y la CLI ✅

```toml
[[entidad.campos]]
nombre = "foto"
tipo = "Option<Fichero>"

[[entidad.campos]]
nombre = "anexos"
tipo = "Vec<Fichero>"
```

- `foto:fichero` y `anexos:vec:fichero` en `scaffold`, `dominio` y `campo`. Los dos tipos entran en
  el registro de tipos (`JSONB` nulable y `JSONB NOT NULL DEFAULT '[]'`).
- Se rechazan, con su `= ayuda:`: `opt:fichero` («un fichero ya es opcional: `foto:fichero`»), `!`,
  `vec:opt:fichero`, y el campo en `--unico`, `--orden`, `--por-defecto`, `--generado`,
  `--ejemplo`, `--textos`, `--privado` y `--propietario`; también en un objeto valor (simple o
  compuesto), en un correo y en una entidad sin CRUD (sin `obtener` ni `actualizar` no hay a quién
  pedir permiso).
- Los casos de uso que salen del campo (`subir_<campo>_<entidad>`, `descargar_<campo>_<entidad>`,
  `quitar_<campo>_<entidad>`) no se listan en `casos_de_uso`. `generar caso-de-uso` y
  `generar transicion` rechazan un nombre que choca con ellos, y `validar` también.
- `validar` comprueba lo mismo que la CLI.

Escenarios: `parse_field_arg` lee `fichero` y `vec:fichero` y rechaza `opt:fichero`, `!` y
`vec:opt:fichero`; `validar` rechaza el campo en cada opción de la lista, en un objeto valor y en un
correo, una entidad sin CRUD con un fichero y un caso de uso que choca.

### 38.3 — Lo generado: dominio, aplicación e infraestructura ✅

- **Dominio.** La entidad lleva el campo, fuera de los props de `new` y de `actualizar` (empieza en
  `None` / `Vec::new()`). Métodos: `cambiar_<campo>(Option<Fichero>) -> Option<Fichero>` (devuelve
  el anterior); en un `vec:`, `anadir_<campo>(Fichero)` (más de `LIMITE_PAGINA_MAXIMO` es
  `Validacion("<campo>_demasiados")`) y `quitar_<campo>(id) -> Result<Fichero, …>` (uno que no
  está es `FicheroNoEncontrado("<campo>")`, `<entidad>.<campo>_no_encontrado`). Con eventos, los
  tres devuelven además `Actualizado`, como `actualizar`; el snapshot no lleva los ficheros.
  `Error<Entidad>` gana `FicheroNoEncontrado(String)` y `AlmacenNoDisponible`
  (`From<ErrorFicheros>`). La madre no cambia: un test pone el fichero en la entidad
  (`entidad.portada = Some(…)`). Un test por regla.
- **Aplicación.** Por campo, tres casos de uso (`use_case/fichero_{subir,descargar,quitar}.tera`,
  un fichero cada uno con su trait, doble, `Impl` y tests), que reciben `repositorio` (y la factoría
  de la unidad de trabajo con eventos) y `almacen: Arc<dyn AlmacenFicheros>`:
  - `subir_<campo>_<entidad>` (`id`, `nombre`, `tipo_contenido`, `contenido: Vec<u8>`, y `actor`
    con auth) → `Fichero`. Un contenido vacío es `Validacion("<campo>_vacio")`. Orden: la regla de
    la entidad, guarda en el almacén, guarda la entidad y luego borra el anterior. Si guardar la
    entidad falla, borra el nuevo; si borrar el anterior falla, `warn` y sigue (queda huérfano).
  - `descargar_<campo>_<entidad>` (`id`, `id_fichero` en un `vec:`) → `(Fichero, Vec<u8>)`. Sin
    fichero (o sin sus bytes en el almacén), `FicheroNoEncontrado`.
  - `quitar_<campo>_<entidad>` (`id`, `id_fichero` en un `vec:`): guarda la entidad y luego borra
    del almacén (mismo `warn`).
  - Permisos: subir y quitar, los de `actualizar_<entidad>` (`--rol`, `--publico`, `--solo-rol`,
    propietario); descargar, los de `obtener_<entidad>`. El almacén caído es `AlmacenNoDisponible`
    (503).
  - Los tests usan `AlmacenFicherosEnMemoria`: el fichero queda bajo su clave, el anterior
    desaparece, un fallo del repositorio no deja el nuevo, el almacén caído y, con propietario, otro
    usuario recibe `Prohibido` sin que se guarde nada.
- **Infraestructura.** `Fila<Entidad>`: `Option<Json<Fichero>>` / `Json<Vec<Fichero>>`, leídos con
  el tipo sobrescrito en el `SELECT`; la columna (`JSONB`; `NOT NULL DEFAULT '[]'` en un `vec:`),
  en la migración de la entidad o en el `ALTER TABLE` de `generar campo`. Un `#[sqlx::test]` guarda
  y relee un fichero y una lista. La siembra y el repositorio en memoria, sin cambios.
- **Cableado.** `cableado::<c>::construir_con_ficheros(…, almacen) -> (CasosDeUso, CasosFicheros)`
  sobre las mismas dependencias (en memoria, el mismo repositorio); `construir` sigue para el
  worker, que no necesita un almacén. Las funciones de `casos.rs` de los ficheros reciben
  `almacen` (ADR-0029). `bootstrap.rs` abre el almacén con `ConfigFicheros::from_env` y
  `AlmacenFicherosObjectStore::new` (sus errores, de arranque). El primer campo `fichero` añade a
  `api` `puerto-ficheros` (con `s3`), a `.env` y `.env.example` `FICHEROS_URL=file://./ficheros`
  y a `.gitignore` `/ficheros`.

### 38.4 — REST ✅

- En el runtime, `puerto_web::ficheros`: `DtoFichero { id, nombre, tipo_contenido, tamano }` (uno
  para todas las entidades: dos `rest_*` con un tipo del mismo nombre chocarían en el OpenAPI),
  `leer_subida(cuerpo, tamano_maximo)`, `tipo_de(peticion)` y la carga `Descarga`.
- `rest/src/ficheros.rs`: `ApiFicheros<Entidad>` (sus casos de uso y `tamano_maximo`), que
  `bootstrap.rs` monta junto a `Api<Entidad>` (`rutas.rs` no cambia). Con el `#[requiere_rol]` y el
  `auth` que toque (38.3):
  - `fichero`: `PUT /<plural>/:id/<campo>` → 200 con el `DtoFichero`; `GET` → los bytes; `DELETE`
    → 204.
  - `vec:fichero`: `POST /<plural>/:id/<campo>` → 201; `GET` y `DELETE`
    `/<plural>/:id/<campo>/:id_fichero`.
- La subida es el fichero tal cual en el cuerpo (`Binary<Body>`, no multipart: el `Upload` de
  poem-openapi lo vuelca a un temporal antes del handler): `Content-Type`, su tipo (poem-openapi lo
  exige); `?nombre=`, su nombre. `leer_subida` corta al pasar de `FICHEROS_TAMANO_MAXIMO`, con o
  sin `Content-Length`: 413 `<entidad>.<campo>_demasiado_grande`; un cuerpo que no se puede leer,
  400 `<entidad>.<campo>_ilegible`.
- Descarga (`Descarga`): en línea solo los tipos de `TIPOS_EN_LINEA`, con ese tipo; lo demás,
  `application/octet-stream` y `attachment`; `filename*=UTF-8''<nombre>` codificado; siempre
  `X-Content-Type-Options: nosniff` y `Cache-Control: private`.
- `Dto<Entidad>` lleva `Option<DtoFichero>` / `Vec<DtoFichero>`; las peticiones de crear y
  actualizar, no. `errores.rs`: `FicheroNoEncontrado` → 404, `AlmacenNoDisponible` → 503.
- Tests de rutas: subir (200 o 201, con su nombre y su tipo), 413 sin llamar al caso de uso, 422
  vacío, una imagen en línea y un HTML como descarga (`nosniff` en los dos), 404, quitar (204), 503
  y, con auth, 401 y 403.

### 38.5 — Web ✅

- `contenedores/ficheros-<k>.tsx` (`ContenedorFicheros<Entidad>`) y su test, que el detalle pinta
  bajo la vista: las llamadas a las rutas (con el cliente tipado: `parseAs: "blob"` al descargar),
  subir y quitar con el permiso de «Editar», y después de cada cambio vuelve a cargar la entidad.
- Con el primer campo `fichero`, una vez: `compartido/ui/fichero.tsx` (`CampoFichero`,
  `CampoFicheros`, solo presentación: la imagen se descarga con la sesión y se pinta con
  `URL.createObjectURL`, que se libera al desmontar; el resto, un enlace de descarga; un
  `<input type="file">` que sube al elegir y «Quitar»), `api/ficheros.ts` (`subida`: el fichero
  como cuerpo, sin serializar) y `pruebas/api-que-apunta.ts`, con sus tests.
- El formulario de crear y editar no lleva el campo. `mensajes.ts`: los códigos de los ficheros, en
  la alerta del campo. La madre de la web: `[]` en cada lista. La API falsa conserva los ficheros
  en un `PUT`, como la API.
- Tests (`bun test`): subir llama a su ruta con su nombre y su tipo; sin permiso no hay subir; una
  imagen se pinta y se libera; un error enseña su mensaje; quitar un fichero de una lista.

### 38.6 — Docs y compile matrix ✅

- Compile matrix: `Documento` con `portada:fichero` y `anexos:vec:fichero` en `FILES` (con web),
  `FILES_AUTH` (descarga pública, subir solo `editor`), `FILES_OWNER_DB` y `FILES_EVENTS_DB`
  (`make test/db`); `generar campo` con ficheros sobre código escrito a mano en `ADDED_FIELDS` (con
  web) y `ADDED_FIELDS_DB` (el `ALTER TABLE`); los snapshots.
- `.claude/rules/contrato.md` (una entrada), `value_objects.md` y `puerto-toml.md` (las filas del
  tipo), el `AGENTS.md` de la plantilla (sección «Ficheros»), la referencia de tipos de la web y el
  CHANGELOG. La ADR-0034, Aceptada.

### Fuera de alcance (Fase 38)

Subir y descargar directo al bucket con URLs prefirmadas (la fase siguiente, sobre el mismo campo y
el mismo puerto); variantes, miniaturas y vistas previas; tipos permitidos y tamaño máximo por
campo; adivinar el tipo por el contenido; limpiar huérfanos y borrar los ficheros con la entidad;
réplica entre motores; GCS y Azure; permisos propios de los casos de uso de un fichero; descargar en
streaming (hoy el contenido pasa por memoria, acotado por `FICHEROS_TAMANO_MAXIMO`).

---

## Fase 39 — El ciclo de la cuenta local: restablecer, verificar, cambiar la contraseña y el perfil (ADR-0035) ✅

**Estado:** ✅ hecha (2026-12-01). Lo que la Fase 16 dejó fuera de las cuentas locales (`--auth local`): quien
olvida la contraseña no puede volver, nadie sabe si un email es de quien lo registró y `/perfil` es
de solo lectura. Inspirada en `mix phx.gen.auth` (Phoenix: una tabla de tokens con su contexto),
el generador de auth de Rails 8 y Fortify (Laravel); la comparación, en la ADR-0035. Decidido con
Sergio el 2026-11-30:

- **La verificación solo se marca.** Quien no ha verificado su email inicia sesión igual;
  `Principal.email_verificado` y `GET /me` lo dicen, y cada proyecto decide qué caso de uso lo exige.
- **Los dos correos salen del caso de uso**, en la misma petición: sin `--eventos` y sin que el
  token pase en claro por el `outbox`.
- **El perfil es el nombre.** Cambiar el email cambia el sujeto de la cuenta y pide verificarlo
  otra vez: otra fase.

Un proyecto sin `--auth local` se genera igual que hoy: ningún snapshot de OIDC ni sin auth cambia.
Una pieza y un commit cada una.

### 39.1 — El runtime: los tokens de un solo uso, revocar todas las sesiones, el email verificado ✅

- `puerto_nucleo::auth`:
  - `#[async_trait] trait AlmacenTokens { emitir(&self, id_usuario: Uuid, uso: &str, vigencia:
    Duration) -> Result<String, ErrorRepositorio>; canjear(&self, token: &str, uso: &str) ->
    Result<Option<Uuid>, ErrorRepositorio> }`. `emitir` sustituye los tokens que el usuario tuviera
    para ese uso (el último enlace enviado es el único que vale); `canjear` lo gasta: devuelve el
    usuario una vez y después `None`, también si es de otro uso o ha caducado.
  - `USO_RESTABLECER = "restablecer_contrasena"`, `USO_VERIFICAR = "verificar_email"`.
  - `AlmacenSesiones::revocar_todas(id_usuario)` y `AlmacenCredenciales::marcar_email_verificado(
    id_usuario)` (marcar dos veces no es un error y conserva la primera fecha).
  - `Principal.email_verificado: Option<bool>` (`con_email_verificado(bool)`): `None` cuando quien
    autentica no lo sabe (OIDC, `Principal::sistema`).
  - Sus dobles: `MockAlmacenTokens`, y los métodos nuevos en `MockAlmacenSesiones` y
    `MockAlmacenCredenciales`.
- `puerto_sqlx::auth`: `TokensPostgres` (el token, `generar_token`; la fila, su `hash_token`, como
  una sesión), `SesionesPostgres::revocar_todas`, `CredencialesPostgres::marcar_email_verificado`,
  y `autenticar` lee `credenciales.email_verificado_en` (`Some(true|false)`).
- La migración de `auth` (la de `crates/sqlx/migrations/` y la de `templates/auth/local/`, iguales
  byte a byte): `credenciales.email_verificado_en TIMESTAMPTZ` y la tabla
  `tokens (hash_token BYTEA PRIMARY KEY, id_usuario UUID → usuarios ON DELETE CASCADE, uso TEXT,
  creado_en, expira_en)` con un índice por `(id_usuario, uso)`. Como las sesiones, los caducados se
  rechazan y no se borran solos.

Escenarios (unitarios): los códigos, `Principal::sistema` y `Principal::new` sin
`email_verificado`, `con_email_verificado`. Contra Postgres (`make test/db`): canjear un token
emitido da su usuario una vez; uno desconocido, uno de otro uso y uno caducado dan `None`; emitir
otro deja sin valor el anterior del mismo uso pero no el de otro uso; la fila no guarda el token;
`revocar_todas` deja en 401 todas las sesiones del usuario y no las de otro; una sesión dice
`email_verificado: Some(false)` y, tras `marcar_email_verificado`, `Some(true)`; marcar dos veces
conserva la fecha.

### 39.2 — Lo generado: los casos de uso, los correos y las rutas ✅

`puerto nuevo --auth local` escribe además, una vez y del usuario desde entonces:

- **Los correos**, como dos `generar correo` (`[[correo]]` en `puerto.toml`, el contexto `correo`,
  Mailpit, `SMTP_URL` y `MAIL_FROM`): `restablecer_contrasena` y `verificar_email`, con el campo
  `enlace: String` y sus plantillas escritas (no las de arranque). `APP_URL=http://localhost:5173`
  en `.env` y `.env.example`: la web a la que apuntan los enlaces.
- **Los casos de uso** (`contextos/usuario/aplicacion/src/`, uno por fichero, con sus tests):
  - `solicitar_restablecimiento { email }`: si hay una cuenta local con ese email, emite un token de
    `USO_RESTABLECER` (`VIGENCIA_RESTABLECIMIENTO`, una hora) y le envía
    `<APP_URL>/contrasena/nueva?token=<token>`. Con o sin cuenta responde `Ok(())`; un fallo del
    envío se registra (`error`) y también responde `Ok(())`: la respuesta no dice qué emails
    existen.
  - `restablecer_contrasena { token, contrasena }`: la longitud primero (sin gastar el token), luego
    canjea el token (`usuario.validacion.token_invalido` si no vale), guarda el hash nuevo y revoca
    todas las sesiones del usuario.
  - `cambiar_contrasena { actor, actual, nueva }`: la longitud de la nueva, la actual contra su
    hash (`usuario.validacion.contrasena_incorrecta`: un 422, no un 401, que haría salir a la web),
    el hash nuevo, revoca todas las sesiones y abre una: devuelve la `Sesion` nueva.
  - `enviar_verificacion { actor }`: si `actor.email_verificado` ya es `Some(true)`, nada; si no,
    emite un token de `USO_VERIFICAR` (`VIGENCIA_VERIFICACION`, siete días) y envía
    `<APP_URL>/verificar?token=<token>`. Un fallo del envío es `ErrorUsuario::CorreoNoDisponible`
    (503, `usuario.correo_no_disponible`).
  - `verificar_email { token }`: canjea (`usuario.validacion.token_invalido`) y marca el email.
  - `actualizar_perfil { actor, nombre }`: el nombre de su `Usuario` (`Usuario::cambiar_nombre`: sin
    espacios alrededor, vacío → sin nombre); `usuario.no_encontrado` si su fila no está.
  - `registrar_usuario` llama a `enviar_verificacion` con la cuenta nueva; si falla, lo registra
    (`warn`) y el registro sigue: el correo se puede reenviar.
- **Las rutas** (`ApiAuth`, `contextos/usuario/rest/src/auth/`): `POST /auth/restablecimiento`
  (`PeticionRestablecimiento { email }`, 204), `POST /auth/restablecimiento/confirmar`
  (`PeticionRestablecer { token, contrasena }`, 204 / 422), `PUT /auth/contrasena` (bearer,
  `PeticionCambiarContrasena { actual, nueva }`, 200 `DtoSesion` / 422), `POST /auth/verificacion`
  (bearer, 204 / 503), `POST /auth/verificacion/confirmar` (`PeticionVerificar { token }`, 204 /
  422) y `PUT /auth/perfil` (bearer, `PeticionPerfil { nombre }`, 200 `DtoMe`); cada una con su
  `Respuesta<Caso>` y un test por estado. `DtoMe.email_verificado` (`emailVerificado`), solo en un
  proyecto local: `GET /me` lo lee del `Principal`.
- **El cableado** (`bootstrap.rs`): `APP_URL` (sin ella, un error de arranque con pista),
  `ConfigCorreo::from_env` + `EnviadorCorreoSmtp`, los dos `EnviadorCorreo<Nombre>Plantilla`,
  `TokensPostgres` y los seis casos de uso; el test de la especificación OpenAPI, con sus dobles.
  `aplicacion_usuario` depende de `dominio_correo`; `api`, de `infra_correo` y `puerto-correo`.
- La sección Auth del `AGENTS.md` raíz: los enlaces, `APP_URL`, que la verificación solo se marca
  (`actor.email_verificado == Some(true)` para exigirla) y que los tokens caducados, como las
  sesiones, se podan a mano.

Escenarios (en `src/tests/auth.rs`, y los tests de cada fichero generado): un proyecto local tiene
los seis ficheros, los dos `[[correo]]`, sus plantillas con `{{ enlace }}`, `APP_URL`, las rutas en
`rutas.rs` y su cableado en `bootstrap.rs`; uno OIDC no tiene nada de esto y su `DtoMe` no cambia.
En el proyecto generado (`make test/full`): cada caso de uso, su camino feliz y cada error (token
inválido sin tocar las credenciales, contraseña corta sin gastar el token, contraseña actual
equivocada, envío fallido); cada ruta, cada estado. `make test/db`: el e2e de la API local sigue de
registro → login → el enlace de verificación (de Mailpit) → `/me` con `emailVerificado: true` →
`restablecimiento` → el enlace (de Mailpit) → contraseña nueva → la sesión vieja es 401 → login con
la nueva.

### 39.3 — La web ✅

- `Cuentas` gana `solicitarRestablecimiento(email)`, `restablecerContrasena(token, contrasena)`,
  `cambiarContrasena(actual, nueva)` (guarda la sesión nueva), `enviarVerificacion()`,
  `verificarEmail(token)` y `actualizarPerfil(nombre)`; `UsuarioActual.emailVerificado` en un
  proyecto local. `pasarelaLocal()` los implementa y `cuentasFalsas()` los dobla.
- Las páginas de acceso nuevas, dentro de `MarcoAcceso`: `/contrasena/olvidada`
  (`PaginaContrasenaOlvidada`: el email y, enviado, el mismo aviso exista o no la cuenta),
  `/contrasena/nueva?token=` (`PaginaContrasenaNueva`: la contraseña nueva; hecha, lo dice y enlaza
  a `/login`) y
  `/verificar?token=` (`PaginaVerificar`: verifica al abrirse y dice «Email verificado» o que el
  enlace no vale). `/login` enlaza «¿Has olvidado la contraseña?».
- `/perfil`, en las dos variantes del hueco `perfil`, pinta `AjustesCuenta`
  (`auth/ajustes-cuenta.tsx`, con su test) en un proyecto local: el aviso «Verifica tu email» con
  «Reenviar» mientras `emailVerificado` sea `false`, el nombre editable y «Cambiar contraseña».
- `auth/mensajes.ts`, los códigos nuevos bajo su campo.

Escenarios (Vitest, en el proyecto generado): cada página y `AjustesCuenta` piden a `Cuentas` lo que
deben y muestran sus errores bajo el campo; `pasarelaLocal()` llama a cada ruta con su cuerpo y
guarda el token de `cambiarContrasena`; el aviso no se pinta con el email verificado.

### 39.4 — Docs y compile matrix ✅

`.claude/rules/contrato.md` (las entradas de `--auth local`), el CHANGELOG, la guía de
`puerto actualizar` para un proyecto local de antes (la migración: la columna y la tabla), los
snapshots, y la ADR-0035, Aceptada.

### Fuera de alcance (Fase 39)

Cambiar el email; limitar los intentos (login, restablecer, reenviar); podar los tokens y las
sesiones caducados; el `email_verified` del token en OIDC; iniciar sesión con un enlace (magic
link); cerrar sesión en los demás dispositivos sin cambiar la contraseña; bloquear el login hasta
verificar (una línea en el login del proyecto).

---

## Fase 40 — Las tareas programadas (ADR-0036) ✅

**Estado:** ✅ hecha (2026-12-01). Un proyecto no tiene cómo hacer algo a
una hora: un resumen cada lunes, recordar lo que vence mañana, podar lo que crece (las sesiones y
los tokens caducados de `--auth local`, que `auth.sql` deja «cosa tuya»; el outbox ya publicado).
Comparada con loco.rs (`scheduler.yaml`), Solid Queue (`config/recurring.yml`) y el planificador
de Laravel; la comparación, en la ADR-0036 (poem-worker no entra: es el adaptador de poem para
Cloudflare Workers). Decidido con Sergio el 2026-12-01:

- **La palabra** es `tarea programada`: `[[tarea_programada]]`, `puerto generar tarea-programada`,
  `worker/src/tareas_programadas/`. `tarea` a secas choca con el Taskfile y la pestaña Tareas.
- **Corren en el worker**, como un bucle más, y el worker deja de exigir `--eventos`: en un proyecto
  `--db` sin eventos, la primera tarea programada lo escribe (sin relay ni consumidores).
- **cron de 5 campos en UTC**, con `--zona <IANA>` opcional por tarea.
- **Con ellas llega `limpiar_registros`**, una tarea programada del usuario como cualquier otra.

Un proyecto sin worker y sin tareas programadas se genera igual que hoy. Un proyecto `--eventos`
gana `limpiar_registros` (snapshots, Tier 1). Una pieza y un commit cada una.

### 40.1 — El runtime: reclamar un disparo, la programación y su bucle ✅

- `puerto_nucleo::programadas`:
  - `#[async_trait] trait TareaProgramada: Send + Sync { async fn ejecutar(&self, programada_para:
    DateTime<Utc>) -> Result<(), Box<dyn Error + Send + Sync>>; }` — `?` vale con cualquier error
    de un caso de uso.
  - `#[async_trait] trait EjecucionesProgramadas: Send + Sync { reclamar(&self, tarea: &str,
    programada_para: DateTime<Utc>) -> Result<bool, ErrorRepositorio>; terminar(&self, tarea,
    programada_para, error: Option<&str>) -> Result<(), ErrorRepositorio>; }`. `reclamar` da `true`
    a quien lo reclama primero y `false` a los demás, para siempre.
  - Su doble, `EjecucionesProgramadasEnMemoria` (feature `pruebas`), compartible entre dos bucles
    (dos réplicas en un test).
- `puerto_sqlx::programadas::EjecucionesProgramadasPostgres`: `reclamar` es
  `INSERT … ON CONFLICT DO NOTHING` (`rows_affected() == 1`), como `solid_queue_recurring_executions`.
  La migración, `crates/sqlx/migrations/scheduled.sql` (`MIGRACION_EJECUCIONES_PROGRAMADAS`) y su
  copia en `templates/infrastructure/`, iguales byte a byte:
  `ejecuciones_programadas (tarea TEXT, programada_para TIMESTAMPTZ, empezada_en TIMESTAMPTZ
  DEFAULT now(), terminada_en TIMESTAMPTZ, error TEXT, PRIMARY KEY (tarea, programada_para))`.
- `puerto_eventos`:
  - `Programacion::new(cron: &str, zona: Option<&str>) -> Result<Programacion, ErrorProgramacion>`
    (`croner` 5, `chrono-tz`): 5 campos (minuto hora día mes día-de-la-semana; `*/5`, `1-5`, `L`,
    `#` sí; segundos no), la zona IANA o UTC. `siguiente(&self, desde: DateTime<Utc>) ->
    Option<DateTime<Utc>>`, estrictamente después de `desde`.
  - `Bucles::tarea_programada(nombre, programacion, tarea: impl TareaProgramada + 'static,
    ejecuciones: Arc<dyn EjecucionesProgramadas>)`; su nombre en `nombres()`, `programada <nombre>`.
    Un `Bucles` sin `relay` ni consumidores es válido (el worker de un proyecto sin eventos).
- El bucle de una tarea programada:
  - Al arrancar calcula el siguiente disparo desde ahora: **los disparos perdidos con el worker
    parado no se ejecutan** (tampoco en loco, Solid Queue ni Laravel).
  - Mira la hora cada segundo, en memoria; solo toca la base de datos al reclamar y al terminar.
  - Llegado el disparo, lo reclama; **solo la réplica que lo reclama lo ejecuta**. Después
    `terminar` guarda el error (`warn`) o nada (`info` con la duración).
  - **Lo que falla no se reintenta**: corre en el siguiente disparo. Para reintentos, la tarea emite
    un evento y lo hace un consumidor (el modelo de Solid Queue: el planificador encola).
  - Si no puede reclamar (la base de datos no responde), no ejecuta y lo intenta en el siguiente
    sondeo **con el mismo disparo**; la pasada cuenta como fallida para `/health/ready`.
  - **En una réplica no se solapa**: los disparos que pasan mientras se ejecuta se saltan (`warn`,
    con su hora), y el siguiente se calcula desde que termina. Entre réplicas no se garantiza
    (Solid Queue tampoco): lo dice el fichero generado.
  - Una ejecución larga no deja el worker como no listo: su bucle late mientras dura.
  - En el apagado, una ejecución en curso tiene `PLAZO_APAGADO`; si no le basta, se corta y su fila
    se queda sin `terminada_en`.

Escenarios (unitarios; el reloj se inyecta): `Programacion` — `0 3 * * *` desde las 02:59 UTC da
las 03:00 de ese día y desde las 03:00, las del siguiente; `0 9 * * *` en `Europe/Madrid` da las
07:00 UTC en verano y las 08:00 en invierno; el cambio de hora (`30 2 * * *` en `Europe/Madrid` el
2027-03-28 y el 2027-10-31) queda fijado en un test con lo que haga croner; 6 campos, una
expresión rota y una zona desconocida son `ErrorProgramacion`. El bucle — un disparo vencido se
ejecuta una vez y se termina; dos bucles sobre las mismas ejecuciones lo ejecutan una sola vez; un
error queda en `terminar` y el siguiente disparo corre; si reclamar falla, no ejecuta y reintenta
el mismo disparo; los disparos de antes de arrancar no corren; los que pasan durante una ejecución
se saltan. Contra Postgres (`make test/db`): reclamar dos veces el mismo disparo da `true` y después
`false`; `terminar` guarda el error.

### 40.2 — Lo generado: `puerto generar tarea-programada` ✅

`puerto generar tarea-programada <nombre> --cron "<expr>" [--zona <IANA>] [--usa <caso_de_uso>,…]`:

- Escribe `[[tarea_programada]] nombre, cron, zona` (sin `zona` si es UTC; `--usa` no se guarda,
  como en `consumidor`), `presentacion/worker/src/tareas_programadas/<nombre>.rs` (del usuario
  desde entonces) y su `pub mod` en `tareas_programadas.rs`, y regenera `generado/registro.rs`
  (también `registro_kafka`): `.tarea_programada("<nombre>", Programacion::new("<cron>",
  <zona>)?, <Nombre>::construir(&pool), ejecuciones.clone())`, con un
  `EjecucionesProgramadasPostgres` para todas. La primera escribe la migración
  `ejecuciones_programadas`.
- El fichero, como un consumidor: `<Nombre>::construir(pool)` y `impl TareaProgramada` con un
  `ejecutar` que solo registra; con `--usa`, un `Arc<dyn …>` por caso de uso sacado de `cableado`
  (lo que hace `generar consumidor --usa`, con el `actor` `Principal::sistema("<nombre>")`). Su
  comentario dice la hora, que una réplica ejecuta cada disparo, que no se recuperan ni se reintentan
  y que entre réplicas se pueden solapar.
- **Sin worker** (`--db` sin `--eventos`), la primera escribe el worker (lo que `--eventos` le da
  hoy, sin el relay, los consumidores, el outbox ni `eventos:descartados`) y `limpiar_registros`
  (40.3). `has_worker` pasa a ser «eventos o alguna `[[tarea_programada]]`». `generar consumidor`
  sigue exigiendo eventos.
- `task programadas:ejecuciones`: las 20 ejecuciones más recientes (`tarea`, `programada_para`, la
  duración, `error`), como `eventos:descartados`.
- Cambiar la hora: se edita el bloque y `puerto generar bootstrap`. Quitarla: el bloque, el fichero
  y `bootstrap`.
- Rechaza (como rustc, con su ayuda): sin `--db` («el worker reclama cada disparo en Postgres»); un
  nombre que no es snake_case o que ya existe; un cron que `Programacion::new` rechazaría (la CLI
  usa `croner` y `chrono-tz` con las mismas opciones; un test recorre los mismos casos); una zona
  desconocida; un caso de uso de `--usa` que no existe (lo de `consumidor`).
- `puerto validar`: el cron y la zona de cada `[[tarea_programada]]`, los nombres, su fichero en
  disco y que el proyecto tiene `db`. `puerto listar`: la sección «Tareas programadas» (`nombre`,
  `cron`, `zona`). `--simular` y `deshacer` funcionan sin más (son genéricos).

Escenarios (estructurales): escribe el bloque, el fichero, el `pub mod` y la línea del registro;
`--zona` y `--usa` llegan al fichero y al registro; en un proyecto sin eventos escribe el worker sin
relay, con `limpiar_registros` y sin `eventos:descartados`; los rechazos de arriba; `validar` señala
un cron roto, una zona desconocida y un fichero que falta; `listar` las muestra. Compile matrix: un
`--db` sin eventos con una tarea programada `--usa`, y uno `--eventos kafka` con una con `--zona`.

### 40.3 — `limpiar_registros` ✅

- `puerto_sqlx::limpiar_registros(pool, antes_de: DateTime<Utc>) -> Result<u64, sqlx::Error>`: borra,
  de las tablas que existen (`to_regclass`), cada una en su sentencia y con un `info` de cuántas
  filas:
  - `sesiones` y `tokens` caducados (`expira_en < now()`: ya no valen);
  - `ejecuciones_programadas` con `empezada_en < antes_de`;
  - `eventos_procesados` y `correos_enviados` anteriores a `antes_de`;
  - del `outbox`, los eventos publicados antes de `antes_de` sin ninguna entrega `pendiente`, y
    antes sus `entregas_eventos`. `descartados` se queda: es para personas.
- Cada worker nace con `[[tarea_programada]] nombre = "limpiar_registros", cron = "0 3 * * *"` y su
  fichero: `const RETENCION` (30 días) y `ejecutar` llama a `limpiar_registros(&self.pool,
  programada_para - RETENCION)`. Es del usuario: puede cambiar la hora, la retención o borrarla.
  `generar tarea-programada limpiar_registros` escribe ese cuerpo (la vía para un proyecto de antes o
  uno `--auth local` sin worker).
- `auth.sql` no se toca: cambiaría el checksum de una migración ya aplicada.

Escenarios contra Postgres (`make test/db`): borra las sesiones y los tokens caducados y deja los
vigentes; deja un evento publicado con una entrega pendiente y uno reciente; borra uno viejo con
sus entregas hechas; sin la tabla `tokens` (un proyecto sin auth) no falla.

### 40.4 — Docs y compile matrix ✅

`.claude/rules/contrato.md` (el worker sin eventos, las tareas programadas, `limpiar_registros`),
`puerto-toml.md` (`[[tarea_programada]]`), `AGENTS.md` (el comando, una línea), el `AGENTS.md`
del worker, el CHANGELOG, la guía de `puerto actualizar` para un proyecto `--eventos` de antes
(`puerto generar tarea-programada limpiar_registros --cron "0 3 * * *"`), los snapshots y la
ADR-0036, Aceptada.

### Fuera de alcance (Fase 40)

Ejecutar una tarea a mano para probarla (`schedule:test` de Laravel); tareas creadas en ejecución
(las dinámicas de Solid Queue); no solaparse entre réplicas (`withoutOverlapping`); segundos en el
cron; recuperar los disparos perdidos; frases en lugar de cron («cada día a las 9»); un worker para
`--auth local` sin eventos al crear el proyecto.

## Fase 41 — En vivo: los cambios, los avisos y la bandeja de notificaciones (ADR-0037) ✅

**Estado:** ✅ hecha (2026-12-01). Un proyecto generado no tiene tiempo real: una lista no se
entera de que otro la cambió, un consumidor no puede decirle nada a quien usa la app y no hay
notificaciones. Comparado con Rails (Action Cable, Solid Cable, `broadcasts_refreshes` de Turbo 8),
Laravel (`ShouldBroadcast`, canales privados, Reverb, Echo, las notificaciones `database` +
`broadcast`), loco.rs (sus canales sobre socketioxide, quitados en la 1.0: «trae tu capa de
websockets de Axum») y digitalia (`ant_backend`: SSE con un `broadcast` de tokio, un
`<F>BackofficeEvent` por feature y la bandeja `notification`, de solo lectura). La comparación, en la
ADR-0037. Decidido con Sergio el 2026-12-01:

- **SSE, no WebSocket.** Solo va del servidor al navegador; el navegador sigue escribiendo por
  REST. HTTP normal (proxies, HTTP/2), y la ruta sale en `openapi.json` con el `EventStream` de
  poem-openapi.
- **Viaja un aviso, no los datos**: `{ tipo: "producto_actualizado", agregado: "producto", id }`, y
  la pantalla vuelve a pedirlo por REST, como `broadcasts_refreshes`. Los campos `--privado`, el
  `--propietario` y los roles los sigue comprobando la API.
- **La palabra** es `en vivo`: `GET /api/en-vivo`, `useEnVivo`, `puerto_web::en_vivo`,
  `AvisoEnVivo`.
- **Las tres piezas**: las pantallas en vivo, los avisos a un usuario y la bandeja de
  notificaciones.

**Cómo cruza de proceso.** El API y el worker son dos procesos (ADR-0018 § 5): un `broadcast` de
tokio, como el de digitalia, no ve lo que pasa en el otro. El aviso viaja por `pg_notify` en la
misma transacción que el outbox, así que llega solo si hay commit; cada réplica del API lo escucha
con un `PgListener` (una conexión por proceso, no por navegador) y lo reparte a sus navegadores
con un `broadcast`. Es el adaptador de Postgres de Action Cable. Vale para los dos transportes
(`db` y `kafka` tienen el outbox en Postgres), así que **todo lo de esta fase pide `--eventos`**.

Un proyecto sin eventos se genera igual que hoy. Uno con eventos gana `/en-vivo` y, con `web/`,
las pantallas en vivo y el aviso flotante (snapshots, Tier 1). Una pieza y un commit cada una.

### 41.1 — El runtime: el aviso, `pg_notify` y `GET /en-vivo` ✅

- `puerto_nucleo::en_vivo`:
  - `AvisoEnVivo { tipo: String, agregado: Option<String>, id: Option<Uuid> }` (serde; un `None` no
    se serializa). `AvisoEnVivo::de_evento(&SobreEvento)`: el `tipo_evento`, el `tipo_agregado` y
    el `id_agregado`.
  - `CANAL_EN_VIVO = "puerto_en_vivo"`, el canal de `LISTEN`/`NOTIFY`.
- `puerto_sqlx`:
  - `TransaccionPostgres::registrar_sobre` hace además `pg_notify(CANAL_EN_VIVO, <el aviso del
    evento>)`, en la misma sentencia que el `INSERT INTO outbox` (un `WITH`): sin ida y vuelta de
    más, y Postgres lo entrega solo con el commit.
  - `en_vivo::escuchar(pool, emisor: broadcast::Sender<AvisoEnVivo>) -> Result<(), sqlx::Error>`:
    abre un `PgListener` sobre el pool, hace `LISTEN` (un fallo aquí es un error de arranque) y
    lanza una tarea que pasa cada notificación al `emisor`. Una que no es un `AvisoEnVivo` se
    salta con un `warn`. Si se corta la conexión, `PgListener` reconecta solo; lo que se notificó
    mientras tanto se pierde (los navegadores no lo saben: lo dice la ADR).
- `puerto_web::en_vivo`:
  - `canal() -> broadcast::Sender<AvisoEnVivo>` (capacidad 256).
  - `ApiEnVivo::new(emisor)` (proyectos sin auth) y `ApiEnVivoConSesion::new(emisor)` (con auth:
    `BearerAuth`, sin sesión `401 auth.no_autenticado`): `GET /en-vivo` →
    `EventStream<DtoAvisoEnVivo>` (`#[oai(rename = "AvisoEnVivo")]`), un `data:` JSON por aviso,
    keep-alive cada 15 s.
  - El flujo de un navegador **termina** cuando se queda atrás (`Lagged`): al volver a conectar
    recarga lo que enseña, así que no hace falta otro mensaje. También termina con
    `senal_apagado()`: el apagado ordenado no espera `PLAZO_APAGADO` por cada navegador abierto.

Escenarios. Unitarios: `de_evento` copia el tipo, el agregado y el id; el JSON no lleva los `None`.
`puerto-web` (`TestClient`): `GET /en-vivo` emite como `data:` un aviso publicado después de
conectar; `ApiEnVivoConSesion` sin token responde 401; un suscriptor que se queda atrás ve terminar
su flujo; la spec lista `/en-vivo` con `text/event-stream`. Contra Postgres (`make test/db`): un
`registrar` con commit llega a un `PgListener` de `puerto_en_vivo` con su aviso, y uno sin commit
no; `escuchar` pasa al `emisor` lo que se notifica y salta lo que no es un aviso.

### 41.2 — Las pantallas en vivo ✅

- `bootstrap.rs` de un proyecto con eventos: `let en_vivo = puerto_web::en_vivo::canal();`,
  `puerto_sqlx::en_vivo::escuchar(&pool, en_vivo.clone())` (con la pista de la base de datos si
  falla) y `ApiEnVivo` / `ApiEnVivoConSesion` en la tupla de `servicio_openapi` (también en el test
  de la spec, sobre un `canal()` sin publicador).
- Web, en un proyecto con eventos (escritos una vez, del usuario):
  - `web/src/api/en-vivo.ts`: `fuenteEnVivo(api): FuenteEnVivo` (`suscribir(oyente) => () =>
    void`). Abre `GET /en-vivo` con el cliente tipado (`parseAs: "stream"`: pasa por el middleware
    bearer, que `EventSource` no deja poner) **una vez para toda la app**, al llegar el primer
    oyente, y la deja abierta mientras dure la app (cerrarla con el último oyente la cortaría en
    cada navegación: la pantalla que se va suelta antes de que suscriba la que llega). Lee los
    `data:`, y si el flujo termina o falla vuelve a
    conectar (1 s, 2 s, 5 s, 10 s y después cada 30 s); al volver, avisa a cada oyente con
    `{ tipo: "reconectado" }`.
  - `web/src/compartido/en-vivo.ts`: `useEnVivo(agregado, recargar, id?)`: llama a `recargar` con
    cada aviso de ese agregado (y de ese `id`, si lo hay) y con `reconectado`. Sin `enVivo` en las
    dependencias (los tests de pantallas no lo dan) no hace nada.
  - `generado/dependencias.ts`: `enVivo?: FuenteEnVivo`, que `crearDependencias` construye.
  - `ContenedorLista<Entidad>` y `ContenedorDetalle<Entidad>`: `useEnVivo("<agregado>",
    <carga>.refrescar)` (el detalle, con su `id`).
- `useCarga` gana `refrescar()`: vuelve a cargar **sin pasar por `cargando`** (la lista no
  parpadea con cada aviso); `recargar()` sigue igual.

Escenarios. `fuenteEnVivo` (con un `fetch` falso): reparte cada `data:` a los oyentes, aunque
llegue partido en dos trozos; una sola petición para dos oyentes; un oyente que se va deja de
recibir; vuelve
a conectar si el flujo termina y avisa `reconectado`. `useEnVivo`: recarga con un aviso de su
agregado, no con el de otro, con el `id` solo el suyo, y con `reconectado`. `useCarga`: `refrescar`
mantiene los datos mientras carga. Estructurales: un proyecto con eventos y web escribe los dos
ficheros, `enVivo` en las dependencias y el `useEnVivo` de los contenedores; uno sin eventos, nada
de esto. Compile matrix: los escenarios con eventos pasan clippy, sus tests y los de la web.
`make test/db`: el e2e de un proyecto `--eventos` abre `/api/en-vivo`, crea un producto por REST y
recibe `producto_creado` con su id.

### 41.3 — Avisos a un usuario ✅

- `AvisoEnVivo` gana `mensaje: Option<String>` (lo que la web enseña) y `para: Option<Uuid>` (el
  `id_usuario`; nunca viaja al navegador). `AvisoEnVivo::para(usuario, tipo, mensaje)`.
- El puerto `puerto_nucleo::en_vivo::AvisosEnVivo` (`async fn avisar(&self, aviso: AvisoEnVivo) ->
  Result<(), ErrorRepositorio>`) y su doble `MockAvisosEnVivo` (feature `pruebas`).
  `puerto_sqlx::en_vivo::AvisosEnVivoPostgres::new(pool)`: `SELECT pg_notify(…)`, sin transacción
  propia. Es lo que usa un consumidor del worker («tu exportación está lista»).
- `ApiEnVivoConSesion` reparte un aviso con `para` solo a esa persona; `ApiEnVivo` (sin auth), solo
  los que no tienen `para`.
- Web: `compartido/ui/avisos.tsx` (`Avisos`), escrito con la primera entidad de un proyecto con
  eventos: cada aviso con `mensaje` sale en un `toast` de daisyUI durante 5 s, con `role="status"`.
  Lo monta `generado/rutas.tsx`: `RutasApp` pinta `<Rutas />` (el `Switch` de siempre) y
  `<Avisos />` (dentro del `Switch`, un hijo sin `path` sería la ruta comodín).
- `presentacion/worker/AGENTS.md` dice cómo: `AvisosEnVivoPostgres::new(pool.clone())` en
  `construir`, y el doble en el test.

Escenarios. `AvisosEnVivoPostgres` contra Postgres: lo que avisa llega a `escuchar`. `puerto-web`:
el aviso `para` otra persona no llega; el suyo, sí; sin sesión, solo los de todos. Web: `Avisos`
enseña el mensaje y lo quita a los 5 s; un aviso sin mensaje no sale.

### 41.4 — La bandeja de notificaciones ✅

Como la de digitalia (`docs/features/notificaciones`), pero genérica: el texto lo escribe quien
notifica, así que la bandeja es del runtime y no un contexto generado. `puerto generar
notificaciones` (pide auth y eventos) la añade a un proyecto.

- `puerto_nucleo::notificaciones`: `Notificacion { id, tipo, mensaje, enlace: Option<String>,
  creada_en, nueva: bool }`, `NotificacionNueva { usuario_id, tipo, mensaje, enlace }` y el puerto
  `Notificaciones`: `notificar(NotificacionNueva)`, `listar(usuario, PeticionPagina) ->
  Pagina<Notificacion>` (la más reciente primero), `contar_nuevas(usuario)`, `marcar_vistas(usuario,
  hasta)` (solo hacia delante), `borrar(usuario, id) -> bool`, `borrar_todas(usuario)`. Su doble.
- `puerto_sqlx::notificaciones::NotificacionesPostgres`: `notificar` inserta y avisa en vivo
  (`{ tipo: "notificacion", mensaje, para }`) en una sentencia. `nueva` es `creada_en >
  visto_hasta`: una marca de agua por usuario, que mueve la web al pintar la bandeja (nunca un
  `GET`). La migración `notificaciones (id, usuario_id, tipo, mensaje, enlace, creada_en)` con
  índice `(usuario_id, creada_en DESC)` y `bandejas (usuario_id PRIMARY KEY, visto_hasta)`, en
  `crates/sqlx/migrations/notifications.sql` y su copia en `templates/infrastructure/`. `usuario_id`
  `REFERENCES usuarios (id) ON DELETE CASCADE`, como `auth.sql`: la bandeja pide auth, así que la
  tabla existe. Borrado físico; `limpiar_registros` no las toca. El aviso lleva `agregado:
  "notificacion"`, así que la web lo escucha con `useEnVivo("notificacion", …)`.
- `puerto_web::notificaciones::ApiNotificaciones` (todas con `BearerAuth`; la bandeja es la del
  `id_usuario` de quien llama): `GET /notificaciones` (paginada), `GET /notificaciones/nuevas` →
  `{ total }`, `POST /notificaciones/vistas { hasta }` → 204, `DELETE /notificaciones/{id}` → 204 o
  404 `notificacion.no_encontrada`, `DELETE /notificaciones` → 204.
- `puerto generar notificaciones`: `[proyecto] notificaciones = true`, la migración, la línea de
  `bootstrap.rs`; con web, `web/src/notificaciones/` (`Campana`: el número de nuevas, «99+», que
  se refresca con el aviso; `PaginaNotificaciones` en `/notificaciones`: las nuevas en otro color,
  borrar una o todas, y la marca de agua al pintarla) y sus tests. La campana va en la cabecera del
  marco: las dos variantes del hueco `marco` con auth ganan la prop opcional `acciones?: ReactNode`,
  que pintan antes de `MenuUsuario`, y `MarcoApp` (generado) pasa `acciones={<Campana />}`; así no
  se parchea ningún fichero del usuario. Un marco de antes, sin la prop, la añade a mano (la guía de
  `puerto actualizar`). Rechaza un
  proyecto sin auth o sin eventos, y uno que ya las tiene. `puerto validar` comprueba que un
  proyecto con `notificaciones` tiene auth y eventos.
- Un consumidor notifica con `NotificacionesPostgres::new(pool.clone())`; el `AGENTS.md` del worker
  lo dice, y que dentro de `procesar_una_vez` una notificación no se repite.

Escenarios. Contra Postgres: `notificar` guarda y avisa; `listar` ordena y marca `nueva` según la
marca de agua; `marcar_vistas` no retrocede; `borrar` de otra persona da `false`; `contar_nuevas`.
`puerto-web` (con el doble): cada ruta, su estado y su 401. Estructurales: el comando escribe lo de
arriba y rechaza lo que debe; `validar`. Web: la campana cuenta y se refresca con el aviso; la
página marca vistas al pintar, borra una y todas. Compile matrix: un escenario con auth, eventos,
web y notificaciones.

### 41.5 — Docs y compile matrix ✅

`.claude/rules/contrato.md` (en vivo, los avisos, la bandeja), `puerto-toml.md` (`notificaciones`),
`AGENTS.md` (el comando, una línea), los `AGENTS.md` del proyecto, del worker y de `web/`, el
CHANGELOG (con su guía para un proyecto con eventos de antes), los snapshots y la ADR-0037,
Aceptada.

### Fuera de alcance (Fase 41)

WebSocket y mensajes del navegador al servidor (chat, «está escribiendo…»); presencia; mandar los
datos (el snapshot) en lugar del aviso; filtrar los avisos de una entidad con `--propietario` para
que solo le lleguen a su dueño (hoy llegan a toda sesión: un id que cambió, sin datos); en vivo sin
eventos; notificaciones por push o por correo (canales de la bandeja); leída una a una; un Redis o
un broker para repartir (Postgres basta hasta que `NOTIFY` sea el cuello de botella, ver la ADR).

---

## Fase 42 — La CLI aprovecha las fases 38–41 ✅

**Estado:** ✅ hecha (2026-12-02); 42.5, la release. Las fases 38–41 dieron al runtime los ficheros,
el ciclo de la cuenta local, las tareas programadas, en vivo y la bandeja, pero la CLI no los conoce
en todas partes: para notificar hay que escribir un consumidor a mano (un correo, en cambio, sale de
`generar correo --tras --para`); la guía de la 0.34 pide copiar unos veinte ficheros de un proyecto
de usar y tirar para tener el ciclo de la cuenta; los snippets no tienen nada de lo nuevo; y
`listar` y la TUI no enseñan el auth, la web, la bandeja ni las tareas programadas. Decidido con
Sergio el 2026-12-02: los nombres `generar notificacion` y `generar ciclo-cuenta`. Una pieza y un
commit cada una.

### 42.1 — `puerto generar notificacion <nombre> --tras <evento>,… --para <campo>` ✅

Como `generar correo --tras --para`, pero a la bandeja: el worker deja una notificación tras un
evento. Es un `[[consumidor]]` normal, así que `puerto.toml`, el registro y `validar` no cambian.

- Pide un proyecto con auth y eventos (el worker); cada evento de `--tras`, declarado. `--para` es
  un campo `Uuid` (obligatorio) del snapshot de **cada** evento que es el `propietario` de su
  entidad o un `ref:Usuario`: el `usuario_id` de la notificación. Cualquier otro se rechaza
  nombrando los que valdrían. Un `ref:opt:Usuario` queda fuera (no siempre hay a quién).
- `<nombre>`, snake_case, es el `tipo` de la notificación; el consumidor es `notificar_<nombre>`
  (`Notificar<Nombre>`), y se rechaza si ya existe (como `generar consumidor`).
- Si el proyecto no tiene la bandeja (`[proyecto] notificaciones`), la instala primero: lo mismo que
  `puerto generar notificaciones`. Todo lo demás se comprueba antes de escribir nada.
- Escribe `[[consumidor]] nombre = "notificar_<nombre>", eventos = [...]`, su `pub mod` y
  `presentacion/worker/src/consumidores/notificar_<nombre>.rs` (del usuario):
  `Notificar<Nombre> { notificaciones: Arc<dyn Notificaciones>, procesados: Arc<dyn
  EventosProcesados> }`; `construir(pool)` con `NotificacionesPostgres` y
  `EventosProcesadosPostgres`; `manejar` decodifica el snapshot de cada evento y, dentro de
  `procesar_una_vez(…, "notificar_<nombre>", evento.id, …)`, llama a
  `notificar(NotificacionNueva::new(<e>.<para>, TIPO, "<Nombre en palabras>"))`, con
  `.con_enlace(format!("/<plural>/{}", <e>.id))` si el proyecto tiene web y la entidad
  `obtener_<e>`. Un fallo de `notificar` es `warn` + `Reintentar`; un payload que no decodifica,
  `descartar(MOTIVO_PAYLOAD_INVALIDO, …)`.
- Sus tests: notifica a `<para>` con el primer evento; una sola vez si el evento llega dos veces;
  descarta un payload mal formado; reintenta si la bandeja no está disponible.
- Como un consumidor con `--usa`: la migración `eventos_procesados` la primera vez, `puerto-nucleo`
  con `pruebas` en las dev-dependencies del worker, el registro regenerado.

Escenarios. Estructurales: escribe el bloque, el fichero y su línea en el registro; la primera
instala la bandeja y la segunda no la vuelve a instalar; sin web, sin enlace; rechaza sin auth, sin
eventos, un `--para` que no es un usuario (un `String`, un `ref:opt:Usuario`, uno que no existe),
un evento no declarado y un nombre repetido. Compile matrix: el escenario `notification` (auth OIDC, `--db`,
eventos, web; `Encargo` con su propietario y un `ref:Usuario`; dos notificaciones).

### 42.2 — `puerto generar ciclo-cuenta [--forzar]` ✅

Lleva el ciclo de la cuenta local (Fase 39) a un proyecto `--auth local` de antes de la 0.34: lo
que hoy es el paso 3 de su guía, a mano.

- Pide `[proyecto] auth = "local"` y se niega si el proyecto ya tiene el ciclo
  (`contextos/usuario/aplicacion/src/solicitar_restablecimiento.rs`).
- Escribe la migración `ciclo_cuenta` (`ALTER TABLE credenciales ADD COLUMN email_verificado_en`,
  la tabla `tokens` y su índice: el SQL de la guía), los dos correos con sus textos si no están
  (`restablecer_contrasena`, `verificar_email`), el dominio, la aplicación y el REST del contexto
  `usuario` como los escribe un proyecto nuevo, `APP_URL` en `.env` y `.env.example` si falta, las
  dependencias de `api` y, con web, los ficheros del ciclo en `web/src/auth/` y `web/src/paginas/` y
  `main.tsx`; después, `generar bootstrap`.
- Lo hace sobre una copia del proyecto (como `--simular`), formateada como el proyecto, y después
  trae los cambios. Los ficheros del usuario que ya existen y cambiarían (bajo `contextos/` y
  `web/src/`, salvo los `lib.rs` y `generado/`) se listan; sin `--forzar`, pregunta en un terminal y
  se niega fuera de él. `puerto deshacer` lo revierte entero.
- No escribe la migración si alguna ya crea `tokens`: el paso 1 de la guía la hace escribir a mano
  antes de subir el runtime.
- La guía de la 0.34 cambia su paso 3 por este comando.

Escenarios. Estructurales: sobre un proyecto local al que le falta el ciclo, lo escribe (el caso de
uso, la migración, el cableado en `bootstrap.rs`, `APP_URL`); no repite la migración del paso 1; se
niega en un proyecto OIDC y en uno que ya lo tiene; sin `--forzar` y sin terminal, se niega sin
escribir nada. A mano (2026-12-02): un proyecto `--auth local` de la 0.33 (crates.io) pasa clippy,
101 tests, los 84 de la web, tsc, biome, dependency-cruiser y `cargo fmt --check` tras
`generar ciclo-cuenta --forzar`.

### 42.3 — Los snippets de lo nuevo ✅

`puerto generar snippets`: `worker-notify` (una notificación dentro de `procesar_una_vez`),
`worker-live-notice` (`AvisoEnVivo::para` con `avisar`), `scheduled-task` (`impl TareaProgramada`)
y, en la web, `web-live` (`useEnVivo` con `refrescar`). Escenarios: los cuatro prefijos están en
los ficheros, y cada snippet de Rust nombra los tipos por la ruta que exporta el runtime.

### 42.4 — `listar` y la TUI enseñan el proyecto entero ✅

- `puerto listar` añade a la cabecera `Auth: <modo>`, `Web: sí`, `Portada: <ruta_app>` y
  `Notificaciones: sí` (cada línea, solo si aplica), y por entidad `ficheros: <campos>`.
- La TUI, en Contextos, añade bajo la lista de entidades un recuadro «Proyecto» con lo mismo
  (base de datos, eventos, auth, web, portada, bandeja) y las tareas programadas con su cron.

Escenarios: el informe de `listar` de un proyecto con todo eso y el de uno sin nada (ninguna línea
de más); en la TUI, el recuadro con una tarea programada.

### 42.5 — Docs y release

`contrato.md`, `puerto-toml.md` (la tabla de lo que escribe cada comando), `AGENTS.md` (una línea
por comando), el `AGENTS.md` del worker (`generar notificacion`), el CHANGELOG, el glosario, los
snapshots y la landing. Después, la 0.34.0 con el crate nuevo `puerto-ficheros`.

### Fuera de alcance (Fase 42)

Una notificación a un `ref:opt:Usuario` o a varios (`vec:ref:Usuario`); el mensaje con datos del
snapshot (es del usuario: edita su fichero); `ciclo-cuenta` con una fusión a tres bandas (no hay
base de la 0.33 con la que fusionar: lo cambiado a mano se recupera del `git diff`).

## Fase 43 — Lo que encontró Puppiter (la 0.34)

**Estado:** hecha el 2026-12-27, en la 0.34.1; 43.5 y lo que quedaba de 43.2 (las pantallas sin su
caso de uso y `scaffold --sin`), en la 0.35 (46.4 y 46.2). Puppiter-puerto (`~/dev/puppiter-puerto`, 2026-12-03) es el clon de Twitter
de `~/dev/puppiter` (Laravel for Rust) rehecho con la `puerto 0.34.0` de crates.io: `puerto nuevo
--db --eventos db --auth local --sin-demo --ruta-app /home`; Puppitero (el alias, `--propietario
usuario_id`), Puppit (`texto:Texto:String`, ≤ 280), Seguimiento (`seguido_id:ref:Usuario`, nadie se
sigue a sí mismo) y Favorito (`puppit_id:ref:Puppit`). Lo escrito a mano: el muro y las fichas
(lecturas que cruzan contextos), el consumidor `avisar_nuevo_seguidor` (un correo) y la web
(inicio, `/@alias`, búsqueda, a quién seguir). Pasa 385 tests de Rust y 192 de la web, y se probó
en Chrome. La lista entera de lo que encontró, en `~/dev/puppiter-puerto/HUECOS-PUERTO.md`; esta
fase arregla los bugs.

Una pieza y un commit cada una. 43.1, 43.3 y 43.4 son arreglos sin cambio de forma (pueden salir
como 0.34.1); 43.2 necesita una decisión y 43.5 cambia lo generado (`!`).

### 43.1 — Dos casos de uso con el mismo nombre en dos contextos ✅

Una entidad `Perfil` en un proyecto `--auth local` genera `actualizar_perfil`, que ya tiene el
contexto `usuario` (el nombre de la cuenta, Fase 39). El test de OpenAPI de `bootstrap.rs` importa
los dobles por su nombre (`use aplicacion_perfil::actualizar_perfil::dobles::MockActualizarPerfil;`
y el de `aplicacion_usuario`), así que no compila (E0252) y con él `task web:sync`. Ni `scaffold`
ni `puerto validar` lo rechazan. Lo mismo pasa con dos entidades que tienen un caso de uso propio
con el mismo nombre (`generar caso-de-uso A ver_muro` y `… B ver_muro`) o con uno que se llama como
uno de `usuario` (`login`, `logout`, `registrar_usuario`…).

- `bootstrap.rs` (y lo demás que genere imports de casos de uso de varios contextos) no depende de
  que los nombres sean únicos: cada API importa sus dobles dentro de su bloque (`let api_perfil = { use
  …; ApiPerfil { … } };`). Por su ruta entera, sin `use`, un nombre largo no cabe en 100 columnas y
  rustfmt deja la sentencia en una línea.
- Repasar `cableado` y el registro del worker por el mismo choque. Repasados: `cableado` va por
  módulos y el registro ya rechaza dos tipos iguales; `--usa` cogía sin avisar el de la primera
  entidad, y ahora un nombre que declaran dos se rechaza diciendo cómo construirlo a mano.

Escenarios: el compile matrix con una entidad `Perfil` en un proyecto `--auth local` (con web)
compila y pasa sus tests, `task web:sync` incluido; dos entidades con el mismo caso de uso propio
compilan.

### 43.2 — Una entidad a la que le falta un caso de uso CRUD ✅ (la unidad de trabajo; `--sin`, en 46.2)

`naming::is_crud_entity` exige los cinco casos de uso CRUD. Si se quita uno de `casos_de_uso` (una
entidad que no se edita: un puppit, un seguimiento), `generar bootstrap` la trata como no CRUD sin
decir nada: quita `uow_factory` de sus `Dependencias` (el `casos.rs` de crear y borrar deja de
compilar), deja de exponer sus eventos y quita sus rutas web, pero sus pantallas siguen en disco
(y llaman al `PUT` que ya no existe). Además, `scaffold` no deja elegir qué casos CRUD genera.

**Por decidir (Sergio):**

- (a) Lo mínimo: `puerto validar` y `generar bootstrap` rechazan una entidad con código CRUD en
  disco (`unit_of_work.rs`, `eventos.rs`) a la que le falta un caso CRUD, con el mensaje que dice
  cuál y por qué.
- (b) Entidades sin todos los casos: lo CRUD de una entidad sale de lo que tiene (la unidad de
  trabajo y los eventos, si escribe: crear, actualizar, borrar o una transición; las pantallas, una
  por caso de uso: sin `actualizar`, sin «Editar» ni el formulario de editar) y `scaffold --sin
  actualizar` no lo genera.

Recomendación: (a) ahora (es un bug: se rompe sin avisar) y (b) como funcionalidad cuando se
repita en otra app.

**Decidido (Sergio, 2026-12-22), con lo de Radagast.** Se ha repetido: su `Mensaje` no tiene crear,
actualizar ni borrar, y `enviar_mensaje` guarda con la unidad de trabajo. (a) rechazaría ese
`puerto.toml`, que hoy funciona porque construye la suya a mano en `casos.rs`. Se hace la primera
mitad de (b) en lugar de (a): una entidad con `unit_of_work.rs` en disco conserva `uow_factory` y
sus eventos, tenga los casos CRUD que tenga (`uses_unit_of_work`, `bootstrap.rs:43`, que también
usan `use_case.rs`, `events.rs`, `transition.rs` y `worker.rs`). Las pantallas sin su caso de uso y
`scaffold --sin`, después.

Escenarios (esa mitad): quitar los tres casos de escritura de `casos_de_uso` y ejecutar `generar
bootstrap` deja un proyecto que compila; un caso de uso propio de esa entidad recibe `uow_factory`;
sus eventos siguen disponibles para `generar evento` y `generar consumidor`.

Hecho: `puerto_toml::read` mira si están los dos `unit_of_work.rs` (dominio e infraestructura) y
`uses_unit_of_work` lo tiene en cuenta. Quien borró los suyos se cablea sin ella, como hasta ahora.
Que compila se comprobó sobre una copia de Radagast: su `mensaje::Dependencias` gana `uow_factory`,
su `casos.rs` compila tal cual, y también usando el campo en lugar de construir la suya.

### 43.3 — El formulario web de una entidad sin campos que se escriben ✅

Con una entidad cuyos únicos campos son el propietario y referencias (`Favorito --propietario
usuario_id -- usuario_id:Uuid puppit_id:ref:Puppit`), `formulario-<e>.test.tsx` declara
`escribir` y no lo usa: `bun run typecheck` falla (TS6133) nada más hacer `scaffold`.

- La plantilla escribe `escribir` solo si algún test lo usa.
- Sin ningún campo que se escriba (`Marca`, solo el propietario), lo mismo en la vista del formulario
  (`valores`, `alCambiar`), en la madre (`peticion()` devuelve `{}`) y en el cuerpo de crear (`{}`).
  `ErrorCampo` y `problema`, solo si algún input los enseña: con solo casillas, tampoco.

Escenarios: el compile matrix web con una entidad así pasa `typecheck`, `lint` y sus tests.

### 43.4 — La web en otro puerto que el 5173: 403 en cada POST ✅

Con el 5173 ocupado, `puerto nuevo` avisa de que `task web:dev` usará el siguiente libre. El proxy
de Vite conserva la cabecera `Origin` (`http://localhost:5174`), la API solo admite los de
`CORS_ALLOWED_ORIGINS` (3000 y 5173) y responde 403 a cada petición que la lleva: el login dice
«http.403».

- El proxy de `vite.config.ts` quita `Origin` de lo que reenvía a `/api`: el navegador ve un solo
  origen, así que en desarrollo no hace falta CORS. (Si no, el aviso de `puerto nuevo` dice que hay
  que añadir el puerto a `CORS_ALLOWED_ORIGINS`.)

Escenarios: con la API en marcha y Vite en otro puerto, `POST /api/auth/login` por el proxy
responde 200; el test de la plantilla que lee `vite.config.ts` lo comprueba.

### 43.5 — El plural de las palabras acabadas en consonante ✅ (en la 0.35, 46.4)

`pluralize` hace `-es` con cualquier consonante: `Puppit` → `puppites` (`listar_puppites`,
`/puppites`, la tabla `puppites`). La RAE: las acabadas en `-l`, `-r`, `-n`, `-d`, `-j`, `-s`,
`-x`, `-y` y `-ch` hacen `-es` (`papeles`, `ciudades`, `relojes`, `paises`, `leyes`); en `-z`,
`-ces`; en cualquier otra consonante, `-s` (`robots`, `chats`, `clubs`, `tickets`, `blogs`).

- `naming::pluralize` sigue esa regla; la tabla de invariables no cambia. Cambia el nombre de la
  tabla y de las rutas de una entidad así: `!` en el changelog (no hay proyectos generados en uso).
  **Ya hay uno en uso** (Radagast, 2026-12-22): sus siete entidades no cambian de plural, pero la guía
  de migración tiene que decirlo.

Escenarios: `puppit` → `puppits`, `chat` → `chats`, `club` → `clubs`, `ticket` → `tickets`;
siguen `ciudad` → `ciudades`, `papel` → `papeles`, `ley` → `leyes`, `lapiz` → `lapices`, `reloj` →
`relojes`, `linea_pedido` → `lineas_pedido`, `analisis` invariable. `make test/mutation` sobre
`naming.rs` sin supervivientes.

### Fuera de alcance (Fase 43)

Los huecos de `HUECOS-PUERTO.md` que no son bugs, para decidir en otra fase: `--propietario` sobre
`ref:Usuario` (con su clave foránea), `--ejemplo` con comas, `generar correo --para` a un
`ref:Usuario` (como `generar notificacion`), la migración `correos_enviados` para un consumidor
escrito a mano, `construir(pool)` que pueda fallar el arranque, `creadoEn` en los DTO, un sitio para
las lecturas que cruzan contextos, el esqueleto de un caso de uso de lectura (sin `uow_factory` ni
`todo!()`), reemplazar la raíz de la app y quitar una entidad de la web.

## Fase 44 — Lo que encontró Radagast (la 0.34)

**Estado:** hecha el 2026-12-27, en la 0.34.1. Radagast (`~/dev/radagast`) es el primer proyecto de Puerto desplegado y en uso: solo
API (`--sin-web --db --eventos db --auth local`), con apps en Kotlin que generan su cliente de
`docs/api/openapi.json`; siete entidades. Lo que falló está reproducido con la `puerto 0.34.0` de
crates.io (2026-12-22), salvo 44.4, que es un aviso. El `uow_factory` que desaparece al quitar los
casos CRUD es 43.2.

Una pieza y un commit cada una. **Orden con la Fase 43:** 44.1 (pierde código del usuario sin
avisar), 43.1, 44.2 (después de 43.1: lleva a los proyectos sin web el mismo test que allí no
compila), 43.2, 44.3 con 43.3 (el mismo fallo, en Rust y en la web), 44.8 (pierde código del usuario, como
44.1), 43.4, 44.4, 44.5 y 44.7. Todo eso puede salir como 0.34.1; 43.5 (`!`), en la 0.35.

**Subir de versión no puede doler (Sergio, 2026-12-22).** Radagast se va a mantener, así que cada pieza
de las fases 43 y 44 se prueba también sobre una copia suya, con la CLI de este checkout:

- `puerto generar bootstrap` no cambia nada que la pieza no diga. Con 44.1, no cambia ni un fichero.
- Nada escrito a mano se pierde ni hay que rehacerlo.
- La 0.34.1 no pide ningún paso a mano: `puerto actualizar` solo compara la minor (`update.rs`), así
  que ni a un proyecto de la 0.34 ni a uno que salte a la 0.35 le enseña una guía de la 0.34.1. Lo que
  la necesite va en la 0.35, o `actualizar` aprende antes a contar los parches.

### 44.1 — `Cargo.toml` raíz: lo escrito a mano no se toca ✅

`sync_workspace_dependencies` (`generators/crates.rs:342`) reescribe con su texto fijo
(`THIRD_PARTY`) las doce dependencias que conoce y borra los comentarios del bloque. La ejecuta casi
todo `generar`. Una `serde_json` con `features = ["preserve_order"]` vuelve a `"1"` sin decir nada: el
proyecto compila y se comporta distinto.

- Una dependencia que ya está se queda como está: versión, features y comentarios.
- Se añade la que un miembro nombra y falta, en su sitio de la lista.
- Se quita la que ningún miembro usa solo si su línea es la que escribió Puerto (con su comentario,
  si es el de Puerto). Si está cambiada o tiene un comentario encima, se queda: Cargo avisa y decide
  el usuario.
- Lo que usa un miembro se lee como TOML: `serde_json.workspace = true` también es un uso.
- Un cambio de versión en `THIRD_PARTY` ya no llega solo a un proyecto: va en la guía de la release.

Escenarios: `serde_json` con `preserve_order` y un comentario encima sobrevive a `generar
caso-de-uso`, `scaffold` y `bootstrap`; una dependencia que falta se añade; una sin usar con la línea
de Puerto se quita, y cambiada a mano, no; ejecutarlo dos veces no cambia nada; los snapshots no
cambian.

### 44.2 — El contrato de la API, también sin web ✅

`bootstrap.tera` escribe el test que exporta `docs/api/openapi.json` solo si `web`. Un proyecto
`--sin-web` con clientes nativos se queda sin contrato: Radagast lo copió a mano
(`presentacion/api/tests/openapi.rs`) y lo amplía con cada entidad. Las dev-dependencies de `api` para
ese test ya se escriben sin web.

- El test se genera siempre, con y sin `web/`.
- Una tarea exporta la spec en todo proyecto (`web:sync` empieza por ella), y sin web el mensaje del
  test y el «Siguiente» de `scaffold`, `campo` y `notificaciones` la nombran en vez de `task web:sync`.
- La tarea se llama `task api:openapi`, como en Radagast (Sergio, 2026-12-22; al glosario).
- En un proyecto que ya existe: el primer `cargo test` escribe el fichero si falta, un test copiado a
  mano sigue pasando, y si el `Taskfile.yml` no tiene la tarea, el mensaje del test dice también el
  comando (`UPDATE_OPENAPI=1 cargo test -p api openapi`).

Escenarios: el compile matrix sin web exporta `docs/api/openapi.json` con auth local, OIDC y sin auth;
el test falla si la API cambia y no se exporta; la tarea lo actualiza.

### 44.3 — El lint de una entidad que solo tiene propietario ✅

`scaffold Marca --propietario propietario_id -- propietario_id:Uuid` no pasa `clippy -D warnings`:
los tests de crear y actualizar declaran `props` y no lo usan (6 errores con eventos, 5 sin ellos). Es
43.3 en Rust.

- `create.tera`, `create_events.tera`, `update.tera`, `update_events.tera` y `owner_tests`
  (`macros.tera`) escriben `props` solo si hay campos que se piden (`asked`); los dos de crear, también
  el import de la madre.
- `routes_crud.tera`: el cuerpo de una petición sin campos es `_cuerpo` en crear y en actualizar.

Escenarios: el compile matrix con una entidad así, con y sin eventos, pasa `clippy` y sus tests.

### 44.4 — `--rol` con propietario: decir quién pasa ✅

Con `--propietario`, `--rol actualizar_mensaje=admin` deja pasar al propietario **o** a un admin; solo
al admin, `--solo-rol`. Está en la ayuda, pero en Radagast se usó lo primero queriendo lo segundo, y el
dueño podía reescribir los mensajes del asistente. Las dos formas son válidas, así que `validar` no
puede rechazarlo.

- `scaffold` y `transicion` terminan con una línea por caso de uso con rol y propietario sin
  `solo_rol`: «actualizar_mensaje: su propietario o admin (solo admin: --solo-rol
  actualizar_mensaje)».

Escenarios: la línea sale con `--rol` y propietario; no sale con `--solo-rol` ni sin propietario.

### 44.5 — Una entidad cuya tabla ya es de Puerto ✅

Visto al hacer 43.1: `scaffold Sesion` en un proyecto `--auth local` pasa `puerto validar`, y
`sqlx migrate run` falla porque la tabla `sesiones` ya la crea la auth. Lo mismo con las demás tablas
de Puerto: `credenciales`, `tokens`, `notificaciones`, `bandejas`, `outbox`, `descartados`,
`entregas_eventos`, `eventos_procesados`, `ejecuciones_programadas` y `correos_enviados`.

- `scaffold` y `validar` rechazan, con `--db`, una entidad cuya tabla es una de esas, y dicen de quién
  es. `sesiones`, `credenciales` y `tokens`, solo con `--auth local`; las demás, siempre: `generar` las
  añade después.
- Un proyecto que ya tiene una (y funciona, porque no usa esa pieza) no se rompe al subir: `validar` lo
  dice como aviso, no como error.

Escenarios: `scaffold Sesion` con auth local se rechaza y no escribe nada; con OIDC o sin auth, no;
`scaffold Notificacion` con `--db` se rechaza; `validar` sobre un proyecto que ya la tiene avisa y
termina bien.

### 44.6 — El test de `Avisos` falla en una máquina cargada ✅

Visto al pasar `make test/full` por partes: «debería quitar el aviso cuando pasa su tiempo» falla 2 de
6 veces con la máquina ocupada (un CI, p. ej.). Su `waitFor(() => expect(nodo).toBeNull())` falla el
primer intento, como debe, pero Bun escribe el DOM entero en ese error: entre 430 y 980 ms de los
1000 de plazo.

- Espera con `waitForElementToBeRemoved`, que no construye ningún error por intento. Es el único
  sitio: los demás `waitFor` con `toBeNull` van negados y reciben `null`.

Un proyecto que ya tiene el test (es suyo) lo cambia si le falla; nada de lo generado depende de ello.

### 44.7 — Más de 16 API no compilan ✅

Visto en Radagast el 2026-12-25, al ir a añadir su entidad 14: `api_expression`
(`generators/bootstrap.rs`) junta en una tupla una API por entidad (las de sus transiciones y sus
ficheros, ya agrupadas), `(api_me, api_usuario)`, `api_auth` y `api_en_vivo`. Radagast lleva 16, y
poem implementa `OpenApi` para tuplas de hasta 16: la 17 es un E0277 en `bootstrap.rs`, que el
proyecto no puede tocar.

- Pasadas las 16, se agrupan de 16 en 16, en tuplas de tuplas (una tupla de API también es una
  `OpenApi`). Con 16 o menos, la misma expresión que antes: `generar bootstrap` no cambia nada.

Escenario: 17 entidades sin casos de uso dan `((api_cosa_a, …, api_cosa_p), api_cosa_q)`.

### 44.8 — `cableado/Cargo.toml`: lo escrito a mano no se toca ✅

Visto el 2026-12-27, al probar 44.3 sobre una copia de Radagast: `regenerate_bootstrap` reescribe
entero `presentacion/cableado/Cargo.toml`. Lo ejecuta casi todo `generar`. `casos.rs` es del usuario
(ADR-0029), pero lo que necesita no cabe en su manifiesto: Radagast pierde `puerto-ficheros`,
`async-trait` y `tracing` (`grabacion/casos.rs`) y `cableado` deja de compilar (E0433). Es 44.1 en otro
fichero, y su `AGENTS.md` lo lleva como un paso a mano tras cada `generar`.

- El manifiesto se parchea, como los de `api` y `worker`: se añade el crate que nombra el `lib.rs`
  generado y falta, al final de `[dependencies]`; lo demás (dependencias, features, comentarios, otras
  secciones) se queda como está. Si no existe, se escribe entero.
- Se quita solo la línea de un crate de un contexto que ya no está en disco ni en `puerto.toml`
  (`--sin-demo`, una entidad borrada): con ella Cargo no carga el workspace.
- Lo que ya está se lee como TOML (`add_crate_dependency`, también para `api` y `worker`):
  `puerto-nucleo.workspace = true` cuenta, y no se añade otra vez.
- La cabecera deja de decir que es GENERADO; los `AGENTS.md` lo pasan a «Parcheados». Un proyecto que ya
  existe conserva la suya.

Escenarios: `puerto-ficheros` con un comentario encima, una dependencia con features y un
`[dev-dependencies]` sobreviven a `bootstrap`, `scaffold` y `generar caso-de-uso`; un contexto nuevo se
añade; los crates de uno borrado se van, y los de `correo`, que no es una entidad, no; ejecutarlo dos
veces no cambia nada; sobre la copia de Radagast, `generar bootstrap` no cambia ni un fichero.

### Fuera de alcance (Fase 44)

- `--auth local` sin registro, correo ni restablecer (una casa, una herramienta interna): Radagast los
  quitó a mano. Es una funcionalidad; se decide cuando lo pida otra app.
- `scaffold --sin <caso>`: es 43.2 (b), hecho en 46.2. A favor: unas 13 de las 51 operaciones de Radagast no las usa
  ninguna app, y `Recuerdo` (un texto) son unas 3.100 líneas, la mitad tests.
- El tiempo y el tamaño de compilación (37 crates, `target/` de 75 GB): la forma es la ADR-0023, y lo
  acumulado lo libera `cargo clean`. Sin medir cuánto es de Puerto.

---

## Fase 45 — Las pruebas de Puerto, en minutos y no en una hora ✅

**Estado:** hecha el 2026-12-27. Sergio, 2026-12-27: «el feedback loop es lentísimo». Medido ese día en su máquina
(16 hilos, 15 GB): `make test` 56 s, `make test/full` 17 min y `make test/db` 21 min. Cerrar una pieza de
Tier 1 eran 40 minutos. Después, si cambia todo lo generado: `make test` 17 s, `make test/full` 1 min 45 s y
`make test/db` 3 min 15 s.

Dónde se iba: en `test/full`, 30 tests de 1474 son el 86 % del tiempo, y en `test/db`, 22 de 93 son el
99 %. Cada uno compilaba un proyecto entero en un `target` nuevo que borraba al acabar, con las mismas
dependencias una y otra vez: 32 s de cargo en frío para un proyecto que sobre un `target` ya usado por
otro tarda 6. En `make test`, dos tercios eran Tera y cargo-generate compilados sin optimizar.

### 45.1 — Las dependencias, optimizadas

`[profile.dev.package."*"] opt-level = 1` en el `Cargo.toml` raíz. No cambia lo que tarda recompilar
Puerto (3 s); las dependencias se compilan una vez más despacio (155 s). El nivel 3 no gana nada.

### 45.2 — Los `target` sobreviven al escenario

- `target/compile-matrix/targets/<n>`: uno por escenario a la vez, el primero libre (un `flock`), para la
  matriz y los e2e. Se conservan entre escenarios y entre ejecuciones; `cargo clean` los borra.
- Antes de usarlo, `cargo clean --workspace` desde el proyecto: dos proyectos tienen los mismos crates en
  las mismas rutas relativas y cargo solo los distingue por la fecha. Sin eso, un escenario podría pasar
  con el código de otro.
- Sin información de depuración ni compilación incremental: solo pesan.

### 45.3 — Lo que ya pasó y no ha cambiado no se repite

- La huella de un proyecto generado: todos sus ficheros (con el `Cargo.lock` recién resuelto, así que una
  versión nueva de una dependencia cuenta), los crates del runtime, `rustc`, `bun` y
  `project_checks.rs`. Al pasar, se guarda en `target/compile-matrix/green/<escenario>`; con la misma
  huella, el escenario se salta y lo dice.
- La fecha de las migraciones no cuenta: es lo único que cambia de una generación a otra.
- En CI (`CI` puesto) nunca se salta. Los e2e tampoco: prueban comportamiento, no solo lo generado.
- Para repetirlo todo: `rm -r target/compile-matrix/green`.

Escenarios: el mismo proyecto generado más tarde tiene la misma huella, y con una línea distinta, otra;
una plantilla rota hace fallar sus escenarios aunque la matriz acabe de pasar; un escenario que falla no
deja huella (estos dos, probados a mano rompiendo `application/create.tera`).

### 45.4 — Menos proyectos, cada uno con más

La matriz generaba 41 proyectos, varios para probar un solo tipo de campo, y cada uno repetía en su
snapshot todo lo que no cambia. Cada entidad es un contexto con sus crates, así que diez entidades en un
proyecto prueban lo mismo que diez proyectos: un import sin usar en una sigue fallando en su crate. Loco,
con el mismo problema, compila 7. Quedan 14:

| Proyecto | Lo que reúne |
|---|---|
| `every_type` | los tipos y los objetos valor (uno por entidad: el enum como único `String`, el `Uuid` suelto…), el mismo caso de uso en dos contextos (43.1), los bloques de web sin auth |
| `references`, `files`, `mail` | como estaban; `files` sin demo y `mail` sin web |
| `references_auth` | auth OIDC con web en memoria: referencias a usuarios, `Marca` y `Favorito` sin nada que escribir (44.3), ficheros con roles |
| `web_blocks` | la portada y los bloques con auth |
| `postgres_every_type` | cada tipo de columna, referencias y una tarea programada sin eventos |
| `events_all`, `kafka_all` | unidades de trabajo, consumidores, correos; con ficheros y referencias el primero, con tarea programada el segundo |
| `events_fresh`, `web_blocks_local` | recién creados: el worker sin consumidores; cuentas locales sin ningún rol |
| `auth_db`, `auth_local`, `auth_oidc_events` | las reglas de acceso, las referencias y los ficheros con propietario en Postgres; las cuentas; las notificaciones |

Aparte siguen los que editan el proyecto a mano (`generar campo`, la regla de una transición, el flujo por
capas) y los e2e.

Escenarios: ninguna línea que vigilaban los 40 snapshots se pierde salvo por el nombre de la entidad o el
ancho de la línea (comparado al fusionarlos). De 40 líneas de plantilla borradas a propósito, los snapshots de
antes cazaban 37 y los de ahora las mismas.

### 45.5 — Las líneas que no vigilaba nadie

De las 40 líneas borradas, dos no las veía ningún test. Las cubren campos nuevos en proyectos que ya se
compilaban:

- `value_object_macros.tera:120`, el test de un objeto valor compuesto sin textos obligatorios: `Medidas
  { ancho, alto }` en `every_type`.
- `detail_view.tera:61`, el enlace de un `vec:ref` que no cabe en una línea: `references` llama
  `EnvioCertificado` a su `Envio`, con `anteriores:vec:ref:EnvioCertificado`.

El segundo destapó un fallo de Puerto: con un plural de 15 letras o más (`/ordenes_trabajo`), el enlace
«Cancelar» del formulario pasaba de las 100 columnas y el proyecto no pasaba su `task web:lint`; lo mismo
en el test del formulario de una autorreferencia. Los dos se parten como los demás (`fits`).

### 45.6 — El texto generado, solo en los snapshots

Unas 2.350 comprobaciones `contains` de `crates/cli/src/tests/` buscaban en lo generado un texto que ya está
en un snapshot. Un cambio querido obligaba a corregirlas a mano y no detectaban nada más: de las 40 líneas
borradas en 45.4, los demás tests vieron 8, y solo una que no vieran los snapshots.

- Se quitan las que repiten un snapshot. Se quedan los tests de lógica (errores, `--forzar`, `generar
  campo`, `deshacer`, lo que un comando conserva) y los que vigilan algo que ningún escenario genera.
- Antes de quitar una, se rompe lo que vigilaba: cada trozo de plantilla del que salía su texto se borra,
  uno a uno, y tiene que fallar un snapshot. Lo que escribe Rust tiene que estar tal cual en uno.
- Con ellas se van las funciones de los generadores que solo usaban los tests.
- Cada snapshot pasa además `puerto validar`, que varios de los tests quitados comprobaban sueltos.
- Lo que solo vigilaba un `contains` y cabía en un escenario se ha añadido a uno que ya había: un consumidor
  y una tarea sin `--usa`, una transición con evento sin auth y una tarea con zona sin eventos.
- Los snapshots esconden la versión de una migración: su orden y que no salga dos veces lo siguen mirando
  tests sueltos.
- Quedan 865 `contains` (eran 2.319) y 737 tests rápidos (eran 1.010): rechazos, lo que un comando conserva,
  y lo que va en la plantilla estática, en `sembrar.sh`, en los snippets o en formas que ningún escenario
  genera.
- La regla, en `.claude/rules/testing.md` § Los tests de Puerto.

### 45.7 — Las pantallas de una entidad de nombre largo pasan el lint ✅

45.5 arregló el enlace «Cancelar» y no miró las demás líneas. Con una entidad de cada ancho, de 5 a 27
letras, Biome partía 24 líneas de las pantallas y sus tests: con `--propietario`, la lista o su test, desde 11
(`OrdenTrabajo`); sin él, las vistas, desde 14. Es solo formato: el proyecto compila, pero su
`task web:lint` falla recién generado.

- La plantilla escribe cada forma de la línea, de la más compacta a la más partida, en un bloque
  `{% filter first_that_fits %}` con `<or>` entre ellas, y se queda la primera que cabe en 100 columnas
  (`render.rs`). Así el texto no se repite en Rust, como pasa con las marcas `…_inline` de `web.rs`.
- `references_auth` gana `ReparacionElectrodomestico`, con propietario y rol para crear: el proyecto pasa
  por Biome. Los demás snapshots no cambian.

Lo demás que alarga una línea (en la 0.34.2), medido igual, de 5 a 27 letras: lo que añaden una transición, una
referencia, un fichero y un enum, y además un nombre de campo largo o una fecha opcional. Tres fallos no
pedían un nombre raro:

- Con propietario, rol para actualizar y un fichero, el detalle escribía `editable={(propio || …)}`, con
  unos paréntesis que Biome quita, se llame como se llame la entidad.
- `fecha_prevista_de_entrega` partía el `onChange` de su input en cualquier entidad.
- Una referencia a sí misma, de 11 a 14 letras: el formulario medía la carga de la lista, que la llama
  `objetivos`.

El arreglo:

- `cell` (`render.rs`) escribe `<td>{…}</td>`: el valor de un enum o de un opcional se parte por su `??` o
  su `? :`, no por la etiqueta.
- `references_auth` gana `PresupuestoReparacion` (enum, fichero, referencia larga, transición, propietario
  y rol) y `OrdenTrabajo` (referencia a sí misma, fecha opcional de nombre largo).

Fuera de alcance: los nombres de más de 27 letras, y el bloque `escaparate/tarjetas` de una entidad de más de 20
letras, donde Biome parte el `.map(` y sangra la tarjeta entera. `bun run format`, en `web/`, los arregla.

## Fase 46 — Menos código por entidad y un límite en el login (la 0.35)

**Estado:** hecha y publicada como 0.35.0 el 2026-12-27 (aprobada por Sergio ese día). Sale de repasar Puerto como marco: una entidad de dos
campos escribe unas 2.800 líneas y toca 48 ficheros, y el login de `--auth local` admite tantos intentos como
quepan. Cuatro piezas, un commit cada una. Las cuatro cambian lo generado, así que van en una minor con su
guía de migración; ninguna obliga a tocar una entidad que ya existe.

### 46.1 — Un límite de intentos en el login ✅

`POST /auth/login` comprueba cuantas contraseñas le manden. El hash argon2id y los 12 caracteres mínimos
frenan, pero nada para a quien prueba una lista de contraseñas filtradas contra un email.

- Un email tiene 10 intentos cada 15 minutos, contando desde el primero. Pasados, el login responde `429
  auth.demasiados_intentos` sin mirar la contraseña, aunque sea la buena. Un login que entra borra la cuenta.
- Se cuentan igual los emails sin cuenta: el 429 no delata cuáles la tienen.
- La regla (cuántos y en cuánto tiempo) está en `login.rs`, que es del proyecto. El runtime solo cuenta:
  `AlmacenIntentos` (nucleo) con `registrar(email, ventana) -> u32`, los que lleva con este, y `borrar(email)`;
  `IntentosPostgres` (sqlx) lo hace en una sentencia, antes de comprobar la contraseña, así que mil
  peticiones a la vez no pasan del límite.
- La tabla `intentos_login` guarda el SHA-256 del email, no el email: quien se equivoca de campo escribe ahí
  su contraseña. `limpiar_registros` la poda.
- Por qué el email y no la IP, en la ADR-0038.
- Un proyecto local de antes compila y funciona sin él: `bootstrap.rs` cablea los intentos cuando `login.rs`
  usa `AlmacenIntentos`. Los pasos para añadirlo, en la guía de la 0.35. `generar ciclo-cuenta` (de antes de
  la 0.34) lo trae, con su migración.

Escenarios: el intento 11 dentro de la ventana responde 429 y no llega al hasher; el 10 todavía se comprueba;
entrar borra la cuenta y equivocarse no; con el almacén caído, 500 y no se comprueba nada. En Postgres: cuenta por
email, vuelve a 1 pasada la ventana, veinte a la vez suman veinte. `bootstrap.rs` no nombra los intentos en un
proyecto cuyo `login.rs` no los usa. El e2e del proyecto local: diez contraseñas malas y la buena, 429.

### 46.2 — `scaffold --sin <casos>` ✅

La segunda mitad de 43.2 (b): `puerto generar scaffold <Entidad> --sin actualizar,borrar [-- <campos>]` no
genera esos casos de uso.

- Admite `crear`, `actualizar` y `borrar`, separados por comas, con el verbo o con el nombre entero
  (`actualizar_producto`). `obtener` y `listar` se generan siempre: de ellos cuelgan la lista, el detalle, las
  etiquetas de las referencias y los selects. Otro nombre se rechaza diciendo los tres que valen.
- Lo que deja de escribir: `aplicacion/src/<caso>.rs`; su handler, su petición y sus tests en `rest_<c>`; su
  línea en `casos_de_uso` y, con ella, su cableado. En la web: el enlace «Crear», el botón «Editar», el botón
  «Borrar» con su diálogo, la ruta del formulario que ya no se usa y `EnlaceCrear<E>` si no hay `crear`. Sin
  `actualizar`, el formulario solo crea (y no lleva los campos `por_defecto`); sin `crear`, solo edita; sin los
  dos, no hay formulario.
- El dominio y la infraestructura no cambian: `actualizar()`, `borrar()`, la unidad de trabajo y los eventos
  son lo que usan los casos de uso propios y las transiciones que ocupan el sitio del CRUD (`enviar_mensaje`).
- El bloque es la fuente de verdad: un re-scaffold, `generar campo` y las capas sueltas escriben los casos CRUD
  que dice `casos_de_uso`. Para recuperar uno, se añade ahí y `scaffold --forzar`.
- `--sin` sobre un caso que el bloque ya tiene se rechaza: Puerto no borra ficheros en los que has podido
  escribir. El mensaje dice cómo: `puerto deshacer`, o quitarlo a mano.
- `generar caso-de-uso` no admite el nombre de un caso CRUD que la entidad no tiene: dejaría en su sitio un caso
  de uso sin la forma que esperan las rutas y la web.
- «Entidad CRUD» pasa a ser la que tiene `obtener` y `listar`: se puede referenciar, admite transiciones y
  campos nuevos, y tiene pantallas. Un campo `fichero` pide además `actualizar`: subir lleva sus permisos.
- La unidad de trabajo sigue la regla de 43.2 (los cinco casos, o sus ficheros en disco): una entidad de antes sin
  ella se cablea como hasta ahora.

Escenarios: la matriz con entidades sin `actualizar`, sin `crear`, sin `borrar` y sin ninguno de los tres, con auth
(propietario, roles), referencias, un campo `por_defecto` y una transición sobre la que no tiene ninguno, compila y
pasa sus tests y los de la web; con eventos, un caso de uso propio de una entidad sin escrituras recibe
`uow_factory`; un re-scaffold y `generar campo` no los devuelven; se rechazan `--sin obtener`, un nombre
desconocido, uno que el bloque tiene y un `fichero` sin `actualizar`, sin dejar nada escrito.

### 46.3 — Las respuestas de la API, compartidas ✅

Cada entidad escribe en `respuestas.rs` cinco enums de respuesta y sus `from_status`, unas 170 líneas que solo
cambian en el nombre; cada transición, otro.

- `puerto_web::respuestas`: `Creado<T>` (201), `SinContenido` (204) y un error por operación, `ErrorCrear`,
  `ErrorObtener` (`ErrorBorrar` es un alias), `ErrorListar` y `ErrorActualizar`, que se construyen del
  `(StatusCode, Json<RespuestaError>)` de `a_respuesta_error`. Un estado que el tipo no documenta es 500.
- Los handlers CRUD y los de las transiciones responden `Result<…, Error…>` y llaman al caso de uso con
  `.map_err(a_respuesta_error)?`. Una entidad nueva no tiene `respuestas.rs`.
- `#[requiere_rol]` entiende un handler que responde un `Result` y uno con un enum propio con `from_status`.
- El 503 queda documentado en todas las rutas. ADR-0039.
- Los snippets `poem-endpoint…` usan estos tipos; `poem-response-enum` queda para una ruta con estados propios.
- No se tocan: las rutas de los ficheros (400, 413), las de `/auth/*` y el demo `Saludo`, que tienen sus propios
  estados.
- Una entidad de antes sigue como está. `scaffold --forzar` sobre ella deja su `respuestas.rs` sin usar: puede
  tener enums de rutas del usuario.

Escenarios: cada tipo responde los estados que documenta y 500 en los demás; el 403 de `#[requiere_rol]` en un
handler que responde un `Result`; un error lleva las cabeceras CORS; los proyectos de la matriz pasan sus tests de
rutas de siempre; `generar campo` sobre una entidad de la 0.34 se fusiona igual que con la 0.34.

### 46.4 — El plural de las palabras acabadas en consonante ✅

La especificación es 43.5. Ninguna entidad de Radagast cambia de plural; una que cambie (`Ticket`, `Club`) se
renombra a mano, y la guía dice qué.

### Aplazado: macros en el `nucleo/` del proyecto

Se midió el 2026-12-27: `macro_rules!` en el crate `nucleo` de cada proyecto (del desarrollador, no de Puerto)
para el id, los enums y el contrato del repositorio quita unas 120 líneas por entidad. Compila, pasa sus tests
y los errores se entienden, pero mete otra forma de leer el dominio a cambio del 4 % del código. Se retoma si Rust
estabiliza los `derive` con `macro_rules!` (rust-lang/rust#143549) o si una app real dice que ese código le
estorba.

## Fase 47 — Capa a capa: una entidad a medias no rompe el proyecto ✅

**Estado:** hecha y publicada como 0.35.1 el 2026-12-27 (aprobada por Sergio ese día). Sale de Despensa (una app hecha sin `scaffold`, con la 0.33) y
de repetir su camino con la 0.35. `dominio → aplicacion → repositorio → presentacion → web`, seguido y en ese orden,
funciona; en otro orden, o con otro comando en medio, no:

- `presentacion` antes que `repositorio`: nadie cablea la entidad. `repositorio` sugiere `generar presentacion`, que ya
  está, y tras `generar web`, `puerto validar` da el proyecto por bueno con una API que no sirve sus rutas.
- Con una entidad a medias, `scaffold` de otra, `caso-de-uso`, `transicion` o `evento` reescriben el cableado con
  crates que no existen: Cargo no carga el workspace, ni siquiera para lo que ya funcionaba.
- `caso-de-uso` antes de `aplicacion`: «No such file or directory», con el caso de uso ya en `puerto.toml` y un
  directorio sin `Cargo.toml` que tampoco deja cargar el workspace.
- Con `--db`, `campo` antes de `repositorio` escribe un `ALTER TABLE` anterior al `CREATE TABLE`: las migraciones fallan.
- `puerto validar` sale con 1 tras cada capa, aunque todo vaya bien.

### 47.1 — El cableado, solo con lo que está en disco ✅

- `regenerate_bootstrap` no añade una entidad a la que le falta un fichero que el cableado importa. La que ya estaba
  cableada sigue: si se borró un fichero suyo, el compilador tiene que decirlo, y no perderse sus rutas en silencio.
- Lo mismo en `web/src/generado/*` con las pantallas.
- Los `eventos.rs` y el registro del worker salen, como hasta ahora, del manifiesto entero.
- `generar bootstrap` ya no se niega por una entidad a medias: cablea las demás y avisa. Sí por una sin código o con un
  fichero borrado; con `--permitir-faltantes`, lo escribe sin ella.

Escenarios: con una entidad que solo tiene dominio, `scaffold` de otra cablea la otra y no nombra la primera ni en
`cableado`, ni en `api`, ni en `web/src/generado/`; un fichero borrado de una entidad cableada no la descablea.

### 47.2 — Cada capa cablea si es la última, y dice la que falta ✅

- `generar aplicacion|repositorio|presentacion|web` terminan igual: si ya están todas las capas de la API, regeneran el
  cableado; y «Siguiente:» sale de lo que falta en disco, no de un orden fijo. Al cablearse, lo que cambia es la API:
  la pista de `task web:sync` o `task api:openapi`.

Escenarios: en los dos órdenes de `repositorio` y `presentacion`, lo generado capa a capa es byte a byte lo que escribe
`scaffold` (con db, eventos, auth y web), salvo el orden de los crates en el `Cargo.toml` raíz.

### 47.3 — `puerto validar` distingue una entidad a medias de una rota ✅

- A medias (tiene dominio, le faltan capas enteras y nada generado la nombra): un aviso con las capas que faltan y el
  comando siguiente. Sale con 0.
- Con todas sus capas y sin cablear, o con pantallas que `rutas.tsx` no monta: un error, con `puerto generar bootstrap`.
- Lo demás sigue siendo un error: una entidad sin código, un fichero borrado, una cableada a la que le falta algo.

### 47.4 — `caso-de-uso` y `campo` sobre una entidad a medias ✅

- `generar caso-de-uso` sin crate de aplicación se niega antes de escribir nada, con el comando que falta.
- `generar campo` con `--db` y sin repositorio no escribe migración: el `CREATE TABLE` de `generar repositorio` ya lleva
  el campo. Sin cablear, tampoco dice que la API cambió.

### 47.5 — Dos entidades a medias, una que referencia a la otra ✅

- La referencia a una entidad con dominio y sin tabla sugiere `generar repositorio`, no `scaffold`, que lo reescribiría.
- El detalle de `Cliente` no importa el enlace para crear un `Pedido` hasta que existe: lo añaden las pantallas de
  `Pedido`, como ya hacían.

Escenario: `Cliente` y `Pedido` (`cliente_id:ref:Cliente`), con sus capas intercaladas, acaban como con dos `scaffold`.

### Fuera de alcance (Fase 47)

Lo demás que encontró Despensa: el conflicto de `generar campo` cuando el usuario añadió tests justo donde va el nuevo;
`consumidor --usa` no añade `dominio_<c>` al worker; el `todo!()` de `caso-de-uso`; `--textos` y `--ejemplo` en
`generar dominio`; los plurales de dos palabras en la web («Lineas lista»). Y `consumidor --usa` de una entidad a
medias, que no compila hasta que se cablea.

## Fase 48 — Las comprobaciones las pasa una herramienta, no una instrucción

**Estado:** ✅ hecha y publicada en la 0.36.0 el 2026-12-28; la CI se vio en GitHub ese día, en Comiditas (Fase 52.1), no
en Radagast. Sergio aprobó los nombres nuevos (al final) ese día. Sale de comparar Puerto con lo que se
recomienda a finales de 2026 para programar con agentes: lo que no puede fallar no se pide en un Markdown, lo
comprueba una herramienta. Hoy un proyecto generado lo pide:

- «Comprueba antes de terminar» son cuatro comandos en `AGENTS.md`. No hay CI ni hooks, y Radagast (247 commits en diez
  días) tampoco los tiene.
- `AGENTS.md` dice que `generado/bootstrap.rs` no se edita a mano, y `puerto validar` da por bueno uno editado
  (comprobado el 2026-12-28 con la 0.35.1). La edición se pierde en el siguiente `generar`.
- Los tests de ruta cambian todos los casos de uso por dobles y los de los casos de uso, el repositorio: ninguno recorre
  la API de verdad. Si el código y su test entienden mal lo mismo, pasan los dos.

Seis piezas, un commit cada una, y una ADR con lo que el código no explica (por qué se comprueba al hacer push y no al
terminar cada turno, por qué lo generado no lleva una regla de permisos, por qué la CI usa devenv). Va en una minor:
`validar` rechaza algo que antes aceptaba.

### 48.1 — `puerto validar` ve un fichero generado cambiado a mano ✅

- Compara con lo que escribiría el generador, ya formateado: `cableado/src/lib.rs`, `api/src/generado/bootstrap.rs`,
  `worker/src/generado/registro.rs`, cada `dominio/src/eventos.rs` y, con web, `web/src/generado/*`.
- Uno distinto es un error que nombra el fichero y el comando que lo reescribe, y recuerda dónde va ese cambio
  (`casos.rs`, `app.rs`, `rutas.tsx`).
- Si el runtime del proyecto es de otra minor que la CLI, es un aviso: la diferencia puede ser de la plantilla.
- No copia el proyecto. `validar` tarda 31 ms en Radagast y `--simular bootstrap`, 36 s (copia los 1,4 GB de `android/`):
  el tope es 1 s. Sin `rustfmt`, un aviso de que no se ha podido comparar.

Escenarios: una línea cambiada en cada uno de los cinco es un error que lo nombra; un proyecto recién generado de cada
escenario de la matriz valida sin errores ni avisos nuevos, también tras `task web:sync`; con el runtime de otra minor,
aviso y sale con 0; una entidad a medias (Fase 47) sigue siendo solo su aviso; `--json` lo lleva en `errores`.

Hecho el 2026-12-28. Radagast valida en 0,12 s y no tiene ningún fichero generado cambiado. Solo se compara con el
manifiesto sin errores: los generadores lo dan por bueno. Encontró un fallo: `puerto nuevo --db --eventos db`, con web y
demo, dejaba el `bootstrap.rs` de la plantilla, sin `/en-vivo` ni pool, hasta el primer `generar`. Como un `validar` en
rojo tras subir un patch de la CLI pararía la CI de cada proyecto, un cambio en esos ficheros va en una minor (skill
`release`).

### 48.2 — `task comprobar`, un solo comando ✅

- `task comprobar`: `puerto validar`, `format`, `lint` y `test`; con `--db`, arranca antes los contenedores y pasa
  `sqlx:check`. Es lo que ejecuta la CI.
- `task comprobar:rapido`: `puerto validar`, `format`, clippy y los tests de dominio y aplicación, sin contenedores ni
  web. Con `sources`: si nada ha cambiado desde la última vez que pasó, no hace nada. En Radagast son 3 s de clippy y
  13 s de tests tras tocar un dominio; en frío, 43 s solo clippy.
- `task check` desaparece de la plantilla y de la página de tareas de la web.
- En `AGENTS.md`, «Comprueba antes de terminar» pasa a ser `task comprobar`, más `web:sync` / `api:openapi` y
  `sqlx:prepare`, que escriben ficheros y siguen siendo del agente.

Escenarios: `comprobar` falla si falla cualquiera de sus pasos, y dice cuál; `comprobar:rapido` no ejecuta cargo la
segunda vez, sí tras cambiar un `.rs`, un `Cargo.toml` o `puerto.toml`, y también si la vez anterior falló; no necesita
Docker en un proyecto `--db`; con `--sin-web` no nombra la web.

Hecho el 2026-12-28. Con `--db`, `comprobar` aplica las migraciones pendientes antes de `sqlx:check`: en la CI la base de
datos nace vacía. Task da por hecha una ejecución que mató un `SIGKILL` (oomd), así que `comprobar:rapido` deja una marca
al terminar. Probado de verdad en un proyecto `--db --auth local` con web: recién creado, 29 s; tras un scaffold, en rojo
hasta `sqlx:prepare`; en rojo también si falta una consulta en `.sqlx/`.

### 48.3 — El hook de git: no se sube nada en rojo ✅

- `.githooks/pre-push`, tuyo, ejecuta `task comprobar:rapido`. Si falla, git no sube nada y la salida dice por qué, a la
  persona o al agente, el que haya hecho el push. `git push --no-verify` lo salta.
- Descartado (Sergio, 2026-12-28): un hook `Stop` de Claude Code que lo ejecute al terminar cada turno. Pararía al agente
  cada poco y lanzaría clippy y tests a la vez que otros procesos de la máquina. Un push es cuando toca, y vale para
  cualquier agente y para una persona.
- Un clon no trae los hooks activados: `devenv.nix` pone `core.hooksPath = .githooks` al entrar (`enterShell`), solo si
  el repositorio no tiene ya uno suyo. Sin crates ni paquetes nuevos.
- Sin `task` en el PATH (fuera de `devenv shell`), avisa y deja subir: lo ve la CI.
- Mira la copia de trabajo y no los commits que se suben: con cambios a medias puede fallar por ellos, o pasar gracias a
  ellos. Se dice en el fichero; la CI comprueba lo subido.

Escenarios: en un repositorio de verdad con un remoto local y un `task` de mentira en el PATH: verde, sube; rojo, no sube
y sale el fallo; `--no-verify`, sube; sin `task`, avisa y sube. El fichero llega ejecutable a un proyecto de `puerto
nuevo`. `enterShell` no pisa un `core.hooksPath` que ya estaba.

Hecho el 2026-12-28 (ADR-0040). `enterShell` respeta también el `core.hooksPath` global de la persona. Probado con devenv
y con direnv: en un proyecto recién creado, el primer push tarda 21 s; uno sin cambios, menos de 1 s.

### 48.4 — La CI ✅

- `.github/workflows/comprobar.yml`, en cada push a `main` y en cada PR: copia `.env.example` a `.env` y ejecuta `task
  comprobar` dentro de `devenv shell`. Un solo fichero para todos los proyectos, sin variantes por funcionalidad: las
  herramientas ya están en `devenv.nix` (ADR-0031). Fuera de GitHub no hace nada.
- Instala la CLI `puerto` de la minor que piden los crates `puerto-*` del `Cargo.toml` raíz: no hay otra versión que
  subir. Cachea `~/.cargo` y `target`.
- Sin secretos: un proyecto que los necesite para sus tests se los añade.

Escenarios: el paquete de crates.io lleva el workflow (`cargo package --list`) y `puerto nuevo` lo copia tal cual, con sus
`${{ }}`. Antes de publicar, en verde en un repositorio de GitHub de verdad, con un proyecto `--db --auth local` y web, y
en rojo con un test roto. Se apunta lo que tarda, en frío y con caché.

Escrita el 2026-12-28. Sergio la probará en Radagast en vez de en un repositorio de prueba. Aquí: `actionlint` limpio y
sus pasos ensayados en un clon de un proyecto `--db --auth local` con web, con las herramientas de devenv y sin las de la
máquina (66 s, sin instalar devenv ni la CLI). Vista en GitHub en Comiditas, el 2026-12-28, con los dos arreglos de la 52.1:
15 minutos en frío y 6–7 con caché.

### 48.5 — Un recorrido por la API de verdad ✅

- `presentacion/api/tests/recorridos.rs`, tuyo: se escribe una vez. Trae cómo levantar la API entera (las rutas, la
  autenticación, los casos de uso y los repositorios de verdad) sobre una base de datos desechable (`#[sqlx::test]`), o
  en memoria sin `--db`, y un recorrido de ejemplo. Con auth local, `sesion(&cliente, email)` registra y entra.
- `bootstrap.rs` se parte en dos: `construir_app(config)` abre el pool y llama a `construir_app_con_pool(config, pool)`,
  que es lo que usan los recorridos. Lo demás sale del entorno, como en `main`.
- `scaffold` no escribe un recorrido por entidad: el CRUD generado ya lo recorren los e2e de Puerto. `AGENTS.md` dice
  cuándo escribir uno: algo que hace una persona y pasa por varios casos de uso o contextos. Se escribe antes que el
  código, y es el test que lee la persona.
- Con OIDC, el ejemplo también inicia sesión, sin Keycloak: la API pregunta al proveedor al arrancar, así que quien
  comprueba los tokens entra como argumento (`construir_app_con_pool(config, pool, proveedor)`; sin `--db`,
  `construir_app_con_proveedor(config, proveedor)`) y en los recorridos el token es el email.

Escenarios: la matriz compila y pasa el ejemplo (memoria, `--db`, auth local, eventos); si `configurar` (`app.rs`) deja
fuera las rutas, falla el recorrido y no los tests de ruta; dos recorridos a la vez no comparten filas; un proyecto de
antes, tras `generar bootstrap`, compila igual.

Hecho el 2026-12-28. Dos cambios que pidió: la escucha en vivo de `puerto-sqlx` suelta su conexión al cerrar el pool (si
no, cada recorrido con eventos tardaba 10 s más y dejaba su base de datos sin borrar), y un proyecto `--db` abre el pool
desde el principio, aunque aún no tenga ninguna entidad en Postgres. Un recorrido tarda medio segundo.

### 48.6 — Lo de Claude Code: la skill `verify` y el `.env` ✅

- `.claude/skills/verify/SKILL.md` (en la plantilla, `.liquid`): cómo arrancar este proyecto (contenedores, API, web,
  `task sembrar`), recorrer lo que cambió como quien lo usa, probar algo que debe fallar y enseñar la salida o una
  captura. El nombre lo impone Claude Code, que la reconoce y la recuerda antes de un commit.
- Menos de 40 líneas, sin repetir lo que ya dice `task --list`.
- `.claude/settings.json` prohíbe leer `.env` (`Read(.env)`): una clave que llega a la conversación ya no se recupera. Lo
  que hace falta saber está en `.env.example`. Con el sandbox de Claude Code activado la regla alcanza también a los
  procesos, y la API no podría leerlo: se dice en `AGENTS.md`. Sin hooks, y sin regla para los ficheros generados: los
  cubre 48.1.

Escenarios: las tareas que nombra la skill existen en el `Taskfile.yml` de cada variante (`flavours()`, en
`tests/taskfile.rs`); el JSON es válido.

Hecho el 2026-12-28. La regla es `Read(./.env)`: `Read(.env)` casa a cualquier profundidad, y `web/.env` no tiene nada
que esconder.

### Radagast y la guía de migración

La guía (CHANGELOG, `[Unreleased]`) dice cómo traer de un proyecto hermano las tareas y los ficheros de 48.2 a 48.6;
`.claude/settings.json` lo pone la persona si el agente no puede cambiarlo. Radagast lo sube Sergio (2026-12-28), y con él
se ve la CI en GitHub y lo que tarda un push en un proyecto grande.

### Nombres aprobados (ADR-0024)

`task comprobar`, `task comprobar:rapido`, `comprobar.yml`, «recorrido» (`recorridos.rs`) y `construir_app_con_pool`.
`verify` y `pre-push` los imponen Claude Code y git. `task check` (`cargo check`) se quita: al lado de `task comprobar`
confunde, y `task lint` ya compila todo.

### Fuera de alcance (Fase 48)

Acortar `AGENTS.md` (Fase 49) y agrupar entidades en un contexto (Fase 51); los tests de propiedades (`proptest`), hasta
que un objeto valor o una suma de una app real los pida; proteger la rama en GitHub y que un agente revise cada PR; un
hook para el repositorio de Puerto; que `--simular` y `generar campo` no copien lo que ignora git.

## Fase 49 — Las instrucciones del agente, cortas y donde hacen falta

**Estado:** hecha y publicada en la 0.36.0 el 2026-12-28, con la 48. Aprobado el nombre de la skill,
`generar-con-puerto`.

El `AGENTS.md` raíz de un proyecto se carga entero en cada sesión. Medido el 2026-12-28 con proyectos recién generados:

| Proyecto | Líneas | Bytes |
|---|---|---|
| `--sin-db --sin-web` | 312 | 25 KB |
| `--db --eventos kafka --auth oidc`, con web | 421 | 33 KB |
| `--db --eventos db --auth local`, con web | 472 | 37 KB |

Claude Code recomienda menos de 200 líneas, y sacar lo que es un procedimiento o solo vale para una parte del código. Aquí
sobran dos cosas: el manual de los generadores (126 líneas) y las secciones que añaden auth, eventos y correo (131).

**Y lo que está junto al código no llega.** Con un `CLAUDE.md` en la raíz, Claude Code no lee los `AGENTS.md` de los
subdirectorios. Probado con la 2.1.337, leyendo `contextos/saludo/dominio/src/modelo.rs` en un proyecto generado:

| | `AGENTS.md` raíz | `contextos/AGENTS.md` |
|---|---|---|
| Hoy: `CLAUDE.md` solo en la raíz | se carga | **no** |
| Un `CLAUDE.md` también en `contextos/` | se carga | se carga |
| Sin ningún `CLAUDE.md` | se carga | se carga |

Así que `contextos/`, `presentacion/`, `presentacion/worker/` y `web/` tienen reglas que un agente solo ve si decide abrir
el fichero. Va primero: sin esto, mover algo ahí es esconderlo.

Cuatro piezas, un commit cada una, y la ADR-0041.

### 49.1 — Un `CLAUDE.md` junto a cada `AGENTS.md` ✅

- Una línea, `@AGENTS.md`, en `contextos/`, `presentacion/`, `web/` (plantilla) y `presentacion/worker/` (la escribe el
  generador del worker). Se carga al leer un fichero de ese directorio, no al empezar.
- No se quita el de la raíz, que también lo arreglaría con un fichero menos: pide la 2.1.277, y un `CLAUDE.local.md` de
  alguien (sus notas, sin commitear) volvería a apagarlos todos sin avisar.

Escenarios: en cada variante de `flavours()`, todo directorio con `AGENTS.md` tiene un `CLAUDE.md` que es `@AGENTS.md`, y al
revés; un worker que nace con `generar tarea-programada` en un proyecto sin eventos, también; `--sin-web` no deja ninguno
en `web/`.

### 49.2 — La skill `generar-con-puerto`: el manual, cuando se va a generar ✅

- `.claude/skills/generar-con-puerto/SKILL.md` (en la plantilla, `.liquid`): la tabla de comandos, las opciones de
  `scaffold`, «Campos», «Ficheros» y «Cambiar los campos de una entidad», tal como están hoy en el `AGENTS.md` raíz, y
  «Añadir una entidad» de `contextos/AGENTS.md`. Sus líneas de web van entre `<!-- web -->` (`WEB_BLOCK_FILES`).
- Su `description` dice cuándo: antes de crear o cambiar una entidad, un campo, un caso de uso, una transición, un evento,
  un correo, una tarea programada o una migración, y antes de escribir a mano algo de eso.
- En el `AGENTS.md` raíz quedan dos frases: `puerto.toml` es la fuente de verdad, y antes de generar o cambiar una entidad se
  lee esa skill, con su ruta. Así la encuentra también un agente que no conoce las skills de Claude Code.

Escenarios: los tests que hoy vigilan el raíz (`root_agent_rules_name_every_generate_subcommand`,
`…_document_the_field_syntax`, los comandos de `tests/update.rs`) pasan a vigilar la skill, sin perder ninguna aserción; la
skill tiene menos de 200 líneas; sin web no nombra `web/` ni deja marcas; el raíz la nombra.

### 49.3 — Ningún generador escribe en el `AGENTS.md` raíz ✅

Lo que explica una funcionalidad va junto a su código, y el raíz es el mismo en todos los proyectos, salvo sus líneas de
web. Es lo que impide que vuelva a crecer.

| Sección de hoy | Va a |
|---|---|
| Auth: lo que toca a cualquier contexto (`BearerAuth`, `#[requiere_rol]`, `actor: Principal`, `publicos` y `roles` a la vez que `rutas.rs`, una regla que depende de los datos va en el caso de uso) | `contextos/AGENTS.md`, la misma en `oidc` y `local` |
| Auth: las cuentas (proveedor o sesiones, contraseñas, intentos, el ciclo de la cuenta, de dónde salen los roles, `/me`, `/usuarios`) | `contextos/usuario/AGENTS.md`, nuevo |
| «Auth en `web/`» | `web/AGENTS.md` |
| Eventos: la entidad los emite, la unidad de trabajo, el snapshot | `contextos/AGENTS.md`, junto con lo que ya dice de ellos |
| Eventos: el worker y en vivo | `presentacion/worker/AGENTS.md`, lo que no esté ya |
| Correo | `contextos/correo/AGENTS.md`, nuevo, con el primer correo |

- Los dos nuevos, con su `CLAUDE.md`. Un fichero dentro de `contextos/<c>/` no molesta al glob `contextos/*/*` de Cargo ni a
  `puerto validar` (comprobado).
- Un proyecto de antes que ya tiene `## Correo` en el raíz se queda como está: su siguiente correo no escribe otro.
- El raíz dice dónde está cada cosa en una lista corta: contextos, usuario (con auth), correo (con correos), presentación,
  worker y web.

Escenarios: el `AGENTS.md` raíz de cada variante con web es idéntico, y el de cada variante sin web también; `generar correo`
y `generar notificaciones` no lo cambian; cada `AGENTS.md` y skill que nombra existe en la variante que lo tiene todo; con
`--auth local`, `contextos/usuario/AGENTS.md` habla de sesiones y no del proveedor, y con `oidc` al revés; un proyecto con
`## Correo` en el raíz no gana `contextos/correo/AGENTS.md`. Los snapshots enseñan el resto.

### 49.4 — Lo que queda en la raíz, recortado ✅

En 150 líneas como mucho, por este orden:

1. Qué es el proyecto, el árbol de crates, la regla de dependencias, el runtime en una frase por crate y `/api`. La tabla
   «Contiene / Nunca» sobra: lo dice `contextos/AGENTS.md`, y Cargo lo impone.
2. Dónde está cada cosa: los `AGENTS.md` y las tres skills.
3. Lo generado y lo tuyo: las cuatro filas, sin la lista entera de ficheros de cada una. `puerto validar` ya dice cuál se
   reescribe y dónde va el cambio (48.1).
4. Trabajar con Puerto: los seis pasos, y que el cableado no se escribe a mano. Lo que deja `generar caso-de-uso` por
   escribir pasa a la skill.
5. Convenciones, entorno (`.env` no se lee), comprobar (`task comprobar`, `task web:sync` o `task api:openapi`,
   `task sqlx:prepare`) y cómo se trabaja (un commit por pieza, los dos niveles de riesgo, las decisiones por escrito).
   Cada regla conserva su porqué. Los bloques de `web-bloque` pasan a `web/AGENTS.md`, y los datos de ejemplo, a una línea.

Escenarios: el raíz, 150 líneas como mucho, y cualquier otro `AGENTS.md`, 200, en todas las variantes (falla el test si una
fase futura lo engorda); `generated_project_has_a_root_entry_point_for_agents` sigue pasando con lo que nombra.

### Antes de darla por hecha

- **Nada se pierde sin decidirlo.** Se compara el raíz de hoy con el conjunto nuevo, sección a sección, y se apunta aquí lo
  que se quita y por qué.
- **Un agente lo encuentra.** Con `claude -p` en un proyecto `--db --auth local` con web, antes y después: añadir un campo
  enum a una entidad con código (usa la skill y `puerto generar campo`, no lo escribe a mano), añadir una regla de negocio
  (sin tocar el cableado) y proteger una ruta con un rol (cambia `rutas.rs` y `puerto.toml`). El proyecto tiene que estar en
  una carpeta en la que Claude Code confía: en una que no, no carga ninguna instrucción y la prueba no dice nada.

Hecho el 2026-12-28. **El tamaño:** el raíz, 145 líneas y 9 KB (144 sin web); el mayor de los demás, `web/`, 167; la skill, 168.

**Lo que se quitó**, porque ya lo dice otro sitio: la tabla «Contiene / Nunca» y quién importa cada crate del runtime
(`contextos/AGENTS.md`, y Cargo lo impone); la lista de ficheros de cada fila de «Lo generado y lo tuyo» (el aviso al
principio de cada fichero generado, y `puerto validar`); por qué se fija la toolchain (`rust-toolchain.toml`); los helpers
de `sembrar.sh` (el propio fichero); «Actualizar Puerto» (su skill). Se corrigió una frase falsa desde la Fase 40: las
sesiones y los tokens caducados los borra `limpiar_registros`.

**Con agentes** (`claude -p`, Opus 5.6, una vez cada encargo, en un proyecto de la 0.35.1 y en uno nuevo): los seis
llegaron al mismo cambio, sin tocar el cableado. En el nuevo, el campo enum lo hizo con la skill, que abrió sin que se le
dijera, y `puerto generar campo`. No sale más barato en un encargo corto (de 0,62 a 0,91 $, de 0,74 a 0,93 y de 0,91 a
1,04): abre más ficheros antes de empezar. Con una sola vez no se puede decir más.

### La guía de migración

El `AGENTS.md` de un proyecto es suyo: Puerto no lo reescribe. La guía (CHANGELOG, `[Unreleased]`) va en dos partes, las dos
opcionales: crear los `CLAUDE.md` de una línea, que es un minuto y sirve en cualquier versión; y traer de un proyecto hermano
la skill y los `AGENTS.md`, y quitar del raíz las secciones que ya están en ellos, conservando lo que se haya escrito a mano.
La Fase 48 pide copiar «Entorno» y «Comprueba antes de terminar» del raíz: se comprueba que esa línea sigue siendo cierta.

### Docs

ADR-0041 (por qué un `CLAUDE.md` en cada directorio y no quitar el de la raíz; por qué una skill y `AGENTS.md` anidados y no
`.claude/rules/` con `paths:`, que solo lee Claude Code; por qué ningún generador toca el raíz) y una nota en la ADR-0010 que
la señala. `contrato.md`, donde dice que auth, eventos y correo añaden su sección al raíz; `docs/glosario.md`, la skill;
`landing/`, si su descripción del `AGENTS.md` deja de ser cierta.

### 49.5 — Las migraciones, en la web ✅

Pedido por Sergio el 2026-12-28: una sección de la web que diga a un proyecto que ya existe qué pasos seguir para estar a la
última.

- Un grupo «Migraciones» en la barra lateral de las docs: «Actualizar un proyecto» (la guía que hay, en
  `/docs/guides/upgrading/`) y una página por versión con cambios que hacer, en el orden en que se aplican: de la más antigua a la más nueva.
- Las páginas de cada versión salen del «Breaking» y la «Migration Guide» del `CHANGELOG.md`, con `sync-repo-docs.mjs`: nada
  se escribe dos veces (`landing/CLAUDE.md`).
- La guía dice qué versiones cruza cada proyecto y enlaza sus páginas: una tabla que sale también del changelog.

Escenarios: cada versión del changelog con guía tiene su página y sale en la tabla y en la barra; una sin guía, no; los
tests de la web (`pnpm test:e2e`) pasan.

### Fuera de alcance (Fase 49)

El `AGENTS.md` y las reglas de este repositorio (239 líneas y 118 KB de reglas); traducir las skills a otros agentes: el raíz
da su ruta; que `puerto actualizar` cambie el `AGENTS.md` de un proyecto; agrupar entidades en un contexto (Fase 51).

## Fase 50 — Puerto estable: lo que se pierde o se pisa sin avisar

**Estado:** ✅ publicada en la v0.37.0 el 2026-12-28 (aprobada por Sergio ese día: «dejemos puerto estable»). Sale de repasar los patrones de un proyecto
generado con la 0.36.0 contra un Postgres de verdad. Va antes que agrupar entidades en un contexto (Fase 51): son errores en
proyectos en uso.

### 50.1 — `generar campo` conserva los ficheros de la entidad ✅

Desde la 0.34, `puerto generar campo` sobre una entidad con un `foto:fichero` lo quitaba de `puerto.toml`, del dominio, del
repositorio y de sus rutas, sin decir nada; `puerto validar` lo daba por bueno. Partía de los campos que van en un
formulario, y un fichero no va en ninguno.

- La lista de la que parte es la de `puerto.toml`, en su orden. Una entidad que solo tiene ficheros gana antes su `nombre`.
- El detalle de una entidad en la TUI enseña también sus ficheros: usaba la misma lista.

Escenarios: un campo más en una entidad con `fichero` y `vec:fichero` los conserva, en su sitio; lo mismo si solo tiene
ficheros; con `--db`, el proyecto compila y pasa sus tests contra Postgres (en el compile matrix).

### 50.2 — Dos escrituras a la vez: la segunda no pisa a la primera ✅

Un caso de uso lee la entidad, la cambia y la guarda entera. Si otra petición la cambió en medio, la pisa: un `PUT` a la vez
que un `DELETE` devolvía la vida a la fila (26–32 de 60 rondas), y dos transiciones a la vez respondían 200 las dos y emitían dos
eventos (59 de 60).

- La entidad gana un campo de sistema, `leido_en: Option<DateTime<Utc>>`: el `actualizado_en` de la fila de la que salió, y
  `None` si es nueva. No es una columna: lo pone el repositorio al leer.
- `guardar` (el repositorio, y la unidad de trabajo con eventos) solo escribe si la fila sigue con ese `actualizado_en`. Si no,
  `ErrorRepositorio::Conflicto`, y no se guarda nada ni se registra el evento. En memoria y en Postgres.
- `Error<Entidad>::Conflicto` → `<entidad>.conflicto`, 409. La web: «Alguien lo ha cambiado mientras tanto. Vuelve a
  intentarlo.»
- Guardar dos veces la misma entidad sin volver a leerla también es un conflicto; `UnitOfWorkFactoryGrabadora` lo dice en los tests.
- Lo que ya está escrito no cambia: Puerto mira si `modelo.rs` tiene `leido_en`, y una entidad que no lo tiene se sigue generando
  como estaba (`scaffold --forzar`, `generar campo`, una transición…).
- **`puerto generar bloqueo-optimista <Entidad>`** lo añade a una que ya existe, fusionado a tres bandas como `generar campo`: lo
  escrito a mano se queda, y donde chocan deja marcas de conflicto. Con `--db` no hay migración.
  - Se niega si la entidad no está en `puerto.toml`, no es CRUD o no tiene código. Si ya lo tiene, lo dice y no toca nada.
- `leido_en` es un nombre de campo reservado.

Escenarios: en memoria y en Postgres, guardar con una lectura vieja es `Conflicto` y no cambia la fila; una fila borrada no
resucita; lo que se ha leído y cambiado una vez se guarda; un campo nuevo en una entidad sin `leido_en` no se lo añade; el comando da
byte a byte lo que escribiría un `scaffold`, salvo lo escrito a mano. Y contra un proyecto en marcha, las 60 rondas de antes.

### 50.3 — Un campo que solo cambian los métodos de la entidad ✅

Con `estado:Estado:enum:Borrador/Enviado` y la transición `enviar`, el `PUT` acepta `estado`: quien edita se salta la regla y su
evento.

- `--generado estado --por-defecto estado=Borrador`, que antes se rechazaba, quiere decir que `crear` pone ese valor y que ni
  `crear` ni `actualizar` lo admiten. Fuera de las dos peticiones y del formulario; se ve en la lista y en el detalle. Lo cambian
  los métodos de la entidad.
- Vale para lo que admite un `por_defecto`: un enum, `String`, `i64`, `f64` y `bool`. Sin `por_defecto`, `generado` sigue siendo un
  `String` único que inventa el servidor.
- `generar transicion` avisa si la entidad tiene un enum que el `PUT` acepta, con el comando que lo quita.
- `puerto generar campo <Entidad> --generado estado [--por-defecto estado=Borrador] [-- <campos>]` lo aplica a una entidad que ya
  existe, con la misma fusión. Sin migración: la columna no cambia.

Escenarios: la petición de actualizar no tiene `estado`, y actualizar conserva el que había; `generado` sin `por_defecto` en un enum
se sigue rechazando; el aviso sale solo si el `PUT` lo acepta; `generar campo --generado` sobre una entidad con código a mano.

### 50.4 — Un límite para el cuerpo JSON ✅

La API leía entero cualquier cuerpo: 64 MB llegaron al login, que es público.

- `puerto-web` corta un cuerpo JSON de más de 2 MB con un `413 peticion.demasiado_grande`, sin leerlo si la cabecera ya lo dice.
  `JSON_TAMANO_MAXIMO` (bytes) lo cambia. Va en el runtime: lo gana todo proyecto al subir de versión.
- Las subidas de ficheros no cambian: su cuerpo no es JSON y tienen `FICHEROS_TAMANO_MAXIMO`. Salvo la de un `.json`, que
  pasa por los dos límites: el runtime no sabe qué ruta sube ficheros, y una señal en la petición la pondría quien ataca.

Escenarios: un JSON de más, con y sin `Content-Length`, es un 413 y no llega al handler; uno que cabe llega entero; un fichero mayor
que el límite de JSON pasa; un valor que no es un número no deja arrancar, como en las demás variables.

### Fuera de alcance (Fase 50)

Enseñar `leido_en` en la API para que dos personas con el mismo formulario abierto no se pisen (`If-Match`); la entidad `Usuario`, que no
es CRUD; los reintentos del worker, volver a encolar los `descartados` y el tamaño del pool, que se han leído pero no han fallado.

---

## Fase 51 — Varias entidades en un contexto

**Estado:** ✅ publicada en la v0.37.0 el 2026-12-28. La opción y la forma (`--contexto`, un módulo cada una) las eligió Sergio.
Decisión: ADR-0043.

Hasta ahora, una entidad es un contexto: `Pedido` y `LineaPedido` son ocho crates, y una línea no puede llamar al dominio de su
pedido sin pasar por la API pública de otro crate.

```bash
puerto generar scaffold LineaPedido --contexto pedido -- pedido_id:ref:Pedido cantidad:i64
puerto generar dominio  LineaPedido --contexto pedido -- …      # y después, capa a capa, como siempre
```

- `[[entidad]] contexto = "pedido"`. Sin él, la entidad es su propio contexto: nada cambia en un proyecto que ya existe, ni en lo que
  se genera sin la opción. `--contexto` con el nombre de la propia entidad es lo mismo que no ponerlo.
- Su código va en un módulo de los crates del contexto, igual en las cuatro capas:
  `contextos/pedido/dominio/src/linea_pedido.rs` (sus `pub mod`) y `contextos/pedido/dominio/src/linea_pedido/modelo.rs`…; en Rust,
  `dominio_pedido::linea_pedido::modelo`. La madre y la siembra, en su `pruebas`.
- La entidad que se llama como el contexto se queda en la raíz de los crates (`dominio_pedido::modelo`). Si ninguna se llama así
  (`--contexto ventas`), cada una va en su módulo.
- Una referencia dentro del contexto es `crate::…`, sin dependencia de Cargo. Hacia otro contexto, como siempre.
- Lo que se pide por entidad sigue igual: `presentacion/cableado/src/linea_pedido/casos.rs`, `cableado::linea_pedido`, las rutas, la
  tabla, los eventos y la web.
- **Los ficheros que comparten** no se reescriben al llegar otra entidad: el `Cargo.toml` y el `lib.rs` de cada crate ganan lo que les
  falta y conservan lo demás, también lo escrito a mano.
- Se rechaza, antes de escribir nada:
  - un contexto que no es snake_case, una palabra clave de Rust, `correo`, o los de auth (`usuario`…) en un proyecto con auth;
  - una entidad cuyo módulo choca con uno de la raíz: `modelo`, `errores`, `repositorio`, `rutas`…, o un fichero que ya está;
  - `--contexto` sobre una entidad que ya está en otro: mover código escrito a mano no es cosa de un generador;
  - una referencia que cierra un ciclo entre contextos, aunque entre entidades no lo haya (`Pedido → Cliente` y
    `Direccion → Pedido`, con `Direccion` en `cliente`): serían crates en círculo. El ciclo entre entidades se sigue rechazando.
- `puerto validar` comprueba lo mismo en `puerto.toml`; `puerto listar` dice el contexto de la entidad que no es el suyo.

Escenarios: el fichero de cada capa cae en el módulo, y ninguno en `contextos/linea_pedido/`; el `Cargo.toml` y el `lib.rs` del
contexto conservan lo escrito a mano; `scaffold --forzar`, `generar campo`, `caso-de-uso`, `transicion` y `bloqueo-optimista` de cada una
de las dos no tocan a la otra; capa a capa da lo mismo que `scaffold`; los rechazos de arriba. Y en el compile matrix, en memoria y con
`--db`, eventos y auth: un contexto con su entidad y dos más, otro sin la suya, referencias dentro y fuera, ficheros, un consumidor, un
correo y una notificación.

### Fuera de alcance (Fase 51)

Mover una entidad de un contexto a otro; un agregado que se guarda entero (el pedido con sus líneas en una transacción), que es una
decisión de dominio y no de carpetas; agrupar las rutas o las pantallas por contexto.

---

## Fase 52 — Lo que encontró Comiditas (la 0.37)

**Estado:** ✅ hecha y publicada en la 0.38.0 el 2026-12-29; aprobada por Sergio ese día («hazlo todo ya»). Comiditas
(`~/dev/comiditas`) es una app hecha con la 0.37.0 y desplegada. Sus huecos se comprobaron ese día sobre copias.

### 52.1 — Un proyecto nuevo pasa su CI ✅

- `.github/workflows/comprobar.yml` solo se ejecutaba en `main`, y `puerto nuevo` crea el repositorio con la rama de git
  (`init.defaultBranch`, o `master`): un push no comprobaba nada. Ahora, en `main` y en `master`.
- `nixpkgs#devenv` es la última de todas, que no siempre está compilada: la 2.4.0 no compilaba. Ahora, la de
  `nixpkgs/nixos-26.05`. En Comiditas, con los dos cambios, la CI pasa en GitHub: es lo que faltaba por ver de la 48.4.
- `docker-compose.yml` sin `container_name`: era el mismo en dos copias del repositorio, y la segunda no arrancaba. Compose les
  da el de su carpeta. Los puertos siguen en `.env`.

Escenarios: la rama que deja `puerto nuevo` es una de las del workflow; ningún `docker-compose.yml` generado fija un nombre (los
snapshots).

### 52.2 — `generar campo` en cualquier entidad con código ✅

`generar campo` (y `bloqueo-optimista`) pedía `obtener` y `listar`. Una app que se sale del CRUD los quita, y a partir de ahí cada
campo va a mano en todas las capas.

- Vale para toda entidad cuyo `modelo.rs` tenga su `Props<Entidad>`, lo que escribe Puerto. El Saludo, no.
- Los casos de uso que la entidad no tiene no cuentan: ni salen conflictos por `crear` o `actualizar` si no están, ni vuelven a
  `casos_de_uso`, al cableado ni a la web. De una entidad sin pantallas de Puerto, en `web/` solo se tocan los ficheros suyos que hay.
- **Dos añadidos en el mismo sitio se quedan los dos**, lo tuyo primero: una variante tuya en `errores.rs` y la del campo, o un test
  tuyo y el suyo. El comando dice en qué ficheros. Donde lo tuyo cambia una línea que cambia el campo, sigue habiendo marcas. Pasaba
  también en Despensa (Fase 47, fuera de alcance).
- Un `fichero` sigue pidiendo `obtener` y `actualizar`: usa sus permisos.

Escenarios: un campo en una entidad sin `obtener`, con y sin web, deja `puerto validar` en verde, no trae nada de los casos que faltan y
escribe su migración; el Saludo se rechaza; un `fichero` sin `actualizar` se rechaza sin escribir nada; dos añadidos en el mismo sitio, sin
marcas; una línea cambiada por los dos lados, con marcas. Y en el compile matrix, el proyecto compila y pasa sus tests.

### 52.3 — El cliente de la API no depende de una entidad CRUD ✅

`generado/dependencias.ts` solo daba `api` si alguna entidad tenía `obtener` y `listar`: quitar el último `listar` dejaba sin cliente a
las pantallas de todas las demás.

- Una vez que está `web/src/api/cliente.ts`, `Dependencias` lleva `api`. Un proyecto recién creado sigue sin él: no tiene todavía
  `esquema.d.ts`.

Escenarios: sin ninguna entidad CRUD y con `cliente.ts`, `dependencias.ts` lleva `api` (también con auth) y no cambia el menú; recién
creado, no lo lleva.

### 52.4 — `--orden` por un campo opcional ✅

- `--orden=caduca_en` y `--orden=-caduca_en` sobre un `opt:`. Lo que no tiene valor va al final en los dos sentidos: es lo que se espera
  de «lo que antes caduca, primero» y de «lo último que se tachó, primero». En Postgres, `NULLS LAST`; en memoria, lo mismo.
- Un `Vec`, un `HashMap`, un fichero o un compuesto se siguen rechazando.

Escenarios: los dos sentidos en memoria y en Postgres, sobre un opcional de cada clase (primitivo, `f64`, objeto valor, referencia; un enum nunca es opcional),
en el compile matrix; un `opt:fichero` se rechaza.

### 52.5 — La API sirve la web compilada ✅

Desplegar con un solo proceso y un solo origen obligaba a escribirlo: la Swagger UI ocupa `/`.

- `WEB_DIR=/srv/web` (la carpeta que deja `bun run build`, `web/dist`): `puerto-web` la sirve en `/`, en vez de la Swagger UI. Una ruta que no es un
  fichero es una pantalla: responde `index.html`, sin caché. `/api/…` y `/health…` siguen siendo de la API, y ahí lo que no existe es un `404`.
- Sin `WEB_DIR`, nada cambia. Si la carpeta no tiene `index.html`, el servidor no arranca y lo dice, como con las demás variables.
- Va en el runtime: lo gana todo proyecto al subir los crates.

Escenarios: la raíz, un fichero y una pantalla salen de la carpeta; la API, su 404 y las sondas, de la API; sin `WEB_DIR`, la Swagger UI; una
carpeta sin `index.html` es un error de arranque.

### Fuera de alcance (Fase 52)

Referencias a una entidad sin `obtener`: el caso de Comiditas (`usa`) es una lista de `{unidad, nombre, agota}`, que no es una referencia; un
campo que sea una lista de compuestos, hasta que lo pida otra app; el Dockerfile y el despliegue, hasta que haya una segunda app desplegada;
`generar transicion` en una entidad sin `obtener`.

## Fase 53 — Las herramientas: la app, también desde un asistente (MCP)

**Estado:** publicada como v0.39.0 (2026-12-31). Sergio aprobó el diseño el 2026-12-30 y confirmó los cuatro puntos de abajo el mismo día.

Quien usa Claude Code, Claude o ChatGPT quiere pedirles cosas de su app («¿qué ideas tengo?», «da por hecha la de comprar pan»). Hoy cada
proyecto lo escribe a mano: Radagast tiene 30 herramientas para su asistente y, para que Claude Code lea las ideas, un script, un emparejamiento
y una skill. Puerto da un servidor MCP y `puerto generar herramienta`: se elige qué casos de uso se ofrecen, como con un consumidor. El modelo
lo paga quien lo usa, no la app.

Decidido con Sergio:

- **Una herramienta no es un caso de uso.** Es un fichero tuyo que usa uno o varios (`completar_tarea` = `listar_mis_tareas` +
  `actualizar_tarea`). Puerto no publica ninguna por su cuenta.
- **Cada una declara su efecto:** `leer`, `cambiar` o `confirmar` (borrar, pagar, enviar: se pregunta antes). Lo hace cumplir `puerto-mcp`, no el
  modelo ni el fichero de la herramienta.
- **Se entra con una clave personal:** de solo lectura salvo que se diga lo contrario, con caducidad, anulable al momento, y que **solo abre el
  servidor MCP**. Si la aceptara la API REST, se saltaría los efectos.
- **Todo cambio queda apuntado antes de hacerse,** también lo denegado: quién, con qué clave, qué y cuándo. La persona lo ve.
- **`rmcp`, no `poem-mcpserver`** (con sesiones, sin OAuth, parado desde la 0.3.1 de 2025-10). Va dentro de `puerto-mcp`; un proyecto no lo ve.

**Confirmado con Sergio el 2026-12-30, antes de escribir código:**

1. Los nombres del glosario (§ Fase 53), todos.
2. La ruta es `/api/mcp`, no `/mcp`: un despliegue que ya manda `/api/*` a la API (el Caddy de Radagast, el proxy de Vite) no cambia.
3. Cambiar o restablecer la contraseña anula también las claves: quien entró en la cuenta pudo crear una.
4. Lo apuntado incluye los argumentos (sin ellos, «Claude borró una tarea» no dice cuál) y se borra a los 30 días.

Una pieza y un commit cada una. Un proyecto sin herramientas se genera igual que hoy.

### ✅ 53.0 — Probarlo con Claude Code antes de escribir nada

Hecho el 2026-12-30, en un spike de 50 líneas y con `curl`: `rmcp` 3.17.1 dentro de Poem 3; sin clave, 401; cada persona ve las herramientas de
su rol; un cliente antiguo (`initialize`, 2025-06-18) también entra; `/api/mcp` convive con `/api/*` y la web en `/`. Falta un cliente de verdad.

- Receta: `poem` con `tower-compat`; `rmcp` sin sus features por defecto, con `server` y `transport-streamable-http-server`;
  `StreamableHttpService::new(|| Ok(Servidor), Arc::new(LocalSessionManager::default()), config).compat()` en `.at("/api/mcp", …)`, después de
  los `nest`; `config.legacy_session_mode = false` y `json_response = true`. Un `.around` deja a quien llama en `req.extensions_mut()`, y el
  `ServerHandler` lo lee en `ctx.extensions.get::<http::request::Parts>()`. `call_tool` devuelve `CallToolResponse`.
- **Con Claude Code 2.1.337 (2026-12-30), funciona, así que `confirmar` se queda.** `claude mcp add --transport http … --header "Authorization: Bearer …"`
  conecta, lista y llama. No manda `initialize`: pregunta con `server/discover`, negocia la 2026-07-28 y repite en el `_meta` de cada petición su versión
  y lo que sabe hacer (`clientCapabilities.elicitation.form`). Con una clave que no vale, dice que se ha rechazado la cabecera (401).
- La pregunta le sale a la persona («Accept» / «Decline») aunque la herramienta esté permitida y la sesión en modo automático. Basta un esquema sin
  campos: aceptar ya es el sí. Vuelve `accept`, `decline` o `cancel`, con los mismos argumentos y el mismo `requestState`.
- **`cancel` no es un «no» de la persona:** es Esc y es también `claude -p`, donde no hay nadie. Con un solo texto («la persona ha dicho que no»), el
  modelo no entendía de dónde salía el no: `decline` y `cancel` responden textos distintos, y ninguno ejecuta.
- Un cliente «sabe preguntar» si negocia la 2026-07-28 o posterior **y** declara `elicitation.form`; con uno de los dos no basta.

### ✅ 53.1 — El runtime: las claves personales

- `puerto_nucleo::claves`: `ClavePersonal { id, nombre, puede_cambiar, creada_en, expira_en, usada_en }` y el puerto `ClavesPersonales`:
  `crear(id_usuario, nombre, puede_cambiar, vigencia) -> (ClavePersonal, String)` (el token, solo esta vez), `listar(id_usuario)`,
  `revocar(id_usuario, id) -> bool`, `autenticar(token) -> Result<(Principal, ClavePersonal), ErrorAuth>`. Su doble, tras `pruebas`.
- `puerto_sqlx::claves::ClavesPersonalesPostgres`: el token se genera y se guarda como el de una sesión (`generar_token`, `hash_token`: solo su
  hash). Los roles son los que tiene la persona en ese momento. `usada_en` se escribe como mucho una vez por minuto.
- La migración `crates/sqlx/migrations/tools.sql` (`MIGRACION_HERRAMIENTAS`) y su copia en `templates/infrastructure/`, iguales byte a byte:
  - `claves_personales (id UUID PRIMARY KEY, id_usuario UUID NOT NULL REFERENCES usuarios ON DELETE CASCADE, nombre TEXT NOT NULL, hash_token
    BYTEA NOT NULL UNIQUE, puede_cambiar BOOLEAN NOT NULL DEFAULT false, creada_en, expira_en TIMESTAMPTZ NOT NULL, usada_en TIMESTAMPTZ)`;
  - `usos_herramientas` (53.2).
- `puerto_web::claves::ApiClaves`, siempre con `BearerAuth` y sobre lo de quien llama: `GET /claves`, `POST /claves { nombre, puede_cambiar, dias }`
  (201 con `clave` y `token`), `DELETE /claves/{id}`, `GET /claves/usos` (paginada; se hace en la 53.2, con su puerto). `clave.no_encontrada`, `clave.validacion.nombre_vacio`,
  `clave.validacion.dias_invalidos` (de 1 a 365: no hay claves sin caducidad).
- `SesionesPostgres::revocar_todas` borra también las claves de esa persona, si existe la tabla. Lo gana todo proyecto al subir los crates, sin tocar
  sus casos de uso.
- `limpiar_registros`: las claves caducadas y los usos anteriores a `antes_de`.

Escenarios (contra Postgres, `make test/db`): una clave vale con su token y da a su dueño con sus roles de ahora; caducada, revocada o inventada,
no; quitar un rol a la persona se lo quita a la clave; revocar la de otro no hace nada; `revocar_todas` se lleva sesiones y claves, y sin la tabla
no falla; en la tabla no está el token. Y por HTTP, **una clave personal en una ruta REST es un 401.**

### ✅ 53.2 — El runtime: `puerto-mcp`

```rust
#[async_trait]
pub trait Herramienta: Send + Sync + 'static {
    /// Lo que lee el modelo para decidir si la usa.
    const DESCRIPCION: &'static str;
    /// Su esquema sale de aquí (`schemars`): el comentario de cada campo es su descripción.
    type Argumentos: DeserializeOwned + JsonSchema + Send;
    /// Lo que se responde al modelo; un `Err` le dice qué hacer.
    async fn ejecutar(&self, actor: &Principal, argumentos: Self::Argumentos) -> Result<String, String>;
    /// Lo que se le pregunta a la persona antes de ejecutar una de efecto `confirmar`.
    async fn pregunta(&self, actor: &Principal, argumentos: &Self::Argumentos) -> Result<String, String>;
}
```

`pregunta` tiene un cuerpo por defecto, vacío, y con una pregunta vacía se pregunta con el nombre y los argumentos. `Herramientas::new().herramienta("<nombre>", Efecto::Cambiar, &["admin"], <h>)`
las reúne y `puerto_mcp::servicio(herramientas, claves, usos)` es el endpoint. `puerto_mcp` reexporta `schemars`.

El orden, el mismo para todas y en un solo sitio:

1. **La clave.** Sin ella, o si no vale, 401 con `WWW-Authenticate`; si no se puede comprobar, 503.
2. **La lista:** las que alcanzan sus roles y, con una clave de solo lectura, solo las de `leer`. Siempre en orden alfabético (la caché del
   cliente). Cada una con `readOnlyHint` y `destructiveHint` según su efecto; el cliente los toma como pistas, así que no deciden nada.
3. **La llamada:** una que no existe y una que no alcanza responden lo mismo. La segunda se apunta como `denegado`.
4. **Los argumentos:** lo que no encaja vuelve al modelo con lo que falta, sin ejecutar.
5. **`leer`** se ejecuta sin apuntar. **`cambiar`** se apunta, se ejecuta y se cierra con su resultado. Si no se puede apuntar, no se ejecuta.
6. **`confirmar`** apunta el uso como pendiente y responde `InputRequired` con la `pregunta` y el id del uso como `requestState`. La segunda
   llamada solo ejecuta si ese uso es de la misma clave, la misma herramienta y los mismos argumentos, tiene menos de 10 minutos y nadie lo ha
   gastado (`UPDATE … WHERE …`): vale una vez, en cualquier réplica y sin otro secreto. Un `decline` y un `cancel` lo dejan `rechazado`. Un cliente que no sabe preguntar recibe «Esto
   pide confirmación y tu cliente no puede preguntarla: hazlo en la web».

- El puerto `UsosHerramientas` (`puerto_nucleo::claves`) y `UsosHerramientasPostgres`: `usos_herramientas (id UUID PRIMARY KEY, id_usuario UUID NOT NULL
  REFERENCES usuarios ON DELETE CASCADE, id_clave UUID REFERENCES claves_personales ON DELETE SET NULL, nombre_clave TEXT NOT NULL, herramienta
  TEXT NOT NULL, argumentos JSONB NOT NULL, empezado_en TIMESTAMPTZ NOT NULL DEFAULT now(), terminado_en TIMESTAMPTZ, resultado TEXT)`. `resultado`:
  `pendiente`, `hecho`, `error`, `denegado`, `rechazado`; sin él, se cortó a medias.
- Traza: el nombre, la clave (su id), la duración y el resultado. Nunca los argumentos.
- La comprobación de `Host` de `rmcp` se quita: protege a servidores locales sin credenciales, y aquí toda petición trae su clave.
- Repetir una llamada: un modelo puede reintentar con argumentos nuevos, así que una clave de idempotencia no lo evita. El fichero generado lo dice:
  mejor «dar por hecha» que «cambiar el estado».

Escenarios (con dobles, por HTTP): cada paso de arriba; el token de una sesión es un 401; una clave de solo lectura no ve ni ejecuta una de `cambiar`, aunque diga su nombre; sin
el rol, tampoco; si apuntar falla, `ejecutar` no se llama; una confirmación con otros argumentos, de otra clave, caducada o ya usada no ejecuta;
un «no» queda `rechazado`; un cliente 2025-06-18 lista y llama, y en una de `confirmar` recibe el texto. Contra Postgres: dos confirmaciones a la vez
del mismo uso ejecutan una.

### ✅ 53.3 — Lo generado: `puerto generar herramienta`

`puerto generar herramienta <nombre> --usa <caso_de_uso>,… [--efecto leer|cambiar|confirmar]`:

```toml
[[herramienta]]                    # proyectos con --auth local (Fase 53)
nombre = "completar_tarea"         # snake_case, único
efecto = "cambiar"
usa = ["listar_mis_tareas", "actualizar_tarea"]
```

- `usa` se guarda, al revés que en un consumidor: los roles de la herramienta salen de ahí cada vez que se regenera `bootstrap.rs`. Son los de las
  rutas de sus casos de uso (`Access::route_roles`), todos. Hoy el rol está en la ruta REST, y una herramienta llama al caso de uso sin
  pasar por ella: sin esto, se lo saltaría. Lo que comprueba el propio caso de uso (el propietario) ya vale igual.
- **El efecto, si no se dice:** `leer` si todos son `obtener_*` o `listar_*`; `confirmar` si alguno es `borrar_*`; si no, `cambiar`. El comando dice cuál ha
  puesto. `--efecto leer` con un caso de uso que escribe (CRUD o transición) se rechaza.
- Escribe `presentacion/api/src/herramientas/<nombre>.rs` (tuyo desde entonces) y su `pub mod` en `herramientas.rs`, y regenera `bootstrap.rs`. El
  fichero, como un consumidor: `<Nombre>` con un `Arc<dyn …>` por caso de uso, `construir(pool)` desde `cableado`, `Argumentos`, `ejecutar` y, con
  `confirmar`, `pregunta`; y su test con dobles. `ejecutar` responde que aún no está escrita. Sus comentarios dicen lo que hace buena una herramienta:
  una tarea entera, respuestas cortas y sin UUID, errores que digan qué hacer, nada de contraseñas en los argumentos (quedan apuntados).
- La primera escribe además la migración `herramientas`, `pub mod herramientas` en el `lib.rs` de `api` y sus dependencias, `ApiClaves` en
  `bootstrap.rs` y, con web, la 53.4. Al terminar dice cómo conectar: crear una clave y `claude mcp add …`.
- Rechaza, con su ayuda: un proyecto sin auth o con `--auth oidc`; un nombre que no es snake_case o que ya existe; un caso de uso que no existe, o
  que está en `internos` (sus params no llevan `actor`: no mira quién llama).
- `puerto validar`: el fichero de cada `[[herramienta]]`, sus casos de uso (existen, no son internos) y que su efecto les vale. `puerto listar`:
  la sección «Herramientas» (`nombre`, `efecto`, `usa`). La skill `generar-con-puerto`: su fila.

Escenarios (estructurales): el bloque, el fichero, el `pub mod`; el efecto por defecto de cada caso; los rechazos; un re-scaffold que cambia
`--rol` cambia los roles de la herramienta al regenerar; `validar` señala un caso de uso que se quitó, uno que pasó a interno y un fichero que falta.
Compile matrix: en `auth_local`, una herramienta de cada efecto, una con dos casos de uso y otra con rol. `make test/db`, en el e2e de auth local: registro →
login → crear una clave → `tools/list` → `tools/call` → el uso aparece → revocarla → 401.

### ✅ 53.4 — La web: «Claves personales»

- `claves/pagina-claves.tsx` (`PaginaClaves`), escrita una vez, y su ruta `/perfil/claves` en lo regenerado, como la bandeja. `paginas/perfil.tsx` es del
  usuario: el comando imprime el enlace que hay que ponerle.
- Las claves, con lo que pueden, cuándo caducan y cuándo se usaron; crear (nombre, «Puede hacer cambios» sin marcar, 30, 90 o 365 días); el token
  una sola vez, con el `claude mcp add …` para copiar; revocar, con confirmación. Debajo, «Lo que han hecho»: herramienta, clave, argumentos, resultado y
  hora.

Escenarios: el token se ve al crearla y no al volver; «Puede hacer cambios» nace sin marcar; revocar pide confirmación; sin claves y sin usos, lo dice.

### ✅ 53.5 — La prueba: las ideas y las tareas de Radagast

Sobre una copia (`~/dev/puerto-qa/radagast-copia.sh`; está en la 0.37): `leer_ideas` (`listar_mis_ideas`), `apuntar_idea` (`crear_idea`), `descartar_idea`
(`listar_mis_ideas`, `borrar_idea`; `confirmar`) y `completar_tarea`. Es lo que hoy hacen `task ideas` y su skill, y lo que la ficha 0017 tiene
pendiente: borrar una idea al desarrollarla.

- Unas 20 frases reales con la herramienta que tocaría, cinco de ellas sin ninguna. Se mira si Claude Code acierta y qué queda; cada fallo se arregla en
  la descripción o en los errores, y lo aprendido va a los comentarios del fichero generado.
- Si Radagast se queda con ellas o no, lo decide Sergio.

Hecho el 2026-12-30, con Claude Code 2.1.337 y Sonnet 5.5, contra la API de la copia y una base de datos de usar y tirar:

- **Elige bien en las 20:** la herramienta que toca en 15 y ninguna en las otras cinco, tampoco en «Recuérdame mañana…» ni en «Dame una idea para cenar».
- **Lo que falla es buscar.** El modelo no dice las palabras exactas: «comprar el pan» por «Comprar pan», «ITV coche» por «Llevar el coche a la ITV». Con un
  error que solo decía que no la encontraba, se rendía; con uno que enumera las que hay, repite con el título y acierta. Queda en el comentario del
  fichero generado y en `presentacion/AGENTS.md`.
- **`confirmar`, con alguien delante:** la pregunta sale con el nombre de la idea; «Accept» la borra y «Decline» la deja, y el modelo no insiste. Con
  `claude -p` no hay nadie, y queda también `rechazado`: la página dice «Sin confirmar», no «Dijiste que no».
- Tres de las cuatro nombran la entidad que buscan: `generar herramienta` añade también `dominio_<c>` al `Cargo.toml` de `api`.

### 53.6 — Docs (✅) y release

La ADR-0044 (una herramienta no es un caso de uso, los tres efectos, la clave que solo abre MCP, por qué `rmcp`), `contrato.md`, `puerto-toml.md`, una línea
en `AGENTS.md`, el `AGENTS.md` de `presentacion`, los snapshots y el CHANGELOG. `puerto-mcp` es un crate nuevo: el token de la release no puede
publicarlo; la primera vez va a mano, después de los crates que usa y antes que `puerto`.

### Fuera de alcance (Fase 53)

- **Para después, en este orden:** la IA dentro de un caso de uso, con un puerto por tarea en el dominio (el `Cocinero` de Comiditas), no uno genérico
  para el modelo; y un asistente dentro de la app, sobre estas mismas herramientas.
- `--auth oidc` y conectar claude.ai o ChatGPT, que piden OAuth y un servidor público (Keycloak lo tiene en experimental); proyectos sin auth.
- Un límite de usos por clave: obligatorio cuando el modelo lo pague la app.
- Elegir herramientas clave a clave; guardar propuestas para aprobarlas más tarde (`leido_en` no ve lo que cambió entre medias); escribir el cuerpo de
  una herramienta de un solo caso de uso; recursos y prompts de MCP, MCP Apps, WebMCP y RAG.

## Fase 54 — Puerto, también para una persona sola

**Estado:** hecha (2027-01-02), publicada en la 0.40.0. Pedido por Sergio: ¿está Puerto preparado para que lo use una persona, sin IA? Se probó como lo haría ella:
el README, un proyecto recién creado, la TUI en una terminal de verdad y los snippets en su editor. Generar y arrancar funciona; lo que falla
es lo que lee una persona antes de saberse los comandos.

### ✅ 54.1 — Los README dicen comandos que existen

El README del repositorio y el de crates.io mandan ejecutar `make run`, `make web/sync`, `make worker`… en un proyecto generado. Desde la
Fase 34 no hay Makefile: el primer comando tras `puerto nuevo` falla.

- `README.md` y `crates/cli/README.md` usan `task`. Los `make` de la tabla final son los de este repositorio y se quedan.
- Un test lee los bloques `bash` de los dos: cada línea `puerto …` tiene que aceptarla la definición de clap, sus campos tras `--` tienen que
  poder leerse, y cada `task <tarea>` tiene que existir en el Taskfile de un proyecto con todo.

Escenarios: una opción que ya no existe, una tarea renombrada y un `make` en un proyecto generado hacen fallar el test.

### ✅ 54.2 — Cada proyecto trae un `README.md`

Un proyecto solo trae `AGENTS.md`, que habla al agente. Quien clona el repositorio no tiene por dónde empezar.

- `template/README.md`, con el nombre del proyecto (`cargo-generate.toml`): qué hace falta, cómo se arranca, los comandos del día a día, dónde
  está cada cosa, qué se edita y qué no, y el enlace a la documentación. Corto: lo que explica `AGENTS.md` o la web no se repite.
- Lo que depende del proyecto va entre marcas, como las de web (`<!-- web -->`): `<!-- db -->`. Un proyecto sin base de datos no lee nada
  de migraciones.
- `puerto nuevo` termina diciendo dónde está la documentación.

Escenarios: cada sabor de proyecto lleva su README sin marcas, con su nombre y solo con tareas que su Taskfile tiene.

### ✅ 54.3 — «¿Qué quieres hacer?»: una guía por necesidad en la web

Sergio pidió una chuleta o un playbook como los de gov.uk, con la duda de si se quedaría viejo. Una chuleta con las opciones ya existe, y no
puede quedarse vieja porque sale de clap (`--help`, el Manual de la TUI, la referencia de la web). Lo que falta es lo contrario: entrar por la
necesidad («quiero que un pedido se pueda cancelar») y salir con el comando.

- Una sola página, `docs/start/recetas` («¿Qué quieres hacer?»). Cada receta: un título que es la necesidad, el comando, lo que queda por
  escribir a mano y el enlace a su guía. No explica opciones: eso lo hace la guía.
- **Para que no se quede vieja, un test la ejecuta.** Crea el proyecto de la primera receta y lanza en orden cada `puerto …` de la página sobre
  él; la última, `puerto validar`. Si cambia un comando, falla `make test` y no quien la lea. No compila lo que escriben: eso se hizo una vez, a
  mano, con Postgres (`task comprobar` tras todas las recetas, tras renombrar un campo y tras quitar una entidad), y de ahí salió 54.6.

### ✅ 54.4 — La TUI, al día

Probada en una terminal (80×24, 100×30, 120×40), con un proyecto con todo, uno vacío y Radagast. Lo que falla:

- El comando que va a ejecutar no se ve en `scaffold`: queda por debajo del borde en una terminal de 30 líneas. Pasa a un recuadro propio, fijo.
- Un comando que falla cierra el formulario y pierde lo escrito. Si falla, el formulario sigue como estaba.
- El mapa no dibuja una entidad cuyo nombre empezaría fuera del borde (en Radagast, `Conversacion`, la elegida).
- «Intro abrir» sale en Contextos y Relaciones, donde Intro no hace nada.
- El resultado del último comando tapa las teclas hasta que se abre un formulario. Se va con la siguiente tecla.
- No ofrece `deshacer` ni `actualizar` (37.6, 37.7), ni la casilla `--simular` (37.5) en los generadores.
- No enseña las herramientas (Fase 53): van en el detalle de la entidad cuyos casos de uso usan.

### ✅ 54.5 — Los snippets, solo los de tu editor

`puerto nuevo` escribía los de Zed y los de VS Code en cada proyecto. Un editor es de quien programa, no del proyecto; y dos de las tres formas
de cargarlos que decía la CLI no funcionan:

- **Zed no lee `.zed/snippets/` de un proyecto**, solo `~/.config/zed/snippets/` (`SnippetProvider::new` sin directorios, en la 1.30.2 y en
  `main`).
- **LuaSnip** pide un `package.json` para `lazy_load({ paths })`; un `.code-snippets` suelto se carga con `load_standalone({ path })`.
- **VS Code** los carga, pero los de Rust y SQL no llevaban `scope` y salían en cualquier lenguaje.

Cambia:

- `puerto nuevo` no escribe ninguno. `puerto generar snippets --ide zed|vscode` pide el editor (**incompatible**: sin `--ide` ya no escribe los
  dos) y clap valida el valor, así que la TUI lo ofrece con `←`/`→`.
- Cada snippet de `.vscode/` lleva su `scope`: `rust`, `sql` o `typescriptreact`.
- Lo que imprime dice la verdad: en Zed, que hay que copiarlos a `~/.config/zed/snippets/` y unirlos si ya hay un `rust.json`; en nvim, el
  `load_standalone`.

Escenarios: un proyecto nuevo no tiene `.zed/` ni `.vscode/`; sin `--ide`, un error que dice los valores; cada snippet de VS Code con `scope`.

**En la release:** la guía de migración dice que `puerto generar snippets` pide `--ide`.

**Fuera los que escribían el fichero entero de una entidad** (decidido por Sergio el 2027-01-02): `domain-model`, `domain-errors`,
`repository-trait`, `object-mother`, `inmemory-repo`, `persistence-entity`, `persistence-repo`, `sqlx-repo-test-module`, `poem-dto`,
`poem-error-mapper` y `poem-api-struct`. Repetían `generar scaffold` y eran de antes del bloqueo optimista (ADR-0042): un repositorio escrito con
ellos pisaba los cambios de otro sin avisar. Quedan los trozos que van dentro de un fichero; sus tests los prueban sobre una entidad generada.

### ✅ 54.6 — Una tarea o un consumidor pueden llamarse como el caso de uso que usan

Lo encontró la página de 54.3 al compilar lo que generan sus recetas: `generar tarea-programada caducar_pedidos --usa caducar_pedidos` escribía
un `struct CaducarPedidos` junto a un `use …::CaducarPedidos`, y el worker no compilaba (`puerto validar` lo daba por bueno). Con un consumidor,
igual. Es el nombre que sale solo.

- Las dos plantillas importan el módulo del caso de uso (`Arc<dyn caducar_pedidos::CaducarPedidos>`), como ya hacían las herramientas (Fase 53).
  Los ficheros ya escritos no cambian: son del usuario.

Escenario: `kafka_all` lleva un consumidor y una tarea con el nombre de su caso de uso; su proyecto compila.
