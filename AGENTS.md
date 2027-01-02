# Puerto — Instrucciones para agentes

Puerto es una CLI en Rust que genera proyectos full-stack DDD. Usa `cargo-generate` para crear
workspaces con un crate por contexto y capa (ADR-0023), siguiendo Clean Architecture (hexagonal,
puertos y adaptadores). Todo lo que genera va en castellano (ADR-0024, `docs/glosario.md`); el
código fuente de Puerto sigue en inglés.

## Stack

- Rust (edition 2024) · cargo-generate · poem-openapi · tokio
- mockall (tests) · thiserror (errores) · async-trait

## La estructura de Puerto

```
crates/
  nucleo/    puerto-nucleo, el runtime que importa el dominio (ADR-0017): ErrorRepositorio, Pagina,
             PeticionPagina y los puertos de eventos (ADR-0018), correo (ADR-0020), auth
             (ADR-0021), ficheros (ADR-0034), en vivo y notificaciones (ADR-0037), claves personales
             (ADR-0044); sus dobles, tras la feature `pruebas`
  macros/    puerto-macros: #[requiere_rol("<rol>")] (ADR-0021 § 4), usado como puerto_web::requiere_rol
  web/       puerto-web: App (tracing, CORS, apagado ordenado), Config::from_env, las sondas de salud,
             RespuestaError, BearerAuth / BearerAuthOpcional, GET /en-vivo, la bandeja y /claves
  sqlx/      puerto-sqlx (--db): el pool, las migraciones, mapear_error_sqlx; el outbox, los correos
             enviados, las sesiones, los avisos en vivo (LISTEN/NOTIFY), la bandeja y las claves en Postgres
  eventos/   puerto-eventos (el worker): Relay, Consumidor, Worker, procesar_una_vez, Programacion
             y el bucle de cada tarea programada (ADR-0036)
  kafka/     puerto-kafka (--eventos kafka); compilarlo pide cmake y las cabeceras de libcurl
  correo/    puerto-correo: el envío SMTP (lettre), Plantillas (minijinja), enviar_una_vez
  auth/      puerto-auth: features `oidc` (AutenticadorOidc) y `local` (HasherArgon2)
  ficheros/  puerto-ficheros: AlmacenFicherosObjectStore (disco, memoria; S3 con la feature `s3`), FICHEROS_URL
  mcp/       puerto-mcp: Herramienta, Efecto, Herramientas y el endpoint `servicio` (sobre rmcp; ADR-0044)
  cli/       el binario `puerto`
    src/main.rs         la definición de la CLI (clap) y el despacho
    src/commands/       nuevo, listar, validar
    src/generators/     un generador por capa y por funcionalidad; layout.rs (toda ruta de un proyecto
                        generado), naming.rs, types.rs (el registro de tipos), merge.rs, conflict.rs
                        (guarda de sobrescritura), consistency.rs (deriva), add_field.rs (a tres bandas)
    src/templates/      las plantillas .tera (embebidas con include_dir)
    src/patchers/       routes_rs.rs: el campo de cada caso de uso nuevo en Api<Entidad>
    src/tui/            `puerto` a secas (Fase 35): solo lee puerto.toml y lanza la CLI como proceso hijo
    src/runtime.rs      de qué crates del runtime depende un proyecto y en qué versión
    src/diagnostics.rs  los errores de lo que se escribe, como los de rustc (Fase 37)
    src/history.rs      .puerto/historial y `puerto deshacer`; src/tree.rs, la copia y la foto
                        de un proyecto (también de --simular y de `generar campo`)
    src/puerto_toml.rs  los structs serde de puerto.toml y el parser de campos
    src/validation.rs   los predicados de nombres del parser y de `puerto validar`
    src/tests/          un módulo por área, el compile matrix #[ignore] (`make test/full`), los snapshots
    template/           la plantilla de `puerto nuevo` (se edita aquí): el workspace, el demo Saludo,
                        presentacion/{cableado,api}, web/ y los AGENTS.md de cada proyecto (ADR-0010)
docs/adr/            el porqué de las convenciones (empieza aquí)
docs/glosario.md     los nombres de lo generado; una palabra nueva se pregunta y se añade antes
```

