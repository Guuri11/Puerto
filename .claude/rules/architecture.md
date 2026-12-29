---
paths:
  - "crates/cli/src/templates/**"
  - "crates/cli/src/generators/**"
  - "crates/cli/src/patchers/**"
  - "crates/cli/template/**"
---

# Guía de arquitectura

Las reglas de lo que Puerto genera: un crate por contexto y capa (ADR-0023), en castellano
(ADR-0024; los nombres, en `docs/glosario.md`). El código de referencia son las plantillas
(`crates/cli/src/templates/`) y el demo Saludo (`crates/cli/template/contextos/saludo/`): esta guía
no lo copia. Lo que añade cada funcionalidad (auth, web, eventos, correo, referencias…), en
`contrato.md`; los ejemplos usan `Producto` y `crear_producto`.

## Regla de dependencias (NUNCA romperla)

```
rest_<c> → aplicacion_<c> → dominio_<c> → nucleo, puerto-nucleo
infra_<c> → dominio_<c>
cableado, api, worker → todo lo anterior (solo ellos dependen de infra_*)
```

- **Dominio**: solo `std`, `async-trait`, `thiserror`, `nucleo` y `puerto-nucleo` (con
  `serde_json`, `uuid`, `chrono`); sin driver, runtime ni E/S (ADR-0017, ADR-0018)
- **Aplicación**: su dominio (y `tracing`). **Infraestructura**: su dominio. **REST**: su
  aplicación y su dominio. **Presentación**: todo, por inyección manual
- **Las referencias son dependencias**: `cliente_id:ref:Cliente` hace que `dominio_pedido` dependa
  de `dominio_cliente` (por `IdCliente`, que vive con su dueño). Cargo no admite ciclos: `scaffold`
  y `validar` rechazan la referencia que cerraría uno, nombrándolo
- Cargo la impone: el `Cargo.toml` de cada crate solo nombra lo que permite la ADR-0023 § 3 (hay
  un test por regla)

## Estructura del proyecto

```
Cargo.toml        members = ["nucleo", "migrador", "contextos/*/*", "presentacion/*"]
nucleo/           objetos valor compartidos (valores.rs, errores.rs); sin E/S
migraciones/      el SQL de toda la base de datos (--db)
migrador/         MIGRADOR + build.rs (--db)
contextos/<c>/{dominio,aplicacion,infraestructura,rest}/   → dominio_<c>, aplicacion_<c>, infra_<c>, rest_<c>
presentacion/{cableado,api,worker}/
web/              solo presentación (ADR-0025)
```

- **Una entidad es un contexto** salvo que se diga otra cosa: `Producto` → `contextos/producto/`, crates
  `dominio_producto`…; sus módulos van en la raíz de cada crate (`dominio_producto::modelo`).
  Con `contexto = "pedido"` (ADR-0043), `LineaPedido` va en un módulo de los crates de `pedido`, igual
  en las cuatro capas: `src/linea_pedido.rs` (sus `pub mod`) y `src/linea_pedido/modelo.rs`
  (`dominio_pedido::linea_pedido::modelo`). Dentro del contexto, las referencias son `crate::…`; su
  `Cargo.toml` y su `lib.rs` solo ganan líneas. En los generadores, `layout::Place`; en las
  plantillas, `{{ here }}` (desde su crate) y `{{ dominio }}`, `{{ aplicacion }}`, `{{ infra }}`,
  `{{ rest }}` (desde otro).
  Los correos son el contexto `correo` (sin aplicación); el usuario de auth, `usuario`
- `members` va por glob: un contexto nuevo no toca la lista. Los crates internos van en
  `[workspace.dependencies]` y cada `Cargo.toml` los usa con `{ workspace = true }`
- **`lib.rs` plano, sin `mod.rs`**: una línea `pub mod` por fichero; un módulo con hijos se declara
  en línea (`#[cfg(any(test, feature = "pruebas"))] pub mod pruebas { pub mod madres; }`).
  `generar caso-de-uso` solo añade su `pub mod <caso>;`

## Dominio (`dominio_<c>`)

