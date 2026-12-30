# Glosario de lo que genera Puerto

Las reglas, en la [ADR-0024](adr/0024-lo-generado-en-castellano.md): todo en castellano y sin
tildes ni ñ en los identificadores; el concepto delante de la entidad; en inglés solo lo que impone
el lenguaje o una librería, la jerga asentada y las variables de entorno. **Una palabra que no está
aquí se pregunta a Sergio y se añade antes de usarla.**

Los ejemplos usan la entidad `Producto` (`producto`, `productos`) y el caso de uso `crear_producto`.
Lo marcado **pendiente** se decide en su fase, antes de escribir código.

## Estructura

| Hoy | Ahora |
|---|---|
| `business/`, `infrastructure/`, `presentation/` | `contextos/<c>/{dominio,aplicacion,infraestructura,rest}`, `presentacion/` |
| crates `business`, `infrastructure`, `presentation` | `dominio_<c>`, `aplicacion_<c>`, `infra_<c>`, `rest_<c>`, `nucleo`, `migrador`, `cableado`, `api`, `worker` |
| `business/src/domain/shared/` | crate `nucleo` |
| `infrastructure/migrations/`, `MIGRATOR` | `migraciones/`, crate `migrador`, `MIGRADOR` |
| `model.rs`, `errors.rs`, `repository.rs`, `value_objects.rs`, `events.rs` | `modelo.rs`, `errores.rs`, `repositorio.rs`, `valores.rs`, `eventos.rs` |
| `unit_of_work.rs` | `unit_of_work.rs` (jerga) |
| `infrastructure/src/<e>/entity.rs` | `infra_<c>/src/fila.rs` |
| `routes.rs`, `dto.rs`, `responses.rs`, `error_mapper.rs` | `rutas.rs`, `dto.rs`, `respuestas.rs`, `errores.rs` |
| `tests/` (módulo), `mothers/`, mocks, feature `test-utils` | `pruebas/`, `madres/`, `dobles/`, feature `pruebas` |
| `generated/bootstrap.rs` | `generado/bootstrap.rs` |
| `worker/src/generated/registry.rs`, `consumers/` | `worker/src/generado/registro.rs`, `consumidores/` |
| `app.rs` | `app.rs` (jerga) |
| `domain/mail/<n>.rs`, `infrastructure/mail/<n>/` | contexto `correo`: `contextos/correo/{dominio,infraestructura}`; plantillas `asunto.txt`, `cuerpo.html`, `cuerpo.txt` |
| demo `Greeting`, `get_greeting` | `Saludo`, `obtener_saludo` |
| `User` (auth) | contexto `usuario`, entidad `Usuario` |

## Tipos

| Hoy | Ahora |
|---|---|
| `ProductId` | `IdProducto` |
| `ProductProps` | `PropsProducto` |
| `ProductError` | `ErrorProducto` |
| `ProductRepositoryTrait` | `RepositorioProducto` |
| `InMemoryProductRepository`, `PgProductRepository` | `RepositorioProductoEnMemoria`, `RepositorioProductoPostgres` |
| `MockProductRepository` | `MockRepositorioProducto` (el prefijo lo pone mockall) |
| `ProductDb` | `FilaProducto` |
| `CreateProductParams` | `ParamsCrearProducto` |
| `CreateProductUseCaseTrait`, `CreateProductUseCaseImpl` | `CrearProducto`, `CrearProductoImpl` |
| `MockCreateProductUseCase` | `MockCrearProducto` |
| `ProductMother` | `MadreProducto` |
| `ProductEvent`, `ProductSnapshot` | `EventoProducto`, `SnapshotProducto` |
| `ProductUnitOfWork`, `ProductUnitOfWorkFactory`, `PgProductUnitOfWorkFactory` | `UnitOfWorkProducto`, `UnitOfWorkFactoryProducto`, `UnitOfWorkFactoryProductoPostgres` |
| `ProductFilter` | `FiltroProducto` |
| `ProductApi`, `ProductDto`, `ProductPageDto` | `ApiProducto`, `DtoProducto`, `DtoPaginaProducto` |
| `CreateProductRequest`, `CreateProductResponse` | `PeticionCrearProducto`, `RespuestaCrearProducto` (un enum propio; desde la 0.35 lo generado usa los de la Fase 46) |
| `WelcomeMail`, `WelcomeMailer`, `TemplateWelcomeMailer`, `SendWelcomeMail` | `CorreoBienvenida`, `EnviadorCorreoBienvenida`, `EnviadorCorreoBienvenidaPlantilla`, `EnviarCorreoBienvenida` |

## Funciones y métodos

| Hoy | Ahora |
|---|---|
| `new`, `from_uuid`, `as_str`, `fmt`, `from`, `try_from` | igual (convención de Rust) |
| `from_repository`, `from_domain`, `to_domain` | `from_repositorio`, `from_dominio`, `to_dominio` (el prefijo, convención de Rust) |
| `value`, `generate` | `valor`, `generar` |
| `execute` | `ejecutar` |
| `find_by_id`, `find_all`, `save` | `buscar_por_id`, `buscar_todos`, `guardar` |
| `begin`, `commit`, `rollback` | igual (unidad de trabajo) |
| `record` (registrar un evento en la unidad de trabajo) | `registrar` |
| `build`, `build_props`, `random`, `random_vec` | `construir`, `construir_props`, `aleatorio`, `aleatorios` |
| `with_<campo>`, `with_empty_<campo>` | `con_<campo>`, `con_<campo>_vacio` |
| `seed` (tests de Postgres) | `sembrar` |
| `into_error_response` | `a_respuesta_error` (función libre, ADR-0023 § 8) |
| `send` | `enviar` |

## Casos de uso, eventos y campos

| Hoy | Ahora |
|---|---|
| `create_<e>`, `list_<plural>`, `get_<e>`, `update_<e>`, `delete_<e>` | `crear_<e>`, `listar_<plural>`, `obtener_<e>`, `actualizar_<e>`, `borrar_<e>` |
| `Created`, `Updated`, `Deleted`; `product_created`; `PRODUCT_CREATED` | `Creado`, `Actualizado`, `Borrado`; `producto_creado`; `PRODUCTO_CREADO` |
| `created_at`, `updated_at`, `deleted`, `deleted_at` (`createdAt`…) | `creado_en`, `actualizado_en`, `borrado`, `borrado_en` (`creadoEn`…); `id` igual |
| tabla `products`, ruta `/products`, `?limit=&offset=` | tabla `productos`, ruta `/productos`, `?limite=&desplazamiento=` |
| `Page { items, total, limit, offset }` (JSON) | `{ elementos, total, limite, desplazamiento }` |

**Plural:** se flexiona la primera palabra, el núcleo de un nombre castellano (`linea_pedido` →
`lineas_pedido`). Si termina en `z`, `ces` (`lapices`); en `l`, `r`, `n`, `d`, `j`, `s`, `x`, `y` o
`ch`, se añade `es` (`ciudades`, `leyes`, `paises`); en vocal o en cualquier otra consonante, `s`
(`productos`, `chats`, `tickets`; desde la 0.35: antes, `ticketes`).
Hay una tabla de invariables, con tests: `analisis`, `crisis`, `tesis`, `lunes`…

## Errores

| Hoy | Ahora |
|---|---|
| `ValidationError(String)`, `NotFound`, `Duplicate` | `Validacion(String)`, `NoEncontrado`, `Duplicado` |
| `RepositoryError`, `Unknown`, `Forbidden`, `Unavailable` | `Repositorio`, `Desconocido`, `Prohibido`, `NoDisponible` |
| `Invalid<Vo>` | `<Vo>Invalido` |
| `product.validation_error.name_empty` | `producto.validacion.nombre_vacio` |
| `product.validation_error.customer_id_not_found` | `producto.validacion.cliente_id_no_encontrado` |
| `product.not_found`, `product.duplicate`, `product.invalid_status` | `producto.no_encontrado`, `producto.duplicado`, `producto.estado_invalido` |
| `ErrorResponse { name, message }` | `RespuestaError { codigo, mensaje }` |

## Tests y logs

| Hoy | Ahora |
|---|---|
| `should_<resultado>_when_<escenario>` | `deberia_<resultado>_cuando_<escenario>` |
| `// Arrange`, `// Act`, `// Assert` | `// Preparar`, `// Actuar`, `// Comprobar` |
| `create_product: start`, `done`, `rejected`, `repository failed` | `crear_producto: inicio`, `fin`, `rechazado`, `fallo del repositorio` |

Desde la Fase 24 (ADR-0026) un caso de uso no escribe esas líneas: su `ejecutar` lleva
`#[tracing::instrument(name = "crear_producto", …)]`, y el span se llama como el caso de uso.

## Lo que la Fase 19.7 decidió por el camino