- Los crates del runtime comparten la versión de `cli/` y los proyectos generados piden su minor;
  el compile matrix compila contra este checkout (`[patch.crates-io]`)
- Copias que un test compara byte a byte con su original (se cambian las dos): las migraciones de
  `crates/sqlx/migrations/` (`outbox`, `sent_mails`, `processed_events`, `scheduled`, `users`, `auth`,
  `notifications`) con las de
  `templates/infrastructure/` y `templates/auth/`, y `bootstrap.rs` y `cableado/` de la plantilla
  (`saludo/casos.rs` incluido) con lo que escribe el generador
- Nunca `bun install` en `template/web/`: la plantilla va embebida (hay test)

## puerto.toml — Fuente de verdad

Cada proyecto generado tiene un `puerto.toml` en la raíz: `[proyecto]`, un `[[entidad]]` por
entidad (`nombre` en PascalCase, `casos_de_uso` en snake_case, `[[entidad.campos]]` con `nombre` y
`tipo`), y `[[objeto_valor]]`, `[[consumidor]]`, `[[correo]]`, `[[tarea_programada]]`, `[[herramienta]]`. El esquema, el registro de tipos y la
derivación de identificadores, en `.claude/rules/puerto-toml.md`.

- `generar scaffold` añade el bloque `[[entidad]]`. Sobre una entidad que ya tiene ficheros se
  rechaza salvo con `--forzar` (en modo interactivo, pregunta), que actualiza el bloque en su sitio
  y conserva los casos de uso añadidos con `generar caso-de-uso`
- Todos los identificadores derivados salen de `nombre` y de `casos_de_uso`. Sin `campos`, la
  entidad lleva `nombre: String` (también un correo)
- **Nombres reservados** (los rechazan la CLI y `puerto validar`): los campos de sistema (`id`,
  `creado_en`, `actualizado_en`, `borrado`, `borrado_en`, `leido_en`), las palabras clave de Rust, las entidades
  que chocan con lo generado (`Error`, `String`, `Option`, `Uuid`…) o con un contexto (`Correo`;
  `Usuario`, `Me`, `Auth` con auth) y, con `--db`, las palabras reservadas de PostgreSQL como
  nombre de campo (`desc`, `order`, `user`…) y las entidades cuya tabla crea Puerto (`Sesion`,
  `Notificacion`…; si ya estaba, `validar` solo avisa). También los campos duplicados
- `generar caso-de-uso` rechaza una acción que ya existe (las CRUD también), escribe un fichero en
  `aplicacion_<c>` con su `pub mod` y añade su campo a `Api<Entidad>` en `rutas.rs`
- `puerto nuevo --nombre`: minúsculas, dígitos, `-` y `_`, y empieza por letra
- `puerto validar` comprueba además los tipos (el registro de tipos), que cada `[[entidad]]` tiene
  código en disco y está cableada, y que ninguna referencia cierra un ciclo entre contextos. Una
  entidad a medias (con dominio y sin alguna capa) solo es un aviso: el cableado no la nombra hasta
  que tiene todas (Fase 47). Un fichero que Puerto reescribe entero y no dice lo que escribiría es un
  error, o un aviso si el runtime del proyecto es de otra minor (48.1, `bootstrap::generated_files`)

## Arquitectura del proyecto generado

Cada proyecto generado es un workspace de Cargo con un crate por contexto y capa (ADR-0023); cada
entidad es un contexto, salvo que comparta el de otra con `--contexto` (ADR-0043). La regla de dependencias (solo hacia dentro) la impone Cargo:

