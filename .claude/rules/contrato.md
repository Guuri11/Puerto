---
paths:
  - "crates/cli/src/templates/**"
  - "crates/cli/src/generators/**"
  - "crates/cli/src/patchers/**"
  - "crates/cli/template/**"
---

# El contrato del proyecto generado (lo que recibe cada proyecto)

- Un crate por contexto y capa (ADR-0023): `contextos/<c>/{dominio,aplicacion,infraestructura,rest}`
  → `dominio_<c>`, `aplicacion_<c>`, `infra_<c>`, `rest_<c>`; `nucleo` (objetos valor compartidos,
  sin E/S); `presentacion/{cableado,api}` (+ `worker` con eventos o tareas programadas); con `--db`, `migraciones/` (el
  SQL de toda la base de datos) y `migrador` (`MIGRADOR` + `build.rs` con `rerun-if-changed`).
  El `lib.rs` de cada crate es plano y sin `mod.rs`. Los crates internos van en
  `[workspace.dependencies]` y cada miembro los usa con `{ workspace = true }`
- Varias entidades en un contexto (Fase 51, ADR-0043), con `--contexto`: cada una en un módulo de sus
  crates. Lo demás sigue siendo por entidad: su cableado (`cableado::linea_pedido`, su `casos.rs`), sus
  rutas, su tabla, sus eventos, su unidad de trabajo y sus pantallas
- Crates del runtime en vez de copias (ADR-0017): `puerto-nucleo = "<minor de la cli>"` en el
  `[workspace.dependencies]` raíz; el dominio importa
  `puerto_nucleo::{ErrorRepositorio, Pagina, PeticionPagina}`. Los `rest_*` y `api` dependen de
  `puerto-web`: `main.rs` es `Config::from_env()` + `App::new(config).intentar_servir(construir_app)`,
  y `bootstrap.rs` entrega su API y su sonda de disponibilidad a `puerto_web::rutas`, y luego al
  `app::configurar` del usuario. En un proyecto `--db`, los `infra_*` y `api` dependen de
  `puerto-sqlx`; `api` arranca con `crear_pool_postgres` + `ejecutar_migraciones(&pool,
  &migrador::MIGRADOR)`
- `cableado` (su `lib.rs`, GENERADO; su `Cargo.toml`, parcheado: 44.8) construye, a partir del pool, las `Dependencias` de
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
  (ADR-0007, ADR-0023 § 8). Los handlers responden `Result<…, Error…>` con los tipos de
  `puerto_web::respuestas` (ADR-0039): una entidad no escribe sus enums de respuesta
- `/health`, `/health/ready`, apagado ordenado con SIGTERM (ADR-0008)
- Toolchain fijada + edition 2024 (ADR-0009)
- Las instrucciones del agente (ADR-0010, ADR-0041, `tests/agent_rules.rs`): el `AGENTS.md` raíz, de 150
  líneas como mucho, que ningún generador toca y es igual en todos los proyectos salvo sus líneas de web; y
  un `AGENTS.md` (200 líneas) en `contextos/`, `contextos/usuario/` (auth), `contextos/correo/` (el primer
  correo), `presentacion/`, `presentacion/worker/` y `web/`, cada uno con un `CLAUDE.md` (`@AGENTS.md`) al
  lado: sin él, Claude Code no lo carga. Lo que explica una funcionalidad va en el de su directorio
  (`project::add_agents_section`, `write_agents_md`). Tres skills que el raíz nombra con su ruta:
  `generar-con-puerto` (49.2: el manual de los generadores; un subcomando o una opción de `scaffold` nuevos
  se añaden ahí, hay test), `actualizar-puerto` (ADR-0033: la subida la hace el agente, con
  `puerto actualizar`) y `verify` (48.6: arrancar el proyecto y usar lo que cambió; el
  nombre lo reconoce Claude Code, que la recuerda antes de un commit).
  `.claude/settings.json` deniega `Read(./.env)`
- `.puerto/` (ADR-0032): cada `puerto generar …` que cambia algo deja ahí su ficha (`historial/<nnnn>/`
  con `operacion.toml`, `antes/` y `despues/`) para `puerto deshacer`; local, con su propio
  `.gitignore` (`*`). Puerto nunca hace commits