| Hoy | Ahora |
|---|---|
| `shared.value_object.<vo>.invalid` (objetos valor compartidos) | `nucleo.<vo>_invalido` |
| `from_entity` (el snapshot de un evento) | `from_entidad` |
| variantes de respuesta `Ok`, `Created`, `NoContent`, `UnprocessableEntity`, `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `Unavailable`, `InternalError` | `Ok`, `Creado`, `SinContenido`, `NoProcesable`, `NoAutorizado`, `Prohibido`, `NoEncontrado`, `Conflicto`, `NoDisponible`, `ErrorInterno` |
| handlers `create`, `get_by_id`, `list`, `update`, `delete` | `crear`, `obtener`, `listar`, `actualizar`, `borrar` |
| `RecordingUnitOfWorkFactory`, `Recorded { saved, events, committed }`, `recorded()` | `UnitOfWorkFactoryGrabadora`, `Grabado { guardados, eventos, confirmado }`, `grabado()` |
| `FailAt::{Begin, Save, Commit}`, `failing_at` | `FallarEn::{Begin, Guardar, Commit}`, `fallando_en` |
| `build_app`, `build_worker`, `openapi_service`, `configure(routes)` (`app.rs`) | `construir_app`, `construir_worker`, `servicio_openapi`, `configurar(rutas)` |
| locales y campos: `result`, `response`, `entity`, `repository`, `mock_repo`, `use_case`, `page`, `filter`, `row`, `body`, `client` | `resultado`, `respuesta`, `entidad`, `repositorio`, `repositorio_doble`, `caso_de_uso`, `pagina`, `filtro`, `fila`, `cuerpo`, `cliente` |
| `make db-up`, `db-down`, `reset-db`, `generate/entity`, `generate/use-case`, `generate/migration` | `make db/arrancar`, `db/parar`, `db/reiniciar`, `generar/entidad`, `generar/caso-de-uso`, `generar/migracion` |
| variables de make `NAME`, `ENTITY`, `ACTION`, `ROLE` | `NOMBRE`, `ENTIDAD`, `ACCION`, `ROL` (`EMAIL` igual) |
| el campo por defecto de una entidad o un correo sin campos, `name: String` | `nombre: String` |
| las APIs en `bootstrap.rs`, `product_api`, `me_api`, `auth_api` | `api_producto`, `api_me`, `api_auth` |
| migraciones `create_<e>_table`, `create_users_table`, `create_auth_tables` | `crear_tabla_<e>`, `crear_tabla_usuarios`, `crear_tablas_auth` |
| auth: `UserId`, `UserError`, `ProvisioningAuthenticator`, `RegisterUserParams`, `LoginParams` | `IdUsuario`, `ErrorUsuario`, `AutenticadorAprovisionador`, `ParamsRegistrarUsuario`, `ParamsLogin` |
| auth: `RegisterRequest`, `LoginRequest`, `SessionDto`, `MeDto`, `MeApi`, `AuthApi`, `InvalidCredentials` | `PeticionRegistro`, `PeticionLogin`, `DtoSesion`, `DtoMe`, `ApiMe`, `ApiAuth`, `CredencialesInvalidas` |
| auth, JSON del API: `password`, `name`, `expiresAt` | `contrasena`, `nombre`, `expiraEn` |
| auth, códigos: `user.*`, `auth.invalid_credentials`, `password_too_short`, `email_invalid` | `usuario.*`, `auth.credenciales_invalidas`, `contrasena_demasiado_corta`, `email_invalido` |
| correo: el campo `to`, el consumidor `mail_<nombre>`, su constante `MAIL`, `Context::of`, `TEMPLATES` | `para`, `correo_<nombre>`, `CORREO`, `Contexto::de`, `PLANTILLAS` |
| los mensajes de arranque del proyecto generado (`DATABASE_URL is not set…`) | en castellano (`DATABASE_URL no está definida…`) |

## `puerto.toml`

| Hoy | Ahora |
|---|---|
| `[project] name web db events auth` | `[proyecto] nombre web db eventos auth` |
| `[[entity]] name use_cases db events public roles` | `[[entidad]] nombre casos_de_uso db eventos publicos roles` |
| `[[entity.fields]] name type unique value_object value_object_kind enum_variants references` | `[[entidad.campos]] nombre tipo unico objeto_valor clase_objeto_valor variantes referencia` |
| `[[value_object]] name type` | `[[objeto_valor]] nombre tipo` |
| `[[consumer]] name events` | `[[consumidor]] nombre eventos` |
| `[[mail]] name on` | `[[correo]] nombre tras` |
| valores `"enum"`, `"db"`, `"kafka"`, `"oidc"`, `"local"` | igual |

## CLI

| Hoy | Ahora |
|---|---|
| `puerto new`, `validate`, `list` | `puerto nuevo`, `validar`, `listar` |
| `generate scaffold`, `bootstrap`, `snippets`, `web` | `generar scaffold`, `bootstrap`, `snippets`, `web` |
| `generate domain`, `application`, `repository`, `presentation` | `generar dominio`, `aplicacion`, `repositorio`, `presentacion` |
| `generate use-case`, `value-object`, `migration`, `event`, `consumer`, `mail` | `generar caso-de-uso`, `objeto-valor`, `migracion`, `evento`, `consumidor`, `correo` |
| `--name`, `--destination`, `--force`, `--allow-missing` | `--nombre`, `--destino`, `--forzar`, `--permitir-faltantes` |
| `--no-db`, `--no-web`, `--no-demo` | `--sin-db`, `--sin-web`, `--sin-demo` |
| `--events`, `--public`, `--role`, `--to` | `--eventos`, `--publico`, `--rol`, `--para` |
| `--db`, `--auth`, `--ide` | igual |
| `--on` | `--tras` |
| sintaxis de campos `opt:`, `vec:`, `ref:`, `enum:`, `map`, `DateTime`, `!` | igual |

## Runtime

Decidido el 2026-11-14 para la Fase 19.4. Se aplican las reglas de siempre: el concepto delante, el adaptador
detrás (`OutboxPostgres` como `RepositorioProductoPostgres`), y `from_`, `into_` y `new` en inglés.
La feature `test-utils` pasa a llamarse `pruebas`, y el módulo `mocks`, `dobles`.

| Crate | Hoy | Ahora |
|---|---|---|
| — | `puerto-core`, `puerto-events`, `puerto-mail` | `puerto-nucleo`, `puerto-eventos`, `puerto-correo` |
| — | `puerto-web`, `puerto-sqlx`, `puerto-kafka`, `puerto-auth`, `puerto-macros` | igual |
| nucleo | `RepositoryError::{Duplicate, InvalidData, Unavailable, MissingReference}` | `ErrorRepositorio::{Duplicado, DatosInvalidos, NoDisponible, ReferenciaInexistente}` |
| nucleo | `PageRequest`, `Page { items, total, limit, offset }`, `limit()`, `offset()`, `map` | `PeticionPagina`, `Pagina { elementos, total, limite, desplazamiento }`, `limite()`, `desplazamiento()`, `map` |
| nucleo | `DEFAULT_PAGE_LIMIT`, `MAX_PAGE_LIMIT` | `LIMITE_PAGINA_POR_DEFECTO`, `LIMITE_PAGINA_MAXIMO` |
| nucleo | `DomainEvent`, `EventEnvelope`, `EnvelopeParts`, `DecodeError`, `decode`, `for_event`, `from_parts` | `EventoDominio`, `SobreEvento`, `PartesSobre`, `ErrorDecodificacion`, `decodificar`, `para_evento`, `from_partes` |
| nucleo | `EventHandler`, `HandlerOutcome::{Ack, Retry, DeadLetter}` | `ManejadorEvento`, `ResultadoManejo::{Ack, Reintentar, Descartar}` |
| nucleo | `Delivery`, `decide`, `backoff_for`, `DEFAULT_MAX_DELIVERIES` | `Entrega`, `decidir`, `espera_para`, `ENTREGAS_MAXIMAS_POR_DEFECTO` |
| nucleo | `DeadLetterRecord`, `DeadLetterSink`, `dead_letter`, `unreadable`, `DEAD_LETTER_PAYLOAD_LIMIT` | `RegistroDescartado`, `DestinoDescartados`, `descartar`, `ilegible`, `LIMITE_PAYLOAD_DESCARTADO` |
| nucleo | `REASON_MAX_DELIVERIES_EXCEEDED`, `REASON_PAYLOAD_INVALID`, `REASON_PERMANENT_ERROR` | `MOTIVO_ENTREGAS_MAXIMAS_SUPERADAS`, `MOTIVO_PAYLOAD_INVALIDO`, `MOTIVO_ERROR_PERMANENTE` |
| nucleo | `TransportError`, `Outbox`, `EventPublisher`, `EventSubscription`, `Claimed` | `ErrorTransporte`, `Outbox`, `PublicadorEventos`, `SuscripcionEventos`, `Reservado` |
| nucleo | `Email`, `Mailer`, `SentMails`, `MailError`, `with_text`, `with_header` | `Correo`, `EnviadorCorreo`, `CorreosEnviados`, `ErrorCorreo`, `con_texto`, `con_cabecera` |
| nucleo | `Principal`, `with_user_id`, `with_email`, `with_roles`, `has_role` | `Principal`, `con_id_usuario`, `con_email`, `con_roles`, `tiene_rol` |
| nucleo | `Authenticator`, `AuthError`, `PasswordHasher`, `HashError` | `Autenticador`, `ErrorAuth`, `HasherContrasena`, `ErrorHash` |
| nucleo | `CredentialStore`, `SessionStore`, `Session` | `AlmacenCredenciales`, `AlmacenSesiones`, `Sesion` |
| web | `App`, `Config`, `ConfigError`, `Error`, `from_env`, `from_vars` | `App`, `Config`, `ErrorConfig`, `Error`, `from_env`, `from_variables` |
| web | `port`, `with_port`, `DEFAULT_PORT`, `banner`, `with_banner`, `cors_allowed_origins` | `puerto`, `con_puerto`, `PUERTO_POR_DEFECTO`, `banner`, `con_banner`, `origenes_cors_permitidos` |
| web | `serve`, `try_serve`, `mount`, `routes`, `shutdown_signal`, `SHUTDOWN_DEADLINE`, `init_tracing`, `load_dotenv` | `servir`, `intentar_servir`, `montar`, `rutas`, `senal_apagado`, `PLAZO_APAGADO`, `iniciar_tracing`, `cargar_dotenv` |
| web | `ErrorResponse { name, message }`, `from_code`, `IntoErrorResponse` | `RespuestaError { codigo, mensaje }`, `from_codigo`, `IntoRespuestaError` |
| web | `BearerAuth`, `bearer_token`, `forbidden()`, `rejection` | `BearerAuth`, `bearer_token`, `prohibido()`, `rechazo` |
| web | códigos `auth.forbidden`, `auth.unauthenticated`, `auth.unavailable`, `auth.not_configured` | `auth.prohibido`, `auth.no_autenticado`, `auth.no_disponible`, `auth.no_configurado` |
| web | `ReadinessProbe`, `probe`, `always_ready` | `SondaDisponibilidad`, `sondear`, `siempre_disponible` |
| sqlx | `create_postgres_pool`, `run_migrations`, `ping`, `DatabaseError` | `crear_pool_postgres`, `ejecutar_migraciones`, `ping`, `ErrorBaseDatos` |
| sqlx | `map_sqlx_error`, `map_sqlx_error_with`, `ForeignKey { constraint, field }` | `mapear_error_sqlx`, `mapear_error_sqlx_con`, `ClaveForanea { restriccion, campo }` |
| sqlx | `PgTransaction`, `begin`, `commit`, `tx`, `record`, `record_envelope` | `TransaccionPostgres`, `begin`, `commit`, `tx`, `registrar`, `registrar_sobre` |
| sqlx | `PgOutbox`, `PgDeliveries`, `PgSubscription`, `PgDeadLetters`, `consumers_for`, `route` | `OutboxPostgres`, `EntregasPostgres`, `SuscripcionPostgres`, `DescartadosPostgres`, `consumidores_de`, `enrutar` |
| sqlx | `DEFAULT_CLAIM_LEASE`, `with_lease`, `RELAY_LOCK_KEY`, `with_lock_key` | `RESERVA_POR_DEFECTO`, `con_reserva`, `CLAVE_BLOQUEO_RELAY`, `con_clave_bloqueo` |
| sqlx | `PgSentMails`, `PgSessions`, `PgCredentials` | `CorreosEnviadosPostgres`, `SesionesPostgres`, `CredencialesPostgres` |
| sqlx | `generate_token`, `token_hash`, `session_ttl_from_env`, `parse_ttl`, `DEFAULT_SESSION_TTL` | `generar_token`, `hash_token`, `ttl_sesion_from_env`, `parsear_ttl`, `TTL_SESION_POR_DEFECTO` |
| sqlx | `OUTBOX_MIGRATION`, `USERS_MIGRATION`, `AUTH_MIGRATION`, `SENT_MAILS_MIGRATION` | `MIGRACION_OUTBOX`, `MIGRACION_USUARIOS`, `MIGRACION_AUTH`, `MIGRACION_CORREOS_ENVIADOS` |
| sqlx | tablas `event_deliveries`, `dead_letters`, `sent_mails`, `users`, `sessions`, `credentials` | `entregas_eventos`, `descartados`, `correos_enviados`, `usuarios`, `sesiones`, `credenciales`; `outbox` igual; las columnas y el JSON del sobre también se traducen |
| eventos | `Relay`, `relay_once`, `Consumer`, `consume_once`, `Worker`, `WorkerConfig`, `Loops`, `Heartbeat`, `Progress` | `Relay`, `relay_una_vez`, `Consumidor`, `consumir_una_vez`, `Worker`, `ConfigWorker`, `Bucles`, `Latido`, `Progreso` |
| eventos | `run`, `try_run`, `with_batch_size`, `with_max_deliveries`, `with_max_retry_delay`, `STALL_GRACE` | `ejecutar`, `intentar_ejecutar`, `con_tamano_lote`, `con_entregas_maximas`, `con_espera_maxima_reintento`, `GRACIA_ATASCO` |
| eventos | `DEFAULT_WORKER_PORT`, `DEFAULT_POLL_INTERVAL_MS`, `DEFAULT_RELAY_BATCH_SIZE`, `DEFAULT_CONSUMER_BATCH_SIZE` | `PUERTO_WORKER_POR_DEFECTO`, `INTERVALO_SONDEO_MS_POR_DEFECTO`, `TAMANO_LOTE_RELAY_POR_DEFECTO`, `TAMANO_LOTE_CONSUMIDOR_POR_DEFECTO` |
| eventos | dobles `FakeOutbox`, `FakePublisher`, `FakeSink`, `FakeSubscription` | `OutboxFalso`, `PublicadorFalso`, `DestinoFalso`, `SuscripcionFalsa` |
| kafka | `KafkaConfig`, `KafkaPublisher`, `KafkaSubscription`, `ensure_topics`, `topic`, `group`, `DEFAULT_BROKERS` | `ConfigKafka`, `PublicadorKafka`, `SuscripcionKafka`, `asegurar_topics`, `topic`, `grupo`, `BROKERS_POR_DEFECTO` |
| correo | `MailConfig`, `MailConfigError`, `SmtpMailer`, `Templates`, `render`, `send_once` | `ConfigCorreo`, `ErrorConfigCorreo`, `EnviadorCorreoSmtp`, `Plantillas`, `renderizar`, `enviar_una_vez` |
| correo | dobles `RecordingMailer`, `InMemorySentMails` | `EnviadorCorreoGrabador`, `CorreosEnviadosEnMemoria` |
| auth | `OidcConfig`, `OidcConfigError`, `OidcError`, `OidcAuthenticator`, `discover`, `LEEWAY`, `REFETCH_INTERVAL` | `ConfigOidc`, `ErrorConfigOidc`, `ErrorOidc`, `AutenticadorOidc`, `descubrir`, `MARGEN`, `INTERVALO_RECARGA` |
| auth | `RolesClaim`, `with_roles_claim`, `Argon2Hasher`, `hash_password`, `verify_password` | `ClaimRoles`, `con_claim_roles`, `HasherArgon2`, `hash_contrasena`, `verificar_contrasena` |
| macros | `#[require_role]` | `#[requiere_rol]` |
| todas | variables de entorno (`SMTP_URL`, `WORKER_PORT`, `KAFKA_BROKERS`, `AUTH_ISSUER`…) | igual |

