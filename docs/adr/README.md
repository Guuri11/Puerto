# Architecture Decision Records

One file per decision that is **not visible in the code**: a trade-off, a convention chosen over an
alternative, a measured result. The code says *what*; an ADR says *why*, so a later session — a
person's or an agent's — inherits the reason instead of re-deriving it or reverting it.

Format: `NNNN-title.md` with **Context**, **Decision**, **Consequences**. Never rewrite an accepted
ADR; supersede it with a new one and link both ways.

| # | Decision | Status |
|---|---|---|
| [0001](0001-enum-value-objects-implement-fromstr.md) | Enum value objects implement `FromStr` | Accepted |
| [0002](0002-response-enums-allow-large-enum-variant.md) | Response enums allow `large_enum_variant` | Superseded by 0039 |
| [0003](0003-unique-indexes-are-partial.md) | Unique indexes are partial (`WHERE deleted = false`) | Accepted |
| [0004](0004-generate-use-case-never-overwrites.md) | `generate use-case` never overwrites and patches `routes.rs` | Accepted |
| [0005](0005-sql-reserved-words-only-in-db-projects.md) | SQL reserved words rejected only in `--db` projects | Accepted |
| [0006](0006-logging-through-tracing-not-a-logger-port.md) | Logging through `tracing`, not a `Logger` port | Accepted |
| [0007](0007-error-contract-code-in-name-422.md) | Error contract: code in `name`, validation is 422 | Accepted |
| [0008](0008-liveness-readiness-graceful-shutdown.md) | Liveness, readiness and graceful shutdown in every project | Accepted |
| [0009](0009-generated-projects-pin-their-toolchain.md) | Generated projects pin their toolchain and use edition 2024 | Accepted |
| [0010](0010-generated-agent-rules-are-tested.md) | Generated agent rules have a root entry point and are tested | Accepted |
| [0011](0011-templates-own-shape-types-own-decisions.md) | Templates own the shape of generated code; `types.rs` owns per-field decisions | Accepted |
| [0012](0012-presentation-holds-use-case-ports.md) | Presentation holds use case ports; routes are tested with mocks | Accepted |
| [0013](0013-web-frontend-react-daisyui-bun.md) | Web frontend: React + daisyUI on Bun; structure by Puerto, wire types from OpenAPI | Accepted (layers superseded by 0025) |
| [0014](0014-entity-ids-are-generated-newtypes.md) | Entity ids are generated newtypes | Accepted |
| [0015](0015-repositories-return-one-repository-error.md) | Repositories return one `RepositoryError` | Accepted |
| [0016](0016-lists-are-offset-pages.md) | Lists are offset pages, capped in the domain | Accepted |
| [0017](0017-runtime-crates-next-to-the-generator.md) | Runtime crates next to the generator, one per layer | Accepted |
| [0018](0018-domain-events-outbox-pluggable-transport.md) | Domain events: unit of work, outbox, pluggable transport (`db`, `kafka`) | Accepted |
| [0019](0019-generated-code-is-formatted-by-cargo-fmt.md) | Generated code is formatted by `cargo fmt` | Accepted |
| [0020](0020-mail-port-per-mail-sent-from-the-worker.md) | Mail: a port per mail, templates in infrastructure, sent from the worker | Accepted |
| [0021](0021-auth-one-authenticator-port-oidc-or-local.md) | Auth: one `Authenticator` port, two adapters (OIDC, local sessions) | Accepted |
| [0022](0022-references-are-typed-ids-checked-by-foreign-keys.md) | References between entities are typed ids, checked by foreign keys | Accepted |
| [0023](0023-crates-por-contexto-y-capa.md) | Un crate por contexto y capa en los proyectos generados | Aceptada |
| [0024](0024-lo-generado-en-castellano.md) | Lo que genera Puerto, en castellano | Aceptada |
| [0025](0025-el-frontend-es-presentacion.md) | El frontend generado es presentación: contenedores sobre el cliente tipado | Aceptada |
| [0026](0026-casos-de-uso-sin-fontaneria.md) | Los casos de uso de escritura: la entidad emite, la factoría guarda, el span registra | Aceptada |
| [0027](0027-la-marca-es-del-proyecto.md) | La marca es un fichero del proyecto, sobre los temas de daisyUI | Aceptada (el «un solo diseño», sustituido por 0028) |
| [0028](0028-los-bloques-web.md) | Los bloques web: variantes de un hueco, instaladas por la CLI | Aceptada |
| [0029](0029-como-se-construye-un-caso-de-uso-es-del-usuario.md) | Cómo se construye cada caso de uso es del usuario (`cableado/src/<c>/casos.rs`) | Aceptada |
| [0030](0030-anadir-un-campo-es-una-fusion-a-tres-bandas.md) | Añadir un campo es una fusión a tres bandas (`puerto generar campo`) | Aceptada |
| [0031](0031-devenv-y-taskfile.md) | Las herramientas con devenv, las tareas con Taskfile (sin `Makefile`) | Aceptada |
| [0032](0032-deshacer-sin-commits.md) | Deshacer sin commits: el antes y el después en `.puerto/` | Aceptada |
| [0033](0033-actualizar-lo-hace-el-agente.md) | Subir de versión lo hace el agente, con lo que le prepara `puerto actualizar` | Aceptada |
| [0034](0034-los-ficheros.md) | Los ficheros: un campo `fichero`, un almacén por URL y una ruta por campo | Aceptada |
| [0035](0035-el-ciclo-de-la-cuenta-local.md) | El ciclo de la cuenta local: tokens de un solo uso y correos desde el caso de uso | Aceptada |
| [0036](0036-las-tareas-programadas.md) | Las tareas programadas: un bucle del worker y una fila por disparo | Aceptada |
| [0037](0037-en-vivo.md) | En vivo: un aviso por SSE, repartido con `pg_notify` | Aceptada |
| [0038](0038-los-intentos-del-login.md) | Los intentos del login: por email, en Postgres y con la regla en el proyecto | Aceptada |
| [0039](0039-las-respuestas-de-la-api-compartidas.md) | Las respuestas de la API, compartidas en `puerto-web` | Aceptada |
| [0040](0040-las-comprobaciones.md) | Las comprobaciones: un comando, un hook al subir y ninguno mientras se trabaja | Aceptada |
| [0041](0041-las-instrucciones-del-agente.md) | Las instrucciones del agente: un raíz corto y el resto donde se usa | Aceptada |
| [0042](0042-el-bloqueo-optimista.md) | El bloqueo optimista: `guardar` no escribe sobre una fila que cambió | Aceptada |
| [0043](0043-varias-entidades-en-un-contexto.md) | Varias entidades en un contexto: un módulo cada una | Aceptada |
| [0044](0044-las-herramientas-de-un-asistente.md) | Las herramientas de un asistente: un fichero tuyo, un efecto y una clave personal | Aceptada |