- `scripts/sembrar.sh` (27.21), escrito una vez y ejecutable: `peticion`, `crear` y, según el auth,
  `sesion` / `conceder`; `task sembrar` lo ejecuta con el `.env` cargado
- Tareas en `Taskfile.yml` (Fase 34, ADR-0031; sin `Makefile`; `task` las lista): `comprobar`
  (48.2: `puerto validar`, `format`, `lint`, `test`; con `--db`, `sqlx:migrate` y `sqlx:check` antes de
  los tests) y `comprobar:rapido` (sin contenedores ni web; con `sources` y la marca
  `.task/comprobado`, no hace nada si nada cambió desde que pasó; es lo que ejecuta `.githooks/pre-push`, del usuario, que
  activa el `enterShell` de `devenv.nix`: ADR-0040), `test:dominio`,
  `test:aplicacion`, `test:infraestructura` (un glob de paquetes cada una), `generar:entidad`,
  `generar:caso-de-uso`, `generar:bootstrap`, `clean:incremental`; con `--db`, `db:arrancar`,
  `db:parar`, `db:reiniciar` (`prompt:`; `task --yes db:reiniciar` no pregunta), `sqlx:*`,
  `generar:migracion`. Los generadores añaden las suyas al final de `tasks:`
  (`project::add_tasks`); un requisito de otra tarea es su `deps: [docker-compose:up]`
  (`project::add_compose_dependency`). Los bloques solo de web van entre `# <!-- web -->`
- `.github/workflows/comprobar.yml` (48.4, ADR-0040), del usuario y el mismo en todos, en cada push a `main` o `master` y en cada PR: `task comprobar`
  dentro de `devenv shell`, con la CLI de la minor de `puerto-nucleo` en el `Cargo.toml` raíz
- `presentacion/api/tests/recorridos.rs` (48.5), del usuario, escrito por `puerto nuevo`: `api(…)`, la API
  entera sobre `construir_app_con_pool` y un `#[sqlx::test]` (o en memoria sin `--db`), y un ejemplo según
  el auth. Con `local`, `sesion(&cliente, email)`; con `oidc`, un `MockAutenticador` en vez del
  proveedor, que `bootstrap.rs` recibe como argumento (`construir_app_con_proveedor` sin `--db`): el
  descubrimiento se queda en `construir_app`. `scaffold` no escribe ninguno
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
  los casos de uso (con y sin `web/`: `task api:openapi`, 44.2), y `task web:sync` la exporta y la
  convierte en los tipos del frontend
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
- Una entidad CRUD tiene siempre `obtener` y `listar`; de `crear`, `actualizar` y `borrar`, los de su
  `casos_de_uso` (`scaffold --sin borrar,…`, 46.2: `naming::CrudWrites`). El que falta no tiene caso de uso,
  ruta, petición, ni su enlace, botón o formulario en la web; el dominio, el repositorio, la unidad de
  trabajo y los eventos no cambian: son para los casos de uso propios y las transiciones. `--sin` no
  quita un caso que la entidad ya tiene
- Los formularios web dicen qué falló junto al campo: `contextos/<entidad>/mensajes.ts` (generado de
  los mismos códigos que `errores.rs`) asocia un código a un mensaje y un campo; `ErrorCampo` lo
  muestra bajo ese input, los demás códigos van a la alerta, los desconocidos se muestran tal cual