```
rest_<c> → aplicacion_<c> → dominio_<c> → nucleo, puerto-nucleo
infra_<c> → dominio_<c>                    (solo cableado y los binarios dependen de infra_*)
```

- **Dominio** (`dominio_<c>`) — Rust puro, sin más crates externos que std, async-trait, thiserror
  y `puerto-nucleo`
- **Aplicación** (`aplicacion_<c>`) — un fichero por caso de uso: params, trait, doble,
  implementación y tests; importa solo el dominio
- **Infraestructura** (`infra_<c>`) — adaptadores (en memoria, Postgres); importa el dominio
- **REST** (`rest_<c>`) — API REST con poem-openapi; importa aplicación y dominio
- **Presentación** (`presentacion/`) — `cableado` (la raíz de composición), `api` y `worker` (los
  binarios)

Una referencia `cliente_id:ref:Cliente` hace que `dominio_pedido` dependa de `dominio_cliente`;
Cargo no admite ciclos, así que el mapa de contextos lo vigila el compilador.

## Reglas críticas

- **Variables de la plantilla**: `{{project-name}}`, solo en los ficheros que lista el `include` de
  `cargo-generate.toml` (`puerto.toml`, `presentacion/api/Cargo.toml`, `web/index.html`,
  `web/src/marca/marca.ts`). Los ficheros que no están en la lista se copian tal cual.
- **Los `Cargo.toml` de la plantilla se llaman `Cargo.toml.liquid`**: cargo-generate les quita la
  extensión (también a los `SKILL.md.liquid` de `.claude/skills/`: con su nombre, Claude
  Code los tomaría por skills de este repositorio). El raíz lleva `PUERTO_RUNTIME_VERSION`, que `commands/new.rs` sustituye por la versión
  de la CLI (`runtime::render_manifest`).
- **`no_workspace: true`** tiene que ir en `GenerateArgs` — evita que cargo-generate intente añadir
  el proyecto generado como miembro del workspace de Puerto.
- **Nunca añadas `[package]` al `Cargo.toml.liquid` raíz de la plantilla** — es solo un manifiesto
  de workspace.
- **`members` va por glob** (`contextos/*/*`, `presentacion/*`): un glob que no casa con nada,
  Cargo lo lee como una ruta y no carga el workspace. Un proyecto `--sin-demo` no lista
  `contextos/*/*` hasta el primer contexto; `migrador` solo aparece en los proyectos `--db`.
- **Toda ruta de un proyecto generado se pide a `generators/layout.rs`**, nunca se escribe literal; lo
  de una entidad, con su `Place` (`config.place(&pascal)`), que sabe en qué contexto y módulo está.
- **`cableado/` y `generado/bootstrap.rs` son generados** — nunca se editan a mano ni se commitean
  ediciones a mano en los proyectos generados, salvo `cableado/src/<c>/casos.rs` (ADR-0029).

## Comandos de la CLI

Las opciones de cada comando, con lo que hace cada una, salen de la definición de clap
(`crates/cli/src/main.rs`): `puerto <comando> --help` (aquí, `cargo run -q -p puerto -- generar
scaffold --help`) o la pestaña Manual de la TUI. Lo que cada uno escribe en `puerto.toml`, en
`.claude/rules/puerto-toml.md`.