`modelo.rs` (la entidad, su id, `Props<Entidad>`), `errores.rs`, `repositorio.rs` (el puerto y su
doble), `valores.rs` (objetos valor locales), `pruebas/madres.rs`; con eventos, `eventos.rs` y
`unit_of_work.rs`. Sin `use_cases/`: la entrada y la salida de un caso de uso son de la aplicación.

- **Constructores**: `new(props)` valida y devuelve `Result<Self, Error<Entidad>>`;
  `from_repositorio(data)` reconstruye sin validar y **solo** la usa la infraestructura
- **Reglas**: `actualizar(&mut self, props)` (las mismas que `new`) y `borrar(&mut self)` (borrado
  lógico: `borrado`, `borrado_en`, `actualizado_en`). Con eventos (ADR-0026),
  `crear(props) -> Result<(Entidad, Evento<Entidad>), _>`, y `actualizar` / `borrar` devuelven su
  evento, `#[must_use]`; `new` sigue para la madre y los tests
- **Campos**: los de sistema (`id`, `creado_en`, `actualizado_en`, `borrado`, `borrado_en`,
  `leido_en`) y los de `[[entidad.campos]]`; sin campos, `nombre: String`
- **`leido_en`** (ADR-0042) no es una columna: el `actualizado_en` de la fila de la que salió la
  entidad. `guardar` es `Conflicto` (409) si la fila cambió desde entonces. Una entidad sin él en
  su `modelo.rs` (anterior a la 0.37) se genera como estaba (`domain::has_optimistic_lock`)
- **Validación en `new()`**: un `String` primitivo vacío tras `trim()` → `Validacion("<campo>_vacio")`;
  `Option<String>`, numéricos y demás pasan; un campo con objeto valor ya lo validó el suyo
- **Ids tipados** (ADR-0014): `Id<Entidad>(Uuid)` en `modelo.rs`, con `generar()`, `from_uuid()`,
  `valor()` y `Display`. Es un `Uuid` solo en los bordes (`Path<Uuid>`, los DTO, las filas); los
  Params, el puerto y los tests usan el newtype
- **El puerto del repositorio**: `Repositorio<Entidad>: Send + Sync` (`buscar_todos(pagina)`,
  `buscar_por_id(id)`, `guardar(&entidad)`). Su doble va junto al trait, en el mismo fichero, tras
  `#[cfg(any(test, feature = "pruebas"))]` (`dobles::MockRepositorio<Entidad>`). El trait es el
  concepto, la implementación dice cómo (`…EnMemoria`, `…Postgres`); sin sufijo `Trait`
- **Errores**: `Error<Entidad>` (thiserror): `Validacion(String)`, `NoEncontrado`, `Duplicado`,
  `Conflicto`, `Repositorio`, `Desconocido`, una `<Vo>Invalido` por objeto valor y, con auth, `Prohibido`. El
  mensaje es un código legible por máquina (`producto.validacion.nombre_vacio`), nunca una frase
- **`ErrorRepositorio`** (ADR-0015, `puerto_nucleo`, `#[non_exhaustive]`): `Duplicado`,
  `Conflicto`, `DatosInvalidos`, `NoDisponible`, `ReferenciaInexistente(&'static str)`, el mismo para toda
  entidad y adaptador. `impl From<ErrorRepositorio> for Error<Entidad>`: `Duplicado → Duplicado`, `Conflicto → Conflicto`,
  `ReferenciaInexistente(campo) → Validacion("<campo>_no_encontrado")`, el resto y `_` →
  `Repositorio`; así los casos de uso lo propagan con `?`
- **Listas** (ADR-0016): `PeticionPagina::new(limite, desplazamiento)` (campos privados; 20 por
  defecto, acotado a `1..=100`: `LIMITE_PAGINA_POR_DEFECTO`, `LIMITE_PAGINA_MAXIMO`) →
  `Pagina<T> { elementos, total, limite, desplazamiento }`; `GET /productos?limite=&desplazamiento=`
  → `DtoPaginaProducto`. Postgres: `ORDER BY creado_en DESC, id LIMIT $1 OFFSET $2` + `COUNT(*)`

### Referencias (ADR-0022)