- `--eventos db|kafka` (necesita `--db`, ADR-0018): `[proyecto] eventos`, la migración del outbox
  (el `templates/infrastructure/outbox.sql` de la CLI), por cada entidad CRUD `eventos.rs`
  (GENERADO) y `unit_of_work.rs` en `dominio_<c>`, un puerto de repositorio de solo lectura,
  escrituras por `UnitOfWorkFactory<Entidad>Postgres` (`infra_<c>/src/unit_of_work.rs`), y una
  sección de `contextos/AGENTS.md` que dice que `eventos.rs` nunca se edita a mano. Una entidad a la que
  se le quitan casos CRUD conserva `uow_factory` y sus eventos mientras tenga los dos
  `unit_of_work.rs` en disco (43.2)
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
- Las tareas programadas (Fase 40, ADR-0036; proyectos `--db`): `puerto generar tarea-programada
  <nombre> --cron "<expr>" [--zona <IANA>] [--usa <caso>,…]` declara `[[tarea_programada]]`
  (`nombre`, `cron`, `zona`; `--usa` no se guarda), escribe
  `presentacion/worker/src/tareas_programadas/<nombre>.rs` (del usuario: `construir(pool)` e
  `impl TareaProgramada` con `ejecutar(programada_para)`, su test; con `--usa`, lo de un consumidor)
  y su `pub mod` en `tareas_programadas.rs`, y regenera el registro: `.tarea_programada("<nombre>",
  Programacion::new("<cron>", <zona>)?, <Nombre>::construir(&pool), ejecuciones)`, con un
  `EjecucionesProgramadasPostgres` para todas. La primera de un worker le añade `mod
  tareas_programadas;` a `main.rs`, `chrono` a su `Cargo.toml`, la migración
  `ejecuciones_programadas` (`templates/infrastructure/scheduled.sql`) y
  `task programadas:ejecuciones`. El cron son 5 campos en UTC salvo `zona`; cada disparo lo reclama
  una réplica (`INSERT … ON CONFLICT DO NOTHING`); un disparo perdido no se recupera, uno que falla no
  se reintenta y en una réplica no se solapa. Sin eventos, la primera escribe el worker sin relay ni
  consumidores (`consumidores.rs`, `eventos:descartados`). Un nombre no puede ser el de un
  consumidor. Cada worker nace con `limpiar_registros` (`0 3 * * *`): su fichero llama a
  `puerto_sqlx::limpiar_registros(&pool, programada_para - RETENCION)` (30 días) y su test
  `#[sqlx::test]` lo ejecuta contra las migraciones del proyecto; `generar tarea-programada
  limpiar_registros` escribe ese cuerpo
- Las herramientas de un asistente (Fase 53, ADR-0044; proyectos `--auth local`): `puerto generar
  herramienta <nombre> --usa <caso>,… [--efecto leer|cambiar|confirmar]` declara `[[herramienta]]`
  (`usa` se guarda), escribe `presentacion/api/src/herramientas/<nombre>.rs` (del usuario: `construir(pool)`
  desde `cableado`, `Argumentos`, `DESCRIPCION`, `ejecutar` y, con `confirmar`, `pregunta`; responde que
  está por escribir) y su `pub mod` en `herramientas.rs`, y `bootstrap.rs` las monta en `/api/mcp`
  (`puerto_mcp::servicio`) con su `Efecto` y los roles de las rutas de sus casos de uso
  (`Access::route_roles`), recalculados en cada regeneración. Sin `--efecto`: `leer` si todos son
  `obtener_*` / `listar_*`, `confirmar` si alguno es `borrar_*`, si no `cambiar`. La que tiene un problema
  (`tools::problems`) no se sirve, `generar bootstrap` se niega y `validar` falla. La primera añade a `api`
  `puerto-mcp`, la migración `herramientas` (`claves_personales`, `usos_herramientas`), `ApiClaves`
  (`/api/claves`, `/api/claves/usos`) y, con pantallas, `web/src/claves/` (`PaginaClaves`, en
  `/perfil/claves`; con la primera pantalla si la herramienta llegó antes) y `pruebas/api-claves.ts`,
  escritos una vez. Una clave personal solo abre `/api/mcp`, y una sesión no lo abre
