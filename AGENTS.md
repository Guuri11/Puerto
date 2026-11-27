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
  nucleo/           — `puerto-nucleo`, crate del runtime (ADR-0017): `ErrorRepositorio`, `PeticionPagina`,
                      `Pagina<T>`; `eventos` (ADR-0018): `EventoDominio`, `SobreEvento`, `ManejadorEvento`,
                      la política de entrega y los puertos de transporte; `correo` (ADR-0020): `Correo`,
                      `EnviadorCorreo`, `CorreosEnviados`; `auth` (ADR-0021): `Principal`, `Autenticador`,
                      `ErrorAuth`, `auth::dobles::{MockAutenticador, MadrePrincipal}` (feature `pruebas`).
                      Los proyectos generados dependen de él en la minor de la CLI; misma versión de
                      workspace que `cli/`. El compile matrix compila contra este checkout
                      (`[patch.crates-io]`, que solo añade el arnés de tests)
  macros/           — `puerto-macros` (proc-macro, ADR-0021 § 4): `#[requiere_rol("<rol>")]`, usado como
                      `puerto_web::requiere_rol` — un 403 al principio de un handler que recibe
                      `auth: BearerAuth`; si se usa mal, emite el método sin tocar junto al error
  web/              — `puerto-web`, el runtime de presentación: `App` (tracing, CORS, apagado ordenado),
                      `Config::from_env`, las sondas de salud, `RespuestaError { codigo, mensaje }`;
                      `auth`: `BearerAuth` (pregunta al `Arc<dyn Autenticador>` que las rutas llevan
                      como data; 401 `auth.no_autenticado`, 503 `auth.no_disponible`), `prohibido()`,
                      `BearerAuthOpcional` (el llamante si lo hay, nunca un 401: rutas públicas con
                      campos privados)
  sqlx/             — `puerto-sqlx`, el runtime de Postgres (proyectos `--db`): `crear_pool_postgres`,
                      `ejecutar_migraciones(pool, &MIGRADOR)`, `ping`, `mapear_error_sqlx` (`_con` las
                      `ClaveForanea` de una entidad: `23503` → `ReferenciaInexistente(campo)`, ADR-0022);
                      para proyectos con eventos, `uow::TransaccionPostgres`,
                      `eventos::{OutboxPostgres, EntregasPostgres, SuscripcionPostgres, DescartadosPostgres}`
                      y `migrations/outbox.sql` (el `templates/infrastructure/outbox.sql` de la CLI debe
                      coincidir byte a byte — hay test); para correo (ADR-0020)
                      `correo::CorreosEnviadosPostgres` y `migrations/sent_mails.sql` (misma regla con
                      `templates/infrastructure/sent_mails.sql`); para cuentas locales (ADR-0021)
                      `auth::{SesionesPostgres, CredencialesPostgres}`, el token de sesión (256 bits; la
                      fila guarda su SHA-256), `ttl_sesion_from_env` y `migrations/{users,auth}.sql`
                      (byte a byte con `templates/auth/users.sql` y `templates/auth/local/auth.sql`)
  eventos/          — `puerto-eventos`, el runtime del worker (proyectos `--eventos`, ADR-0018): `Relay`
                      (outbox → `PublicadorEventos`), `Consumidor` (suscripción → `ManejadorEvento`,
                      `decidir`, descarte antes de retirar), `Worker` + `Bucles` (salud en `WORKER_PORT`,
                      drenaje con SIGTERM), `ConfigWorker::from_env`
  kafka/            — `puerto-kafka`, el transporte Kafka (`--eventos kafka`, ADR-0018): `ConfigKafka`
                      (`KAFKA_BROKERS`, `KAFKA_TOPIC_PREFIX`, `asegurar_topics`), `PublicadorKafka`,
                      `SuscripcionKafka` (un registro por lote, reintento en proceso, commit tras el
                      resultado). `make test/kafka` lo prueba contra Redpanda. Compilarlo pide `cmake` y
                      las cabeceras de libcurl (librdkafka 2.12 incluye `curl/curl.h` aunque no use curl)
  correo/           — `puerto-correo`, el correo (ADR-0020): `ConfigCorreo` (`SMTP_URL`, `MAIL_FROM`),
                      `EnviadorCorreoSmtp` (lettre, rustls; 5xx → `Permanente`, el resto → `Transitorio`),
                      `Plantillas` (minijinja, estricto, el asunto en una línea), `enviar_una_vez` (el
                      registro de enviados, luego el envío, luego la marca) y, tras la feature `pruebas`,
                      `EnviadorCorreoGrabador` / `CorreosEnviadosEnMemoria`. Los puertos (`Correo`,
                      `EnviadorCorreo`, `CorreosEnviados`) son de `puerto-nucleo`. `make test/mail` lo
                      prueba contra Mailpit
  auth/             — `puerto-auth`, adaptadores de auth (ADR-0021). Feature `oidc`: `ConfigOidc`
                      (`AUTH_ISSUER`, `AUTH_AUDIENCE`, `AUTH_ROLES_CLAIM`), `ClaimRoles` (un nombre de
                      primer nivel tal cual; si no, una ruta con puntos), `AutenticadorOidc::descubrir`
                      (solo RS256/ES256, `iss`/`aud`/`exp`/`nbf` ± 60 s, un `kid` desconocido vuelve a
                      pedir el JWKS como mucho una vez por minuto; el `id_usuario` del `Principal` es
                      nil). Feature `local`: `HasherArgon2`. Sus tests activan la feature con una
                      dev-dependency sobre sí mismo. `make test/auth` lo prueba contra Keycloak
  cli/              — El binario `puerto`
    src/main.rs     — Definición de la CLI y despacho
    src/commands/   — Handlers de comandos (new, list, validate)
    src/generators/ — Generadores por capa + bootstrap (`cableado`, con los `casos.rs` del usuario, y `bootstrap.rs`), crates (el
                      `Cargo.toml` y el `lib.rs` plano de cada crate de un contexto), merge (contrato e
                      implementación de un caso de uso en un fichero), conflict (guarda de
                      sobrescritura), consistency (deriva, incluida la deriva textual de auth en
                      `rutas.rs`), auth (`nuevo --auth`: el contexto `usuario`, aprovisionamiento,
                      `GET /me`, Keycloak), web (el slice del frontend +
                      web/src/generado/*), blocks (`generar web-bloque`: el catálogo de bloques
                      de web/), events (`eventos.rs`, los puertos de
                      unidad de trabajo, `generar evento`), worker (`presentacion/worker`,
                      `registro.rs`, `generar consumidor`), mail (el contexto `correo`, `generar correo`),
                      naming (pascal/snake, el plural en castellano, los verbos CRUD), layout (dónde va
                      cada pieza de un proyecto generado: toda ruta del proyecto se le pide, nunca se
                      escribe a mano), add_field (`generar campo`: la entidad generada sin y con los
                      campos, fusionada a tres bandas con lo que hay en disco)
    src/templates/  — Las plantillas .tera que renderizan los generadores (embebidas con include_dir)
    src/patchers/   — `routes_rs.rs`: añade a `Api<Entidad>` el campo de cada caso de uso nuevo
    src/tui/        — `puerto` a secas, en una terminal y en un proyecto (Fase 35): `map` (contextos,
                      referencias, capas, oyentes de eventos), `forms` (un formulario por generador:
                      solo construye argumentos; la TUI lanza la propia CLI como proceso hijo),
                      `view` (ratatui). Solo lee `puerto.toml`
    src/runtime.rs  — De qué crates del runtime depende un proyecto y en qué versión (se renderiza con
                      la de la CLI; `puerto validar` avisa si la minor no coincide)
    src/puerto_toml.rs — Structs serde de puerto.toml + read/write/add_entity + parser de campos
    src/validation.rs  — Predicados de nombres que comparten el parser de campos y `puerto validar`
    src/tests.rs    — Raíz de los tests: helpers compartidos + un módulo por área en src/tests/
    src/tests/      — Tests estructurales + compile matrix `#[ignore]` (`make test/full`) + snapshots
    template/       — La plantilla base (se edita aquí directamente)
      Cargo.toml.liquid   — Manifiesto del workspace (solo workspace, sin [package]; edition 2024,
                            resolver 3; `members` por glob; los crates internos en
                            `[workspace.dependencies]`)
      cargo-generate.toml — Configuración de la plantilla (qué ficheros llevan sustitución)
      rust-toolchain.toml — Fija la toolchain con la que lintea el matrix (ADR-0009)
      AGENTS.md, CLAUDE.md, contextos/AGENTS.md, presentacion/AGENTS.md
                          — Reglas para agentes que lleva cada proyecto (ADR-0010; con tests)
      web/                — Frontend React + daisyUI sobre Bun (ADR-0013); `--sin-web` lo quita.
                            Nunca `bun install` aquí: la plantilla va embebida (hay test)
      puerto.toml         — Fuente de verdad de las entidades ({{project-name}} sustituido)
      nucleo/             — Crate `nucleo`: los objetos valor compartidos
      contextos/<c>/{dominio,aplicacion,infraestructura,rest}/ — El demo `Saludo`
      presentacion/
        cableado/         — GENERADO, `Cargo.toml.liquid` incluido, salvo `src/<c>/casos.rs` (del
                            usuario: cómo se construye cada caso de uso, ADR-0029)
        api/src/
          main.rs         — Punto de entrada: `puerto_web::Config::from_env()` +
                            `App::new(config).intentar_servir(…)`
          lib.rs          — `mod app; pub mod generado { pub mod bootstrap; }`
          app.rs          — El hook del proyecto: `configurar(rutas)`, se escribe una vez, nunca se
                            regenera
          generado/bootstrap.rs — GENERADO, monta las `Api*` sobre `cableado`
        (la copia de `bootstrap.rs` y de `cableado/` de la plantilla, `saludo/casos.rs` incluido,
        debe coincidir byte a byte con el generador — hay test)
docs/adr/           — Architecture Decision Records: el *porqué* de las convenciones (empieza aquí)
docs/glosario.md    — Los nombres de todo lo generado. Una palabra nueva se pregunta y se añade antes
```

## puerto.toml — Fuente de verdad

Cada proyecto generado tiene un `puerto.toml` en la raíz:

```toml
[proyecto]
nombre = "mi-app"

[[entidad]]
nombre = "Saludo"                    # PascalCase
casos_de_uso = ["obtener_saludo"]    # acciones en snake_case

[[entidad]]
nombre = "Producto"
casos_de_uso = ["crear_producto", "listar_productos"]

[[entidad.campos]]
nombre = "nombre"                    # nombre del campo en snake_case
tipo = "String"                      # tipo Rust del registro de tipos

[[entidad.campos]]
nombre = "precio"
tipo = "i64"

[[entidad.campos]]
nombre = "sku"
tipo = "String"
unico = true                         # CREATE UNIQUE INDEX productos_sku_key … WHERE borrado = false (solo SQL)

[[entidad.campos]]
nombre = "descripcion"
tipo = "Option<String>"              # campo nullable

[[entidad.campos]]
nombre = "etiquetas"
tipo = "Vec<String>"                 # campo array
```

**Reglas:**

- `puerto generar scaffold <Nombre>` añade el bloque `[[entidad]]` automáticamente
- Volver a hacer scaffold de una entidad que ya tiene ficheros generados se **rechaza** salvo con
  `--forzar` (en modo interactivo, pregunta). Con `--forzar`, el bloque `[[entidad]]` se actualiza
  en su sitio para que el manifiesto siga describiendo el código en disco — los casos de uso
  añadidos con `generar caso-de-uso` se conservan
- `presentacion/cableado/` y `presentacion/api/src/generado/bootstrap.rs` se regeneran desde
  puerto.toml en cada scaffold
- **Nunca edites a mano `cableado/` ni `generado/bootstrap.rs`** — ejecuta `puerto generar bootstrap`;
  la excepción es `cableado/src/<c>/casos.rs`, del usuario (Fase 33.2): se escribe una vez y después
  solo gana al final la función de un caso de uso nuevo
- Todos los identificadores derivados salen de `nombre` (PascalCase) y de las entradas de
  `casos_de_uso` (snake_case)
- Si `campos` está vacío o no existe, la entidad lleva por defecto `nombre: String` (también un
  correo sin campos)
- Los tipos de los campos deben estar en el registro de tipos — `puerto validar` lo comprueba
- **Nombres reservados** (los rechazan la CLI y `puerto validar`): los campos de sistema `id`,
  `creado_en`, `actualizado_en`, `borrado`, `borrado_en`; las palabras clave de Rust (`type`,
  `match`, `move`, …); nombres de entidad que chocan con el código generado (`Error`, `String`,
  `Option`, `Uuid`, …) o con un contexto que ya existe (`Correo`; `Usuario`, `Me`, `Auth` en
  proyectos con auth); en proyectos `--db`, palabras reservadas de PostgreSQL como nombre de campo
  (`desc`, `order`, `user`, …)
- Se rechazan los nombres de campo duplicados; las acciones de los casos de uso van en snake_case
- `generar caso-de-uso` rechaza una acción que ya existe (incluidas las CRUD del scaffold), escribe
  un solo fichero en `aplicacion_<c>` con su `pub mod`, y añade el campo del caso de uso a
  `Api<Entidad>` en `rutas.rs`, para que `bootstrap.rs` siga compilando
- `generar objeto-valor` valida el nombre (PascalCase), el tipo interno y los duplicados antes de
  escribir puerto.toml
- `puerto nuevo --nombre` admite minúsculas, dígitos, `-` y `_`, y empieza por letra
- `puerto validar` también comprueba que cada `[[entidad]]` declarada tiene código en disco — una
  entidad declarada sin scaffold hace que `cableado` y `bootstrap.rs` importen crates que no
  existen — y que ninguna referencia cierra un ciclo entre contextos

### Registro de tipos

| Tipo Rust | Tipo SQL | OpenAPI | Valor por defecto (tests) |
|-----------|----------|---------|---------------------------|
| `String` | `TEXT` | `string` | `"example"` |
| `i64` | `BIGINT` | `integer(int64)` | `42` |
| `bool` | `BOOLEAN` | `boolean` | `true` |
| `f64` | `DOUBLE` | `number(double)` | `1.5` |
| `Uuid` | `UUID` | `string(uuid)` | `Uuid::new_v4()` |
| `DateTime<Utc>` | `TIMESTAMPTZ` | `string(date-time)` | `Utc::now()` |
| `Option<T>` (`T` = `String`, `i64`, `bool`, `f64`, `Uuid`, `DateTime<Utc>`) | SQL nullable | `T?` | `None` |
| `Vec<String>` | `TEXT[]` | `array[string]` | `vec![]` |
| `Vec<i64>` | `BIGINT[]` | `array[integer]` | `vec![]` |
| `HashMap<String, String>` | `JSONB` (campo de la fila `sqlx::types::Json<…>`) | `object` | `HashMap::new()` |

La tabla completa de derivación y las reglas de los campos, en `.claude/rules/puerto-toml.md`.

## Arquitectura del proyecto generado

Cada proyecto generado es un workspace de Cargo con un crate por contexto y capa (ADR-0023); en la
v1, cada entidad es un contexto. La regla de dependencias (solo hacia dentro) la impone Cargo:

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
  `cargo-generate.toml` (`puerto.toml`, `presentacion/api/Cargo.toml`, `Makefile`,
  `web/index.html`). Los ficheros que no están en la lista se copian tal cual.
- **Los `Cargo.toml` de la plantilla se llaman `Cargo.toml.liquid`**: cargo-generate les quita la
  extensión. El raíz lleva `PUERTO_RUNTIME_VERSION`, que `commands/new.rs` sustituye por la versión
  de la CLI (`runtime::render_manifest`).
- **`no_workspace: true`** tiene que ir en `GenerateArgs` — evita que cargo-generate intente añadir
  el proyecto generado como miembro del workspace de Puerto.
- **Nunca añadas `[package]` al `Cargo.toml.liquid` raíz de la plantilla** — es solo un manifiesto
  de workspace.
- **`members` va por glob** (`contextos/*/*`, `presentacion/*`): un glob que no casa con nada,
  Cargo lo lee como una ruta y no carga el workspace. Un proyecto `--sin-demo` no lista
  `contextos/*/*` hasta el primer contexto; `migrador` solo aparece en los proyectos `--db`.
- **Toda ruta de un proyecto generado se pide a `generators/layout.rs`**, nunca se escribe literal.
- **`cableado/` y `generado/bootstrap.rs` son generados** — nunca se editan a mano ni se commitean
  ediciones a mano en los proyectos generados, salvo `cableado/src/<c>/casos.rs` (ADR-0029).

## Comandos de la CLI

```bash
puerto                                         # A secas, en un proyecto: la TUI (contextos, mapa, generadores)
puerto nuevo                                   # Interactivo: pide el nombre y si lleva base de datos
puerto nuevo --nombre <nombre>                 # Sin preguntar el nombre
puerto nuevo --db                              # Sin preguntar por la base de datos (SQLx/Postgres)
puerto nuevo --nombre <nombre> --db            # Sin preguntas, con base de datos
puerto nuevo --nombre <nombre> --sin-db        # Sin preguntas, sin base de datos
puerto nuevo --nombre <nombre> --sin-db --destino /tmp/proyectos  # Elige el directorio de salida
puerto nuevo --sin-web                         # Sin frontend (web/ se incluye por defecto)
puerto nuevo --sin-demo                        # Sin el demo Saludo (proyecto vacío)
puerto nuevo --db --eventos db                 # Eventos de dominio (ADR-0018): unidades de trabajo + outbox (db | kafka)
puerto nuevo --auth oidc                       # Auth (ADR-0021): tokens de un proveedor OIDC (Auth0, Keycloak); Keycloak en compose
puerto nuevo --db --auth local                 # Auth: cuentas y sesiones en esta base de datos; /auth/registro|login|logout, pantallas /login y /register
puerto nuevo --portada [--ruta-app /panel]     # Un SaaS con portada pública en / y la app debajo (ADR-0028); --sin-portada, sin preguntar

puerto generar scaffold <Nombre>                                            # Entidad DDD nueva — todas las capas (db, deducida de puerto.toml)
puerto generar scaffold <Nombre> --forzar                                   # Regenera una entidad existente, pisando los cambios a mano
puerto generar scaffold <Nombre> -- nombre:String precio:i64!              # Campos primitivos (! = único)
puerto generar scaffold Linea --unico jugador_id,partido_id -- …          # Un único sobre varios campos ([[entidad]] unicos)
puerto generar scaffold Clasificacion --orden=-puntos,nombre -- …         # El orden de la lista ([[entidad]] orden; - = descendente)
puerto generar scaffold Entrada --por-defecto estado=Pendiente --generado codigo -- …   # Lo que pone el servidor al crear (27.17)
puerto generar scaffold Entrada --propietario comprador_id -- comprador_id:Uuid …   # Proyectos con auth: de quién es cada fila (27.18)
puerto generar scaffold Entrada --propietario comprador_id --rol actualizar_entrada=admin --solo-rol actualizar_entrada -- …   # Solo el rol, no el propietario (28.2)
puerto generar scaffold Jugador --publico obtener_jugador --privado email -- …   # Proyectos con auth: un campo que las rutas públicas solo dan con sesión
puerto generar scaffold <Nombre> -- descripcion:opt:String etiquetas:vec:String   # Primitivos Option / Vec
puerto generar scaffold <Nombre> -- nombre:Nombre:String edad:Edad:i64     # Campos con objeto valor
puerto generar scaffold Entrada --ejemplo cantidad=3 -- cantidad:Cantidad:i64   # El valor válido de los tests de un objeto valor local (28.3)
puerto generar scaffold Concierto --textos 'estado.AlaVenta=A la venta' -- estado:Estado:enum:AlaVenta/Agotado   # Lo que se lee de una variante (28.4)
puerto generar scaffold Producto --publico listar_productos --rol borrar_producto=admin   # Proyectos con auth: rutas abiertas, roles exigidos
puerto generar scaffold <Nombre> -- estado:Estado:enum:Activo/Inactivo     # Objeto valor enum
puerto generar scaffold <Nombre> -- segundo_nombre:SegundoNombre:opt:String   # Objeto valor Option
puerto generar scaffold <Nombre> -- etiquetas:Etiqueta:vec:String          # Objeto valor Vec
puerto generar scaffold Pedido -- cliente_id:ref:Cliente revisor_id:ref:opt:Cliente   # Referencias (ADR-0022): el id del objetivo, una clave foránea
puerto generar scaffold Pedido -- etiquetas:vec:ref:Etiqueta              # Muchos a muchos (Fase 32): un conjunto de ids, en la tabla pedidos_etiquetas
puerto generar objeto-valor <Nombre> <tipo>         # Declara un objeto valor compartido en puerto.toml (p. ej. Email String; vale DateTime)
puerto generar objeto-valor Email String --ejemplo ana@ejemplo.es   # + el valor válido que usan los tests de sus campos (27.15)
puerto generar objeto-valor Precio dinero           # Una clase con regla (27.16): email | dinero; en un campo, contacto:Email:email, precio:Precio:dinero
puerto generar objeto-valor Direccion -- calle:String ciudad:String cp:opt:String   # Un compuesto (Fase 31): en un campo, direccion:Direccion; una columna por campo
puerto generar transicion Concierto cancelar [--evento concierto_cancelado] [--rol admin]   # Un cambio de estado de punta a punta (27.12)
puerto generar transicion Concierto agotar --interno   # Sin ruta ni botón: la llama el worker (27.13; también `caso-de-uso … --interno`)
puerto generar evento <Entidad> <nombre>            # Proyectos con eventos: un evento propio (producto_publicado) + regenera eventos.rs
puerto generar consumidor <nombre> --tras producto_creado,producto_publicado   # Proyectos con eventos: un consumidor del worker + regenera registro.rs
puerto generar consumidor <nombre> --tras producto_creado --usa obtener_producto,listar_productos   # + los casos de uso que llama, de cableado (27.14)
puerto generar correo <nombre> [-- nombre:String plazas:i64 plan:opt:String]  # Un correo: puerto, enviador con plantillas, plantillas; el primero añade Mailpit
puerto generar correo <nombre> --tras cliente_creado --para email   # Proyectos con eventos: + el consumidor correo_<nombre> que lo envía una vez por evento
puerto generar dominio <Nombre>                     # Solo el crate de dominio: modelo, errores, repositorio, madre
puerto generar dominio <Nombre> -- precio:i64 estado:Estado:enum:Borrador/Pagado   # Misma sintaxis que scaffold — los campos van a puerto.toml
puerto generar aplicacion <Nombre>                  # Solo el crate de aplicación: los casos de uso
puerto generar repositorio <Nombre>                 # Solo el crate de infraestructura: en memoria o Postgres (deducido de puerto.toml)
puerto generar presentacion <Nombre>                # Solo el crate REST + regenera el cableado; se niega hasta que existe la aplicación
                                                    # (los tres: sobre una capa que ya existe, preguntan o se niegan; --forzar la reescribe)
puerto generar web <Nombre>                         # Proyectos con web: solo el slice del frontend (+ core/generated/*); --forzar sobrescribe
puerto generar web-bloque                           # Proyectos con web: el catálogo de bloques (otras pantallas, la portada, temas)
puerto generar web-bloque marco/superior --forzar   # Instala un bloque: el fichero de su hueco, nada más
puerto generar campo <Entidad> -- stock:i64 nota:opt:String   # Campos nuevos en una entidad con código: fusionados con lo tuyo (a tres bandas); con --db, el ALTER TABLE
puerto generar caso-de-uso <Entidad> <accion>       # Añade un caso de uso (rechaza acciones existentes; añade el campo a Api<Entidad>)
puerto generar migracion <nombre>                   # Nueva migración SQLx en migraciones/ (solo proyectos --db; las versiones nunca chocan)
puerto generar bootstrap                            # Regenera cableado y bootstrap.rs desde puerto.toml (se niega si hay deriva manifiesto/disco)
puerto generar bootstrap --permitir-faltantes       # Los escribe igualmente, aunque una entidad declarada no tenga código
puerto generar snippets                             # Ficheros de snippets para el IDE (Zed + VS Code)
puerto generar snippets --ide zed                   # Solo Zed  (.zed/snippets/rust.json)
puerto generar snippets --ide vscode                # Solo VS Code (.vscode/puerto.code-snippets)
puerto validar                                      # Valida puerto.toml (tipos, nombres, reservados, ciclos, deriva manifiesto/disco)
puerto listar                                       # Lista las entidades y casos de uso de puerto.toml
```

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

- [ ] `make test` pasa (tests estructurales — rápidos)
- [ ] `make test/full` pasa (los proyectos generados lintean limpios y pasan sus tests — lento;
      necesita `bun` en el `PATH` para los escenarios web)
- [ ] `make test/db` pasa cuando el cambio toca la generación `--db` (repositorio Postgres,
      migraciones, SQL)
- [ ] Cambio de Tier 1 (plantillas, esquema, bootstrap, migraciones, patchers): diff leído entero —
      ver `.claude/rules/workflow.md` § Niveles de riesgo
- [ ] Un commit por pieza; una decisión de diseño sin rastro en el código lleva una ADR
- [ ] `make lint` limpio (cero warnings)
- [ ] `make format/fix` ejecutado

## El contrato del proyecto generado (lo que recibe cada proyecto)

- Un crate por contexto y capa (ADR-0023): `contextos/<c>/{dominio,aplicacion,infraestructura,rest}`
  → `dominio_<c>`, `aplicacion_<c>`, `infra_<c>`, `rest_<c>`; `nucleo` (objetos valor compartidos,
  sin E/S); `presentacion/{cableado,api}` (+ `worker` con eventos); con `--db`, `migraciones/` (el
  SQL de toda la base de datos) y `migrador` (`MIGRADOR` + `build.rs` con `rerun-if-changed`).
  El `lib.rs` de cada crate es plano y sin `mod.rs`. Los crates internos van en
  `[workspace.dependencies]` y cada miembro los usa con `{ workspace = true }`
- Crates del runtime en vez de copias (ADR-0017): `puerto-nucleo = "<minor de la cli>"` en el
  `[workspace.dependencies]` raíz; el dominio importa
  `puerto_nucleo::{ErrorRepositorio, Pagina, PeticionPagina}`. Los `rest_*` y `api` dependen de
  `puerto-web`: `main.rs` es `Config::from_env()` + `App::new(config).intentar_servir(construir_app)`,
  y `bootstrap.rs` entrega su API y su sonda de disponibilidad a `puerto_web::rutas`, y luego al
  `app::configurar` del usuario. En un proyecto `--db`, los `infra_*` y `api` dependen de
  `puerto-sqlx`; `api` arranca con `crear_pool_postgres` + `ejecutar_migraciones(&pool,
  &migrador::MIGRADOR)`
- `cableado` (GENERADO, `Cargo.toml` incluido) construye, a partir del pool, las `Dependencias` de
  cada contexto (repositorio, unidad de trabajo, pool) y con ellas sus casos de uso:
  `cableado::<c>::construir(…)` devuelve sus `CasosDeUso`, y cada uno sale de una función de
  `cableado/src/<c>/casos.rs`, del usuario (ADR-0029: ahí se le da a un caso de uso una dependencia
  más; Puerto solo le añade la función de un caso de uso nuevo). No conoce poem. Lo que pide configuración propia (el proveedor OIDC, la
  duración de las sesiones, el SMTP) se queda en el binario que lo usa
- Formateado: todo comando que escribe Rust termina con `cargo fmt --all` en el proyecto, así que
  su `make format` pasa; si el formateo falla, solo avisa (ADR-0019)
- Un fallo de arranque es un mensaje, no un panic: `construir_app` / `construir_worker` devuelven
  `Result<_, String>` (`?`, una pista por causa: `.env`, `task docker-compose:up`), y `main` los
  pasa a `intentar_servir` / `intentar_ejecutar`, que registran el error y salen con 1.
  `puerto_sqlx::ErrorBaseDatos` dice `host:puerto/base` y la causa del driver, nunca la contraseña
- Logs con `tracing` directamente — sin puerto de logger (ADR-0006)
- Errores: `RespuestaError { codigo, mensaje }` con el código en `codigo`; validación → 422; cada
  `rest_<c>/errores.rs` exporta la función libre `a_respuesta_error(err)`, con un test por rama
  (ADR-0007, ADR-0023 § 8)
- `/health`, `/health/ready`, apagado ordenado con SIGTERM (ADR-0008)
- Toolchain fijada + edition 2024 (ADR-0009); `AGENTS.md` + `CLAUDE.md` en la raíz, y
  `contextos/AGENTS.md`, `presentacion/AGENTS.md` (ADR-0010)
- `scripts/sembrar.sh` (27.21), escrito una vez y ejecutable: `peticion`, `crear` y, según el auth,
  `sesion` / `conceder`; `task sembrar` lo ejecuta con el `.env` cargado
- Tareas en `Taskfile.yml` (Fase 34, ADR-0031; sin `Makefile`; `task` las lista): `test:dominio`,
  `test:aplicacion`, `test:infraestructura` (un glob de paquetes cada una), `generar:entidad`,
  `generar:caso-de-uso`, `generar:bootstrap`, `clean:incremental`; con `--db`, `db:arrancar`,
  `db:parar`, `db:reiniciar` (`prompt:`; `task --yes db:reiniciar` no pregunta), `sqlx:*`,
  `generar:migracion`. Los generadores añaden las suyas al final de `tasks:`
  (`project::add_tasks`); un requisito de otra tarea es su `deps: [docker-compose:up]`
  (`project::add_compose_dependency`). Los bloques solo de web van entre `# <!-- web -->`
- `web/` salvo con `--sin-web`: `[proyecto] web = true`, tareas `task web:*` (ADR-0013). Es
  solo presentación (ADR-0025) y va en castellano (Fase 22, `docs/glosario.md`): `scaffold` escribe
  las pantallas de una entidad CRUD en `web/src/contextos/<entidad>/` (contenedores que llaman al
  cliente tipado de `api/` con `useDependencias()` + `desenvolver`, vistas que solo reciben los DTO
  de `esquema.d.ts`, `mensajes.ts`, tests contra `pruebas/api-falsa.ts`) y regenera
  `web/src/generado/{dependencias.ts,rutas.tsx,textos.ts}` (`textos.ts`, 28.4: `TEXTOS_<ENTIDAD>_<CAMPO>`
  de cada enum, que importan las vistas, el formulario y el escaparate; `scaffold --textos
  'campo.Variante=texto'`); sin modelo, puerto ni adaptador por entidad, y dependency-cruiser
  impide que una vista llame a la API (`generado/textos.ts` sí lo importan). Los textos de la interfaz son frases
  neutras (`Crear producto`, `¿Borrar producto?`): Puerto no sabe el género de una entidad.
  `bootstrap.rs` exporta la especificación OpenAPI a `docs/api/openapi.json` desde los dobles de
  los casos de uso, y `task web:sync` la convierte en los tipos del frontend
- La marca y las pantallas base de `web/` (Fase 25, ADR-0027): `web/src/marca/marca.ts` (nombre del
  proyecto, eslogan, logo; en el `include` de `cargo-generate.toml`), `web/src/marca/tema.css` (el
  `@plugin "daisyui"` y los temas `light`/`dark` recoloreados; `index.css` solo lo importa) y
  `web/public/logo.svg`, escritos una vez. `Marco` es un lateral (`drawer lg:drawer-open`) con la
  marca, «Panel» y una entrada por sección; `paginas/panel.tsx` (`PaginaPanel`, en `/`) muestra el
  `total` de cada lista, que da cada `EntradaMenu` (`contarTotal(api.GET("/<plural>",
  PAGINA_DE_UNO))`, generado en `rutas.tsx`; en `<RequiereAuth>` si alguna lista lo está)
- Los bloques de `web/` (Fase 26, ADR-0028): `puerto generar web-bloque [<hueco>/<variante>]
  [--forzar]` (`generators/blocks.rs`, plantillas en `templates/web/bloques/`). Un bloque es una
  variante de un hueco (un fichero con un export y unas props fijos) y cumple su contrato y los
  textos de los tests de la plantilla, así que instalarlo no toca nada más; la primera variante de
  cada hueco es el fichero de la plantilla, no una copia. Huecos: `acceso`, `marco`, `panel`,
  `perfil`, `tema`, `portada` y sus secciones (`cabecera`, `caracteristicas`, `precios`,
  `preguntas`, `llamada`, `pie`). Sin argumento, el catálogo; con uno, rechaza un bloque de auth sin
  auth y uno de la portada sin portada, y protege un fichero con otro contenido salvo `--forzar`
- El escaparate (27.20): `puerto generar web-bloque escaparate/tarjetas <Entidad>` (una entidad con
  `listar` público, con la portada de producto) escribe `src/portada/escaparate.tsx`
  (`SeccionEscaparate`: los 6 primeros en tarjetas, la etiqueta de cada referencia obligatoria, los
  textos de los enums, `euros()`) y su test, y añade `<SeccionEscaparate />` tras la cabecera de
  `paginas/portada.tsx` y `{ api: apiFalsa([]) }` a su test; `landing/scripts/bloques.mjs` lo instala
  con `Producto`
- La portada (Fase 26): `puerto nuevo --portada [--ruta-app <ruta>]` (o la pregunta, con web):
  `[proyecto] portada`, `ruta_app` (`/panel`), `paginas/portada.tsx` (`portada/bienvenida`) y su
  test; `generado/rutas.tsx` exporta `rutaApp` (`"/"` sin portada) y `main.tsx` (de
  `templates/web/main.tsx.tera`, que también escribe el de auth) monta la portada en `/` y la app
  con `<Route path={rutaApp} nest>`; el login vuelve a `rutaApp`
- Los formularios web dicen qué falló junto al campo: `contextos/<entidad>/mensajes.ts` (generado de
  los mismos códigos que `errores.rs`) asocia un código a un mensaje y un campo; `ErrorCampo` lo
  muestra bajo ese input, los demás códigos van a la alerta, los desconocidos se muestran tal cual
- `--eventos db|kafka` (necesita `--db`, ADR-0018): `[proyecto] eventos`, la migración del outbox
  (el `templates/infrastructure/outbox.sql` de la CLI), por cada entidad CRUD `eventos.rs`
  (GENERADO) y `unit_of_work.rs` en `dominio_<c>`, un puerto de repositorio de solo lectura,
  escrituras por `UnitOfWorkFactory<Entidad>Postgres` (`infra_<c>/src/unit_of_work.rs`), y una
  sección del `AGENTS.md` raíz que dice que `eventos.rs` nunca se edita a mano
- `--eventos` también escribe `presentacion/worker` (ADR-0018 § 5): `main.rs` es
  `ConfigWorker::from_env()` + `Worker::new(config).intentar_ejecutar(construir_worker)`
  (`puerto-eventos`), `generado/registro.rs` (GENERADO desde `[[consumidor]]`: construye cada uno con
  `<Consumidor>::construir(&pool)`), `consumidores/<nombre>.rs` (del usuario; su `construir(pool)`
  saca de `cableado` los casos de uso que necesita, tras añadirlo al `Cargo.toml` del worker),
  `task worker`, `task eventos:descartados`, `WORKER_PORT`. Con `db`, el registro pasa
  `OutboxPostgres` → `EntregasPostgres`, con una `SuscripcionPostgres` por consumidor. Con `kafka`,
  pasa a `PublicadorKafka` (los topics se crean al arrancar), con una `SuscripcionKafka` por
  consumidor (`puerto-kafka`); la migración del outbox no tiene `entregas_eventos`,
  `docker-compose.yml` gana Redpanda y `.env`, `KAFKA_BROKERS`
- `--auth oidc` (ADR-0021): `[proyecto] auth`, escrito una vez: el contexto `usuario` con la
  entidad `Usuario` (`contextos/usuario/`, en memoria o en Postgres con consultas comprobadas en
  ejecución, la migración de `usuarios` con `UNIQUE (emisor, sujeto)`),
  `contextos/usuario/infraestructura/src/aprovisionamiento.rs` (el autenticador del proyecto:
  pregunta al proveedor y busca o crea el usuario, con una caché de 60 s), `GET /me`
  (`contextos/usuario/rest/src/me/`) y `GET /usuarios` (Fase 30: `listar_usuarios`, `ApiUsuario`,
  para cualquiera con sesión, por email; también con `--auth local`). `bootstrap.rs` descubre el proveedor
  (`puerto_auth::AutenticadorOidc::descubrir`; si está caído, un error de arranque con pista) y da
  a las rutas `.data(Arc<dyn Autenticador>)`. Keycloak 26.8 en `docker-compose.yml` con
  `keycloak/realm.json` (cliente `web`, mapper de audiencia `api`, usuario
  `admin@<proyecto>.localhost`; un cliente solo de desarrollo `dev-cli` con password grant y un
  usuario `user@<proyecto>.localhost` sin roles), `AUTH_*` en `.env`, `task auth:ui`,
  `task auth:token [-- <email>]` (un access token de `dev-cli`), una sección del `AGENTS.md` raíz.
  El demo Saludo es público. `scaffold` en un proyecto con auth: cada handler CRUD recibe
  `auth: BearerAuth` salvo los `--publico`, `--rol` añade `#[requiere_rol]` (los dos quedan en
  `[[entidad]] publicos` / `roles`); los params protegidos llevan `actor: Principal` y sus
  respuestas un 503 `NoDisponible`; `Error<Entidad>::Prohibido` (403, `<entidad>.prohibido`) con
  su test; los tests de rutas inician sesión con un `MockAutenticador` (un llamante con todos los
  roles y otro sin ninguno) y añaden un 401 por ruta protegida y un 403 por ruta con rol. Los tests
  construyen el actor con `puerto_nucleo::auth::dobles::MadrePrincipal`
- `--auth local` (necesita `--db`): el mismo `Usuario` (uno local tiene emisor `local` y como
  sujeto su email en minúsculas) en Postgres, sin aprovisionamiento ni Keycloak; `registrar_usuario`
  / `login` / `logout` (`contextos/usuario/aplicacion/`, sobre `HasherContrasena`,
  `AlmacenCredenciales` y `AlmacenSesiones` de `puerto-nucleo`) y
  `POST /auth/{registro,login,logout}` (`contextos/usuario/rest/src/auth/`, 422/401/409/500, tests
  de rutas). `bootstrap.rs` construye `HasherArgon2`, `CredencialesPostgres` y `SesionesPostgres` —
  el autenticador. Las migraciones de `usuarios` y de `auth`, `AUTH_SESSION_TTL=30d` en `.env`,
  `task auth:conceder EMAIL= ROL=`, su propia sección Auth en el `AGENTS.md` raíz
- `--auth local` con `web/`: los mismos ficheros compartidos que OIDC (`sesion.ts`, el middleware
  bearer, `auth.tsx`, el menú de usuario, `renderizarPantalla`), más `auth/{cuentas,mensajes}.ts`
  (el puerto `Cuentas`, los códigos de la API como mensajes de formulario),
  `auth/pasarela-local.ts` (el token en `localStorage`; `login(volverA)` lo borra y va a
  `/login?siguiente=`) y las páginas `/login` y `/registro`. `dependencias.ts` construye una sola
  `pasarelaLocal()` como `auth` y `cuentas`; `main.tsx` monta `/login` y `/registro` en vez de
  `/auth/callback`. Sin `oidc-client-ts`, sin `web/.env`
- Con auth y `web/` (los dos modos): `main.tsx` monta las páginas de acceso (`/login` y
  `/registro`, o `/auth/callback`) en `MarcoAcceso` (`compartido/ui/marco-acceso.tsx`, la marca a
  un lado y el formulario en una tarjeta) y el resto en `MarcoApp` (`generado/rutas.tsx`: el
  `Marco` con `useEntradasMenu()`, que quita del menú y del panel una lista cuyo rol no tiene quien
  la usa — `ROLES_LISTA`, con su `generado/rutas.test.tsx` mientras alguna lista pida un rol). Tras
  crear sin el rol de `obtener`, el formulario va a la lista o, sin poder verla, al panel con
  `?guardado` (el aviso «Guardado»); `MenuUsuario` es un desplegable
  con `Avatar` (`compartido/ui/avatar.tsx`, `iniciales(usuario)`) que lleva a `/perfil`
  (`paginas/perfil.tsx`, de solo lectura sobre `GET /me`, en `<RequiereAuth>` en `rutas.tsx`)
- `--auth oidc` con `web/`: escrito una vez, en `web/src/auth/` — `sesion.ts` (`PasarelaAuth`,
  `UsuarioActual`), `{pasarela-oidc,middleware-bearer}.ts` (`oidc-client-ts`, fijado, en memoria;
  dependency-cruiser lo mantiene en la pasarela), `auth.tsx` (`ProveedorAuth`, `useAuth`,
  `RequiereAuth`), `/auth/callback` (en `main.tsx`), un menú de usuario en el marco,
  `pruebas/auth.ts` y un `renderizarPantalla` que inicia sesión con un llamante con todos los
  roles; `VITE_AUTH_*` en
  `web/.env`. Regenerados: `dependencias.ts` construye la pasarela y firma el cliente, `rutas.tsx`
  envuelve en `<RequiereAuth>` cada pantalla cuyo caso de uso está protegido, `roles.ts` lista los
  roles. Las pantallas del scaffold ocultan Crear/Editar/Borrar tras `puede(rol)` cuando el caso de
  uso tiene rol, con un test cada uno, y un test de 403 en un borrado
  protegido
- `puerto generar transicion <Entidad> <verbo>` (27.12, entidades CRUD): `[[entidad]] transiciones`;
  `dominio/src/<verbo>.rs` (`impl <Entidad> { fn <verbo> }`, la regla por escribir, el código
  `<entidad>.validacion.no_se_puede_<verbo>`), el caso de uso `<verbo>_<entidad>` entero,
  `rest/src/<verbo>_<entidad>.rs` con su propio `Api<Caso>` + `Respuesta<Caso>` (`bootstrap.rs` lo
  monta como `(api_<c>, api_<caso>)`; `rutas.rs` no cambia) y, con pantallas,
  `contenedores/<verbo>-<entidad>.tsx` (`Boton<Caso>`, `DialogoConfirmar` con `textoCancelar` y el
  rechazo dentro), una línea en el `card-actions` del detalle y otra en `mensajes.ts`. La regla es
  `<Entidad>::puede_<verbo>()` (28.5), que `<verbo>` llama primero; `Dto<Entidad>.puede_<verbo>`
  (`puede<Verbo>`) la expone en cada transición con ruta y el botón no se pinta si es `false`.
  `generar transicion` añade el campo al `dto.rs` que hay, `puede<Verbo>: true` a la madre de la web
  y lo pone en lo que conserva su `coleccion<Entidad>`
- Lo que necesita un consumidor (27.14): `puerto_nucleo::auth::Principal::sistema(nombre)` (el
  `actor` del worker), `puerto_nucleo::todas_las_paginas(|pagina| …)` (una lista entera),
  `generar consumidor … --usa <caso_de_uso>,…` (un campo `Arc<dyn …>` por caso de uso, sacado de
  `cableado::<c>::construir`, `cableado` y `aplicacion_<c>` en el `Cargo.toml` del worker, un doble
  en sus tests) y `consumidores/comun.rs` (lo que comparten, escrito una vez; ningún consumidor se
  llama `comun`)
- `--propietario <campo>` (27.18, proyectos con auth, `[[entidad]] propietario`): el campo `Uuid`
  fuera de las peticiones y los Params de crear y actualizar (`crear` pone `actor.id_usuario`,
  `actualizar` lo conserva); `obtener`/`actualizar`/`borrar` dejan pasar al propietario o a quien
  tiene todos los roles de la ruta (los comprueba el caso de uso, `Access::route_roles` los quita de
  la ruta); `listar_mis_<plural>` y `GET /mis_<plural>`; `Filtro<Entidad>` gana el propietario. Web:
  «Mis <plural>» (`ContenedorLista<Entidad> propias`), Editar/Borrar con `propio || puede(…)`. Sus
  transiciones con ruta comprueban al propietario igual (28.2); `--solo-rol <caso>` (`[[entidad]]
  solo_rol`, también `generar transicion … --rol <rol> --solo-rol`) deja un caso de uso solo a su
  rol: la ruta conserva su `#[requiere_rol]` y el propietario no pasa. `Boton<Caso>` recibe la
  entidad (`{ <entidad>, alTerminar }`) y se oculta salvo `propio || puede(…)`
- `--interno` (27.13) en `generar caso-de-uso` y `generar transicion`: `[[entidad]] internos`, los
  `Params` sin `actor`, sin campo en `Api<Entidad>` (tampoco tras `scaffold --forzar`) y, en una
  transición, sin `Api<Caso>` ni botón; `cableado` los construye igual
- Referencias (ADR-0022): `cliente_id:ref:Cliente` (`[[entidad.campos]] referencia`) — el dominio,
  los Params y la madre guardan `IdCliente` (`IdCliente::generar()` en los tests), las filas y los
  DTO un `Uuid`; `dominio_pedido` depende de `dominio_cliente`. `--db`:
  `CONSTRAINT pedidos_cliente_id_fkey REFERENCES clientes (id)` + un índice; el repositorio
  Postgres (la unidad de trabajo en proyectos con eventos) traduce `23503` con sus `REFERENCES` a
  `ErrorRepositorio::ReferenciaInexistente(campo)`, que `errores.rs` convierte en
  `Validacion("cliente_id_no_encontrado")` (422). Los tests de Postgres siembran el objetivo con
  `infra_cliente::pruebas::siembra::sembrar` (dependencia opcional activada por la feature
  `pruebas`). La lista filtra por cada referencia: `GET /pedidos?clienteId=` →
  `ParamsListarPedidos { cliente_id }` → `buscar_todos(pagina, FiltroPedido)` (Postgres:
  `$3::uuid IS NULL OR cliente_id = $3`). Web: un `<select>` con los primeros `LIMITE_PAGINA_MAXIMO`
  elementos del objetivo (`opcionesReferencia`, etiquetados por su primer campo `String` obligatorio
  o, si no, por su id), `<EnlaceReferencia>` en el detalle, `cliente_id_no_encontrado` bajo el
  select (`mensajes.ts`). Con pantallas en los dos lados, el hijo escribe
  `contenedores/enlace-crear-<entidad>.tsx` (28.6: `EnlaceCrear<Entidad>({ campo, id, base })`,
  «Crear <entidad>» a `<base>/<plural>/nuevo?<campo>=<id>`, oculto a quien tiene sesión sin el rol
  de crear; el texto es tuyo) y lo pone en las acciones del detalle del objetivo y, al instalarlo,
  en cada tarjeta del escaparate (`base={rutaApp}`); no para un `vec:ref`, `Usuario` ni una
  autorreferencia. `scaffold` rechaza un objetivo que aún no tiene código, y `scaffold` y `validar`,
  una referencia que cierra un ciclo. Una autorreferencia (`padre_id:ref:opt:Categoria`, Fase 29) es
  siempre opcional: ningún crate depende de sí mismo, la clave foránea va a su propia tabla y el
  `<select>` quita la fila que se edita. En un proyecto con auth, `responsable_id:ref:Usuario`
  (Fase 30) apunta a la fila `Usuario`: `scaffold` no pide su código, con OIDC solo existe tras su
  primer login (si no, la clave foránea da el 422), los tests de Postgres siembran con
  `infra_usuario::pruebas::siembra::sembrar`, y la web lo etiqueta por su email sin enlace
  (`EnlaceReferencia` sin `ruta`; `web/src/pruebas/usuario.ts`, con el primer slice que lo
  referencia). Un `etiquetas:vec:ref:Etiqueta` (Fase 32) es un conjunto: `Vec<IdEtiqueta>`, sin
  columna — la tabla `pedidos_etiquetas (pedido_id, etiqueta_id)` con sus dos claves foráneas
  (`origen_id`/`destino_id` en una autorreferencia), leída con un `ARRAY(…)` y reescrita en la
  transacción de la fila; `<campo>_repetido` y `<campo>_demasiados` (más de
  `LIMITE_PAGINA_MAXIMO`) son 422, `?etiquetas=` filtra con un `EXISTS`, y la web lo edita con una
  casilla por opción
- `puerto generar correo <nombre>` (cualquier proyecto, ADR-0020): el contexto `correo`
  (`contextos/correo/{dominio,infraestructura}`, sin aplicación): `dominio_correo::<nombre>`
  (`Correo<Nombre>` + el puerto `EnviadorCorreo<Nombre>` + su doble),
  `infra_correo::<nombre>` (`EnviadorCorreo<Nombre>Plantilla` sobre `puerto-correo`, con tests de
  renderizado) y `contextos/correo/infraestructura/plantillas/<nombre>/{asunto.txt,cuerpo.html,
  cuerpo.txt}` — escritos una vez, del usuario. El primer correo añade `puerto-correo`, Mailpit a
  `docker-compose.yml` (que se crea si no hay `--db`; sus puertos, `SMTP_HOST_PORT` / `MAILPIT_UI_PORT`), `SMTP_URL` / `MAIL_FROM`, `task correo:ui` y
  una sección del `AGENTS.md` raíz. Una entidad no puede llamarse `Correo`. Con
  `--tras <tipo_evento> --para <campo>` (proyectos con eventos), también
  `presentacion/worker/src/consumidores/correo_<nombre>.rs` (`EnviarCorreo<Nombre>`: snapshot →
  correo → `puerto_correo::enviar_una_vez`), `[[correo]] tras`, el consumidor `correo_<nombre>` en
  `registro.rs` (un `EnviadorCorreoSmtp` + un `CorreosEnviadosPostgres`) y, la primera vez, la
  migración de `correos_enviados` (el `templates/infrastructure/sent_mails.sql` de la CLI) y
  `puerto-correo` en `worker`

## Reglas detalladas

- `.claude/rules/architecture.md` — Reglas de capas, convenciones de nombres, patrones de error
- `.claude/rules/puerto-toml.md` — Esquema de puerto.toml + tabla de derivación de identificadores
- `.claude/rules/testing.md` — Ciclo TDD, nombres de tests, patrón AAA, qué sí y qué no
- `.claude/rules/testing-conventions.md` — Object Mother, dobles, tabla de nombres
- `.claude/rules/workflow.md` — Flujo de desarrollo de Puerto (Spec-Driven) + TDD del proyecto generado
- `.claude/rules/value_objects.md` — Objetos valor: sintaxis, esquema y su paso por las capas
- `.claude/rules/release.md` — Versionado, changelog, proceso de release, cambios incompatibles, crates.io
- `docs/adr/` — Architecture Decision Records
- `docs/glosario.md` — El vocabulario de lo generado
