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

El registro de tipos, la tabla de derivación y las reglas de los campos, en
`.claude/rules/puerto-toml.md`.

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