- En vivo (Fase 41, ADR-0037; proyectos con eventos): `TransaccionPostgres::registrar_sobre`
  notifica en la misma sentencia que el outbox (`pg_notify(CANAL_EN_VIVO, …)`, entregado con el
  commit) un `AvisoEnVivo { tipo, agregado, id }`; `bootstrap.rs` lo escucha
  (`puerto_sqlx::en_vivo::escuchar(&pool, puerto_web::en_vivo::canal())`, una conexión por
  proceso) y sirve `GET /en-vivo` (SSE): `ApiEnVivo` o, con auth, `ApiEnVivoConSesion`, que a cada
  uno le da además los avisos `para` él. Un navegador que se queda atrás ve terminar su flujo.
  Web, con la primera entidad (o con `generar bootstrap`, si faltan), escritos una vez:
  `api/en-vivo.ts` (`fuenteEnVivo(api)`: una conexión para toda la app por el cliente tipado, que
  vuelve a conectar y avisa `reconectado`), `compartido/en-vivo.ts` (`useEnVivo(agregado,
  recargar, id?)`) y `compartido/ui/avisos.tsx` (`Avisos`: los avisos con `mensaje`, 5 s), con sus
  tests; regenerados: `Dependencias.enVivo?` y `RutasApp`, que pinta `<Rutas />` y `<Avisos />`.
  La lista y el detalle llaman a `useEnVivo` con `useCarga().refrescar` (sin pasar por `cargando`).
  Un consumidor avisa a alguien con `AvisosEnVivoPostgres` (`AvisoEnVivo::para`)
- `puerto generar notificaciones` (Fase 41.4; auth y eventos): `[proyecto] notificaciones`, la
  migración `crear_notificaciones` (el `templates/infrastructure/notifications.sql` de la CLI:
  `notificaciones` y `bandejas (visto_hasta)`, con `REFERENCES usuarios`), `ApiNotificaciones`
  sobre `NotificacionesPostgres` en `bootstrap.rs` (`(api_en_vivo, api_notificaciones)`) y
  `puerto-nucleo` con `pruebas` en las dev-dependencies de `api`. `GET /notificaciones` (paginada,
  con `nueva`), `GET /notificaciones/nuevas`, `POST /notificaciones/vistas { hasta }` (nunca hacia
  atrás), `DELETE /notificaciones/:id` (404 `notificacion.no_encontrada`) y `DELETE
  /notificaciones`, todas con `BearerAuth` y sobre la bandeja de quien llama. Con web, escritos una
  vez: `notificaciones/campana.tsx` (`Campana`, «99+»), `notificaciones/pagina-notificaciones.tsx`
  (`PaginaNotificaciones`: marca vistas al pintar, borra una o todas), sus tests y
  `pruebas/api-notificaciones.ts`; regenerados: la ruta `/notificaciones` y `acciones={<Campana />}`
  en `MarcoApp` (las variantes del marco con auth tienen `acciones?: ReactNode`). Un consumidor
  notifica con `NotificacionesPostgres` (`NotificacionNueva`), que también avisa en vivo
- `puerto generar notificacion <nombre> --tras <evento>,… --para <campo>` (Fase 42.1; auth y
  eventos; la primera instala la bandeja si falta): un `[[consumidor]]` `notificar_<nombre>` normal
  (`consumidores/notificar_<nombre>.rs`, del usuario: `Notificar<Nombre>` con `notificaciones` y
  `procesados`, `NotificacionNueva::new(<e>.<para>, TIPO, "<Nombre en palabras>")`, con
  `.con_enlace("/<plural>/<id>")` si hay web y la entidad tiene `obtener_<e>`, dentro de
  `procesar_una_vez`; sus cuatro tests), la migración `eventos_procesados` la primera vez y
  `puerto-nucleo` con `pruebas` en las dev-dependencies del worker. `--para` es un campo `Uuid` del
  snapshot de cada evento: el `propietario` de su entidad o un `ref:Usuario` obligatorio
- `puerto generar ciclo-cuenta [--forzar]` (Fase 42.2; `--auth local` sin
  `solicitar_restablecimiento.rs`): el ciclo de la cuenta en un proyecto de antes de la 0.34 — la
  migración `ciclo_cuenta` (`templates/auth/local/ciclo_cuenta.sql`: `email_verificado_en`,
  `tokens`), los dos correos si faltan, el dominio, la aplicación y el REST de `usuario` como los
  escribe un proyecto nuevo, `APP_URL` si falta, las dependencias de `api` y, con web, los ficheros
  del ciclo y `main.tsx`; después, el cableado. Se ejecuta sobre una copia formateada; los
  ficheros del usuario que reescribe (bajo `contextos/` y `web/src/`, salvo los `lib.rs` y
  `generado/`) piden `--forzar` o una confirmación en un terminal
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
  `task auth:token [-- <email>]` (un access token de `dev-cli`), su sección en `contextos/AGENTS.md` y
  `web/AGENTS.md`, y `contextos/usuario/AGENTS.md`.
  El demo Saludo es público. `scaffold` en un proyecto con auth: cada handler CRUD recibe
  `auth: BearerAuth` salvo los `--publico`, `--rol` añade `#[requiere_rol]` (los dos quedan en
  `[[entidad]] publicos` / `roles`); los params protegidos llevan `actor: Principal` y sus
  respuestas un 503 `NoDisponible` (documentado en todas las rutas); `Error<Entidad>::Prohibido` (403, `<entidad>.prohibido`) con
  su test; los tests de rutas inician sesión con un `MockAutenticador` (un llamante con todos los
  roles y otro sin ninguno) y añaden un 401 por ruta protegida y un 403 por ruta con rol. Los tests
  construyen el actor con `puerto_nucleo::auth::dobles::MadrePrincipal`