```bash
puerto                                    # en un proyecto: la TUI (contextos, mapa, generadores)
puerto nuevo [--nombre <n>] [--db|--sin-db] [--eventos db|kafka] [--auth oidc|local] [--sin-web]
             [--sin-demo] [--portada [--ruta-app /panel]|--sin-portada] [--destino <dir>]
puerto listar
puerto validar [--json]                   # tipos, nombres, reservados, ciclos, deriva manifiesto/disco
puerto deshacer [--forzar]                # revierte el último `generar` (.puerto/historial, ADR-0032)
puerto actualizar                         # las guías de migración hasta la versión de la CLI (ADR-0033)

puerto generar scaffold <Entidad> [--forzar] [opciones] [-- <campos>]  # todas las capas
puerto generar dominio|aplicacion|repositorio|presentacion <Entidad>   # una capa; sobre una que existe,
                                          # preguntan o se niegan (--forzar). dominio admite -- <campos>
puerto generar web <Entidad> [--forzar]   # solo las pantallas (proyectos con web)
puerto generar campo <Entidad> [--generado <campo>] [--por-defecto campo=valor] [-- <campos>]   # campos nuevos, o que el
                                          # servidor pone, fusionados a tres bandas; con --db, el ALTER TABLE
puerto generar caso-de-uso <Entidad> <accion> [--interno]
puerto generar transicion <Entidad> <verbo> [--evento <tipo>] [--rol <roles>] [--solo-rol] [--interno]
puerto generar objeto-valor <Nombre> <tipo|email|dinero> [--ejemplo <valor>]   # o <Nombre> -- <campos>: un compuesto
puerto generar evento <Entidad> <nombre>                                        # con eventos
puerto generar consumidor <nombre> --tras <evento>,… [--usa <caso_de_uso>,…]    # con eventos
puerto generar tarea-programada <nombre> --cron "<expr>" [--zona <IANA>] [--usa <caso_de_uso>,…]  # con --db
puerto generar herramienta <nombre> --usa <caso_de_uso>,… [--efecto leer|cambiar|confirmar]   # MCP, con --auth local
puerto generar notificaciones             # la bandeja de cada usuario (auth y eventos)
puerto generar notificacion <nombre> --tras <evento>,… --para <campo>   # a la bandeja, tras unos eventos
puerto generar correo <nombre> [--tras <evento>,… --para <campo>] [-- <campos>]
puerto generar web-bloque [<hueco>/<variante> [<Entidad>]] [--forzar]          # sin argumento, el catálogo
puerto generar migracion <nombre>                                               # con --db
puerto generar bloqueo-optimista <Entidad>   # `leido_en` y `Conflicto` (ADR-0042) en una entidad de antes de la 0.37
puerto generar ciclo-cuenta [--forzar]   # el ciclo de la cuenta local en un proyecto de antes de la 0.34
puerto generar bootstrap [--permitir-faltantes]   # regenera cableado y bootstrap.rs; se niega si hay deriva
puerto generar snippets --ide zed|vscode  # los de un editor; `puerto nuevo` no escribe ninguno
puerto generar --simular <subcomando> …   # lo que cambiaría, sobre una copia del proyecto
```

- **Campos**, tras `--`: `precio:i64`, `!` al final para único (`sku:String!`), `nota:opt:String`,
  `etiquetas:vec:String`, `ocurrido_en:DateTime`, `meta:map`; con objeto valor `nombre:Nombre:String`,
  `estado:Estado:enum:Activo/Inactivo`, `email:Email` (compartido), `precio:Precio:dinero`;
  referencias `cliente_id:ref:Cliente`, `revisor_id:ref:opt:Cliente`, `etiquetas:vec:ref:Etiqueta`;
  ficheros `foto:fichero`, `anexos:vec:fichero` (sus rutas, en `.claude/rules/contrato.md`).
  La tabla entera, en `.claude/rules/value_objects.md`
- **Opciones de `scaffold`**: `--unico a,b`, `--orden=-puntos,nombre`, `--por-defecto campo=valor`,
  `--generado <campo>` (con `--por-defecto`, solo lo cambian los métodos), `--ejemplo campo=valor`, `--textos 'campo.Variante=texto'`,
  `--sin crear,actualizar,borrar` (los que la entidad no tendrá), `--contexto <c>` (en un módulo de
  los crates de otro contexto; también en `dominio`); con auth,
  `--publico <casos>`, `--rol caso=rol`, `--privado <campos>`, `--propietario <campo>`,
  `--solo-rol <casos>`. Un re-scaffold sin ellas conserva lo que dice el bloque