Lo que la Fase 19.4 decidió por el camino, con las mismas reglas:

| Crate | Hoy | Ahora |
|---|---|---|
| nucleo | campos y métodos: `event_type`, `aggregate_id`, `occurred_at`, `headers`, `decode`, `handle`, `send`, `authenticate`, `user_id`, `subject` (de `Principal`), `subject`/`to`/`text` (de `Correo`) | `tipo_evento`, `id_agregado`, `ocurrido_en`, `cabeceras`, `decodificar`, `manejar`, `enviar`, `autenticar`, `id_usuario`, `sujeto`, `asunto`/`para`/`texto` |
| nucleo | `Claimed { envelope, attempt }`, `settle`, `next_batch`, `try_lead`, `fetch_unpublished`, `mark_published` | `Reservado { sobre, intento }`, `resolver`, `siguiente_lote`, `intentar_liderar`, `buscar_sin_publicar`, `marcar_publicados` |
| sqlx | `DatabaseError::{ConnectionError, MigrationError} { target, cause }` | `ErrorBaseDatos::{ErrorConexion, ErrorMigracion} { destino, causa }` |
| sqlx | `outbox` (`seq`, `published_at`…), `event_deliveries` (`status` `pending` \| `done` \| `dead`, `next_attempt_at`, `last_error`), `dead_letters` (`reason`, `detail`, `recorded_at`) | `outbox` (`secuencia`, `publicado_en`…), `entregas_eventos` (`estado` `pendiente` \| `hecho` \| `descartado`, `siguiente_intento_en`, `ultimo_error`), `descartados` (`motivo`, `detalle`, `registrado_en`) |
| sqlx | `users` (`issuer`, `subject`, `name`, `created_at`, `updated_at`), `credentials` (`user_id`, `password_hash`), `sessions` (`token_hash`, `expires_at`) | `usuarios` (`emisor`, `sujeto`, `nombre`, `creado_en`, `actualizado_en`), `credenciales` (`id_usuario`, `hash_contrasena`), `sesiones` (`hash_token`, `expira_en`) |
| eventos | `Progress`, `Pass`, `Heartbeat`, `drive`, `Scripted`, `Fake*` (`with`, `marked`, `published`…) | `Progreso`, `Pasada`, `Latido`, `conducir`, `Guion`, `*Falso` (`con`, `marcados`, `publicados`…) |
| kafka | cabeceras de cada registro `event_id`, `event_type`, `aggregate_type`, `aggregate_id`, `schema_version`, `occurred_at` | `id_evento`, `tipo_evento`, `tipo_agregado`, `id_agregado`, `version_esquema`, `ocurrido_en` |
| correo | `Templates { subject, html, text }`, `render`, `MailConfig { smtp_url, from }`, `failing_with`, `sent` | `Plantillas { asunto, html, texto }`, `renderizar`, `ConfigCorreo { url_smtp, remitente }`, `fallando_con`, `enviados` |
| auth | `OidcConfig { issuer, audience, roles_claim }`, `RolesClaim::{DEFAULT, read}`, `LEEWAY`, `REFETCH_INTERVAL` | `ConfigOidc { emisor, audiencia, claim_roles }`, `ClaimRoles::{POR_DEFECTO, leer}`, `MARGEN`, `INTERVALO_RECARGA` |
| todas | los mensajes para personas (errores de arranque y de configuración, logs) | en castellano; los códigos (`auth.no_autenticado`…) siguen siendo códigos |