- `--auth local` (necesita `--db`): el mismo `Usuario` (uno local tiene emisor `local` y como
  sujeto su email en minúsculas) en Postgres, sin aprovisionamiento ni Keycloak; `registrar_usuario`
  / `login` / `logout` (`contextos/usuario/aplicacion/`, sobre `HasherContrasena`,
  `AlmacenCredenciales` y `AlmacenSesiones` de `puerto-nucleo`) y
  `POST /auth/{registro,login,logout}` (`contextos/usuario/rest/src/auth/`, 422/401/409/500, tests
  de rutas). El login admite 10 intentos por email cada 15 minutos (429 `auth.demasiados_intentos`,
  ADR-0038), contados en `intentos_login` por `AlmacenIntentos`; `bootstrap.rs` los cablea si
  `login.rs` lo usa. `bootstrap.rs` construye `HasherArgon2`, `CredencialesPostgres` y `SesionesPostgres` —
  el autenticador. Las migraciones de `usuarios` y de `auth`, `AUTH_SESSION_TTL=30d` en `.env`,
  `task auth:conceder EMAIL= ROL=`, su propio `contextos/usuario/AGENTS.md`
- El ciclo de la cuenta local (Fase 39, ADR-0035), escrito una vez: `solicitar_restablecimiento`,
  `restablecer_contrasena`, `cambiar_contrasena`, `enviar_verificacion` (también tras
  `registrar_usuario`, que no falla si el correo no sale), `verificar_email` y `actualizar_perfil`
  (el nombre) en `contextos/usuario/aplicacion/`, sobre `AlmacenTokens` (`TokensPostgres`: tokens de
  un solo uso, solo su SHA-256, en `tokens`), `AlmacenSesiones::revocar_todas` y
  `AlmacenCredenciales::marcar_email_verificado` (`credenciales.email_verificado_en`). Sus rutas en
  `ApiAuth`: `POST /auth/restablecimiento` (204 haya cuenta o no) y `/confirmar`,
  `PUT /auth/contrasena` (una sesión nueva; la actual equivocada es 422), `POST /auth/verificacion`
  y `/confirmar`, `PUT /auth/perfil`. Restablecer o cambiar la contraseña revoca todas las sesiones.
  Los dos correos (`restablecer_contrasena`, `verificar_email`, con `enlace`) son `[[correo]]`
  normales que salen del caso de uso; sus enlaces apuntan a `APP_URL` (`.env`). La verificación solo
  se marca: `Principal.email_verificado` (`Some` en local, `None` en OIDC) y
  `DtoMe.email_verificado`, solo en local. `bootstrap.rs` cablea el ciclo cuando el proyecto tiene
  `solicitar_restablecimiento.rs`: uno local de antes sigue compilando sin él