## Comandos de make

```bash
make run           # Ejecuta la CLI puerto (pide el nombre del proyecto)
make test          # Tests estructurales rápidos (estructura de lo generado y snapshots)
make test/full     # Lento: genera proyectos reales, ejecuta su `clippy --all-targets -D warnings` y sus tests
                   #        y los checks del frontend generado (necesita `bun` en el PATH)
make test/db       # Lento: un proyecto --db generado contra un Postgres + Mailpit desechables (Docker + sqlx-cli);
                   #        también el e2e de la API de un proyecto con auth local (registro → login → /me → logout)
make test/kafka    # Lento: el transporte Kafka contra un Redpanda desechable (+ Postgres, Mailpit; Docker, cmake)
make test/mail     # Lento: el adaptador SMTP contra un Mailpit desechable (Docker)
make test/ficheros # Lento: el adaptador S3 de puerto-ficheros contra un S3Mock desechable (Docker)
make test/auth     # Lento: el adaptador OIDC + la API de un proyecto OIDC generado contra un Keycloak 26.8
                   #        y un Postgres desechables (Docker + sqlx-cli)
make test/mutation # Lento: cargo-mutants sobre validation / migrations / types / patchers
make test/snapshots # Regraba los snapshots de lo generado tras un cambio de salida intencionado
make lint          # cargo clippy --workspace --all-targets -- -D warnings
make check         # cargo check --workspace
make format        # cargo fmt --all -- --check
make format/fix    # cargo fmt --all
```

## Lista de comprobación al terminar

- [ ] La especificación estaba en `PLAN.md` y los tests se escribieron antes que la implementación
- [ ] Las palabras nuevas de lo generado, en `docs/glosario.md` antes de usarlas
- [ ] `make test` pasa (tests estructurales — rápidos)
- [ ] `make test/full` pasa (los proyectos generados lintean limpios y pasan sus tests — lento;
      necesita `bun` en el `PATH` para los escenarios web)
- [ ] `make test/db` pasa cuando el cambio toca la generación `--db` (repositorio Postgres,
      migraciones, SQL)
- [ ] Cambio de Tier 1 (plantillas, esquema, bootstrap, migraciones, patchers): diff leído entero —
      ver `.claude/rules/workflow.md` § Niveles de riesgo
- [ ] Un commit por pieza; una decisión de diseño sin rastro en el código lleva una ADR; docs
      solo donde cambió el comportamiento
- [ ] `make lint` limpio (cero warnings)
- [ ] `make format/fix` ejecutado

## El contrato del proyecto generado

Lo que recibe cada proyecto (crates, runtime, web, eventos, auth, correo, referencias…), en
`.claude/rules/contrato.md`.

## Reglas detalladas

Las de `.claude/rules/` con `paths:` solo se cargan al abrir un fichero de su área; ábrelas a mano
si trabajas en ella sin haber leído uno.

- `.claude/rules/contrato.md` — Lo que recibe cada proyecto generado, funcionalidad a funcionalidad
- `.claude/rules/architecture.md` — Reglas de capas, convenciones de nombres, patrones de error
- `.claude/rules/puerto-toml.md` — Esquema de puerto.toml + tabla de derivación de identificadores
- `.claude/rules/testing.md` — Ciclo TDD, nombres de tests, patrón AAA, qué sí y qué no
- `.claude/rules/testing-conventions.md` — Object Mother, dobles, tabla de nombres
- `.claude/rules/workflow.md` — Flujo de desarrollo de Puerto (Spec-Driven) + TDD del proyecto generado
- `.claude/rules/value_objects.md` — Objetos valor: sintaxis, esquema y su paso por las capas
- `.claude/skills/release/SKILL.md` (`/release`) — Versionado, changelog, proceso de release, cambios incompatibles, crates.io
- `docs/adr/` — Architecture Decision Records
- `docs/glosario.md` — El vocabulario de lo generado