Un agregado guarda el **id** de otro, nunca el agregado: sin navegación ni carga perezosa; el caso
de uso que necesita el cliente se lo pide a su repositorio.

- `IdCliente` en el dominio, los Params, el puerto, la madre y los tests; `Uuid` en las filas, los
  DTO y el snapshot de eventos
- La existencia la comprueba la base de datos, no el caso de uso (clave foránea + índice; `23503`
  → `ReferenciaInexistente` → 422). El borrado lógico deja la referencia apuntando a la fila
  borrada; en memoria no se comprueba nada
- `Filtro<Entidad>`, junto al puerto y solo con referencias, filtra la lista por cada una; en
  Postgres, una sola consulta estática (`$3::uuid IS NULL OR cliente_id = $3`, en la página y en
  su `COUNT`). Los conjuntos (`vec:ref`) y la web, en `contrato.md`

### Eventos y worker (ADR-0018)

- El puerto del repositorio **solo lee**: la entidad emite el evento y la escritura es
  `uow_factory.guardar(&entidad, evento)`, que hace `begin()` → `guardar` → `registrar` → `commit`.
  Para escribir más de una vez, esos pasos a mano: soltar la unidad de trabajo sin `commit` deshace,
  así que un `?` temprano es el rollback
- `crear` usa solo la factoría; `obtener` / `listar`, solo el repositorio; `actualizar` / `borrar`
  y los casos de uso propios, los dos. El upsert vive en `unit_of_work.rs` de la infraestructura,
  y sus `#[sqlx::test]` comprueban que la fila y su evento se confirman (y se deshacen) juntos
- `eventos.rs` es GENERADO; los modelos de dominio y los objetos valor siguen sin serde. El
  snapshot (`Snapshot<Entidad>`, primitivos con la forma del DTO) es un contrato público: los
  consumidores lo decodifican
- Un consumidor compara `tipo_evento` con las constantes `<ENTIDAD>_<VERBO>`, decodifica el
  snapshot (si falla, `descartar(MOTIVO_PAYLOAD_INVALIDO, …)`) y actúa. Es **idempotente**: la
  entrega es al menos una vez, con `event.id` como clave (lo que escribe, dentro de
  `procesar_una_vez`, que lleva la cuenta en `eventos_procesados`; un correo, `enviar_una_vez`). `Ack` / `Reintentar` / `Descartar`:
  nada se retira sin una fila en `descartados`
- Kafka: un registro cada vez por partición; un `Reintentar` se reintenta en proceso y retiene su
  partición, nunca se reordena. Un registro que no es un sobre se descarta

### Correo (ADR-0020)

`dominio_correo::<nombre>` es el puerto `EnviadorCorreo<Nombre>` (sin plantillas ni SMTP) y
`infra_correo::<nombre>` lo implementa con plantillas minijinja estrictas, embebidas con
`include_str!` y con tests de renderizado. Quien envía un correo depende del puerto.

## Aplicación (`aplicacion_<c>`)

- **Un fichero por caso de uso, con todo lo suyo** (ADR-0023 § 4): `Params<Caso>`, el trait
  `<Caso>` (`ejecutar(params)`), su doble (`dobles::Mock<Caso>`), `<Caso>Impl` y sus tests
- Siempre el trait: las rutas guardan `Arc<dyn <Caso>>` y se prueban con dobles. Las dependencias
  se inyectan como `Arc<dyn Trait>`, nunca tipos concretos
- Sus tests construyen el `Impl` en un solo sitio, `fn caso_de_uso(<dobles>) -> <Caso>Impl` (36.4):
  una dependencia más es una línea ahí
- CRUD: `crear_<e>`, `obtener_<e>`, `listar_<plural>`, `actualizar_<e>`, `borrar_<e>`
- Los Params son primitivos: todos los campos propios, sin los de sistema (`actualizar`, también
  `id: Id<Entidad>`); la implementación construye los objetos valor antes de `new()`
- **Logs con `tracing` directamente**, sin puerto `Logger` (ADR-0006): el subscriber lo instala
  `puerto_web::App`. `ejecutar` lleva `#[tracing::instrument(name = "<caso>", skip_all,
  err(level = "warn"))]` (`fields(id = %params.id)` si hay id) y no escribe líneas propias
  (ADR-0026): el adaptador registra cada fallo con su causa y `err`, una vez, el código.
  `skip_all`: los datos de la petición son del usuario y nunca se registran