- `--auth local` con `web/`: los mismos ficheros compartidos que OIDC (`sesion.ts`, el middleware
  bearer, `auth.tsx`, el menú de usuario, `renderizarPantalla`), más `auth/{cuentas,mensajes}.ts`
  (el puerto `Cuentas`, los códigos de la API como mensajes de formulario),
  `auth/pasarela-local.ts` (el token en `localStorage`; `login(volverA)` lo borra y va a
  `/login?siguiente=`) y las páginas `/login` y `/registro`. `dependencias.ts` construye una sola
  `pasarelaLocal()` como `auth` y `cuentas`; `main.tsx` monta `/login` y `/registro` en vez de
  `/auth/callback`. Sin `oidc-client-ts`, sin `web/.env`. El ciclo de la cuenta (Fase 39): `Cuentas`
  gana `solicitarRestablecimiento`, `restablecerContrasena`, `cambiarContrasena` (guarda la sesión
  nueva), `enviarVerificacion`, `verificarEmail` y `actualizarPerfil`; `UsuarioActual.emailVerificado`;
  las páginas `/contrasena/olvidada` (enlazada desde `/login`), `/contrasena/nueva?token=` y
  `/verificar?token=` en `MarcoAcceso`; y `AjustesCuenta` (`auth/ajustes-cuenta.tsx`) bajo `/perfil`,
  en las dos variantes del hueco `perfil`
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
  `<Entidad>::puede_<verbo>()` (28.5), que `<verbo>` llama primero; sus tests del camino feliz
  (dominio, caso de uso, propietario) parten de `Madre<Entidad>::para_<verbo>()` (36.3), en el
  mismo `<verbo>.rs`; `Dto<Entidad>.puede_<verbo>`
  (`puede<Verbo>`) la expone en cada transición con ruta y el botón no se pinta si es `false`.
  `generar transicion` añade el campo al `dto.rs` que hay, `puede<Verbo>: true` a la madre de la web
  y lo pone en lo que conserva su `coleccion<Entidad>`
- Lo que necesita un consumidor (27.14): `puerto_nucleo::auth::Principal::sistema(nombre)` (el
  `actor` del worker), `puerto_nucleo::todas_las_paginas(|pagina| …)` (una lista entera),
  `generar consumidor … --usa <caso_de_uso>,…` (un campo `Arc<dyn …>` por caso de uso, sacado de
  `cableado::<c>::construir`, `cableado` y `aplicacion_<c>` en el `Cargo.toml` del worker, un doble
  en sus tests; 36.5: el campo `procesados` (`EventosProcesadosPostgres`), cada evento dentro de
  `puerto_eventos::procesar_una_vez` y, la primera vez, la migración de `eventos_procesados`; se
  niega a `listar_<plural>` de una entidad con propietario: el sistema no es dueño de ninguna fila) y `consumidores/comun.rs` (lo que comparten, escrito una vez; ningún consumidor se
  llama `comun`)