Los correos generados (`generar correo bienvenida`): `CorreoBienvenida`,
`EnviadorCorreoBienvenida`, `EnviadorCorreoBienvenidaPlantilla` y el consumidor `EnviarCorreoBienvenida`.

## Auth y Makefile

| Hoy | Ahora |
|---|---|
| `GET /me`, `POST /auth/register`, `/auth/login`, `/auth/logout` | `GET /me`, `POST /auth/registro`, `/auth/login`, `/auth/logout` (`me`, `login` y `logout` son jerga) |
| `make test/domain`, `test/application`, `test/infrastructure` | `make test/dominio`, `test/aplicacion`, `test/infraestructura` |
| `make generate/*`, `events/dead-letters`, `mail/ui`, `auth/grant` | `make generar/*`, `eventos/descartados`, `correo/ui`, `auth/conceder` |
| `make test`, `lint`, `format`, `run`, `check`, `audit`, `setup`, `docker-compose/*`, `sqlx/*`, `web/*`, `auth/token`, `auth/ui` | igual (jerga y nombres de herramientas) |

## Fase 20 (2026-11-17)

Lo que añadió la Fase 20 (lo que encontró canasta); no hay un nombre anterior.

| Dónde | Nombre |
|---|---|
| modelo | `Producto::actualizar(&mut self, props)` (las mismas reglas que `new`), `Producto::validar(props)` (privada: la llaman `new` y `actualizar`) |
| consumidor del worker | `AvisarProductoNuevo::construir(pool: &PgPool) -> Self` (lo llama `registro.rs`) |
| `puerto.toml` | `[[entidad]] orden unicos`, `[[entidad.campos]] privado` |
| CLI | `--orden`, `--unico`, `--privado` |
| runtime (`puerto-web`) | `BearerAuthOpcional(pub Option<Principal>)` |
| DTO | `DtoProducto::from_dominio_publico(&entidad)` (los campos privados a `None`) |
| SQL | el índice de un único compuesto: `<tabla>_<campo>_<campo>_key` |

## Fase 24 (decidido el 2026-11-18)

Los casos de uso de escritura (ADR-0026). No hay un nombre anterior.

| Dónde | Nombre |
|---|---|
| modelo (proyectos con eventos) | `Producto::crear(props) -> Result<(Producto, EventoProducto), ErrorProducto>` (`new` + el evento `Creado`) |
| modelo | `Producto::borrar(&mut self)` (el borrado lógico; con eventos devuelve `EventoProducto`); con eventos, `actualizar` devuelve `EventoProducto` |
| unidad de trabajo | `UnitOfWorkFactoryProducto::guardar(&self, entidad, evento)` (`begin` + `guardar` + `registrar` + `commit`) |

## Fase 22 — el frontend (decidido el 2026-11-17)

`web/` pasa a castellano: estructura, nombres y textos. Mismas reglas que el backend (el concepto
delante, sin tildes ni ñ en los identificadores, la jerga igual); en inglés también lo que imponen
React, Vite, Bun y las librerías (el prefijo `use` de los hooks, `main.tsx`, `index.css`, `*.test.tsx`,
los scripts de `package.json`, `happy-dom.ts`, `testing-library.ts`). Los textos que ve el usuario y
los nombres de los tests son frases: con tildes.

### Carpetas y ficheros

| Hoy | Ahora |
|---|---|
| `api/`, `auth/` | igual (jerga) |
| `features/<e>/` | `contextos/<e>/` (el mismo nombre que en el backend) |
| `containers/`, `views/` | `contenedores/`, `vistas/` |
| `pages/`, `shared/`, `shared/ui/`, `generated/`, `test-support/` | `paginas/`, `compartido/`, `compartido/ui/`, `generado/`, `pruebas/` |
| `routes.tsx`, `dependencies.tsx` | `rutas.tsx`, `dependencias.tsx` |
| `api/client.ts`, `api/schema.d.ts`, `api/http.ts` | `api/cliente.ts`, `api/esquema.d.ts`, `api/http.ts` |
| `containers/producto-list-container.tsx` (`-detail-`, `-form-`) | `contenedores/lista-producto.tsx` (`detalle-`, `formulario-`) |
| `views/producto-list-view.tsx` | `vistas/lista-producto.tsx` |
| `messages.ts`, `shared/forms.ts`, `shared/use-async.ts` | `mensajes.ts`, `compartido/formularios.ts`, `compartido/use-carga.ts` |
| `test-support/producto.ts`, `fake-api.ts`, `render.tsx`, `auth.ts` | `pruebas/producto.ts`, `api-falsa.ts`, `renderizar.tsx`, `auth.ts` |
| `shared/ui/error-alert.tsx`, `field-error`, `confirm-dialog`, `empty-state`, `layout`, `pagination`, `reference-link`, `user-menu` | `compartido/ui/alerta-error.tsx`, `error-campo`, `dialogo-confirmar`, `sin-elementos`, `marco`, `paginacion`, `enlace-referencia`, `menu-usuario` |
| `pages/home.tsx`, `not-found`, `login`, `register`, `auth-callback` | `paginas/inicio.tsx`, `no-encontrada`, `login`, `registro`, `auth-callback` |
| `auth/session.ts`, `accounts`, `messages`, `auth.tsx`, `oidc-auth-gateway`, `local-auth-gateway`, `bearer-middleware` | `auth/sesion.ts`, `cuentas`, `mensajes`, `auth.tsx`, `pasarela-oidc`, `pasarela-local`, `middleware-bearer` |

### Nombres