- El caso de uso se renderiza con dos plantillas (contrato e implementación) que
  `generators/merge.rs` une bajo un solo bloque de `use`: dos `use` del mismo nombre son E0252

## Infraestructura (`infra_<c>`)

- `[proyecto] db` (fijado con `puerto nuevo --db`; `scaffold` no tiene `--db`) decide el
  adaptador: `Repositorio<Entidad>EnMemoria`, o Postgres con `fila.rs`, `repositorio.rs`,
  `unit_of_work.rs` (eventos) y `pruebas/siembra.rs`
- `from_repositorio()` es la **única** entrada desde la persistencia: nunca `new()` en un
  repositorio. `TryFrom<Fila<Entidad>>` reconstruye la entidad y sus objetos valor (puede fallar:
  `to_dominio` lo convierte en `DatosInvalidos`); `From<&Entidad>` saca la fila (no falla)
- Sin `db.rs`: el pool, `ejecutar_migraciones`, `ping` y `mapear_error_sqlx` son de `puerto-sqlx`;
  el proyecto aporta `migrador::MIGRADOR` (`sqlx::migrate!`; el `build.rs` con
  `cargo:rerun-if-changed` le hace ver una migración nueva aunque no cambie ningún `.rs`)
- El repositorio registra el error del driver con su contexto y lo convierte con
  `mapear_error_sqlx` (`_con(err, REFERENCES)` con referencias), el único sitio que conoce los
  códigos de Postgres (`23505` → `Duplicado`, `23503` → `ReferenciaInexistente`). Nunca un
  `map_err` que devuelve su entrada sin cambiarla (clippy `manual_inspect`)
- Tests: `#[sqlx::test(migrator = "migrador::MIGRADOR")]`, sin copias de las migraciones
  (ADR-0023 § 6). La siembra (`construir`, `sembrar`) va en `infra_<c>::pruebas::siembra`, tras
  `pruebas` y en cadena por las referencias (`pruebas = ["dominio_pedido/pruebas",
  "dep:infra_cliente", "infra_cliente/pruebas"]`): dentro del módulo de los tests quedarían
  helpers sin usar, que `-D warnings` rechaza
- Las columnas salen del registro de tipos; la tabla es el plural. `HashMap<String, String>` es
  `JSONB`: el campo de la fila es `sqlx::types::Json<…>`, el `SELECT` sobrescribe su tipo
  (`meta as "meta: Json<HashMap<String, String>>"`) y el bind lo envuelve en `Json(…)`. `unico` →
  índice único parcial `… WHERE borrado = false` (ADR-0003)

## REST (`rest_<c>`)

- `rutas.rs` (`Api<Entidad>`; handlers `crear`, `obtener`, `listar`, `actualizar`, `borrar` en
  `/productos` y `/productos/:id`; tests de rutas), `dto.rs`, `errores.rs`. **API
  primero**: `rutas.rs` + `dto.rs` antes que la implementación
- Los DTO derivan el `Object` de poem-openapi (no serde), en camelCase (`publicado_en` →
  `publicadoEn`), con los tipos OpenAPI del registro. Un modelo de dominio nunca sale en una
  respuesta: `Dto<Entidad>::from_dominio(&entidad)`
- `Api<Entidad>` guarda puertos (`Arc<dyn CrearProducto>`); solo `cableado` nombra las `…Impl`
  (ADR-0012)
- **Errores** (ADR-0007, ADR-0023 § 8): la orphan rule impide `impl IntoRespuestaError for
  Error<Entidad>`, así que `errores.rs` exporta `a_respuesta_error(err)`, exhaustiva (sin `_`) y
  con un test por rama, que construye `RespuestaError::from_codigo(err.to_string())`. Validación y
  objeto valor inválido → 422, no encontrado → 404, duplicado → 409, prohibido → 403, repositorio
  y desconocido → 500; el 400 es de poem (cuerpos mal formados)