- `--propietario <campo>` (27.18, proyectos con auth, `[[entidad]] propietario`): el campo `Uuid`
  fuera de las peticiones y los Params de crear y actualizar (`crear` pone `actor.id_usuario`,
  `actualizar` lo conserva); `obtener`/`actualizar`/`borrar` dejan pasar al propietario o a quien
  tiene todos los roles de la ruta (los comprueba el caso de uso, `Access::route_roles` los quita de
  la ruta) y `listar_<plural>` (36.2) da a cada uno sus filas y todas a quien tiene esos roles (con
  `solo_rol`, solo al rol: así se lo puede dar el worker, que no es dueño de ninguna);
  `listar_mis_<plural>` y `GET /mis_<plural>`; `Filtro<Entidad>` gana el propietario. Web:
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
- Ficheros (Fase 38, ADR-0034): `foto:fichero` (`tipo = "Option<Fichero>"`) y
  `anexos:vec:fichero` (`Vec<Fichero>`), solo en una entidad CRUD. La entidad los lleva fuera de sus
  props (crear y actualizar no los tocan) y gana `cambiar_<campo>` / `anadir_<campo>` (como mucho
  `LIMITE_PAGINA_MAXIMO`) / `quitar_<campo>`, que con eventos emiten `Actualizado`; el snapshot no
  los lleva. `Error<Entidad>` gana `FicheroNoEncontrado(campo)` (404) y `AlmacenNoDisponible` (503,
  `From<ErrorFicheros>`). Por campo, tres casos de uso fuera de `casos_de_uso`
  (`subir_`/`descargar_`/`quitar_<campo>_<entidad>`, con `almacen: Arc<dyn AlmacenFicheros>`): subir
  guarda los bytes en `<contexto>/<campo>/<id>`, guarda la fila (si falla, borra el nuevo) y borra
  el anterior (si no puede, `warn`: queda huérfano). Subir y quitar llevan los permisos de
  `actualizar_<entidad>` y descargar los de `obtener_<entidad>` (roles, `--publico`, propietario).
  `rest/src/ficheros.rs` (`ApiFicheros<Entidad>`, con `tamano_maximo`): `PUT` (`POST` en un
  `vec:`) `/<plural>/:id/<campo>` con el fichero tal cual en el cuerpo (`Content-Type`, su tipo;
  `?nombre=`, su nombre), leído con `puerto_web::ficheros::leer_subida` hasta
  `FICHEROS_TAMANO_MAXIMO` (413 `<entidad>.<campo>_demasiado_grande`); `GET` y `DELETE`
  (`…/:id_fichero` en un `vec:`), la descarga como `puerto_web::ficheros::Descarga` (en línea solo
  PNG, JPEG, GIF, WebP y PDF, con su tipo; lo demás `octet-stream` y `attachment`; siempre `nosniff`).
  `Dto<Entidad>` lleva `DtoFichero` (`puerto-web`). `--db`: una columna `JSONB` (nulable; `NOT NULL
  DEFAULT '[]'` en un `vec:`), leída como `Option<Json<Fichero>>` / `Json<Vec<Fichero>>`, con un
  `#[sqlx::test]` de ida y vuelta. `cableado::<c>::construir_con_ficheros(…, almacen)` devuelve
  `(CasosDeUso, CasosFicheros)` sobre las mismas dependencias (`construir` sigue para el worker), y
  las funciones de `casos.rs` reciben `almacen`. El primer fichero añade a `api`
  `puerto-ficheros` (feature `s3`), a `.env` y `.env.example` `FICHEROS_URL=file://./ficheros` y a
  `.gitignore` `/ficheros`; `bootstrap.rs` abre el almacén con `ConfigFicheros::from_env`. Web:
  `contenedores/ficheros-<k>.tsx` (`ContenedorFicheros<Entidad>`, en el detalle, con subir y quitar
  bajo el permiso de «Editar») y su test; con el primer fichero, una vez,
  `compartido/ui/fichero.tsx` (`CampoFichero`, `CampoFicheros`: la imagen se descarga con la sesión
  y se pinta con `URL.createObjectURL`), `api/ficheros.ts` (`subida`) y `pruebas/api-que-apunta.ts`;
  la madre, `[]` en cada lista; `mensajes.ts`, sus códigos; la API falsa los conserva en un `PUT`
- `puerto generar correo <nombre>` (cualquier proyecto, ADR-0020): el contexto `correo`
  (`contextos/correo/{dominio,infraestructura}`, sin aplicación): `dominio_correo::<nombre>`
  (`Correo<Nombre>` + el puerto `EnviadorCorreo<Nombre>` + su doble),
  `infra_correo::<nombre>` (`EnviadorCorreo<Nombre>Plantilla` sobre `puerto-correo`, con tests de
  renderizado) y `contextos/correo/infraestructura/plantillas/<nombre>/{asunto.txt,cuerpo.html,
  cuerpo.txt}` — escritos una vez, del usuario. El primer correo añade `puerto-correo`, Mailpit a
  `docker-compose.yml` (que se crea si no hay `--db`; sus puertos, `SMTP_HOST_PORT` / `MAILPIT_UI_PORT`), `SMTP_URL` / `MAIL_FROM`, `task correo:ui` y
  `contextos/correo/AGENTS.md`. Una entidad no puede llamarse `Correo`. Con
  `--tras <tipo_evento> --para <campo>` (proyectos con eventos), también
  `presentacion/worker/src/consumidores/correo_<nombre>.rs` (`EnviarCorreo<Nombre>`: snapshot →
  correo → `puerto_correo::enviar_una_vez`), `[[correo]] tras`, el consumidor `correo_<nombre>` en
  `registro.rs` (un `EnviadorCorreoSmtp` + un `CorreosEnviadosPostgres`) y, la primera vez, la
  migración de `correos_enviados` (el `templates/infrastructure/sent_mails.sql` de la CLI) y
  `puerto-correo` en `worker`