| Hoy | Ahora |
|---|---|
| `ProductoListContainer`, `ProductoDetailContainer`, `ProductoFormContainer`, `ProductoForm` | `ContenedorListaProducto`, `ContenedorDetalleProducto`, `ContenedorFormularioProducto`, `FormularioProducto` |
| `ProductoListView`, `ProductoDetailView`, `ProductoFormView` | `VistaListaProducto`, `VistaDetalleProducto`, `VistaFormularioProducto` |
| `ProductoFormValues`, `ProductoFormOptions`, `toProductoForm`, `toProductoRequest` | `ValoresFormularioProducto`, `OpcionesFormularioProducto`, `aFormularioProducto`, `aPeticionProducto` |
| `ProductoProblem`, `toProblem`, `TEXTS`, `FIELDS` | `ProblemaProducto`, `aProblema`, `TEXTOS`, `CAMPOS` |
| `clienteLabel` (el detalle de una referencia) | `etiquetaCliente` |
| `ApiClient`, `createApiClient`, `Schemas` | `ClienteApi`, `crearClienteApi`, `Esquemas` |
| `ApiError`, `apiErrorCode`, `unwrap`, `PAGE_SIZE`, `MAX_PAGE_LIMIT` | `ErrorApi`, `codigoErrorApi`, `desenvolver`, `TAMANO_PAGINA`, `LIMITE_PAGINA_MAXIMO` |
| `Dependencies`, `createDependencies`, `DependenciesProvider`, `useDependencies` | `Dependencias`, `crearDependencias`, `ProveedorDependencias`, `useDependencias` |
| `AppRoutes`, `customRoutes`, `navEntries`, `NavEntry` | `RutasApp`, `rutasPropias`, `entradasMenu`, `EntradaMenu` |
| `useAsync`, `AsyncState { status: "loading" \| "error" \| "ok", data, error }` | `useCarga`, `EstadoCarga { estado: "cargando" \| "error" \| "listo", datos, error }` |
| `ErrorAlert`, `errorCode`, `FieldError`, `ConfirmDialog`, `EmptyState`, `Layout`, `Pagination`, `ReferenceLink` | `AlertaError`, `codigoError`, `ErrorCampo`, `DialogoConfirmar`, `SinElementos`, `Marco`, `Paginacion`, `EnlaceReferencia` |
| `offsetFromSearch`, `pageSearch`, `HomePage`, `NotFoundPage` | `desplazamientoDeUrl`, `busquedaPagina`, `PaginaInicio`, `PaginaNoEncontrada` |
| `textOf`, `optionalText`, `optionalNumber`, `optionalBoolean`, `optionalDateTime` | `textoDe`, `textoOpcional`, `numeroOpcional`, `booleanoOpcional`, `fechaHoraOpcional` |
| `splitList`, `splitNumbers`, `formatEntries`, `parseEntries` | `separarLista`, `separarNumeros`, `formatearEntradas`, `leerEntradas` |
| `toDateTimeLocal`, `fromDateTimeLocal`, `formatDateTime`, `ReferenceOption`, `referenceOptions` | `aFechaHoraLocal`, `deFechaHoraLocal`, `formatearFechaHora`, `OpcionReferencia`, `opcionesReferencia` |
| `ProductoMother.request()`, `.random()`, `productoCollection` | `MadreProducto.peticion()`, `.aleatorio()`, `coleccionProducto` |
| `fakeApi`, `collection`, `Collection { path, notFound, items }` | `apiFalsa`, `coleccion`, `Coleccion { ruta, noEncontrado, elementos }` |
| `renderScreen`, `referencedBy`, `fillIn`, `choose`, `type` | `renderizarPantalla`, `referenciadosPor`, `rellenar`, `elegir`, `escribir` |
| el sufijo de una variable que choca con una palabra reservada o un local (`caseItem`, `seriesList`) | `caseElemento`, `seriesLista` |
| locales: `seeded`, `stored`, `failures`, `request`, `values`, `saving`, `failure`, `problem`, `existing`, `navigate`, `location`, `goTo`, `offset`, `query`, `confirming`, `remove`, `save`, `saved`, `found`, `target`, `owner`, `options`, `history`, `user`, `code`, `created`, `input` | `sembrado`, `guardados`, `fallos`, `peticion`, `valores`, `guardando`, `fallo`, `problema`, `existente`, `navegar`, `ubicacion`, `irA`, `desplazamiento`, `consulta`, `confirmando`, `borrar`, `guardar`, `guardado`, `encontrado`, `objetivo`, `dueno`, `opciones`, `historial`, `usuario`, `codigo`, `creado`, `campo` |
| auth: `AuthGateway`, `CurrentUser`, `Accounts`, `Registration`, `AuthError`, `AuthProvider`, `RequireAuth`, `useAuth` | `PasarelaAuth`, `UsuarioActual`, `Cuentas`, `Registro`, `ErrorAuth`, `ProveedorAuth`, `RequiereAuth`, `useAuth` |
| auth: `currentUser`, `accessToken`, `login`, `completeLogin`, `logout`, `refresh`, `can(role)`, `register`, `signIn` | `usuarioActual`, `tokenAcceso`, `login`, `completarLogin`, `logout`, `refrescar`, `puede(rol)`, `registrar`, `iniciarSesion` |
| auth: `oidcAuthGateway`, `localAuthGateway`, `bearerMiddleware`, `OidcSettings`, `oidcSettingsFromEnv`, `TOKEN_KEY` | `pasarelaOidc`, `pasarelaLocal`, `middlewareBearer`, `AjustesOidc`, `ajustesOidcDeEntorno`, `CLAVE_TOKEN` |
| auth: `CurrentUserMother`, `fakeAuthGateway`, `fakeAccounts`, `UserMenu`, `LoginPage`, `RegisterPage`, `AuthCallbackPage`, `nextPath`, `AccountProblem`, `toAccountProblem` | `MadreUsuarioActual`, `pasarelaAuthFalsa`, `cuentasFalsas`, `MenuUsuario`, `PaginaLogin`, `PaginaRegistro`, `PaginaAuthCallback`, `rutaSiguiente`, `ProblemaCuenta`, `aProblemaCuenta` |
| reglas de dependency-cruiser | `vistas-solo-props`, `solo-generado-construye-el-cliente`, `solo-los-tests-importan-pruebas`, `sin-ciclos`, `solo-la-pasarela-importa-oidc-client-ts` |
| decididos por el camino: la primera página de las entidades referenciadas, los cambios de una madre, la carga de la etiqueta de un objetivo | `PRIMERA_PAGINA`, `cambios`, `etiquetaCliente` (`objetivo`, `encontrado`) |

### Rutas y textos

| Hoy | Ahora |
|---|---|
| `/productos/new`, `/productos/:id/edit`, `?page=2` | `/productos/nuevo`, `/productos/:id/editar`, `?pagina=2` |
| `/register`, `/login?next=`, `/login`, `/auth/callback` | `/registro`, `/login?siguiente=`; `/login` y `/auth/callback` igual (el callback lo registra Keycloak) |
| `New producto`, `Edit producto`, `Delete this producto?` | `Crear producto`, `Editar producto`, `¿Borrar producto?` (frases neutras: sin artículo ni adjetivo que concuerde, porque el género de la entidad no se sabe) |
| `View`, `Edit`, `Delete`, `Save`, `Cancel`, `Yes`, `No`, `Previous`, `Next`, `1–20 of 45` | `Ver`, `Editar`, `Borrar`, `Guardar`, `Cancelar`, `Sí`, `No`, `Anterior`, `Siguiente`, `1–20 de 45` |
| `Back to productos`, `No productos yet.`, `Choose a cliente` / `Choose…`, `None` | `Volver a productos`, `Todavía no hay productos.`, `Elige una opción`, `—` |
| `Home`, `Page not found`, `key=value, one per line` | `Inicio`, `Página no encontrada`, `clave=valor, una por línea` |
| mensajes: `Title is required`, `Sku is not valid`, `Cliente does not exist` | `Título: campo obligatorio` (27.5; antes `Título: obligatorio`), `Sku: no válido`, `Cliente: no existe` (con dos puntos: concuerdan con cualquier campo) |
| mensajes: `A producto with these values already exists`, `This producto no longer exists`, `… could not be saved, try again later`, `Something went wrong` | `Estos valores ya están en uso` (27.11: con un campo único, `Sku: ya está en uso`; con un grupo `unicos`, `Equipo y dorsal: ya están en uso`), `Ya no existe`, `No se ha podido guardar; inténtalo más tarde`, `Algo ha ido mal` |
| auth: `Sign in`, `Sign out`, `Create account`, `Create an account`, `Email`, `Password`, `Name`, `Wrong email or password`, `An account with this email already exists`, `This is not an email address` | `Iniciar sesión`, `Cerrar sesión`, `Crear cuenta`, `Crea una cuenta`, `Email`, `Contraseña`, `Nombre`, `Email o contraseña incorrectos`, `Ya hay una cuenta con este email`, `No es una dirección de email` |
| tests: `should show … when …`, `// Arrange`, `// Act`, `// Assert` | `debería mostrar … cuando …`, `// Preparar`, `// Actuar`, `// Comprobar` |

## Fase 25 — la marca y las pantallas base (decidido el 2026-11-18)

No hay un nombre anterior. Sergio aprobó `marca`, `tema`, `panel`, `perfil` y `acceso`; el resto se
decidió por el camino, con las mismas reglas.

| Dónde | Nombre |
|---|---|
| ficheros | `web/src/marca/marca.ts`, `web/src/marca/tema.css`, `web/public/logo.svg`, `compartido/ui/marco-acceso.tsx`, `compartido/ui/avatar.tsx`, `paginas/panel.tsx` (antes `inicio.tsx`), `paginas/perfil.tsx` |
| nombres | `marca { nombre, eslogan, logo }`, `MarcoAcceso`, `Avatar`, `iniciales`, `PaginaPanel` (antes `PaginaInicio`), `TarjetaTotal`, `PaginaPerfil`, `EntradaMenu.total`, `contarTotal`, `PAGINA_DE_UNO` |
| rutas | `/perfil` |
| textos | `Panel`, `Perfil`, `Roles`, `Sin roles`, `Sin nombre`, `Sin email`, `Ver la lista`, `Abrir el menú`, `Cerrar el menú`, el eslogan `Todo lo que gestionas, en un solo sitio.` |

## Fase 26 — los bloques web (decidido el 2026-11-19)

Sergio eligió `web-bloque` para el comando y aprobó tal cual los huecos, las variantes y los textos.
`portada/bienvenida` sale de su «algo básico de bienvenida»; `ruta_app` / `rutaApp`, de «en qué
ruta quieres el SaaS».

| Dónde | Nombre |
|---|---|
| comando | `puerto generar web-bloque <hueco>/<variante>`; en `puerto nuevo`, `--portada`, `--sin-portada`, `--ruta-app` |
| conceptos | un **bloque** es una variante de un **hueco**; el **escaparate** es `/bloques` en la web de Puerto |
| huecos | `acceso`, `marco`, `panel`, `perfil`, `tema`, `portada`, `cabecera`, `caracteristicas`, `precios`, `preguntas`, `llamada` (la llamada a la acción), `pie` |
| variantes | `acceso/{dividido,centrado}`, `marco/{lateral,superior}`, `panel/{tarjetas,resumen}`, `perfil/{tarjeta,banda}`, `tema/{puerto,bosque,ciruela,coral,pizarra,miel}`, `portada/{bienvenida,producto}`, `cabecera/{centrada,dividida}`, `caracteristicas/rejilla`, `precios/planes`, `preguntas/acordeon`, `llamada/banda`, `pie/columnas` |
| ficheros | `paginas/portada.tsx`, `web/src/portada/{cabecera,caracteristicas,precios,preguntas,llamada,pie}.tsx` |
| nombres | `PaginaPortada`, `SeccionCabecera`, `SeccionCaracteristicas`, `SeccionPrecios`, `SeccionPreguntas`, `SeccionLlamada`, `SeccionPie`, `rutaApp`; en `puerto.toml`, `[proyecto] portada`, `ruta_app` |
| textos | `Entrar`, `Ir al panel`, `Características`, `Precios`, `Preguntas frecuentes` |

## Fase 27 — lo que encontró Aforo (2026-11-19)

Los de 27.1 y 27.2 vienen del plan. El resto se decidió por el camino, con las mismas reglas
(Sergio puede cambiarlos); las palabras de «Por decidir» de la Fase 27 se preguntan antes.