- **Respuestas** (ADR-0039): un handler responde `Result<éxito, error>` con los tipos de
  `puerto_web::respuestas` — `Json<T>` (200), `Creado<T>`, `SinContenido`; `ErrorCrear`,
  `ErrorObtener`, `ErrorListar`, `ErrorActualizar`, `ErrorBorrar` — y llama al caso de uso con
  `.map_err(a_respuesta_error)?`. Una ruta con otros estados declara su enum `ApiResponse`, con
  `from_status(StatusCode, Json<RespuestaError>)`; las variantes: `Ok`, `Creado`, `SinContenido`,
  `NoProcesable`, `NoAutorizado`, `Prohibido`, `NoEncontrado`, `Conflicto`, `NoDisponible`,
  `ErrorInterno`
- Tests de rutas (ADR-0012): `poem::test::TestClient` sobre el `OpenApiService` real, un caso de
  uso doblado por test, un test por camino de estado; `rest_<c>` declara `aplicacion_<c>` con
  `features = ["pruebas"]` en `[dev-dependencies]`

## Presentación (`presentacion/`)

- **`cableado`** (`lib.rs`, GENERADO): `cableado::<c>::construir(…)` construye una vez las
  `Dependencias` del contexto (repositorio, unidad de trabajo, pool) y devuelve sus `CasosDeUso`. No
  conoce poem. Su `Cargo.toml` solo gana los crates que le faltan: lo que añade el usuario para un
  `casos.rs` se conserva (44.8)
- **`cableado/src/<c>/casos.rs` es del usuario** (ADR-0029): una función por caso de uso que
  construye su `Impl`; ningún fichero generado nombra un `Impl`. Para darle una dependencia más: el
  campo en su `Impl`, el adaptador en `infra_<c>` y la línea en su función. La regeneración lo
  escribe si falta y, si está, solo le añade al final la función de un caso de uso nuevo; nunca lo
  reescribe, tampoco `scaffold --forzar`
- **`generado/bootstrap.rs`** (GENERADO) monta las `Api*` sobre `cableado`, el autenticador (que
  pide configuración, así que se queda aquí), el OpenAPI y las rutas, y termina en
  `crate::app::configurar(puerto_web::rutas(…))`. `app.rs` es del usuario: ningún generador lo
  escribe. `api` tiene `lib.rs`: un binario sin él compila más lento
- El `lib.rs` de `cableado` y `bootstrap.rs` los regeneran `scaffold` y `generar bootstrap`; nunca se
  editan a mano
- `/health` es solo vida; `/health/ready` sondea las dependencias (`puerto_sqlx::ping` con `--db`)
  y responde 503 si una cae; SIGTERM drena durante `PLAZO_APAGADO` (ADR-0008). `Config::from_env()`
  lee `SERVICE_PORT`, `CORS_ALLOWED_ORIGINS`, `JSON_TAMANO_MAXIMO`, `PUERTO_BANNER` y `WEB_DIR` (la web
  compilada, que `puerto_web::rutas` sirve en `/` en vez de la Swagger UI: 52.5) tras `.env`: un
  valor puesto pero inválido es un error de arranque. Todo de `puerto-web`
- Un cuerpo JSON de más de `JSON_TAMANO_MAXIMO` (2 MiB) es un `413 peticion.demasiado_grande` antes de
  llegar a la ruta (`limitar_json`, en `app.rs`). Va por el `Content-Type`, así que un `.json` subido a
  un campo `fichero` también lo pasa

## Convenciones de Rust

- `snake_case` en ficheros, módulos, variables y funciones; `PascalCase` en tipos;
  `SCREAMING_SNAKE_CASE` en constantes
- Lo generado, en castellano sin tildes ni ñ (`anio`), con el concepto delante de la entidad
  (`RepositorioProducto`). En inglés solo lo que impone el lenguaje o una librería (`new`, `from_`,
  `Mock`), la jerga asentada (`id`, `Dto`, `Api`, `Params`, `Props`, `Impl`, `Snapshot`,
  `UnitOfWork`…) y las variables de entorno (ADR-0024). Una palabra que no está en
  `docs/glosario.md` se pregunta antes
- **Nunca** `unwrap()` ni `expect()` fuera de los tests