| Dónde | Nombre |
|---|---|
| `.env` | `SMTP_HOST_PORT`, `MAILPIT_UI_PORT` |
| madre | `Madre<Entidad>::<campo>_unico()` (un campo `unico`) |
| API falsa | `fetchFalso`, `Coleccion.acciones`, `Coleccion.conservados` (27.17: lo que `PUT` conserva, los campos generados), el fallo de una acción `"POST /productos/{id}/<accion>"` |
| referencias en una lista | `etiquetasReferencia(cargados, campo)`, `etiquetas<Objetivo>` (`etiquetasCliente`), `EnlaceReferencia etiquetas` |
| logs | `guardar rechazado` (un duplicado o una referencia inexistente, con `warn!`) |
| las etiquetas y los enums (27.5, 27.9) | `naming::etiqueta`, `naming::texto_variante`, `TEXTOS_<CAMPO>` (`TEXTOS_ESTADO`, en las vistas de lista y de detalle; desde la 28.4, `TEXTOS_<ENTIDAD>_<CAMPO>` en `generado/textos.ts`) |
| la web y los roles (27.8) | `useEntradasMenu`, `MarcoApp`, `ROLES_LISTA`, la ruta `/?guardado`, el local `entradas` |
| decididos por Sergio (Grupo B) | 27.12: `puerto generar transicion <Entidad> <verbo>`, `[[entidad]] transiciones`, el código `<entidad>.validacion.no_se_puede_<verbo>`; `dominio/src/<verbo>.rs`; la ruta en `rest/src/<caso>.rs` con `Api<Caso>` (`ApiCancelarConcierto`) y `Respuesta<Caso>`; en la web `contenedores/<caso>.tsx` con `Boton<Caso>({ id, alTerminar })` (`BotonCancelarConcierto`), `DialogoConfirmar` con `textoCancelar`, los textos «Cancelar concierto», «¿Cancelar concierto?», «Volver» y «No se puede cancelar». 27.13: `--interno`, `[[entidad]] internos`. 27.14: `Principal::sistema(nombre)` (sujeto `sistema:<nombre>`), `todas_las_paginas`, `generar consumidor … --usa <caso_de_uso>,…` (casos de uso, no contextos: un campo cada uno), `consumidores/comun.rs`. 27.15: `[[objeto_valor]] ejemplo`, `generar objeto-valor … --ejemplo <valor>`. 27.20: el hueco `escaparate` (`escaparate/tarjetas <Entidad>`), `src/portada/escaparate.tsx` con `SeccionEscaparate`. 27.21: `scripts/sembrar.sh`, `make sembrar`. 27.18: `[[entidad]] propietario`, `scaffold --propietario <campo>`, `GET /mis_<plural>`, el caso de uso `listar_mis_<plural>`, «Mis <plural>» en la web. 27.17: `[[entidad.campos]] por_defecto` y `generado`, `scaffold --por-defecto <campo>=<valor> --generado <campo>`, `dominio/src/generados.rs` con `<Entidad>::generar_<campo>()`, la prop `creando` de `VistaFormulario`. 27.16: las clases van donde `enum` — `email:Email:email`, `precio:Precio:dinero` (`clase_objeto_valor = "email"` / `"dinero"`), `generar objeto-valor Email email` (`[[objeto_valor]] clase`); `dinero` se escribe en euros con coma («12,50») y se muestra con `euros()`; el formulario lo convierte con `aImporte(1250)` → «12,50» y `deImporte("12,50")` → 1250 |
| el género de lo generado | se queda como está (decidido el 2026-11-19): los eventos CRUD (`entrada_creado`, `entrada_actualizado`, `entrada_borrado`) y los códigos de objeto valor (`sala.capacidad_invalido`) concuerdan con «evento» y «código», no con la entidad, cuyo género Puerto no sabe. Los eventos propios los nombra quien los declara (`entrada_anulada`) |
| decididos por Sergio | `[[entidad.campos]] etiqueta` (27.5) y `textos` (27.9: `{ AlaVenta = "A la venta" }`); el mensaje `<Etiqueta>: campo obligatorio`; `CONFIRM=DESTRUIR make db/reiniciar` (27.22, en inglés como toda variable de entorno); tras crear sin poder ver el detalle ni la lista, el panel con el aviso `Guardado` (27.8) |

## Fase 29 — autorreferencias (2026-11-20)

Decidido por el camino (Sergio puede cambiarlo).

| Dónde | Nombre |
|---|---|
| la lista de una entidad que se referencia a sí misma | `objetivos`: lo que carga para las etiquetas de sus referencias, porque su plural (`categorias`) ya es la página |
| su test de formulario | «debería quitar de <Campo> lo que se edita» |

## Fase 30 — referencias al usuario (2026-11-20)

Sin palabras nuevas: el contexto `usuario` gana lo que deriva de la tabla para la entidad
`Usuario`.

| Dónde | Nombre |
|---|---|
| la lista de usuarios | `listar_usuarios` (`ListarUsuarios`, `ParamsListarUsuarios`, `ListarUsuariosImpl`), `GET /usuarios` |
| su API y sus DTO | `ApiUsuario`, `RespuestaListarUsuarios`, `DtoUsuario`, `DtoPaginaUsuario` |
| los tests de las pantallas | `MadreUsuario`, `coleccionUsuario` (`web/src/pruebas/usuario.ts`) |
| su test de detalle | «debería nombrar <Campo> por su etiqueta» (sin enlace) |

## Fase 31 — objetos valor compuestos (decidido el 2026-11-21)

| Dónde | Nombre |
|---|---|
| un campo obligatorio vacío | `Error<Vo>::Vacio("<campo>")`, `nucleo.<vo>.<campo>_vacio`; en la entidad, `<entidad>.validacion.<campo>_<interior>_vacio` (422) |
| sus columnas, los Params y los inputs | `<campo>_<interior>` (`direccion_calle`; `direccionCalle` en el formulario) |
| la API y el snapshot | `Dto<Vo><Entidad>` (`DtoDireccionCliente`), `Snapshot<Vo><Entidad>` |
| la lista y el detalle | `unirCampos(…)` (`compartido/formularios.ts`): sus campos separados por comas |

## Fase 32 — muchos a muchos (decidido el 2026-11-25)

| Dónde | Nombre |
|---|---|
| el campo, en los ejemplos y la documentación | el plural del objetivo, sin `_id`: `etiquetas:vec:ref:Etiqueta` (`"etiquetas"` en el JSON, `?etiquetas=` en la lista) |
| la tabla intermedia | `<tabla>_<campo>`: `pedidos_etiquetas` |
| sus columnas | `<entidad>_id`, `<objetivo>_id`: `pedido_id`, `etiqueta_id` |
| sus restricciones y su índice | `<tabla intermedia>_<columna>_fkey`, `<tabla intermedia>_<objetivo>_id_idx` |
| un id repetido | `<entidad>.validacion.<campo>_repetido` (422) |
| más de `LIMITE_PAGINA_MAXIMO` ids | `<entidad>.validacion.<campo>_demasiados` (422) |
| las columnas de una autorreferencia (`relacionados:vec:ref:Pedido`) | `origen_id`, `destino_id` |
| lo que dicen los formularios | «`<Etiqueta>`: hay uno repetido», «`<Etiqueta>`: demasiados» |
| sus tests de formulario | «debería mandar en `<Campo>` las casillas marcadas» |

## Fase 33 — extender lo generado (decidido el 2026-11-26)

| Dónde | Nombre |
|---|---|
| cómo se construye cada caso de uso de un contexto, del usuario | `presentacion/cableado/src/<contexto>/casos.rs`: `pub fn <caso>(dependencias: &Dependencias) -> Arc<dyn <Caso>>` |
| lo que Puerto sabe construir para ellos | `cableado::<contexto>::Dependencias { repositorio, uow_factory, pool }` |
| añadir campos a una entidad que ya existe | `puerto generar campo <Entidad> -- <campo:Tipo> …` |
| su migración | `anadir_<campo>_a_<tabla>` (`_y_` entre varios campos) |

## Fase 28 — lo que encontró la Aforo de la 0.28 (decidido el 2026-11-26)

| Dónde | Nombre |
|---|---|
| un caso de uso de una entidad con propietario que solo alcanza su rol | `[[entidad]] solo_rol`, `scaffold --solo-rol <caso>`, `generar transicion … --solo-rol` |
| el ejemplo de un campo con objeto valor local | `[[entidad.campos]] ejemplo`, `scaffold --ejemplo <campo>=<valor>` |
| los textos de las variantes, desde la CLI | `scaffold --textos '<campo>.<Variante>=<texto>'` |
| los textos de todos los enums, generados | `web/src/generado/textos.ts`, `TEXTOS_<ENTIDAD>_<CAMPO>` (`TEXTOS_CONCIERTO_ESTADO`) |
| si una transición se puede hacer ahora | `<Entidad>::puede_<verbo>()` (`puede_cancelar`), `Dto<Entidad>.puede_<verbo>` (`puedeCancelar`) |
| el enlace a crear un hijo desde su objetivo | `contenedores/enlace-crear-<entidad>.tsx`, `EnlaceCrear<Entidad>` (`EnlaceCrearEntrada`), «Crear <entidad>» |

## Fase 36 — lo que encontró Taller (decidido el 2026-11-28)

| Dónde | Nombre |
|---|---|
| la entidad desde la que se puede hacer una transición, en sus tests | `Madre<Entidad>::para_<verbo>()` (`MadreReparacion::para_terminar()`), en `dominio/src/<verbo>.rs` |
| lo que construye el `Impl` en los tests de un caso de uso | `fn caso_de_uso(…) -> <Caso>Impl` |
| nucleo: el registro de los eventos que ya procesó un consumidor | `EventosProcesados` (`fue_procesado`, `marcar_procesado`), su doble `EventosProcesadosEnMemoria` |
| eventos: hacer el trabajo de un evento una sola vez | `procesar_una_vez(procesados, consumidor, id_evento, trabajo)` |
| sqlx | `EventosProcesadosPostgres`, `MIGRACION_EVENTOS_PROCESADOS`, la tabla `eventos_procesados` (`consumidor`, `id_evento`, `procesado_en`) |
| el consumidor generado con `--usa` | el campo `procesados` |

## Fase 37 — la CLI acompaña (decidido el 2026-11-28)

| Dónde | Nombre |
|---|---|
| lo que cambiaría un comando, sin escribirlo | `puerto generar --simular <subcomando> …` |
| el historial de lo que hizo cada `puerto generar …` en el proyecto | `.puerto/` (con su `.gitignore`: `*`), `.puerto/historial/<nnnn>/` con `operacion.toml` (`comando`, `version`), `antes/` y `despues/` |
| revertir el último | `puerto deshacer [--forzar]` |
| el informe para un agente | `puerto validar --json` (`valido`, `entidades`, `errores`, `avisos`) |
| subir de versión, a través del agente | `puerto actualizar`; la skill `.claude/skills/actualizar-puerto/SKILL.md` |
| un error de lo que se escribió | `error:`, `-->`, `= ayuda:`, `= nota:`, `aviso:` (como rustc) |

## Fase 38 — los ficheros (decidido el 2026-11-30)

| Dónde | Nombre |
|---|---|
| el tipo de campo | `foto:fichero`, `anexos:vec:fichero` (`Option<Fichero>`, `Vec<Fichero>` en `puerto.toml`) |
| nucleo | `Fichero { id, nombre, tipo_contenido, tamano }`, `Fichero::nuevo`, `clave`, `tipo_en_linea`, `en_linea`, `TIPOS_EN_LINEA` |
| nucleo | `AlmacenFicheros` (`guardar`, `leer`, `borrar`), `ErrorFicheros::{NoEncontrado, NoDisponible}` |
| nucleo, tras `pruebas` | `AlmacenFicherosEnMemoria` (`claves`, `no_disponible`), `MockAlmacenFicheros`, `MadreFichero` |
| el crate del runtime | `puerto-ficheros`: `ConfigFicheros { motor, tamano_maximo }`, `Motor::{Disco, Memoria, S3}`, `ErrorConfigFicheros::{Falta, Invalido, SinS3, Motor}`, `TAMANO_MAXIMO_POR_DEFECTO`, `AlmacenFicherosObjectStore::new`, feature `s3` |
| web (runtime) | `puerto_web::ficheros`: `DtoFichero`, `Descarga`, `leer_subida`, `ErrorSubida::{DemasiadoGrande, Ilegible}`, `tipo_de` |
| variables de entorno | `FICHEROS_URL`, `FICHEROS_TAMANO_MAXIMO`; el directorio `ficheros/` |
| casos de uso | `subir_<campo>_<entidad>`, `descargar_<campo>_<entidad>`, `quitar_<campo>_<entidad>`; el param `contenido`, el campo `almacen` |
| la entidad | `cambiar_<campo>`, `anadir_<campo>`, `quitar_<campo>`; `Error<Entidad>::{FicheroNoEncontrado, AlmacenNoDisponible}` |
| cableado | `construir_con_ficheros`, `CasosFicheros` |
| códigos | `<entidad>.<campo>_no_encontrado`, `<entidad>.<campo>_demasiado_grande`, `<entidad>.<campo>_ilegible`, `<entidad>.validacion.<campo>_vacio`, `<entidad>.almacen_no_disponible` |
| REST | `rest/src/ficheros.rs`, `ApiFicheros<Entidad>` (`tamano_maximo`), `Respuesta<Caso>`, `:id_fichero`, `?nombre=` |
| web | `contenedores/ficheros-<k>.tsx` (`ContenedorFicheros<Entidad>`, `editable`, `alCambiar`, `RUTA_<CAMPO>`); `compartido/ui/fichero.tsx` (`CampoFichero`, `CampoFicheros`, `DatosFichero`, `tamanoLegible`); `api/ficheros.ts` (`subida`); `pruebas/api-que-apunta.ts` (`apiQueApunta`) |
| make | `make test/ficheros` |

## Fase 39 — el ciclo de la cuenta local (decidido el 2026-11-30)

Sergio aprobó la lista tal cual; `CorreoNoDisponible`, las vigencias y `AjustesCuenta` se decidieron
por el camino (Sergio puede cambiarlos).

| Dónde | Nombre |
|---|---|
| nucleo | `AlmacenTokens` (`emitir`, `canjear`), `USO_RESTABLECER`, `USO_VERIFICAR`, `MockAlmacenTokens`; `AlmacenSesiones::revocar_todas`, `AlmacenCredenciales::marcar_email_verificado`; `Principal.email_verificado`, `con_email_verificado` |
| sqlx | `TokensPostgres`; la tabla `tokens` (`hash_token`, `id_usuario`, `uso`, `creado_en`, `expira_en`); la columna `credenciales.email_verificado_en` |
| casos de uso | `solicitar_restablecimiento`, `restablecer_contrasena`, `cambiar_contrasena`, `enviar_verificacion`, `verificar_email`, `actualizar_perfil`; sus params `email`, `token`, `contrasena`, `actual`, `nueva`, `nombre`; los campos `tokens`, `correo`, `url_app`, `verificacion`; `VIGENCIA_RESTABLECIMIENTO`, `VIGENCIA_VERIFICACION`; `Usuario::cambiar_nombre` |
| correos | `restablecer_contrasena`, `verificar_email`, con el campo `enlace` |
| códigos | `usuario.validacion.token_invalido`, `usuario.validacion.contrasena_incorrecta`, `usuario.correo_no_disponible` (`ErrorUsuario::CorreoNoDisponible`) |
| REST | `POST /auth/restablecimiento`, `/auth/restablecimiento/confirmar`, `PUT /auth/contrasena`, `POST /auth/verificacion`, `/auth/verificacion/confirmar`, `PUT /auth/perfil`; `PeticionRestablecimiento`, `PeticionRestablecer`, `PeticionCambiarContrasena`, `PeticionVerificar`, `PeticionPerfil`, `Respuesta<Caso>`; `DtoMe.email_verificado` (`emailVerificado`) |
| variables de entorno | `APP_URL` |
| web | `/contrasena/olvidada`, `/contrasena/nueva?token=`, `/verificar?token=`; `PaginaContrasenaOlvidada`, `PaginaContrasenaNueva`, `PaginaVerificar`; `auth/ajustes-cuenta.tsx` (`AjustesCuenta`); `Cuentas`: `solicitarRestablecimiento`, `restablecerContrasena`, `cambiarContrasena`, `enviarVerificacion`, `verificarEmail`, `actualizarPerfil`; `UsuarioActual.emailVerificado` |
| textos | «¿Has olvidado la contraseña?», «Restablecer contraseña», «Cambiar contraseña», «Verifica tu email», «Reenviar», «Email verificado» |
| decididos por el camino | `cuentasFalsas().llamadas`; los textos «Enviar enlace», «Volver a iniciar sesión», «Contraseña nueva», «Guardar contraseña», «Pedir otro enlace», «Contraseña cambiada», «Contraseña actual», «Guardar nombre», «Guardado», «Verificar el email», «Ir a la app», y los mensajes de `token_invalido`, `contrasena_incorrecta`, `correo_no_disponible` y `no_encontrado` en `auth/mensajes.ts` |

## Fase 40 — las tareas programadas

Decidido el 2026-12-01: **tarea programada** (`tarea` a secas choca con el Taskfile y la pestaña
Tareas de la TUI), y el resto de la tabla con la especificación.

| Dónde | Nombre |
|---|---|
| puerto.toml | `[[tarea_programada]] nombre cron zona` |
| la CLI | `puerto generar tarea-programada <nombre> --cron <expr> [--zona <IANA>] [--usa <caso>,…]` |
| el worker | `src/tareas_programadas.rs`, `src/tareas_programadas/<nombre>.rs` |
| nucleo | `TareaProgramada` (`ejecutar(programada_para)`), `EjecucionesProgramadas` (`reclamar`, `terminar`), su doble `EjecucionesProgramadasEnMemoria` |
| eventos | `Programacion` (`Programacion::new(cron, zona)`, `siguiente(desde)`), `ErrorProgramacion`, `Bucles::tarea_programada`; el bucle `programada <nombre>` |
| sqlx | `EjecucionesProgramadasPostgres`, `MIGRACION_EJECUCIONES_PROGRAMADAS`, la tabla `ejecuciones_programadas` (`tarea`, `programada_para`, `empezada_en`, `terminada_en`, `error`); `limpiar_registros(pool, antes_de)` |
| la tarea con la que nace cada worker | `limpiar_registros`, `RETENCION` |
| Taskfile | `task programadas:ejecuciones` |

## Fase 41 — en vivo

Decidido el 2026-12-01: **en vivo** (no «tiempo real» ni «cambios»), SSE y un aviso en lugar de los
datos; el resto de la tabla con la especificación.

| Dónde | Nombre |
|---|---|
| nucleo | `en_vivo`: `AvisoEnVivo { tipo, agregado, id, mensaje, para }`, `AvisoEnVivo::de_evento`, `AvisoEnVivo::para`, `CANAL_EN_VIVO` (`puerto_en_vivo`), el puerto `AvisosEnVivo` (`avisar`), `MockAvisosEnVivo` |
| nucleo | `notificaciones`: `Notificacion { id, tipo, mensaje, enlace, creada_en, nueva }`, `NotificacionNueva { usuario_id, … }`, el puerto `Notificaciones` (`notificar`, `listar`, `contar_nuevas`, `marcar_vistas`, `borrar`, `borrar_todas`) |
| sqlx | `en_vivo::escuchar(pool, emisor)`, `AvisosEnVivoPostgres`, `NotificacionesPostgres`; las tablas `notificaciones` y `bandejas` (`visto_hasta`) |
| web (runtime) | `puerto_web::en_vivo`: `canal()`, `ApiEnVivo`, `ApiEnVivoConSesion`, `DtoAvisoEnVivo` (`AvisoEnVivo` en la spec); `puerto_web::notificaciones::ApiNotificaciones` |
| REST | `GET /en-vivo`; `GET /notificaciones`, `GET /notificaciones/nuevas`, `POST /notificaciones/vistas`, `DELETE /notificaciones/{id}`, `DELETE /notificaciones`; `notificacion.no_encontrada` |
| tipos de aviso | `<tipo_evento>` (`producto_actualizado`), `notificacion`, `reconectado` (solo en la web) |
| la CLI | `puerto generar notificaciones`; `[proyecto] notificaciones` |
| web | `api/en-vivo.ts` (`fuenteEnVivo`, `FuenteEnVivo`, `suscribir`), `compartido/en-vivo.ts` (`useEnVivo`), `useCarga().refrescar`, `compartido/ui/avisos.tsx` (`Avisos`); `RutasApp` sobre `Rutas`; `Dependencias.enVivo` |
| la bandeja en web | `notificaciones/campana.tsx` (`Campana`), `notificaciones/pagina-notificaciones.tsx` (`PaginaNotificaciones`), `pruebas/api-notificaciones.ts` (`apiNotificaciones`, `notificacion`); la prop `acciones` del `Marco` |
| la bandeja en REST | `DtoNotificacion`, `DtoPaginaNotificacion`, `DtoNotificacionesNuevas`, `PeticionNotificacionesVistas`, `RespuestaBandeja`; `notificacion.repositorio`; la migración `crear_notificaciones` |
| textos | «Notificaciones», «Notificaciones: N nuevas», «Nueva», «Borrar todas», «¿Borrar todas las notificaciones?», «No tienes notificaciones.», «Borrar «<mensaje>»» |

## Fase 42 — la CLI aprovecha las fases 38–41

Decidido el 2026-12-02 con Sergio.

| Dónde | Nombre |
|---|---|
| la CLI | `puerto generar notificacion <nombre> --tras <evento>,… --para <campo>`; `puerto generar ciclo-cuenta [--forzar]` |
| el worker | `consumidores/notificar_<nombre>.rs` (`Notificar<Nombre>`, `TIPO`) |
| migraciones | `ciclo_cuenta` |
| snippets | `worker-notify`, `worker-live-notice`, `scheduled-task`, `web-live` |
| la TUI | el recuadro «Proyecto» de Contextos |

## Fase 44 — lo que encontró Radagast

Decidido el 2026-12-22: la tarea que exporta el contrato de la API, con el nombre que ya tenía en
Radagast.

| Dónde | Nombre |
|---|---|
| Taskfile | `task api:openapi` |

## Fase 46 — menos código por entidad y un límite en el login

Las cuatro piezas las aprobó Sergio el 2026-12-27; estos nombres, hechos con palabras que ya estaban aquí,
se decidieron por el camino y los confirmó Sergio ese día, antes de publicar la 0.35.0.

| Dónde | Nombre |
|---|---|
| nucleo | `AlmacenIntentos` (`registrar`, `borrar`), `MockAlmacenIntentos` |
| sqlx | `IntentosPostgres`; la tabla `intentos_login` (`hash_email`, `intentos`, `empezado_en`); la migración `intentos_login` |
| el login | `INTENTOS_MAXIMOS`, `VENTANA_INTENTOS`; el campo `intentos` de `LoginImpl` |
| códigos y REST | `auth.demasiados_intentos` (`ErrorUsuario::DemasiadosIntentos`), la variante de respuesta `DemasiadosIntentos` (429) |
| web (runtime) | `puerto_web::respuestas`: `Creado<T>`, `SinContenido`, `ErrorCrear`, `ErrorObtener`, `ErrorBorrar`, `ErrorListar`, `ErrorActualizar`, con las variantes de respuesta de siempre |
| CLI | `scaffold --sin <casos>`: los casos CRUD (`crear`, `actualizar`, `borrar`) que la entidad no tiene |
| textos | «Demasiados intentos; prueba otra vez dentro de unos minutos» |

## Pendiente

Los nombres de la Fase 53, menos «herramienta» y «clave personal». Una palabra nueva se pregunta antes de usarla.

## Fase 48 — las comprobaciones las pasa una herramienta

Decidido el 2026-12-28 con Sergio. **Recorrido** es un test que usa la API entera como quien la usa. `verify` y
`pre-push` los imponen Claude Code y git.

| Dónde | Nombre |
|---|---|
| Taskfile | `task comprobar`, `task comprobar:rapido` (y su marca, `.task/comprobado`); se quita `task check` |
| CI | `.github/workflows/comprobar.yml` |
| tests | `presentacion/api/tests/recorridos.rs` |
| `bootstrap.rs` | `construir_app_con_pool(config, pool)`; con OIDC, `(config, pool, proveedor)` y, sin `--db`, `construir_app_con_proveedor(config, proveedor)` |

## Fase 49 — las instrucciones del agente

Decidido el 2026-12-28 con Sergio.

| Dónde | Nombre |
|---|---|
| el manual de los generadores, para el agente | la skill `.claude/skills/generar-con-puerto/SKILL.md` |

## Fase 50 — puerto estable

Decidido el 2026-12-28 con Sergio.

| Dónde | Nombre |
|---|---|
| la CLI | `puerto generar bloqueo-optimista <Entidad>`; `scaffold --generado <campo> --por-defecto <campo>=<valor>`, los dos juntos; `generar campo <Entidad> --generado <campo>` |
| la entidad | el campo de sistema `leido_en` |
| errores | `ErrorRepositorio::Conflicto`, `Error<Entidad>::Conflicto` → `<entidad>.conflicto` (409); `peticion.demasiado_grande` (413) |
| configuración | `JSON_TAMANO_MAXIMO` (bytes; 2 MiB) |
| textos | «Alguien lo ha cambiado mientras tanto. Vuelve a intentarlo» |

## Fase 51 — varias entidades en un contexto

Decidido el 2026-12-28 con Sergio.

| Dónde | Nombre |
|---|---|
| la CLI | `scaffold` y `dominio --contexto <contexto>` |
| `puerto.toml` | `contexto`, en `[[entidad]]` |
| el código | un módulo con el nombre de la entidad, en los crates del contexto: `dominio_pedido::linea_pedido` |

## Fase 52 — lo que encontró Comiditas

| Dónde | Nombre |
|---|---|
| configuración | `WEB_DIR` (la carpeta de la web compilada), como ya la llamaba Comiditas |

## Fase 53 — las herramientas (MCP)

**Herramienta** y **clave personal**, decididas el 2026-12-30 con Sergio. El resto de la tabla viene de la especificación: se
confirma antes de escribir código.

| Dónde | Nombre |
|---|---|
| la CLI | `puerto generar herramienta <nombre> --usa <caso>,… [--efecto leer\|cambiar\|confirmar]` |
| puerto.toml | `[[herramienta]] nombre efecto usa` |
| la API | `src/herramientas.rs`, `src/herramientas/<nombre>.rs`; la ruta `/api/mcp` |
| el crate del runtime | `puerto-mcp`: `Herramienta` (`DESCRIPCION`, `Argumentos`, `ejecutar`, `pregunta`), `Efecto::{Leer, Cambiar, Confirmar}`, `Herramientas`, `servicio` |
| nucleo | `claves`: `ClavePersonal { id, nombre, puede_cambiar, creada_en, expira_en, usada_en }`, los puertos `ClavesPersonales` (`crear`, `listar`, `revocar`, `autenticar`) y `UsosHerramientas` |
| sqlx | `ClavesPersonalesPostgres`, `UsosHerramientasPostgres`, `MIGRACION_HERRAMIENTAS`; las tablas `claves_personales` y `usos_herramientas` (`resultado`: `pendiente`, `hecho`, `error`, `denegado`, `rechazado`); la migración `herramientas` |
| REST | `ApiClaves`: `GET /claves`, `POST /claves`, `DELETE /claves/{id}`, `GET /claves/usos`; `clave.no_encontrada`, `clave.validacion.nombre_vacio`, `clave.validacion.dias_invalidos` |
| web | `claves/pagina-claves.tsx` (`PaginaClaves`), la ruta `/perfil/claves` |
| textos | «Claves personales», «Puede hacer cambios», «Lo que han hecho» |
