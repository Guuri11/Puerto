## [Unreleased]

## [0.40.0] - 2027-01-02

Puerto, también para una persona sola, sin un agente (PLAN Fase 54). El código generado es el mismo que con la 0.39, salvo el
de un consumidor o una tarea programada con `--usa`; los crates del runtime no cambian.

### Added

- **«[¿Qué quieres hacer?](https://puerto-rs.vercel.app/docs/start/recetas/)»** (PLAN Fase 54.3), una guía por necesidad: de
  guardar algo nuevo a deshacer un error, con el comando y lo que te queda por escribir. Un test ejecuta sus comandos.
- **Cada proyecto nuevo trae un `README.md`** (PLAN Fase 54.2): cómo se arranca, el día a día, dónde está cada cosa y qué no se
  edita. Solo habla de lo que el proyecto tiene.
- **La TUI ofrece `deshacer`, `actualizar` y la casilla `--simular`** (PLAN Fase 54.4), y enseña las herramientas de cada
  entidad. Tras simular, el formulario sigue abierto para lanzarlo de verdad.

### Fixed

- **Un consumidor o una tarea programada con el nombre de un caso de uso que usa no compilaba** (PLAN Fase 54.6):
  `puerto generar tarea-programada caducar_pedidos --usa caducar_pedidos`.
- **La TUI**: el comando que va a lanzar se ve siempre, también en una terminal de 24 líneas; si falla, no se pierde lo
  escrito; y el mapa ya no se deja el nombre de una entidad en una fila llena.
- Los README mandaban ejecutar `make` en un proyecto generado, que usa `task` desde la 0.31.
- Los snippets de Rust y SQL para VS Code salían en todos los lenguajes. Y las instrucciones para cargarlos en Zed y en nvim con
  LuaSnip no funcionaban.

### Breaking

- **`puerto generar snippets` pide el editor** (PLAN Fase 54.5): `--ide zed` o `--ide vscode`. Sin él escribía los de los dos.
- **`puerto nuevo` ya no escribe snippets.**
- **Ya no están los 11 snippets que escribían el fichero entero de una entidad**: `domain-model`, `domain-errors`,
  `repository-trait`, `object-mother`, `inmemory-repo`, `persistence-entity`, `persistence-repo`, `sqlx-repo-test-module`,
  `poem-dto`, `poem-error-mapper` y `poem-api-struct`. Eso lo escribe `puerto generar scaffold`; ellos eran de antes del bloqueo
  optimista (ADR-0042), y un repositorio escrito con ellos pisaba los cambios de otro sin avisar.

### Migration Guide

Un proyecto de la 0.39 no tiene que cambiar nada para compilar:

1. Sube los crates del runtime a la 0.40 en el `[workspace.dependencies]` del `Cargo.toml` raíz y ejecuta `puerto generar
   bootstrap`.
2. **Los snippets.** Los que dejó `puerto nuevo` están en `.zed/snippets/` y en `.vscode/puerto*.code-snippets`: bórralos si no los
   usas. Para tener los de ahora, `puerto generar snippets --ide vscode` (o `zed`).
3. **Si escribiste un repositorio con `inmemory-repo` o `persistence-repo`**, no tiene el bloqueo optimista: añádeselo con
   `puerto generar bloqueo-optimista <Entidad>`. En el repositorio y en los errores te dejará marcas de conflicto que resolver a
   mano.
4. **El README**, si lo quieres: de un proyecto nuevo generado al lado, `README.md`.
5. **Las instrucciones del agente.** De ese mismo proyecto, `.claude/skills/generar-con-puerto/`.
6. `task comprobar`.

### Release

- Ningún crate nuevo. Mismo orden que la 0.39.0.

## [0.39.0] - 2026-12-31

La app, también desde un asistente (PLAN Fase 53, ADR-0044): Claude Code, o cualquier cliente de MCP, usa lo que tú le
ofrezcas, en nombre de cada persona. Un proyecto sin herramientas se genera igual que con la 0.38.

### Added

- **`puerto generar herramienta <nombre> --usa <caso_de_uso>,…`** (PLAN Fase 53.3), en proyectos con `--auth local`: escribe
  `presentacion/api/src/herramientas/<nombre>.rs`, tuyo, y la sirve en `/api/mcp`. Una herramienta es una tarea entera
  («da por hecha la de Ana»), no un caso de uso suelto. Pide los roles de las rutas de sus casos de uso.
- **Tres efectos** (`--efecto`): `leer`; `cambiar`, que pide una clave que pueda hacer cambios y queda apuntado; y
  `confirmar`, en el que además la persona dice que sí cada vez. Los hace cumplir el servidor, no el modelo.
- **Las claves personales** (PLAN Fase 53.1): `GET`, `POST` y `DELETE /api/claves`, con caducidad y de solo lectura salvo que se
  diga. Solo abren `/api/mcp`. `GET /api/claves/usos` dice qué se ha hecho con ellas en los últimos 30 días.
- **La página `/perfil/claves`** (PLAN Fase 53.4), en proyectos con web: crear una clave con el `claude mcp add` listo para
  copiar, revocarla y ver lo que se ha hecho.
- **`puerto-mcp`**, un crate nuevo del runtime (PLAN Fase 53.2), sobre `rmcp`. Lo usan solo los proyectos con herramientas.
- `[[herramienta]]` en `puerto.toml`, que comprueban `puerto validar` y `generar bootstrap` y enseña `puerto listar`.

### Changed

- Cambiar o restablecer la contraseña de una cuenta local anula también sus claves personales, si el proyecto las tiene.

### Migration Guide

Un proyecto de la 0.38 no tiene que cambiar nada:

1. Sube los crates del runtime a la 0.39 en el `[workspace.dependencies]` del `Cargo.toml` raíz y ejecuta `puerto generar
   bootstrap`.
2. **Las instrucciones del agente.** De un proyecto nuevo generado al lado, `.claude/skills/generar-con-puerto/`.
3. `task comprobar`.

### Release

- `puerto-mcp` es un crate nuevo: el token de la release no puede publicarlo. La primera vez, a mano, después de
  `puerto-ficheros` y antes que `puerto`.

## [0.38.0] - 2026-12-29

Lo que encontró Comiditas, una app hecha con la 0.37 y desplegada (PLAN Fase 52): las entidades que no son un CRUD entero
dejan de ser de segunda, y la API sirve la web. Un proyecto de la 0.37 compila con los crates de la 0.38 sin tocar nada.

### Added

- **`puerto generar campo` en cualquier entidad con código** (PLAN Fase 52.2), también en la que ya no tiene `obtener` o
  `listar`: hasta ahora la rechazaba, y cada campo iba a mano en todas las capas. Lo que le quitaste no vuelve. Lo mismo
  `generar bloqueo-optimista`.
- **Menos conflictos en `generar campo`**: si tú y el campo solo añadís en el mismo sitio, como una variante de error o un
  test, se quedan los dos y el comando dice en qué fichero.
- **El cliente de la API ya no se va con el último `listar`** (PLAN Fase 52.3): `generado/dependencias.ts` lo quitaba si
  ninguna entidad tenía `obtener` y `listar`, y con él se quedaban sin API todas las pantallas. Con eventos, lo mismo con la
  conexión en vivo.
- **`--orden` por un campo opcional** (PLAN Fase 52.4): `--orden=caduca_en`, `--orden=-comprada_en`. Las filas sin valor van
  al final en los dos sentidos (`NULLS LAST` en Postgres, lo mismo en memoria).
- **La API sirve la web compilada** (PLAN Fase 52.5): con `WEB_DIR=/srv/web`, `puerto-web` la da en `/` en vez de la Swagger
  UI, y una dirección que no es un fichero responde `index.html`. Lo gana todo proyecto al subir los crates; sin la variable,
  nada cambia. `CORS_ALLOWED_ORIGINS`, vacía o con el origen de la web.

### Fixed

- **La CI de un proyecto nuevo no se ejecutaba** (PLAN Fase 52.1) si git crea los repositorios en `master`, que es lo que
  hace sin configurar: `.github/workflows/comprobar.yml` solo miraba `main`. Ahora, las dos. Si tu rama es `master`, cambia
  `branches: [main]` en el tuyo.
- Esa CI instalaba el devenv de la última versión de nixpkgs, que no siempre está compilada y puede no compilar. Ahora, la de
  `nixpkgs/nixos-26.05`.
- `docker-compose.yml` ya no fija el nombre de los contenedores: en una segunda copia del repositorio, `task
  docker-compose:up` fallaba. En un proyecto que ya existe, borra las líneas `container_name`; los puertos de cada copia
  van en su `.env`.
- `puerto generar campo … -- foto:fichero` en una entidad sin `actualizar` escribía el campo y dejaba `puerto validar` en
  rojo. Ahora se rechaza antes de escribir, como en `scaffold`.

### Breaking

- Un proyecto con `web/src/api/cliente.ts` y ninguna entidad con `obtener` y `listar` recupera `api` en las `Dependencias` de
  `web/src/generado/dependencias.ts`: un test tuyo que las construya a mano tiene que dársela.

### Migration Guide

Un proyecto de la 0.37:

1. Sube los crates del runtime a la 0.38 en el `[workspace.dependencies]` del `Cargo.toml` raíz y ejecuta `puerto generar
   bootstrap`.
2. **La CI.** En `.github/workflows/comprobar.yml`, si tu rama es `master`: `branches: [main, master]`; con `[main]` no se
   ejecuta nunca. Y `nixpkgs/nixos-26.05#devenv` en vez de `nixpkgs#devenv`.
3. **Los contenedores.** Borra las líneas `container_name` de `docker-compose.yml`: así arrancan dos copias del repositorio a
   la vez. `task docker-compose:up` los recrea con su nombre nuevo, y los datos siguen en sus volúmenes.
4. **Si tu API ya servía la web**, con código tuyo en `presentacion/api/src/app.rs`: `WEB_DIR` lo hace ahora el runtime, y el
   tuyo sobra. `CORS_ALLOWED_ORIGINS`, vacía o con el origen de la web.
5. **Las instrucciones del agente.** De un proyecto nuevo generado al lado, `.claude/skills/generar-con-puerto/` y
   `presentacion/AGENTS.md`.
6. `task comprobar`.

### Release

- Cambia `puerto-web`. Mismo orden que la 0.37.0.

## [0.37.0] - 2026-12-28

Lo que se perdía o se pisaba sin avisar (PLAN Fase 50, ADR-0042), y varias entidades en un contexto (PLAN Fase 51,
ADR-0043). Un proyecto de la 0.36 sigue compilando con los crates de la 0.37, salvo lo de `ErrorBorrar`; el bloqueo
optimista le llega cuando lo pide, entidad a entidad.

### Added

- **Dos escrituras a la vez ya no se pisan** (PLAN Fase 50.2, ADR-0042). Un caso de uso lee la entidad, la cambia y la
  guarda entera: un `PUT` a la vez que un `DELETE` devolvía la vida a la fila, y dos transiciones a la vez respondían 200
  las dos y emitían dos eventos. Ahora `guardar` no escribe si la fila cambió desde que se leyó, y responde
  `ErrorRepositorio::Conflicto`: un `409` con `<entidad>.conflicto`. La entidad recuerda lo que leyó en `leido_en`, que
  no es una columna.
- **`puerto generar bloqueo-optimista <Entidad>`** lo añade a una entidad que ya existe, fusionado con lo que escribiste.
- **Un estado que solo cambian las transiciones** (PLAN Fase 50.3): `--generado estado --por-defecto estado=Borrador`, que
  antes se rechazaba. `crear` pone ese valor y ninguna petición lo cambia; sin esto, el `PUT` se salta la regla de la
  transición y su evento. `generar transicion` avisa si es el caso.
- **Un límite para el cuerpo JSON** (PLAN Fase 50.4): la API leía entero lo que le mandaran, también en el login, que es
  público. Ahora más de 2 MiB es un `413` con `peticion.demasiado_grande`, sin leer el resto. `JSON_TAMANO_MAXIMO`, en
  bytes, lo cambia. Lo gana todo proyecto al subir los crates.
- **Varias entidades en un contexto** (PLAN Fase 51, ADR-0043): `puerto generar scaffold LineaPedido --contexto pedido`, y
  lo mismo en `generar dominio`. Su código va en un módulo de los crates de `pedido`, en vez de en cuatro crates suyos, y
  las dos entidades se ven con `crate::…`. Las rutas, la tabla, los eventos y las pantallas siguen siendo de cada una. Sin
  la opción, nada cambia.
- `puerto generar campo <Entidad>` acepta `--generado` y `--por-defecto`, sobre campos nuevos o de los que ya tiene.

### Breaking

- `puerto-web`: `ErrorBorrar` es un tipo suyo, con el `409`; era otro nombre de `ErrorObtener`.
- Un cuerpo JSON de más de 2 MiB se rechaza al subir los crates (`JSON_TAMANO_MAXIMO`).
- `leido_en` es un nombre de campo reservado.
- Una entidad nueva lleva `leido_en` y `Error<Entidad>::Conflicto`, y su código pide los crates 0.37.

### Fixed

- **`puerto generar campo` quitaba los ficheros de la entidad.** Desde la 0.34, añadir un campo a una entidad con un
  `foto:fichero` o un `anexos:vec:fichero` los borraba de `puerto.toml`, del dominio, del repositorio y de la API, sin
  decirlo, y `puerto validar` lo daba por bueno. Si te ha pasado, `puerto deshacer` lo revierte, o míralo en `git diff`.
- El detalle de una entidad en la TUI no enseñaba sus ficheros.

### Migration Guide

Un proyecto de la 0.36:

1. Sube los crates del runtime a la 0.37 en el `[workspace.dependencies]` del `Cargo.toml` raíz y ejecuta `puerto generar
   bootstrap`. Compila sin tocar nada más, salvo que tengas una ruta que responda `ErrorObtener` donde pone `ErrorBorrar`, o
   al revés: ya no son el mismo tipo. Borrar documenta ahora un `409`: `task api:openapi` y, con web, `task web:sync`.
   Si alguna ruta tuya recibe más de 2 MiB de JSON, o subes ficheros `.json` mayores, pon `JSON_TAMANO_MAXIMO` en `.env` y
   en producción.
2. **Recomendado, el bloqueo optimista.** Lo que ya tienes sigue como estaba hasta que lo pidas. Por cada entidad,
   `puerto generar bloqueo-optimista <Entidad>`, y al final `task sqlx:prepare`; no lleva migración. Antes de darlo por
   bueno:
   - Si un fichero queda con `<<<<<<<`, quédate con lo tuyo y añádele las líneas nuevas de `leido_en`: lo habías cambiado a
     mano justo ahí.
   - Un caso de uso tuyo que guarde dos veces la misma lectura es ahora un `Conflicto`: que la vuelva a leer. Un test que
     cree una entidad y la guarde otra vez pone antes `entidad.leido_en = Some(entidad.actualizado_en)`.
   - Un método tuyo que cambie la entidad tiene que poner `actualizado_en`, o el siguiente en guardar no verá el cambio.
   - Una ruta con su propio enum de respuestas (las de antes de la 0.35, y las tuyas) necesita su `409` en `from_status`; sin
     él, el conflicto sale como `500`. El comando dice cuáles son, y el test nuevo de borrar no pasa hasta que lo tiene.
3. **Recomendado, los estados con transiciones.** Si una entidad tiene transiciones y su estado se puede cambiar editándola,
   `puerto generar campo <Entidad> --generado estado --por-defecto estado=<el primero>`. La petición de actualizar pierde
   ese campo: mira antes quién lo manda. No lleva migración.
4. **Las instrucciones del agente.** De un proyecto nuevo generado al lado, `.claude/skills/generar-con-puerto/` y
   `contextos/AGENTS.md`: cuentan los comandos y las opciones nuevas.
5. `task comprobar`.

### Release

- Cambian `puerto-nucleo` y `puerto-web`. Mismo orden que la 0.36.0.

## [0.36.0] - 2026-12-28

Las comprobaciones las pasa una herramienta, no una instrucción (PLAN Fase 48, ADR-0040): un comando, un hook al
subir y una CI. Y las instrucciones del agente son más cortas y le llegan (PLAN Fase 49, ADR-0041). Un proyecto de la
0.35 sigue compilando con los crates de la 0.36 sin tocar nada.

### Added

- **`task comprobar`**: `puerto validar`, formato, lint y tests, con los contenedores y las migraciones que haga falta.
  Falla en el primer paso que no pasa, y dice cuál. `task comprobar:rapido` es lo que no necesita contenedores, y no
  hace nada si nada cambió desde que pasó.
- **`.githooks/pre-push`**: `git push` ejecuta antes `task comprobar:rapido`. Lo activa `devenv shell`, si el repositorio
  no tenía ya sus hooks; `--no-verify` lo salta.
- **`.github/workflows/comprobar.yml`**: `task comprobar` dentro de `devenv shell`, en cada push a `main` y en cada PR.
- **`presentacion/api/tests/recorridos.rs`**: tests por la API entera, con su base de datos desechable y su sesión, y un
  ejemplo. Con `--auth oidc` no piden el proveedor en marcha.
- La skill `verify` para Claude Code (arrancar el proyecto y usar lo que cambió), y `.claude/settings.json`, que le impide
  leer el `.env` de la raíz.
- **La skill `generar-con-puerto`**: los comandos, sus opciones y la sintaxis de los campos, que antes se cargaban en cada
  sesión con el `AGENTS.md` raíz. Dice además lo que faltaba: `scaffold --ejemplo` y `--textos`.
- `contextos/usuario/AGENTS.md` (con auth) y `contextos/correo/AGENTS.md` (con el primer correo).

### Changed

- El `AGENTS.md` raíz pasa de 472 líneas a 145 en un proyecto con todo, y ningún generador escribe ya en él: lo de auth,
  eventos y correo está junto a su código.
- `puerto validar` falla si un fichero que Puerto reescribe entero (`bootstrap.rs`, el `lib.rs` de `cableado`,
  `eventos.rs`, `registro.rs`, `web/src/generado/`) no dice lo que escribiría, y dice dónde va ese cambio. Con el runtime
  del proyecto en otra minor es un aviso.
- `bootstrap.rs`: `construir_app` abre el pool y llama a `construir_app_con_pool(config, pool)`. Con OIDC, quien comprueba
  los tokens es otro argumento.
- Un proyecto `--db` abre el pool desde el principio, también sin ninguna entidad en Postgres: `task run` necesita la base
  de datos, y `/health/ready` la sondea.
- Un proyecto nuevo no tiene `task check` (`cargo check`): `task lint` ya compila todo.

### Fixed

- Claude Code no cargaba los `AGENTS.md` de `contextos/`, `presentacion/`, `presentacion/worker/` y `web/`: con un
  `CLAUDE.md` en la raíz, se salta los que no tienen uno al lado. Ahora lo tienen.
- `puerto nuevo --eventos` dejaba el proyecto sin la conexión en vivo hasta el primer `puerto generar`.
- `puerto-sqlx`: la escucha en vivo suelta su conexión cuando se cierra el pool. Antes, un `#[sqlx::test]` sobre la API
  entera tardaba 10 s más y dejaba su base de datos sin borrar.

### Migration Guide

Un proyecto de la 0.35:

1. Sube los crates del runtime a la 0.36 en el `[workspace.dependencies]` del `Cargo.toml` raíz y ejecuta `puerto generar
   bootstrap`: parte `construir_app` en dos y, con `--db`, añade `sqlx` al `Cargo.toml` de `api`. Mira su `git diff`: si
   quita algo más, alguien lo había escrito a mano. Va en `presentacion/api/src/app.rs` (middleware, rutas) o en
   `presentacion/cableado/src/<contexto>/casos.rs`; a partir de ahora `puerto validar` lo diría.
2. **Opcional, las comprobaciones.** Crea al lado un proyecto con tus mismas opciones (`puerto nuevo --nombre <el tuyo>
   --db --auth local … --destino <otro directorio>`) y trae de él:
   - De `Taskfile.yml`, las tareas `comprobar` y `comprobar:rapido`. Si tienes código fuera de los directorios de sus
     `sources`, añádelos. `check` sobra.
   - `.githooks/pre-push`, con `cp -p` (tiene que seguir siendo ejecutable), y la orden `git config` del `enterShell` de
     `devenv.nix`. Si ya tienes un `enterShell`, añádela al tuyo.
   - `.github/workflows/comprobar.yml`, si el repositorio está en GitHub. Si tus tests piden una clave que no está en
     `.env.example`, dásela en `env:`.
   - `presentacion/api/tests/recorridos.rs`, y del `Cargo.toml` de `api` las líneas de `[dev-dependencies]` que te falten
     (`poem`, y `serde_json` o `uuid` según el auth). Si `serde_json` o `uuid` no están en el `Cargo.toml` raíz, también.
   - `.claude/skills/verify/SKILL.md` y `.claude/settings.json`. Este último lo pone una persona si el agente no puede
     cambiar sus propios permisos.
3. **Las instrucciones del agente.** Lo primero vale para cualquier versión de Puerto y es un minuto; lo segundo es
   opcional.
   - Un `CLAUDE.md` junto a cada `AGENTS.md`, para que Claude Code los cargue. En la raíz del proyecto:
     `for d in contextos presentacion presentacion/worker web; do [ -f $d/AGENTS.md ] && echo '@AGENTS.md' > $d/CLAUDE.md; done`
   - Del mismo proyecto de al lado, `.claude/skills/` (`generar-con-puerto` es nueva, y `actualizar-puerto` termina ahora
     con `task comprobar`) y todos los `AGENTS.md` con su `CLAUDE.md`, también el raíz (el de `contextos/correo/` lo
     escribe el primer `puerto generar correo`). Cópialos encima de los tuyos y mira el `git diff`: lo que escribiste tú
     sale como borrado; devuélvelo al fichero del directorio del que habla. Si prefieres dejar tu raíz como está, trae al
     menos sus secciones «Entorno» y «Comprueba antes de terminar».
4. `task comprobar`.

### Release

- Cambia `puerto-sqlx`. Mismo orden que la 0.35.1.

## [0.35.1] - 2026-12-27

Generar una entidad capa a capa, en cualquier orden y con otros comandos en medio, ya no rompe el proyecto
(PLAN Fase 47). Lo que escribe `scaffold` no cambia, y subir no pide ningún paso a mano. Si `puerto validar` dice
ahora que una entidad tiene todas sus capas pero el cableado no la nombra, la API no estaba sirviendo sus
rutas: `puerto generar bootstrap` lo arregla.

### Fixed

- Con una entidad a medias, `scaffold` de otra, `generar caso-de-uso`, `transicion` o `evento` escribían en el
  cableado crates que no existen, y Cargo no cargaba el workspace. El cableado y `web/src/generado/` ya solo
  nombran las entidades completas.
- Con `generar presentacion` antes que `generar repositorio`, nadie cableaba la entidad, y `puerto validar` lo daba
  por bueno. Cablea el comando que completa la última capa, y una entidad entera sin cablear es un error.
- `generar caso-de-uso` antes de `generar aplicacion` fallaba con el caso de uso ya declarado y un directorio sin
  `Cargo.toml`. Se niega antes de escribir nada.
- Con `--db`, `generar campo` antes de `generar repositorio` escribía un `ALTER TABLE` anterior al `CREATE TABLE`, y
  las migraciones fallaban. El campo va en el `CREATE TABLE`.
- El detalle de una entidad importaba el enlace para crear otra que la referencia y cuyas pantallas aún no
  existían.
- Las pistas: «Siguiente:» dice la capa que falta de verdad, y la referencia a una entidad sin tabla sugiere
  `generar repositorio` en vez de un `scaffold` que reescribiría su dominio.

### Changed

- `puerto validar` avisa de una entidad a medias, con el comando siguiente, y sale con 0; antes fallaba tras cada capa.
- `generar bootstrap` no se niega por una entidad a medias: la deja fuera y avisa. Con `--permitir-faltantes`, lo
  mismo con una que no tiene código; antes la nombraba y el proyecto no compilaba.

### Release

- Los crates del runtime no cambian; se publican a la versión de la CLI. Mismo orden que la 0.35.0.

## [0.35.0] - 2026-12-27

Menos código por entidad y un límite en el login (PLAN Fase 46). Un proyecto de la 0.34 sigue compilando con
los crates de la 0.35, sin tocar nada; las entidades que ya tienes no cambian.

### Added

- **Un límite de intentos en el login** (`--auth local`, ADR-0038): 10 por email cada 15 minutos, tenga
  cuenta o no. Después, `429 auth.demasiados_intentos` sin mirar la contraseña. Los dos números están en
  `login.rs`, que es tuyo; el runtime cuenta (`AlmacenIntentos`, `IntentosPostgres`) en la tabla nueva
  `intentos_login`, y `limpiar_registros` la poda.
- **`puerto generar scaffold <Entidad> --sin actualizar,borrar`**: una entidad sin los casos de uso que nadie va
  a llamar, de `crear`, `actualizar` y `borrar`: ni su fichero, ni su ruta, ni su enlace, botón o formulario en
  la web. El dominio no cambia. Manda `casos_de_uso`: un re-scaffold y `generar campo` no los devuelven.

### Changed

- **Las respuestas de la API vienen de `puerto_web::respuestas`** (ADR-0039): los handlers de una entidad nueva
  responden `Result<Creado<Dto…>, ErrorCrear>` y llaman al caso de uso con `.map_err(a_respuesta_error)?`. Son
  unas 170 líneas menos por entidad y 45 menos por transición. El 503 queda documentado en todas las rutas.
- `#[requiere_rol]` entiende un handler que responde un `Result`, además de uno con un enum propio.

### Breaking

- **El plural de una palabra acabada en `b`, `c`, `f`, `g`, `h` (no `ch`), `k`, `m`, `p`, `q`, `t`, `v` o `w` es
  con `s`**: `Ticket` da `tickets`, y no `ticketes`; `Club`, `clubs`. Cambian la tabla, las rutas y el caso de uso
  de listar de una entidad así.
- Una entidad nueva no tiene `rest/src/respuestas.rs`, y el código que escriben `scaffold` y `generar transicion`
  pide `puerto-web` 0.35.
- Una entidad con `obtener` y `listar` es una entidad CRUD aunque le falte alguno de los otros tres. En un proyecto
  con web, eso le da pantallas.

### Migration Guide

Un proyecto de la 0.34:

1. Sube los crates del runtime a la 0.35 en el `[workspace.dependencies]` del `Cargo.toml` raíz, antes de generar
   nada nuevo. Las entidades que ya tienes siguen con su `respuestas.rs`. `scaffold --forzar` sobre una deja ese
   fichero sin usar: bórralo, con su `pub mod respuestas;`, si no tiene respuestas tuyas.
2. **Solo si una entidad cambia de plural** (la primera palabra de su nombre acaba como dice arriba: `Ticket`,
   `ChatGrupal`). Hasta que la renombres, `puerto validar` no reconoce su caso de uso de listar y `generar
   bootstrap` quita sus pantallas de las rutas. Con `Ticket`:
   - Cambia `ticketes` por `tickets` y `Ticketes` por `Tickets` en `puerto.toml`, `contextos/`, `presentacion/` y
     `web/src/`, también en los nombres de fichero (`listar_ticketes.rs`, `listar_mis_ticketes.rs`), pero no en
     `migraciones/`.
   - `puerto generar migracion renombrar_tickets` con `ALTER TABLE ticketes RENAME TO tickets;`. Las
     restricciones y los índices conservan su nombre, y siguen valiendo.
   - Las rutas pasan de `/api/ticketes` a `/api/tickets`: avisa a quien las llame (una app de móvil, los enlaces
     de un correo).
3. **Un proyecto con web y una entidad con `obtener` y `listar` pero sin alguno de los otros tres**: si `generar
   bootstrap` dice que faltan sus pantallas, `puerto generar web <Entidad>` las escribe.
4. **Opcional, el límite del login** (`--auth local`). Sin esto, el login sigue como estaba.
   - `puerto generar migracion intentos_login`, con:

     ```sql
     CREATE TABLE intentos_login (
         hash_email  BYTEA       PRIMARY KEY,
         intentos    INT         NOT NULL DEFAULT 1,
         empezado_en TIMESTAMPTZ NOT NULL DEFAULT now()
     );
     ```

   - En `contextos/usuario/dominio/src/errores.rs`, la variante de `ErrorUsuario`:

     ```rust
     /// Demasiados intentos de login con ese email, tenga cuenta o no: toca esperar.
     #[error("auth.demasiados_intentos")]
     DemasiadosIntentos,
     ```

   - En `contextos/usuario/rest/src/auth/`: en el `match` de `errores.rs`, `ErrorUsuario::DemasiadosIntentos =>
     StatusCode::TOO_MANY_REQUESTS,`; en `respuestas.rs`, la variante `#[oai(status = 429)]
     DemasiadosIntentos(Json<RespuestaError>)` de `RespuestaLogin` y, en su `from_status`,
     `StatusCode::TOO_MANY_REQUESTS => Self::DemasiadosIntentos(error),`.
   - En `contextos/usuario/aplicacion/src/login.rs`, el campo `pub intentos: Arc<dyn AlmacenIntentos>` de
     `LoginImpl` (`puerto_nucleo::auth::AlmacenIntentos`), y en `ejecutar`, después de calcular `sujeto`:

     ```rust
     // Antes de buscar la cuenta: un email sin ella se cuenta igual, y el rechazo no lo delata.
     if self.intentos.registrar(&sujeto, VENTANA_INTENTOS).await? > INTENTOS_MAXIMOS {
         return Err(ErrorUsuario::DemasiadosIntentos);
     }
     ```

     y, con la contraseña ya comprobada, antes de abrir la sesión, `self.intentos.borrar(&sujeto).await?;`. Arriba,
     los dos números, que son tuyos:

     ```rust
     const INTENTOS_MAXIMOS: u32 = 10;
     const VENTANA_INTENTOS: Duration = Duration::from_secs(15 * 60);
     ```

     Sus tests no compilan hasta que le dan un `intentos` a `LoginImpl`: `MockAlmacenIntentos`
     (`puerto_nucleo::auth::dobles`), con `expect_registrar` (responde cuántos lleva) y, donde se abre la sesión,
     `expect_borrar`.
   - Con web, en `web/src/auth/mensajes.ts`: `"auth.demasiados_intentos": "Demasiados intentos; prueba otra vez
     dentro de unos minutos",`.
   - `puerto generar bootstrap` lo cablea (lo hace cuando `login.rs` nombra `AlmacenIntentos`).
5. Si hiciste el 2 o el 4: `task sqlx:migrate && task sqlx:prepare`, `UPDATE_OPENAPI=1 cargo test -p api openapi`
   y, con web, `task web:sync`.

### Release

- Cambian `puerto-nucleo`, `puerto-macros`, `puerto-web` y `puerto-sqlx`; los demás crates del runtime se publican
  a la versión de la CLI. Ninguno es nuevo. Mismo orden que la 0.34.2.

## [0.34.2] - 2026-12-27

La web recién generada pasa su propio `task web:lint` con nombres largos (PLAN Fase 45.7). Era solo
formato: el proyecto compilaba y sus tests pasaban, pero Biome fallaba nada más generarlo. Subir no pide
ningún paso a mano, y las pantallas que ya tienes no cambian; si alguna no pasa el lint, `bun run format`
en `web/` la arregla.

### Fixed

Lo que fallaba con entidades de nombre corriente:

- Un campo de nombre largo (`fecha_prevista_de_entrega`), en el formulario de cualquier entidad.
- Una fecha opcional (`ocurrido_en:opt:DateTime`), en la lista de una entidad de 9 letras o más, y un enum,
  desde 11 a 14 según lo largo de su campo.
- El detalle de una entidad con propietario, un rol para actualizarla y un fichero.
- Una entidad de 11 a 14 letras que se referencia a sí misma.
- La lista y su test de una entidad con `--propietario`, desde 11 letras (`OrdenTrabajo`).

Y con nombres más largos, hasta 27 letras: las demás pantallas y sus tests, los botones de las transiciones,
los mensajes de los ficheros, las referencias, `EnlaceCrear<Entidad>` y el escaparate de la portada (este,
hasta 20).

### Release

- Los crates del runtime no cambian; se publican a la versión de la CLI. Mismo orden que la 0.34.1.

## [0.34.1] - 2026-12-27

Lo que encontraron las dos primeras apps hechas con la 0.34 (PLAN Fases 43 y 44): una red social de
prueba y Radagast, el primer proyecto de Puerto desplegado y en uso. Subir no pide ningún paso a mano:
actualiza la CLI y sigue.

### Added

- **`docs/api/openapi.json`, también sin web**: todo proyecto lleva en `bootstrap.rs` el test que
  exporta la especificación, y uno nuevo trae `task api:openapi` para regrabarla. Una app de móvil
  genera de ahí su cliente. En un proyecto que ya existe, el test llega con el siguiente `generar`, y
  cada comando que cambia la API dice cómo regrabarla (`UPDATE_OPENAPI=1 cargo test -p api openapi`).
- **Quién pasa con `--rol` y propietario**: `scaffold` y `generar transicion` terminan con una línea
  por caso de uso que alcanzan los dos, «actualizar_mensaje: su propietario o admin (solo admin:
  --solo-rol actualizar_mensaje)».

### Fixed

Lo que se perdía sin avisar:

- El `Cargo.toml` raíz conserva las dependencias como las escribiste (sus features, su versión) y tus
  comentarios. Cada `generar` las reescribía con el texto de Puerto.
- `presentacion/cableado/Cargo.toml` conserva los crates que necesita tu `casos.rs`. Casi todo
  `generar` lo reescribía entero, y `cableado` dejaba de compilar.
- `generar dominio Usuario` se rechaza en un proyecto con auth, como ya hacía `scaffold`: reescribía
  sin preguntar el usuario de la auth.
- Una entidad a la que le quitas crear, actualizar o borrar de `casos_de_uso` conserva `uow_factory`
  y sus eventos.

Lo que no compilaba o no pasaba su lint nada más generarlo:

- Dos contextos con un caso de uso del mismo nombre (una entidad `Perfil` con auth local). Además,
  `--usa` rechaza un nombre que declaran dos entidades, en vez de coger el de la primera.
- Más de 16 API en un proyecto.
- Una entidad sin campos que se escriben, solo con su propietario o con referencias (clippy y el
  `typecheck` de la web).
- El formulario web de una entidad cuyo plural pasa de 14 letras (`/ordenes_trabajo`).

Y además:

- `scaffold` y `generar dominio` rechazan, con `--db`, una entidad cuya tabla ya crea Puerto
  (`Notificacion`, `Bandeja`… y, con auth local, `Sesion`): `sqlx migrate run` fallaba después. Si tu
  proyecto ya tiene una, `puerto validar` solo avisa.
- Con el 5173 ocupado, la web ya no recibe un 403 en cada `POST`: el proxy de desarrollo quita la
  cabecera `Origin`. En un proyecto que ya existe, copia el bloque `proxy` de un
  `web/vite.config.ts` nuevo.
- El test de los avisos en vivo de la web no falla en una máquina cargada.

### Release

- Los crates del runtime no cambian; se publican a la versión de la CLI. Mismo orden que la 0.34.0.

## [0.34.0] - 2026-12-02

Los ficheros (PLAN Fase 38, ADR-0034): una entidad con una foto, un PDF o unos anexos, inspirado en
Active Storage (Rails), Storage (Laravel) y `storage` (loco.rs).

El ciclo de la cuenta local (PLAN Fase 39, ADR-0035): con `--auth local`, quien olvida la
contraseña puede volver, el email se verifica con un enlace, y desde `/perfil` se cambian el nombre
y la contraseña. Inspirado en `mix phx.gen.auth` (Phoenix), el generador de auth de Rails 8 y
Fortify (Laravel).

Las tareas programadas (PLAN Fase 40, ADR-0036): algo que el worker hace a una hora, un disparo por
réplica, comparado con el planificador de loco.rs, las tareas recurrentes de Solid Queue (Rails) y
el de Laravel.

En vivo (PLAN Fase 41, ADR-0037): con eventos, una pantalla se entera de que otro cambió lo que
enseña, el worker puede avisar a alguien mientras usa la app, y cada usuario tiene una bandeja de
notificaciones. Comparado con Action Cable y Turbo (Rails), el broadcasting de Laravel, loco.rs y el
SSE de una app propia en producción.

La CLI aprovecha lo anterior (PLAN Fase 42): una notificación tras un evento se genera como un
correo, el ciclo de la cuenta llega a un proyecto de antes con un comando, y los snippets, `listar`
y la TUI conocen lo nuevo.

### Added

- **`puerto generar notificacion <nombre> --tras <evento>,… --para <campo>`** (proyectos con auth y
  eventos): como `generar correo --tras --para`, pero a la bandeja. Escribe el consumidor
  `notificar_<nombre>` (del usuario, con sus tests), que deja la notificación una vez por evento
  (`procesar_una_vez`) con un enlace al detalle si hay web. `--para` es el propietario de la
  entidad o un `ref:Usuario` obligatorio de su snapshot. La primera instala la bandeja si falta.
- **`puerto generar ciclo-cuenta [--forzar]`**: el ciclo de la cuenta local en un proyecto
  `--auth local` de la 0.33 (abajo, en la guía). Lo prepara sobre una copia del proyecto y lista los
  ficheros tuyos que reescribe; sin `--forzar` pregunta, y `puerto deshacer` lo revierte.
- **Snippets** (`puerto generar snippets`): `worker-notify`, `worker-live-notice`,
  `scheduled-task` y, en la web, `web-live`.
- **`puerto listar`** dice además el auth, la web, la portada, la bandeja y los ficheros de cada
  entidad; **la TUI**, en Contextos, un recuadro «Proyecto» con lo mismo y las tareas programadas.
  Su pestaña Generar ya no ofrece la bandeja sin auth ni eventos, ni el ciclo de la cuenta sin
  `--auth local`.

- **En vivo** (proyectos con eventos): cada evento sale también como un aviso
  (`{ tipo, agregado, id }`, sin datos) por `GET /api/en-vivo`, en Server-Sent Events. Viaja con
  `pg_notify` en la misma sentencia que el outbox, así que solo sale con el commit, y cada réplica de
  la API lo escucha con una conexión. Con auth, el flujo pide sesión. En la web, la lista y el
  detalle de cada entidad se recargan solos (`useEnVivo`), sin parpadear (`useCarga().refrescar`),
  sobre una sola conexión para toda la app que vuelve a conectar sola.
- **Avisos a una persona**: un consumidor del worker manda `AvisoEnVivo::para(id_usuario, tipo,
  mensaje)` con `AvisosEnVivoPostgres`, y la web se lo enseña unos segundos (`Avisos`).
- **`puerto generar notificaciones`** (proyectos con auth y eventos): la bandeja de cada usuario,
  del runtime — `GET /api/notificaciones` (paginada, con `nueva`), `GET …/nuevas`, `POST …/vistas`
  (una marca de agua que nunca retrocede), `DELETE …/{id}` y `DELETE /api/notificaciones` — con su
  migración (`notificaciones`, `bandejas`). Con web, la campana de la cabecera con las nuevas
  («99+») y la página `/notificaciones`. Un consumidor notifica con `NotificacionesPostgres`, y la
  notificación también llega en vivo.
- En el runtime: `puerto_nucleo::en_vivo` (`AvisoEnVivo`, `AvisosEnVivo` y su doble) y
  `puerto_nucleo::notificaciones` (`Notificaciones` y su doble); `puerto_sqlx::en_vivo` (`escuchar`,
  `AvisosEnVivoPostgres`), `puerto_sqlx::notificaciones::NotificacionesPostgres` y
  `MIGRACION_NOTIFICACIONES`; `puerto_web::en_vivo` (`canal`, `ApiEnVivo`, `ApiEnVivoConSesion`) y
  `puerto_web::notificaciones::ApiNotificaciones`.

- **`puerto generar tarea-programada <nombre> --cron "<expr>" [--zona <IANA>] [--usa <caso>,…]`**
  (proyectos `--db`): el bloque `[[tarea_programada]]` (`nombre`, `cron`, `zona`), su fichero en
  `presentacion/worker/src/tareas_programadas/` (del usuario, con `--usa` como un consumidor) y su
  línea en `generado/registro.rs`. El cron son 5 campos, en UTC salvo `--zona`. Cada disparo se
  reclama en la tabla `ejecuciones_programadas` y lo ejecuta una sola réplica; un disparo perdido con
  el worker parado no se recupera y uno que falla no se reintenta. `task programadas:ejecuciones`
  lista las últimas; `validar` comprueba el cron, la zona y el fichero, y `listar` las muestra.
- **El worker sin eventos**: en un proyecto `--db` sin `--eventos`, la primera tarea programada
  escribe `presentacion/worker` sin relay ni consumidores.
- **`limpiar_registros`**, la tarea con la que nace cada worker (cada noche a las 03:00 UTC):
  `puerto_sqlx::limpiar_registros` borra las sesiones y los tokens caducados y, de más de 30 días,
  las ejecuciones programadas, los eventos procesados, los correos enviados y el outbox ya
  entregado. Es del usuario: se le cambia la hora o la retención, o se quita.
- En el runtime: `puerto_nucleo::programadas` (`TareaProgramada`, `EjecucionesProgramadas` y su
  doble `EjecucionesProgramadasEnMemoria`), `puerto_eventos::Programacion` (croner y chrono-tz) y
  `Bucles::tarea_programada`, `puerto_sqlx::programadas::EjecucionesProgramadasPostgres` y
  `MIGRACION_EJECUCIONES_PROGRAMADAS`.

- **`foto:fichero` y `anexos:vec:fichero`** en `scaffold`, `dominio` y `campo` (solo en una entidad
  CRUD): la entidad lleva el `Fichero` (`id`, `nombre`, `tipo_contenido`, `tamano`) fuera de sus
  props, con `cambiar_<campo>` / `anadir_<campo>` / `quitar_<campo>`; tres casos de uso por campo
  (`subir_`, `descargar_`, `quitar_<campo>_<entidad>`) con los permisos de actualizar y de obtener;
  sus rutas en `rest/src/ficheros.rs` (`PUT`/`POST` con el fichero tal cual en el cuerpo, `GET`,
  `DELETE`); una columna `JSONB` con `--db`; y en la web, `ContenedorFicheros<Entidad>` en el
  detalle, sobre `CampoFichero` y `CampoFicheros`. Un fichero de más de `FICHEROS_TAMANO_MAXIMO`
  (10 MiB por defecto) es un `413`; al descargar, solo las imágenes y los PDF se ven en el
  navegador, lo demás se descarga con `nosniff`.
- **El crate `puerto-ficheros`**: el almacén de ficheros sobre `object_store`, elegido por
  `FICHEROS_URL` (`file://./ficheros`, `memory://` o, con la feature `s3`, `s3://<bucket>` con las
  `AWS_*`, también R2 o MinIO). `puerto-nucleo` gana el puerto `AlmacenFicheros` y su doble en
  memoria; `puerto-web`, `puerto_web::ficheros` (`DtoFichero`, `Descarga`, `leer_subida`).
- `make test/ficheros`: el adaptador S3 contra un S3Mock desechable.
- **El ciclo de la cuenta local** (`puerto nuevo --auth local`, Fase 39): seis casos de uso en
  `contextos/usuario/aplicacion/` con sus rutas en `ApiAuth` — `POST /auth/restablecimiento` envía
  el enlace para elegir una contraseña nueva (204 haya cuenta o no) y `/confirmar` la guarda;
  `PUT /auth/contrasena` la cambia sabiendo la actual y responde una sesión nueva;
  `POST /auth/verificacion` reenvía el enlace para verificar el email (el registro ya lo envía) y
  `/confirmar` lo marca; `PUT /auth/perfil` cambia el nombre. Cambiar o restablecer la contraseña
  cierra todas las sesiones. Los dos correos son `[[correo]]` normales (`restablecer_contrasena`,
  `verificar_email`) que salen del caso de uso, con enlaces a `APP_URL`. La verificación solo se
  marca: `actor.email_verificado` y `GET /me` (`emailVerificado`) lo dicen.
- En la web local: `/contrasena/olvidada` (desde `/login`), `/contrasena/nueva?token=`,
  `/verificar?token=` y, bajo `/perfil`, `AjustesCuenta`: el aviso «Verifica tu email» con
  «Reenviar», el nombre y «Cambiar contraseña».
- En el runtime: `puerto_nucleo::auth::AlmacenTokens` (`emitir`, `canjear`; `USO_RESTABLECER`,
  `USO_VERIFICAR`) y `puerto_sqlx::auth::TokensPostgres`, tokens de un solo uso de los que la base
  de datos solo guarda el SHA-256; `Principal.email_verificado` (`None` en OIDC).

### Breaking

- `AlmacenSesiones` gana `revocar_todas` y `AlmacenCredenciales`, `marcar_email_verificado`: un
  adaptador propio tiene que implementarlos.
- `SesionesPostgres::autenticar` lee `credenciales.email_verificado_en`: un proyecto `--auth local`
  necesita la migración de abajo antes de subir `puerto-sqlx`, o cada petición autenticada responde
  503.

### Migration Guide

Un proyecto `--auth local` de la 0.33 (uno OIDC o sin auth solo sube los crates del runtime):

1. **Antes de subir los crates del runtime**, una migración (`puerto generar migracion ciclo_cuenta`)
   con:

   ```sql
   ALTER TABLE credenciales ADD COLUMN email_verificado_en TIMESTAMPTZ;

   CREATE TABLE tokens (
       hash_token BYTEA       PRIMARY KEY,
       id_usuario UUID        NOT NULL REFERENCES usuarios (id) ON DELETE CASCADE,
       uso        TEXT        NOT NULL,
       creado_en  TIMESTAMPTZ NOT NULL DEFAULT now(),
       expira_en  TIMESTAMPTZ NOT NULL
   );

   CREATE INDEX tokens_id_usuario_uso_idx ON tokens (id_usuario, uso);
   ```

   Las cuentas que ya existen quedan sin verificar.
2. Sube los crates del runtime. Sin más, el proyecto sigue igual: `puerto generar bootstrap` solo
   cablea el ciclo de la cuenta si existe `contextos/usuario/aplicacion/src/solicitar_restablecimiento.rs`.
3. **Opcional, el ciclo de la cuenta.** Antes, haz commit de lo que tengas. `puerto generar
   ciclo-cuenta` lista los ficheros tuyos que reescribiría (`registrar_usuario.rs`, el modelo y los
   errores de `Usuario`, `rest/src/auth/` y `me/`, `web/src/auth/`, `main.tsx`…) y, con
   `--forzar`, escribe el ciclo: los seis casos de uso, los dos correos, `APP_URL`, las
   dependencias de `api` y, con web, las páginas del ciclo y `AjustesCuenta` (la migración del paso
   1 ya la tienes: no la repite). Después, recupera de `git diff` lo que habías cambiado a mano en
   esos ficheros, y `task web:sync`.

Un proyecto `--eventos` de la 0.33 sigue compilando igual. **Opcional, `limpiar_registros`**: tras
subir los crates del runtime, `puerto generar tarea-programada limpiar_registros --cron "0 3 * * *"`
escribe la tarea que poda las tablas de Puerto, su migración y `task programadas:ejecuciones`. Lo
mismo en un proyecto `--db` sin eventos: su primera tarea programada escribe el worker con ella.

Un proyecto `--eventos` de antes, para tener en vivo (sin esto sigue compilando igual):

1. Sube los crates del runtime y ejecuta `puerto generar bootstrap`: cablea `/en-vivo` y, con web,
   escribe los ficheros que faltan (`api/en-vivo.ts`, `compartido/en-vivo.ts`,
   `compartido/ui/avisos.tsx`). Después, `task web:sync`.
2. Para que tus pantallas se recarguen solas, añade `refrescar` a `web/src/compartido/use-carga.ts`
   (cópialo de un proyecto nuevo) y en cada contenedor `useEnVivo("<entidad>",
   <carga>.refrescar)`, con el `id` en un detalle.
3. Para `puerto generar notificaciones` con un marco de antes: dale a `Marco`
   (`web/src/compartido/ui/marco.tsx`) la prop `acciones?: ReactNode` y píntala antes de
   `<MenuUsuario />`.

## [0.33.0] - 2026-11-30

La CLI acompaña (PLAN Fase 37): un error de lo que se escribe se explica como los de rustc, un
generador se puede simular antes y deshacer después, y subir de versión lo hace el agente con lo
que le prepara `puerto actualizar`. Puerto sigue sin hacer commits.

### Added

- **`puerto deshacer [--forzar]`** (Fase 37.6, ADR-0032): revierte el último `puerto generar …`
  sin pisar lo que cambiaste después; otra vez, el anterior. Cada `generar` que cambia algo deja en
  `.puerto/historial/<nnnn>/` su `operacion.toml` y el antes y el después de lo que tocó, y
  deshacer es una fusión a tres bandas, la de `generar campo`. Si algo no se puede fusionar (un
  fichero que creó y cambiaste, una fusión que choca) no toca nada y dice qué y por qué;
  `--forzar` deshace el resto y deja las marcas de conflicto. `.puerto/` es local: trae su propio
  `.gitignore`. Deshacer una migración avisa de que la base de datos no se toca.
- **`puerto generar --simular <subcomando> …`** (Fase 37.5): el mismo comando sobre una copia del
  proyecto, y lo que cambiaría (`+ nuevo`, `~ cambiado (+3 −1)`, `- borrado`), sin escribir nada.
- **`puerto actualizar`** (Fase 37.7, ADR-0033): no toca código. Dice de qué minor es el proyecto
  y cuál es la de la CLI, los pasos y, de la más antigua a la más nueva, el `Breaking` y la
  `Migration Guide` de cada versión que cruza, del CHANGELOG que lleva dentro la CLI.
- Los proyectos nuevos traen la skill `.claude/skills/actualizar-puerto/SKILL.md`, que le dice al
  agente cómo subir el proyecto de versión, y su `AGENTS.md` la nombra junto a `puerto deshacer`,
  `puerto generar --simular` y `puerto validar --json`.
- **`puerto validar --json`** (Fase 37.4): el informe (`valido`, `entidades`, `errores`, `avisos`)
  en stdout, para un agente.
- **La TUI ejecuta el Taskfile** (Fase 37.8): la pestaña `4 Tareas` lista las tareas de
  `task --list --json`; `Intro` ejecuta la elegida y `/` abre una línea para escribir una con sus
  argumentos (`test:dominio -- --nocapture`; `Tab` completa). Ctrl+C para la tarea, no la TUI.

### Changed

- **Los errores, como los de rustc** (Fase 37.3): qué falla, dónde (el argumento, con `^^^` bajo
  la parte mala), una `ayuda:` con el arreglo y una `nota:` con lo que vale, en la sintaxis de la
  CLI (`precio:opt:i46` es `i46`, nunca `Option<i46>`). Sugiere lo parecido: un tipo (`i64`), un
  modificador (`opt`), un objeto valor compartido declarado, una entidad (`Salud` → `Saludo`; todo
  comando que nombra una que existe lo comprueba antes de empezar) y el nombre bien escrito
  (`Precio` → `precio`, `linea_pedido` → `LineaPedido`, `PublicarProducto` → `publicar_producto`).
  Empiezan por `error:`, como los de clap, con colores solo en una terminal y sin `NO_COLOR`.
- `puerto validar` dice cada error una vez (antes los imprimía y los devolvía), cada aviso como
  `aviso:`, y termina con cuántos errores hay.
- `puerto generar --help` lista los generadores por el orden en que se usan (los de una entidad,
  las capas sueltas, el mantenimiento) y termina con ejemplos; `scaffold`, `dominio` y `campo`
  traen la tabla de la sintaxis de los campos.
- La TUI: el Manual pasa a la tecla `5`.

### Migration Guide

Un proyecto de la 0.32:

1. Sube los crates del runtime a la 0.33 en el `[workspace.dependencies]` del `Cargo.toml` raíz.
   El código generado no cambia.
2. **Opcional, la skill de las próximas subidas.** Genera un proyecto de usar y tirar
   (`puerto nuevo --nombre x --sin-db --sin-web --sin-portada --destino /tmp`) y copia su
   `.claude/skills/actualizar-puerto/SKILL.md` al proyecto. En su `AGENTS.md` raíz, añade la
   sección «Actualizar Puerto» (antes de «Entorno») y, en la tabla de comandos, las filas de
   `puerto validar --json`, `puerto generar --simular`, `puerto deshacer` y `puerto actualizar`.

## [0.32.0] - 2026-11-28

Lo que encontró Taller, un taller de bicicletas hecho con la 0.31 de crates.io (PLAN Fase 36): con
propietario, la lista ya no enseña las filas de todos; un consumidor que escribe lo hace una vez
por evento; y los tests generados aguantan que escribas la regla de una transición o le des una
dependencia más a un caso de uso.

### Added

- **`puerto_eventos::procesar_una_vez`** (Fase 36.5): hace el trabajo de un evento una sola vez
  por consumidor. Lo salta si ya se hizo, reintenta si no puede leer el registro y lo marca tras un
  `Ack`; el mismo compromiso que `puerto_correo::enviar_una_vez` (solo se repetiría si el worker
  cae entre la escritura y su marca). Su puerto es `puerto_nucleo::eventos::EventosProcesados`, con
  el doble `EventosProcesadosEnMemoria` tras `pruebas`, y su adaptador
  `puerto_sqlx::eventos::EventosProcesadosPostgres`, sobre la tabla `eventos_procesados`
  (`MIGRACION_EVENTOS_PROCESADOS`).
- `generar consumidor --usa …` lo deja cableado: el campo `procesados`, cada evento dentro de
  `procesar_una_vez`, un test de que un evento ya procesado no llama a sus casos de uso y, la
  primera vez, la migración de `eventos_procesados`.

### Changed

- **Con `--propietario`, `listar_<plural>` comprueba al propietario como `obtener`** (Fase 36.2):
  da a cada uno sus filas, y todas solo a quien tiene los roles de `--rol listar_<plural>=…`, que
  comprueba el caso de uso y no la ruta; con `--solo-rol listar_<plural>`, la lista es solo de su
  rol. La web ofrece esa lista a todos en el menú y en el panel (cada uno ve las suyas), salvo con
  `--solo-rol`. `generar consumidor --usa listar_<plural>` de una entidad con propietario se niega:
  el worker no es dueño de ninguna fila y la lista le llegaría vacía.
- **Los tests de una transición parten de `Madre<Entidad>::para_<verbo>()`** (Fase 36.3), en el
  propio `dominio/src/<verbo>.rs`: si la regla rechaza lo de `aleatorio()`, se cambia solo esa
  función y pasan los del dominio, el caso de uso y el propietario. El test del caso de uso enseña
  el código del error (`Ok(id)` contra `map_err(|e| e.to_string())`), no `left: None`. El aviso de
  `generar transicion` nombra los dos ficheros.
- **Los tests de cada caso de uso construyen su `Impl` en `fn caso_de_uso(…)`** (Fase 36.4): una
  dependencia más es una línea ahí, otra en el `Impl` y otra en `casos.rs`, y `generar campo` lo
  sigue fusionando.
- Las tareas `web:test`, `web:lint`, `web:dev` y `web:sync` (y con ellas `task test` y
  `task lint`) dependen de `web:install`, que solo instala si falta `web/node_modules` o cambió
  `package.json`/`bun.lock` (`--force`, siempre). `.task/` va al `.gitignore`.
- «Esquema ya escrito; ejecuta: task sqlx:migrate && task sqlx:prepare» sale una vez por comando,
  y en `puerto nuevo`, en los siguientes pasos; `scaffold` dice «✓ Hecho» después de su migración.

### Fixed

- `generar campo` en un proyecto tras `devenv shell` fallaba con «the source path is neither a
  regular file nor a symlink to a regular file»: la copia del proyecto ya no sigue los enlaces ni
  lleva `.devenv`/`.direnv`, y un error al copiar dice la ruta, en castellano (Fase 36.1).
- La TUI enseña un objeto valor compuesto con sus partes (`Direccion (calle, cp)`), no
  `Direccion Direccion`.

### Breaking

- En una entidad con propietario, `listar_<plural>` cambia de comportamiento: quien no tiene su rol
  recibe solo sus filas. Con `--rol listar_<plural>=…`, la ruta deja de llevar `#[requiere_rol]`
  (lo comprueba el caso de uso), así que `puerto validar` avisa en un proyecto de la 0.31 que lo
  tenga.
- Los tests generados de los casos de uso y de las transiciones cambian de forma (`caso_de_uso`,
  `para_<verbo>`); los de un proyecto de la 0.31 siguen compilando tal cual.

### Migration Guide

Un proyecto de la 0.31:

1. Sube los crates del runtime a la 0.32 en el `[workspace.dependencies]` del `Cargo.toml` raíz.
2. **Entidades con propietario.** Si `listar_<plural>.rs` sigue siendo lo que escribió Puerto,
   `puerto generar scaffold <Entidad> --forzar` lo reescribe. Si es tuyo, a mano: en `ejecutar`, el
   campo del propietario del `Filtro<Entidad>` pasa de `None` a `Some(params.actor.id_usuario)` o,
   con rol, a `propias.then_some(params.actor.id_usuario)` con
   `let propias = !params.actor.tiene_rol("<rol>");`; y quita el `#[requiere_rol]` de la ruta
   `listar` en `rutas.rs`. `puerto validar` dice qué falta.
3. **Un consumidor que escribe.** `puerto generar migracion eventos_procesados` con el SQL de
   `puerto_sqlx::MIGRACION_EVENTOS_PROCESADOS`; después, en el consumidor, el campo
   `procesados: Arc<dyn EventosProcesados>` (`Arc::new(EventosProcesadosPostgres::new(pool.clone()))`
   en `construir`) y su trabajo dentro de `procesar_una_vez(&*self.procesados, "<consumidor>",
   evento.id, async { … })`. En sus tests, `EventosProcesadosEnMemoria::new()` y
   `puerto-nucleo = { workspace = true, features = ["pruebas"] }` en las `[dev-dependencies]` del
   worker.
4. **El `Taskfile.yml`.** En `web:dev`, `web:test`, `web:lint` y `web:sync`, cambia las
   `preconditions` de `web/node_modules` por `deps: [web:install]`, y dale a `web:install`
   `sources: [web/package.json, web/bun.lock]` y `status: [test -d web/node_modules]`. Añade
   `.task/` al `.gitignore`.

## [0.31.0] - 2026-11-27

Las herramientas y las tareas de un proyecto generado, como ya se hace en otros proyectos
(PLAN Fase 34): devenv las instala y un `Taskfile.yml` sustituye al `Makefile`. Y `puerto`, a secas,
abre una TUI para ver los contextos y sus relaciones y lanzar los generadores (Fase 35).

### Added

- **`puerto` a secas abre una TUI** (Fase 35), en una terminal y dentro de un proyecto (fuera, la
  ayuda). *Contextos*: el detalle de cada entidad (sus campos, con `→` en una referencia, `⇉` en un
  conjunto y `↺` en una autorreferencia; sus casos de uso, público, con rol o interno; transiciones,
  eventos y quién los escucha). *Relaciones*: el mapa de contextos, cada uno en una capa sobre los
  que referencia. *Generar*: un formulario por comando, leído de la propia definición de la CLI,
  con todas sus opciones y lo que hace cada una (el mismo texto que `--help`), y el comando que va
  a ejecutar siempre a la vista; la TUI lanza la propia CLI, con sus preguntas, y vuelve con
  `puerto.toml` releído. *Manual*: la ayuda larga de cada comando de `puerto`.
- **devenv** (Fase 34.2, ADR-0031): `devenv.nix`, `devenv.yaml` y `.envrc` en cada proyecto.
  Instala la toolchain de `rust-toolchain.toml` (un solo sitio para la versión), Task,
  cargo-nextest, cargo-audit y, según el proyecto, bun, sqlx-cli y lo que pide librdkafka. Los
  servicios siguen en `docker-compose.yml`. `.gitignore` en la raíz con `.devenv*` y `.direnv/`.

### Changed

- **`Taskfile.yml` en vez del `Makefile`** (Fase 34.1, ADR-0031): las mismas tareas con `:` en
  vez de `/` (`task test:dominio`, `task web:sync`, `task sqlx:prepare`); `task` las lista. Las
  que piden un valor lo dicen si falta (`task generar:entidad NOMBRE=Producto`).
  `task --yes db:reiniciar` no pregunta (sustituye a `CONFIRM=DESTRUIR`) y
  `task auth:token -- user@<proyecto>.localhost` toma la cuenta tras `--`: un `EMAIL` de la shell
  ya no cuenta. Todo lo que decía `make …` en lo generado (los `AGENTS.md`, las pistas de
  arranque, los mensajes de la CLI, `scripts/sembrar.sh`) dice `task …`.
- `puerto nuevo` termina sugiriendo `devenv shell` antes de `task run`.
- Compilar la CLI pide Rust 1.88 (ratatui); los crates del runtime siguen en 1.85.

### Breaking

- Un proyecto nuevo no trae `Makefile` ni el target `setup`: sus tareas son las de `Taskfile.yml`
  (con Task) y sus herramientas, las de `devenv.nix`.
- Los generadores de la 0.31 añaden sus tareas a `Taskfile.yml`: en un proyecto de la 0.30, un
  primer correo, `--auth` o el worker ya no tocan su `Makefile`.

### Migration Guide

Un proyecto de la 0.30 sigue funcionando con su `Makefile`. Para pasarlo a Task y devenv:

1. Genera uno vacío con los mismos flags (`puerto nuevo --nombre <nombre> --db …` en otro
   directorio, con el primer correo si el tuyo tiene alguno) y copia a tu proyecto `Taskfile.yml`,
   `devenv.nix`, `devenv.yaml` y `.envrc`; añade `.devenv*` y `.direnv/` a tu `.gitignore`.
2. Pasa a `Taskfile.yml` los targets que añadiste tú al `Makefile`, y bórralo.
3. Cambia `make <grupo>/<tarea>` por `task <grupo>:<tarea>` en tus scripts y en tu CI
   (`scripts/sembrar.sh` llama a `task -s auth:conceder` y `task auth:token -- <email>`).

## [0.30.0] - 2026-11-26

Extender lo generado sin perderlo (PLAN Fase 33) y lo que encontró la Aforo de la 0.28 (Fase 28).
Cómo se construye cada caso de uso es tuyo, un campo nuevo se fusiona con lo que escribiste a mano,
y Puerto genera lo que Aforo seguía escribiendo: el caso de uso que solo alcanza un rol, el botón
de una transición que solo sale cuando se puede y el «Comprar» desde el concierto.

### Added

- **`puerto generar campo <Entidad> -- <campo:Tipo> …`** (Fase 33.3, ADR-0030): campos nuevos en
  una entidad que ya tiene código. La entidad se genera sin y con ellos en dos copias del proyecto
  y cada fichero que cambia se fusiona a tres bandas con el tuyo: lo que escribiste se queda, y una
  línea que choca deja marcas de conflicto (`<<<<<<<`) y el comando falla. Con `--db`, la migración
  `anadir_<campo>_a_<tabla>` (`ALTER TABLE`; las filas que ya existen reciben un valor por tipo,
  con un comentario arriba para cambiarlo). Rechaza un campo `!` y, con `--db`, una referencia
  obligatoria.
- **`presentacion/cableado/src/<contexto>/casos.rs`** (Fase 33.2, ADR-0029): una función por caso
  de uso, `pub fn <caso>(dependencias: &Dependencias) -> Arc<dyn <Caso>>`, que construye su `Impl`.
  Es tuyo: darle a un caso de uso una dependencia más es un campo en su `Impl`, su adaptador y una
  línea ahí. Se escribe una vez y solo gana al final la función de un caso de uso nuevo; nunca lo
  reescribe nada, tampoco `scaffold --forzar`.
- **`scaffold --solo-rol <caso>`** (Fase 28.2, `[[entidad]] solo_rol`; también `generar transicion
  … --rol <rol> --solo-rol`): en una entidad con propietario, un caso de uso que solo alcanza su
  rol. La ruta conserva su `#[requiere_rol]` y el propietario no pasa.
- **`scaffold --ejemplo <campo>=<valor>`** (Fase 28.3, `[[entidad.campos]] ejemplo`): el valor
  válido que usan los tests de un campo con objeto valor local, como el `ejemplo` de un compartido.
- **`scaffold --textos 'campo.Variante=texto'`** (Fase 28.4) y **`web/src/generado/textos.ts`**:
  `TEXTOS_<ENTIDAD>_<CAMPO>` de cada enum, que importan la lista, el detalle, el formulario y el
  escaparate. Cambiar un texto es `puerto.toml` y `puerto generar bootstrap`, sin `--forzar`.
- **`<Entidad>::puede_<verbo>()`** (Fase 28.5): la regla de una transición en su propio método, que
  el verbo llama primero. `Dto<Entidad>.puede_<verbo>` (`puede<Verbo>`) la expone y el botón no se
  pinta si es `false`.
- **`EnlaceCrear<Entidad>`** (Fase 28.6): «Crear <entidad>» desde el detalle de lo que referencia
  y desde cada tarjeta del escaparate, con la referencia ya elegida en el formulario
  (`contenedores/enlace-crear-<entidad>.tsx`; el texto es tuyo). Se oculta a quien tiene sesión y
  no tiene el rol de crear; sin sesión se ve, y crear pide entrar.

### Changed

- Las transiciones de una entidad con propietario lo comprueban como `obtener`, `actualizar` y
  `borrar`: el propietario o quien tiene sus roles (Fase 28.2).
- `Boton<Caso>` recibe la entidad (`{ <entidad>, alTerminar }`) en vez del id, y se oculta salvo
  `propio || puede(…)` en una entidad con propietario.
- Un rechazo se registra una vez, en el `#[tracing::instrument]` del caso de uso: las rutas ya no
  repiten su `warn!`, y los crates `rest_*` no dependen de `tracing` (Fase 28.1).
- La ayuda de `make run` y `make worker` nombra `SERVICE_PORT` y `WORKER_PORT` de `.env`; el
  `conceder` de `scripts/sembrar.sh` solo enseña la salida de `docker compose` si falla.
- `web-bloque` reemplaza sin `--forzar` un fichero que está tal cual lo escribe otra variante del
  mismo hueco (`portada/producto` sobre la bienvenida de un proyecto nuevo); uno cambiado a mano
  sigue pidiéndolo.
- La API falsa de la web conserva en un `PUT` lo que pone la API (los campos generados, el
  propietario, los `puede<Verbo>`).

### Fixed

- `generar aplicacion|repositorio|presentacion <Entidad>` pisaban una capa cambiada a mano sin
  `--forzar`; ahora preguntan o se niegan, como `scaffold`. `validar` ya no sugiere reescribir la
  capa entera por un fichero borrado (Fase 33.1).
- Un re-scaffold con `--rol` conserva los roles de las transiciones de la entidad.
- El test web «debería guardar la edición» espera a que cada `<select>` de una referencia
  obligatoria tenga su opción antes de pulsar «Guardar»: sin ella el formulario no se envía, y en un
  runner lento el test fallaba.

### Breaking

- `cableado/src/lib.rs` llama a `casos::<caso>(&dependencias)`: un proyecto de la 0.29 o anterior
  no tiene `casos.rs`. `puerto generar bootstrap` los escribe (Fase 33.2).
- Con transiciones, `Dto<Entidad>` escrito por la 0.30 (`scaffold --forzar`, `generar
  presentacion`) llama a `<Entidad>::puede_<verbo>()`, que una transición de la 0.29 no tiene.
- `Boton<Caso>` cambia de props: un botón escrito por la 0.29 recibe `id`, y el detalle que escribe
  la 0.30 le pasa la entidad.
- `rest_<c>` ya no lleva `tracing`: una ruta propia que lo use necesita volver a declararlo.

### Migration Guide

Un proyecto de la 0.29, antes de regenerar nada con la 0.30:

1. `puerto generar bootstrap`: escribe `presentacion/cableado/src/<contexto>/casos.rs` con lo que
   construía el cableado.
2. Por cada transición (`[[entidad]] transiciones`), en `contextos/<c>/dominio/src/<verbo>.rs`:
   mueve la regla a `pub fn puede_<verbo>(&self) -> Result<(), Error<Entidad>>` (devuelve `Ok(())`
   si no la tienes) y llama a `self.puede_<verbo>()?;` al principio de `<verbo>`. Después, en
   `rest/src/dto.rs`, añade `pub puede_<verbo>: bool` a `Dto<Entidad>` y
   `puede_<verbo>: entidad.puede_<verbo>().is_ok(),` a su `from_dominio` (o `puerto generar
   presentacion <Entidad> --forzar`, que los escribe), y `make web/sync`.
3. Con pantallas y transiciones: `puerto generar web <Entidad> --forzar` reescribe los botones, el
   detalle y la madre de la web con la nueva forma (pisa lo que hayas cambiado en ese slice).
4. Si una ruta propia de `rest_<c>` usa `tracing`, añade `tracing = { workspace = true }` a su
   `Cargo.toml`.

## [0.29.0] - 2026-11-25

Lo que faltaba en el modelo de datos (PLAN Fases 29–32): una entidad apunta a otra fila suya, a un
usuario o a un conjunto de filas, y un campo puede ser un objeto valor con varios campos.

### Added

- **Autorreferencias** (Fase 29): `padre_id:ref:opt:Categoria`, siempre opcional. La clave foránea
  va a su propia tabla, ningún crate depende de sí mismo, y el `<select>` del formulario quita la
  fila que se edita.
- **Referencias al usuario** (Fase 30, proyectos con auth): `responsable_id:ref:Usuario` apunta a
  la fila `Usuario` (con OIDC existe tras su primer login; si no, la clave foránea da el 422).
  `puerto nuevo --auth` escribe `listar_usuarios` y `GET /usuarios` (cualquiera con sesión; el
  proyecto lo cierra con un `#[requiere_rol]`), y la web nombra a cada usuario por su email, sin
  enlace.
- **Objetos valor compuestos** (Fase 31): `puerto generar objeto-valor Direccion -- calle:String
  ciudad:String cp:opt:String` declara un compartido con campos (`[[objeto_valor.campos]]`), que un
  campo usa con `direccion:Direccion`. `Direccion::new` recorta y rechaza vacío cada `String`
  obligatorio (`<entidad>.validacion.direccion_calle_vacio`, 422); una columna por campo
  (`direccion_calle`), `Dto<Vo><Entidad>` anidado en la API y en el snapshot de los eventos, y en
  la web un `<fieldset>` con un input por campo. `compartido/formularios.ts` gana `unirCampos`.
- **Muchos a muchos** (Fase 32): `etiquetas:vec:ref:Etiqueta` guarda un conjunto de ids en la
  tabla intermedia `pedidos_etiquetas (pedido_id, etiqueta_id)`, con las dos claves foráneas
  (`origen_id`/`destino_id` en una autorreferencia; también `vec:ref:Usuario`). Se lee con un
  `ARRAY(…)` y se reescribe en la transacción de la fila; un id repetido y más de
  `LIMITE_PAGINA_MAXIMO` son 422 (`<campo>_repetido`, `<campo>_demasiados`); `?etiquetas=<uuid>`
  filtra la lista; la web lo edita con una casilla por opción.

### Changed

- Un proyecto con auth gana `listar_usuarios` (`aplicacion_usuario`, un crate nuevo en los proyectos
  OIDC) y `ApiUsuario` (`GET /usuarios`), que `bootstrap.rs` monta.
- El `guardar` de los repositorios y las unidades de trabajo Postgres traduce los errores del driver
  con un solo cierre, `rechazado`, en todas sus sentencias.
- Un `listar` con cinco referencias o más lleva `#[allow(clippy::too_many_arguments)]`: un
  parámetro de consulta por filtro.

### Breaking

- `bootstrap.rs` monta `ApiUsuario` sobre `aplicacion_usuario::listar_usuarios`: un proyecto con
  auth generado con la 0.28 o antes no los tiene, porque `puerto nuevo --auth` escribe el contexto
  `usuario` una vez, así que deja de compilar en cuanto un `scaffold` o `generar bootstrap` de la
  0.29 regenera el bootstrap.

### Migration Guide

Un proyecto con auth de la 0.28 o anterior, antes de regenerar nada con la 0.29: genera uno nuevo
con las mismas opciones (`puerto nuevo --nombre tmp --db --auth <oidc|local>`) y copia de él a tu
proyecto lo que añadió la Fase 30, sin pisar lo que hayas cambiado en `contextos/usuario/`:

- `contextos/usuario/aplicacion/src/listar_usuarios.rs` y su `pub mod` (con OIDC, el crate
  `contextos/usuario/aplicacion/` entero, y `aplicacion_usuario` en el `[workspace.dependencies]`
  raíz y en el `Cargo.toml` de `presentacion/api`, también en `[dev-dependencies]` con
  `features = ["pruebas"]`);
- `contextos/usuario/rest/src/{dto,rutas}.rs` y sus `pub mod`;
- `buscar_todos` en `contextos/usuario/dominio/src/repositorio.rs` (el puerto y su doble) y en
  `contextos/usuario/infraestructura/src/repositorio.rs`;
- con `--db`, `contextos/usuario/infraestructura/src/pruebas/siembra.rs`, su módulo y la feature
  `pruebas` de `infra_usuario`.

Después, `puerto generar bootstrap`.

## [0.28.0] - 2026-11-20

Lo que encontró Aforo (una venta de entradas para salas pequeñas, hecha con la 0.27 para
enseñar todo Puerto) entra en Puerto (PLAN Fase 27): el grupo A arregla lo que ya se generaba y el B
genera lo que Aforo escribió a mano. Aforo, rehecha desde cero con esta versión, ya no escribe a mano
ni casos de uso de cambio de estado, ni rutas, ni botones, ni la cartelera pública, ni la fontanería
de sus consumidores.

### Added

- **`puerto generar transicion <Entidad> <verbo> [--evento <tipo>] [--rol <rol>]`**: un cambio de
  estado de punta a punta en una entidad CRUD. El método `dominio/src/<verbo>.rs` (la regla es
  tuya, con el código `<entidad>.validacion.no_se_puede_<verbo>`), el caso de uso `<verbo>_<entidad>`
  con sus tests, `POST /<plural>/:id/<verbo>` en su propio `rest/src/<verbo>_<entidad>.rs` (con su
  `Api<Caso>`, que `bootstrap.rs` monta) y el botón con su diálogo en el detalle web.
  `[[entidad]] transiciones`.
- **`--interno`** en `generar caso-de-uso` y `generar transicion`: un caso de uso sin ruta, sin
  `actor` y sin botón, que llama el worker. `[[entidad]] internos`.
- **Lo que necesita un consumidor**: `generar consumidor … --usa <caso_de_uso>,…` le da un campo
  por caso de uso, sacado de `cableado`, con sus dependencias en el `Cargo.toml` del worker y un
  doble en sus tests; `Principal::sistema(nombre)` (el `actor` del worker) y
  `puerto_nucleo::todas_las_paginas` (una lista entera) en `puerto-nucleo`; y
  `consumidores/comun.rs`, para lo que comparten.
- **`generar objeto-valor … --ejemplo <valor>`** (`[[objeto_valor]] ejemplo`): el valor válido que
  usan los tests de sus campos (madres, cuerpos de las rutas, siembra, la madre de la web).
- **Objetos valor con regla**: `email:Email:email` (`usuario@dominio.tld`) y `precio:Precio:dinero`
  (un `i64` de céntimos, nunca negativo), también compartidos (`generar objeto-valor Email email`),
  con sus tests. En la web, `<input type="email">` y el dinero en euros con coma, mostrado con
  `euros()`.
- **Campos que pone el servidor**: `scaffold --por-defecto estado=Pendiente` (fuera de la petición
  de crear) y `--generado codigo` (un `String` único que inventa `<Entidad>::generar_<campo>()`,
  en `dominio/src/generados.rs`; fuera de las dos peticiones).
- **El propietario de una fila**: `scaffold --propietario comprador_id` (proyectos con auth).
  `crear` lo pone con quien llama; `obtener`, `actualizar` y `borrar` dejan pasar al propietario o
  a quien tiene los roles de la ruta, que comprueba el caso de uso; `GET /mis_<plural>`
  (`listar_mis_<plural>`) y «Mis <plural>» en la web.
- **El escaparate de una lista pública**: `generar web-bloque escaparate/tarjetas <Entidad>` pone en
  la portada de producto los primeros elementos de una lista pública, en tarjetas.
- **Datos de ejemplo**: `puerto nuevo` escribe `scripts/sembrar.sh` (con `peticion`, `crear` y,
  según el auth, `sesion` y `conceder`), y `make sembrar` lo ejecuta con el `.env` cargado.
- `[[entidad.campos]] etiqueta` (lo que dicen las pantallas de un campo) y `textos` (lo que se lee
  de cada variante de un enum).
- `/<plural>/nuevo?<referencia>=<id>` abre el formulario con esa referencia elegida.
- `CONFIRM=DESTRUIR make db/reiniciar` no pregunta.

### Changed

- Las etiquetas de los campos llevan sus tildes (`direccion` → Dirección), y los enums se leen
  como texto en las pantallas (`EnRevision` → En revisión); un enum obligatorio empieza en su
  primera variante.
- Las fechas de la web se muestran en castellano, sea cual sea el idioma del navegador, y las
  listas nombran cada referencia por su etiqueta, no por su id.
- La web respeta los roles de las rutas: el menú y el panel quitan una lista que quien la usa no
  puede ver, y tras crear sin poder ver el detalle se vuelve a la lista o al panel.
- Un duplicado nombra en el formulario el campo único o el grupo que choca.
- Los puertos de Postgres y de Mailpit están en `.env` (`DB_HOST_PORT`, `SMTP_HOST_PORT`,
  `MAILPIT_UI_PORT`), el proxy de Vite sigue a `SERVICE_PORT`, y `puerto nuevo` y el primer
  `generar correo` avisan de los puertos ocupados.
- La API falsa de los tests web entiende las acciones (`POST <ruta>/{id}/<accion>`), y conserva al
  actualizar lo que la API no deja cambiar.

### Fixed

- La siembra de un campo único en los tests de Postgres sale de la madre, así que cumple las reglas
  de su objeto valor.
- Los tests del formulario web sacan sus textos de `mensajes.ts`.
- Un duplicado o una referencia inexistente al guardar se registran como `warn`, no como `error`:
  son un `409` o un `422`, no un fallo del servidor.

Un proyecto de 0.27 sube con los crates del runtime a `0.28` en su `Cargo.toml` raíz; lo nuevo
llega con los scaffolds y los comandos nuevos, y ningún fichero suyo cambia.

## [0.27.0] - 2026-11-19

Un escaparate de bloques para el frontend generado: otras pantallas de la app, una portada pública
con sus secciones y seis temas, cada uno instalado por la CLI sin tocar nada más (PLAN Fase 26,
ADR-0028). Se ven en https://puerto-rs.vercel.app/bloques/. El backend no cambia.

### Added

- **`puerto generar web-bloque`**: sin argumento, el catálogo; con `<hueco>/<variante> --forzar`,
  instala un bloque: el fichero de su hueco y nada más, porque cada variante conserva el
  componente, las props y los textos que buscan los tests de su hueco. Sin `--forzar` no pisa un
  fichero con otro contenido. Huecos y variantes: `acceso/{dividido,centrado}` y
  `perfil/{tarjeta,banda}` (con auth), `marco/{lateral,superior}`, `panel/{tarjetas,resumen}` y
  `tema/{puerto,bosque,ciruela,coral,pizarra,miel}`; la primera de cada hueco es la de siempre.
- **La portada pública**: `puerto nuevo` pregunta, con web, si es un SaaS con portada pública
  (`--portada`, `--sin-portada`; `--ruta-app <ruta>` la implica). La portada va en `/`
  (`paginas/portada.tsx`, una bienvenida con su test) y la app debajo de `ruta_app` (`/panel` por
  defecto), montada con el `nest` de wouter: las pantallas no cambian. `[proyecto] portada` y
  `ruta_app` en `puerto.toml`; `puerto validar` los comprueba.
- **Las secciones de la portada**: `portada/producto` cambia la bienvenida por una web de producto,
  con una sección por fichero en `web/src/portada/` (cabecera, características, precios, preguntas
  frecuentes, llamada a la acción y pie), y `cabecera/dividida` es otra cabecera.
- **El escaparate**, en la web (`/bloques/`): cada bloque pintado en claro y en oscuro, en escritorio
  y en móvil, con su comando, el código de sus ficheros y un texto para un agente. Lo construye
  `make site/data` instalando cada bloque con la CLI.

### Changed

- `generado/rutas.tsx` exporta `rutaApp` (`"/"` sin portada), y el login de `--auth local` vuelve a
  ella cuando no hay `?siguiente=`. Sin portada, va a `/` como antes.
- `puerto nuevo` escribe el `main.tsx` de auth con la misma plantilla que el de la portada: sin
  portada, sale igual que en 0.26.

Para añadir la portada a un proyecto de 0.26: pon `portada = true` y `ruta_app = "/panel"` en
`[proyecto]`, ejecuta `puerto generar web-bloque portada/bienvenida` y `puerto generar bootstrap`,
y copia `web/src/main.tsx` y `web/src/paginas/portada.test.tsx` de un proyecto nuevo creado con las
mismas opciones y `--portada`.

## [0.26.0] - 2026-11-18

Un proyecto nuevo con `web/` se ve como un producto: su marca en un solo sitio, un marco lateral,
un panel con el total de cada lista y, con auth, una página de acceso y un perfil (PLAN Fase 25,
ADR-0027). El backend no cambia.

### Added

- **La marca del proyecto**: `web/src/marca/marca.ts` (nombre, eslogan, logo),
  `web/src/marca/tema.css` (los colores y los radios de la marca sobre los temas claro y oscuro de
  daisyUI; la app sigue el modo del sistema) y `web/public/logo.svg`, que también es el icono de la
  pestaña. Los escribe `puerto nuevo` una vez; ningún generador los vuelve a tocar.
- **El panel** (`paginas/panel.tsx`, en `/`): una tarjeta por entidad con el total de su lista, que
  sale del `total` de una página de un elemento (`contarTotal`, `PAGINA_DE_UNO` en `api/http.ts`).
  Con auth, va en `<RequiereAuth>` cuando alguna de las listas que cuenta está protegida.
- **Con auth**: `MarcoAcceso` (`compartido/ui/marco-acceso.tsx`) para `/login` y `/registro` (o
  `/auth/callback`), con la marca a un lado y el formulario en una tarjeta; `Avatar` con las
  iniciales (`compartido/ui/avatar.tsx`); el menú de usuario es un desplegable que lleva a
  `/perfil` (`paginas/perfil.tsx`), de solo lectura sobre `GET /me`: nombre, email y roles.

### Changed

- **El marco es un lateral** (`drawer` de daisyUI): la marca, «Panel» y una entrada por entidad,
  la actual marcada; en el móvil se abre desde un botón. Con auth, la barra de arriba lleva el menú
  de usuario.
- Cada entrada de `entradasMenu` (`generado/rutas.tsx`) lleva su `total`.

### Breaking

- `paginas/inicio.tsx` (`PaginaInicio`) pasa a `paginas/panel.tsx` (`PaginaPanel`); `Marco` ya no
  recibe `titulo` (lo da la marca) y `EntradaMenu` exige `total`. Con auth, `generado/rutas.tsx` ya
  no tiene `/login`, `/registro` ni `/auth/callback`: las monta `main.tsx`. Las rutas del backend,
  los crates, `puerto.toml` y la API de los crates del runtime no cambian.

### Migration Guide

Un proyecto con `web/` generado con 0.25 regenera `generado/rutas.tsx` en el siguiente scaffold o
`puerto generar bootstrap`, y ese fichero ya espera los de 0.26. Antes de regenerar, copia de un
proyecto nuevo (`puerto nuevo` con las mismas opciones):

1. `web/src/marca/`, `web/public/logo.svg` y `web/src/index.css`; añade el
   `<link rel="icon" …>` de `index.html`.
2. `web/src/compartido/ui/marco.tsx`, `web/src/paginas/panel.tsx` (+ su test) y `web/src/api/http.ts`
   (o solo `PAGINA_DE_UNO` y `contarTotal`); borra `web/src/paginas/inicio.tsx` y su test.
3. Con auth: `web/src/main.tsx` (monta las páginas de acceso), `compartido/ui/marco-acceso.tsx`,
   `compartido/ui/avatar.tsx` (+ test), `compartido/ui/menu-usuario.tsx` (+ test) y
   `paginas/perfil.tsx` (+ test).
4. `puerto generar bootstrap` y `make web/lint web/test`.

## [0.25.0] - 2026-11-18

Los casos de uso de escritura se quedan en el negocio: la entidad emite sus eventos, la factoría de
unidades de trabajo los guarda en una llamada y `#[tracing::instrument]` hace los logs (PLAN Fase 24,
ADR-0026). Sin bus de comandos ni middleware.

### Changed

- **Los logs de los casos de uso, con `#[tracing::instrument]`**: todo `ejecutar` generado lleva
  `#[tracing::instrument(name = "<caso>", skip_all, err(level = "warn"))]` (con
  `fields(id = %params.id)` si hay id) en lugar de las líneas `inicio` / `fin` / `rechazado` /
  `fallo del repositorio`, los cierres `fallido` y los `inspect_err`. El span da nombre a los logs
  del adaptador (que ya registra cada fallo con la causa del driver) y `err` registra una vez el
  código del error; `skip_all` no registra la petición (el demo `obtener_saludo` registraba el
  nombre). También el esqueleto de `generar caso-de-uso` y los casos de uso de `--auth local`.
- **`UnitOfWorkFactory<Entidad>::guardar(&entidad, evento)`** (proyectos con eventos): un método por
  defecto que hace `begin`, `guardar`, `registrar` y `commit`. Los `crear` / `actualizar` /
  `borrar` generados escriben con él; `begin` / `commit` siguen para escribir más de una vez.
- **La entidad emite sus eventos** (proyectos con eventos): `Producto::crear(props)` devuelve
  `(Producto, EventoProducto)` (`new` + `Creado`; `new` sigue para la madre y los tests),
  `actualizar` devuelve su `Actualizado` y el nuevo `borrar` su `Borrado`, con tests en `modelo.rs`.
  `EventoProducto` es `#[must_use]`: un evento que nadie guarda es un aviso, y `make lint` lo
  rechaza.
- **El borrado lógico es de la entidad**: `Producto::borrar(&mut self)` marca `borrado`,
  `borrado_en` y `actualizado_en`; `borrar_<e>` ya no lo hace a mano.
- Snippets: `domain-event` (un método de la entidad que emite un evento propio); `app-use-case`,
  `app-use-case-uow` y `uow-write` (ahora, varias escrituras en una transacción) siguen el patrón
  nuevo. El mensaje de `generar evento`, los `AGENTS.md` generados y las guías de la web, también.

### Breaking

- En un proyecto con eventos, `Producto::actualizar` devuelve `Result<EventoProducto, _>` en vez de
  `Result<(), _>`: el código escrito a mano que lo llama como `entidad.actualizar(props)?;` da el
  aviso `unused_must_use` y falla el `make lint` del proyecto. Ni las rutas de los ficheros, ni los
  crates, ni `puerto.toml`, ni la API de los crates del runtime cambian.

### Migration Guide

Un proyecto 0.24 conserva sus casos de uso tal como están: un re-scaffold con `--forzar` reescribe
los CRUD, y lo escrito a mano se adapta así:

1. Con eventos, guarda el evento que devuelve la entidad:
   `let evento = entidad.actualizar(props)?; self.uow_factory.guardar(&entidad, evento).await?;`.
   Un evento propio lo emite un método tuyo de la entidad que devuelve
   `EventoProducto::Publicado(SnapshotProducto::from_entidad(self))`.
2. Opcional: cambia las líneas `inicio` / `fin` de tus casos de uso por
   `#[tracing::instrument(name = "<caso>", skip_all, err(level = "warn"))]` sobre `ejecutar`.

## [0.24.0] - 2026-11-18

La CLI, el README y la web, en castellano como lo que genera Puerto (PLAN Fase 23, ADR-0024). Lo
generado no cambia: solo la versión de los crates del runtime que piden los proyectos. Las entradas
anteriores de este changelog se quedan en inglés.

### Changed

- **Los mensajes de la CLI en castellano**: lo que imprime cada generador, los errores y avisos de
  `puerto validar`, `puerto listar`, las preguntas de `puerto nuevo` y la ayuda de cada comando,
  con los nombres de los valores en castellano (`<NOMBRE>`, `<CAMPOS>`, `<ENTIDAD>`…). Las piezas
  fijas de la ayuda y de los errores de clap (`Uso:`, `Opciones:`, `argumento inesperado`,
  `consejo:`…) también. Los nombres de los subcomandos y de los flags no cambian.
- `puerto nuevo` pregunta el nombre del proyecto él mismo, al principio y con la misma validación
  que `--nombre`, en lugar de dejarlo para cargo-generate.
- La salida de `generar scaffold` alinea la línea de `web/` con las demás y ya no habla de un
  repositorio HTTP.
- `README.md`, el README de crates.io y la `description` de cada crate, en castellano.
- La web (<https://puerto-rs.vercel.app>) en castellano: la portada, las docs y la referencia de la
  CLI, generada de la ayuda nueva. El lema pasa a «Genera. Ordena. Zarpa.».

### Breaking

- Un script que leía la salida de `puerto` en inglés deja de encajar: los mensajes, la ayuda y los
  errores cambian de idioma. Ni la estructura de lo generado, ni `puerto.toml`, ni la API de los
  crates del runtime cambian.

## [0.23.0] - 2026-11-17

The generated frontend is the presentation layer and nothing more, and it speaks Spanish like the
backend (PLAN Phases 21 and 22, ADR-0025).

### Changed

- **The frontend is presentation** (ADR-0025): `web/src/` has no `domain/`, `application/` or
  `infrastructure/` any more. The screens use the API's own types (`Esquemas["DtoProducto"]`,
  from `api/esquema.d.ts` through `openapi-typescript`); containers call the typed `openapi-fetch`
  client from `useDependencias()` and unwrap each call with `desenvolver`, which rejects with one
  `ErrorApi` for every entity; views only take props. Per entity, 11 files instead of 16: no
  model, error class, repository port, HTTP adapter or adapter test.
- **Screen tests talk HTTP to one fake**: `pruebas/api-falsa.ts` (`apiFalsa(colecciones, fallos)`)
  answers the way the generated API does — pages, `404` with `<entidad>.no_encontrado`, `201`,
  `200`, `204` — and the code a test asks for (`{ "POST /productos": "producto.duplicado" }`).
  It replaces the in-memory fake repository each entity had.
- **dependency-cruiser checks the container/view split**: a view cannot import the API client,
  `useDependencias` or `useCarga` (types are fine), and only `generado/dependencias.ts` and the
  tests build the client.
- **The frontend in Spanish** (ADR-0024, `docs/glosario.md` § Fase 22): folders (`api/`,
  `contextos/<entidad>/{contenedores,vistas}`, `paginas/`, `compartido/`, `generado/`, `pruebas/`),
  files (`contenedores/lista-producto.tsx`), names (`ContenedorListaProducto`, `VistaFormularioProducto`,
  `MadreProducto.peticion()`, `useCarga`, `PasarelaAuth`), routes (`/productos/nuevo`,
  `/productos/:id/editar`, `?pagina=`, `/registro`, `/login?siguiente=`), tests (`debería …`,
  `// Preparar` / `// Actuar` / `// Comprobar`) and the screens' texts, in neutral phrases where an
  entity's gender would matter (`Crear producto`, `¿Borrar producto?`, `Título: obligatorio`,
  `Estos valores ya están en uso`). `<html lang="es">`.
- An optional field is the API's optional property: an empty input is left out of the request
  (`textoOpcional`…) instead of sent as `null`, and an absent one reads as empty. An enum value
  object is the API's `string`; its `<select>` offers the variants.
- The detail container loads a reference's label (`etiquetaCliente`) and hands it to the view, so
  the view stays props-only.
- The frontend IDE snippets follow the new names; the HTTP repository method snippet is gone with
  the repository.

### Breaking

- The structure, the names and the routes of the generated `web/` changed (Changed, above). Nothing
  in the backend, `puerto.toml` or the runtime crates changed.

### Migration Guide

A 0.22 project keeps its `web/` as it is: no command rewrites the files a project already owns. To
move it to the 0.23 frontend:

1. Generate a new project with the same flags (`puerto nuevo --nombre … [--db] [--auth …]`) and
   replace your `web/` with its `web/`, keeping `web/node_modules` if you like.
2. For each CRUD entity, `puerto generar web <Entidad> --forzar`, then `puerto generar bootstrap`
   and `make web/sync`.
3. Bring back any screen you wrote by hand under the new names (`docs/glosario.md` § Fase 22 maps
   each old name to its new one): its route goes in `web/src/rutas.tsx` (`rutasPropias`), and it
   reaches the API with `useDependencias().api` + `desenvolver`.

## [0.22.0] - 2026-11-17

What a basketball league built with Puerto found missing (PLAN Phase 20).

### Added

- **Uniques over several fields**: `--unico jugador_id,partido_id` (repeatable) in `generar scaffold`
  and `generar dominio`, `[[entidad]] unicos` in `puerto.toml`. A partial unique index per group
  (`<tabla>_<a>_<b>_key … WHERE borrado = false`) in the create-table migration; the in-memory
  repository answers `Duplicado` too. Each group gets its tests, in memory and against Postgres.
- **The order of a list**: `--orden=-puntos,nombre` (`-` for descending), `[[entidad]] orden`.
  Postgres lists `ORDER BY puntos DESC, nombre, creado_en DESC, id`; the in-memory repository
  sorts the same way. Without it, the newest first, as before.
- **Private fields** (auth projects): `--privado email[,…]`, `[[entidad.campos]] privado = true`,
  text fields only. The field is optional in `Dto<Entidad>`; a public route that answers the entity
  takes `auth: BearerAuthOpcional` and gives a caller without a session
  `Dto<Entidad>::from_dominio_publico`, without the field. Route tests cover both callers.
- **`puerto-web`**: `BearerAuthOpcional(pub Option<Principal>)` — the caller when the token is
  valid, `None` otherwise, never a `401`. The spec lists the bearer scheme and anonymous access.
- **The model's rules in one place**: `Entidad::actualizar(props)` runs the same `validar(props)`
  as `new`, and `actualizar_<entidad>` calls it instead of repeating the empty-string checks and
  assigning the fields itself.
- **Consumers get their dependencies**: each consumer's file has
  `construir(pool: &PgPool) -> Self`, which `generado/registro.rs` calls (both transports).
  `cableado::<contexto>::construir(pool)` gives a context's use cases once the worker depends on
  `cableado`.

### Changed

- The generated tests take their valid values from the Object Mother: the model's, the use
  cases' and the repositories'. A rule that rejects a default is fixed by changing the default in
  the mother, not dozens of `42`s. Repository seeds still set a fresh value per unique field and a
  whole-second timestamp.
- The web detail screen names a reference by its target's label (as the form's `<select>` does)
  instead of its UUID. `ReferenceLink` takes a `load`, built with `labelOf(repository, label)`.
- The root `AGENTS.md` of every project says the routes are served under `/api`.

### Fixed

- `puerto nuevo --sin-demo` wrote `entidad = []` above `[proyecto]`.

### Breaking

- `generado/registro.rs` builds each consumer with `<Consumidor>::construir(&pool)`: a consumer
  written with 0.21 does not compile until it has one.

### Migration Guide

Bump the runtime crates to `0.22` and run `puerto generar bootstrap`. Then give each consumer in
`presentacion/worker/src/consumidores/` the function the registry now calls:

```rust
use sqlx::PgPool;

impl AvisarProductoNuevo {
    pub fn construir(_pool: &PgPool) -> Self {
        Self
    }
}
```

and add `sqlx = { workspace = true }` to `presentacion/worker/Cargo.toml`. Everything else is
additive: re-scaffolding an entity with `--forzar` picks up `actualizar` / `validar` and the
tests that take their values from the mother.

## [0.21.0] - 2026-11-16

One crate per context and layer, and everything Puerto generates in Spanish (PLAN Phase 19,
[ADR-0023](docs/adr/0023-crates-por-contexto-y-capa.md),
[ADR-0024](docs/adr/0024-lo-generado-en-castellano.md); the vocabulary is
[docs/glosario.md](docs/glosario.md)). Puerto's own source code, its website, README and CLI
messages stay in English; the frontend (`web/`) keeps its internal vocabulary until its own phase,
and follows the API's contract (JSON fields, routes, error codes).

### Breaking

- **Layout**: `business/`, `infrastructure/`, `presentation/` are gone. Each entity is a context,
  `contextos/<c>/{dominio,aplicacion,infraestructura,rest}` with the crates `dominio_<c>`,
  `aplicacion_<c>`, `infra_<c>`, `rest_<c>`; `nucleo` holds the shared value objects;
  `presentacion/{cableado,api,worker}` the wiring and the binaries; `migraciones/` + `migrador`
  every migration and the one `MIGRADOR` the Postgres tests run on. A use case is one file
  (contract + implementation); doubles live next to their trait (`dobles`, feature `pruebas`)
- **`puerto.toml`** in Spanish: `[proyecto] nombre`, `[[entidad]] nombre casos_de_uso publicos
  roles eventos`, `[[entidad.campos]] nombre tipo unico objeto_valor clase_objeto_valor variantes
  referencia`, `[[objeto_valor]]`, `[[consumidor]]`, `[[correo]] tras`
- **The CLI** in Spanish: `puerto nuevo`, `puerto validar`, `puerto listar`, `puerto generar
  scaffold|dominio|aplicacion|repositorio|presentacion|caso-de-uso|objeto-valor|migracion|evento|consumidor|correo|bootstrap|web|snippets`;
  `--nombre`, `--destino`, `--forzar`, `--permitir-faltantes`, `--sin-db`, `--sin-web`,
  `--sin-demo`, `--eventos`, `--publico`, `--rol`, `--tras`, `--para`
- **The runtime crates**: `puerto-core` → `puerto-nucleo`, `puerto-events` → `puerto-eventos`,
  `puerto-mail` → `puerto-correo`, and every crate's API, tables and messages in Spanish
  (`ErrorRepositorio`, `PeticionPagina`, `Pagina { elementos, total, limite, desplazamiento }`,
  `RespuestaError { codigo, mensaje }`, `ManejadorEvento`, `EnviadorCorreo`, `Autenticador`,
  `#[requiere_rol]`, `ConfigKafka::asegurar_topics`…)
- **Generated code** in Spanish: types (`RepositorioProducto`, `CrearProductoImpl`,
  `MadreProducto`, `DtoProducto`, `RespuestaCrearProducto`), methods (`ejecutar`, `guardar`,
  `buscar_por_id`, `construir`, `aleatorio`, `con_<campo>`), system fields (`creado_en`,
  `actualizado_en`, `borrado`, `borrado_en`), error variants and codes
  (`producto.validacion.nombre_vacio`, `producto.no_encontrado`), events (`producto_creado`),
  tables and routes with Spanish plurals (`/productos`, `?limite=&desplazamiento=`), tests
  (`deberia_…_cuando_…`, `// Preparar // Actuar // Comprobar`), logs, comments and the `AGENTS.md`
  of every project. The demo entity is `Saludo` (`GET /saludos/:nombre`); auth's is `Usuario`
  (`POST /auth/registro`); mail templates are `asunto.txt`, `cuerpo.html`, `cuerpo.txt`; the
  generated Makefile's targets are `test/dominio`, `generar/entidad`, `db/reiniciar`,
  `eventos/descartados`, `correo/ui`, `auth/conceder`…
- An entity declared without fields gets `nombre: String` (was `name: String`)

No migration guide: there are no generated projects to migrate (the exception to `release.md`
decided on 2026-11-14 for this release).

## [0.20.0] - 2026-10-14

References between entities (PLAN Phase 18,
[ADR-0022](docs/adr/0022-references-are-typed-ids-checked-by-foreign-keys.md)): an entity holds
another's typed id, and in `--db` projects a foreign key checks that the target exists. A project
without references is generated as in 0.19, but for its `AGENTS.md` and its Pg test modules.

### 🚀 Features

- **`customer_id:ref:Customer`** and **`reviewer_id:ref:opt:Customer`** (`[[entity.fields]]
  references = "Customer"`): the domain, Params, repository port, Object Mother and tests hold the
  target's `CustomerId`, so ids of two entities cannot be swapped; rows, DTOs and the events
  snapshot hold a `Uuid`. `!` (one-to-one) is allowed on `ref:`, not on `ref:opt:`. `scaffold`
  refuses a target that is not a CRUD entity with code on disk, the entity itself, and `ref:User`
- **`--db`**: `CONSTRAINT orders_customer_id_fkey REFERENCES customers (id)` plus an index. A
  write naming a missing target is `422` `order.validation_error.customer_id_not_found` — Postgres
  checks it, the use case does not look the target up. Soft deletes leave references pointing at
  the deleted row. Pg integration tests seed the targets first, through the target's own
  `integration_tests::seed`
- **The list filters by each reference**: `GET /orders?customerId=&limit=&offset=` →
  `ListOrdersParams { customer_id }` → `find_all(page, OrderFilter)` (one static query,
  `$3::uuid IS NULL OR customer_id = $3`)
- **The frontend**: the form's `<select>` lists the target's first 100 items (labelled by its
  first required `String` field, else its id), the detail links to the target, and
  `customer_id_not_found` shows under the select
- `puerto validate` checks that a `references` names another declared CRUD entity and is a `Uuid`
  or `Option<Uuid>`
- Runtime: `puerto_core::RepositoryError::MissingReference(field)`;
  `puerto_sqlx::map_sqlx_error_with(err, &[ForeignKey])` maps SQLSTATE `23503` through the
  entity's constraint names (an unknown one stays `Unavailable`)

### 📚 Documentation

- The generated root `AGENTS.md` documents the `ref:` syntax and how references behave
- The website documents references (field types, `puerto.toml`, entities and web guides)

### Migration Guide

Nothing to migrate: bump the runtime crates to `0.20`. To refer to another entity from an
existing one, replace its `customer_id:Uuid` field with `customer_id:ref:Customer` and re-scaffold
with `--force`; the existing table needs an `ALTER TABLE … ADD CONSTRAINT … FOREIGN KEY` written
with `puerto generate migration`, since a re-scaffold keeps the existing create migration.

## [0.19.1] - 2026-10-13

The agent instructions every project ships, checked against what Puerto writes (PLAN Phase 17).

### 🐛 Bug Fixes

- `puerto generate scaffold <Name> --force` in a `--db` project (and `puerto generate repository`
  on a scaffolded entity) no longer writes a second `create_<entity>_table` migration, which made
  `sqlx migrate run` fail on the existing table. The existing migration is kept and the command says
  how a changed field set is migrated: edit it if it was never applied, else
  `puerto generate migration` with the `ALTER TABLE`. An existing project with a duplicate only
  needs the newer file deleted (if it was never applied)
- The generated `make lint` runs `clippy --workspace --all-targets`: the project's test code was
  never linted. An existing project can add `--all-targets` to its Makefile's `lint` target

### 📚 Documentation

- The generated root `AGENTS.md` says how to work with Puerto: every command and when it applies,
  the field syntax (value objects, enums, shared value objects), which files a generator rewrites
  and which are yours, how an entity's fields change once its table exists, the loop (generate,
  then test first — what `generate use-case` leaves to fill in) and a checklist with
  `puerto validate`, `make web/sync` and the `--db` steps. A test fails when a `puerto generate`
  subcommand is not named there
- `business/AGENTS.md` describes what a use case file holds (its mock included), the unit of work
  of `events` projects, `domain/mail` and `domain/user`

### Release

- Publish order: `puerto-core` → `puerto-macros` → `puerto-web` → `puerto-sqlx` →
  `puerto-events` → `puerto-kafka` → `puerto-mail` → `puerto-auth` → `puerto` (runtime crates
  unchanged, republished at the CLI's version)

## [0.19.0] - 2026-10-13

Auth (PLAN Phase 16, [ADR-0021](docs/adr/0021-auth-one-authenticator-port-oidc-or-local.md)): one
`Authenticator` port, answered by an OpenID Connect provider (Auth0, Keycloak) or by accounts and
sessions in the project's own database. A project without `--auth` is generated exactly as in 0.18.

### 🚀 Features

- **`puerto new --auth oidc`**: the API verifies the provider's bearer tokens (RS256/ES256, `iss`,
  `aud`, `exp`/`nbf`, JWKS refetched on an unknown `kid` at most once a minute). Written once and
  yours: the `User` entity (in memory, or `PgUserRepository` with a `users` migration in `--db`),
  `ProvisioningAuthenticator` (a caller becomes a `User` on their first request) and `GET /me`.
  Keycloak 26.8 in `docker-compose.yml` with a realm of its own (client `web`, PKCE; a dev-only
  password-grant client `dev-cli`; `admin@<project>.localhost` with `admin`, `user@` without),
  `AUTH_*` in `.env`, `make auth/ui`, `make -s auth/token [EMAIL=…]`, an Auth section in `AGENTS.md`
- **`puerto new --db --auth local`**: accounts in Postgres — `POST /auth/register`, `/auth/login`
  (an opaque session token; the row keeps its SHA-256), `/auth/logout`; argon2id passwords; an
  unknown email and a wrong password get the same 401 in the same time. `AUTH_SESSION_TTL`,
  `make auth/grant EMAIL=… ROLE=…`
- **Protected scaffolds**: in an auth project every CRUD handler takes `auth: BearerAuth`
  (401 `auth.unauthenticated`, 503 `auth.unavailable`) except `--public <uc>,…`;
  `--role <uc>=<role>` adds `#[require_role("<role>")]` (403 `auth.forbidden`; two roles: both
  required). Protected params carry `actor: Principal`; route tests sign in through a
  `MockAuthenticator` and add a 401 per protected route and a 403 per role. `generate use-case`
  protects the new use case too
- **The frontend signs in**: OIDC through `oidc-client-ts` (token in memory, `/auth/callback`),
  local through `/login` and `/register` (token in `localStorage`). `AuthProvider` / `useAuth` /
  `RequireAuth`, a bearer middleware, a user menu; generated routes wrap protected screens in
  `<RequireAuth>` and screens hide the actions a role guards (`can(role)`)
- `puerto.toml` gains `[project] auth = "oidc" | "local"` and `[[entity]] public` / `roles`;
  `puerto validate` checks them and that `routes.rs` still says the same (`BearerAuth`,
  `require_role`)
- New runtime crates **`puerto-macros`** (`#[require_role]`, reached as `puerto_web::require_role`)
  and **`puerto-auth`** (`OidcAuthenticator`, `Argon2Hasher`). `puerto-core::auth` (`Principal`,
  `Authenticator`, the local ports and their mocks), `puerto-web::auth` (`BearerAuth`,
  `forbidden()`, `bearer_token`), `puerto-sqlx::auth` (`PgSessions`, `PgCredentials`, the `users`
  and `auth` migrations)
- `make test/auth` runs the OIDC adapter and a generated OIDC project's API against Keycloak +
  Postgres; `make test/db` runs a local-auth project's API end to end

### 🐛 Bug Fixes

- `puerto new --auth oidc --no-demo` compiles: auth runs after the demo strip

### Migration Guide

Nothing to migrate: 0.19 changes no project generated without `--auth`. Bump the runtime crates to
`0.19`. In an auth project, `User`, `Me` and `Auth` are reserved entity names.

### Release

- Publish order: `puerto-core` → `puerto-macros` → `puerto-web` → `puerto-sqlx` →
  `puerto-events` → `puerto-kafka` → `puerto-mail` → `puerto-auth` → `puerto`

## [0.18.0] - 2026-10-12

Mail (PLAN Phase 14, [ADR-0020](docs/adr/0020-mail-port-per-mail-sent-from-the-worker.md)): a
port per mail, its templates in infrastructure, sent by the worker once per event.

### 🚀 Features

- **`puerto generate mail <name> [-- field:Type …]`** (any project) writes, once and yours from
  then on: `business/src/domain/mail/<name>.rs` (`{Name}Mail` + the port `{Name}Mailer` + its
  mock), `infrastructure/src/mail/<name>.rs` (`Template{Name}Mailer`, whose tests render every
  template — a typo fails `make test`) and `infrastructure/mail/<name>/{subject.txt, body.html,
  body.txt}` (minijinja, strict). The first mail adds `puerto-mail`, Mailpit to
  `docker-compose.yml` (created in a project without `--db`), `SMTP_URL` / `MAIL_FROM` in `.env`,
  `make mail/ui` and a Mail section in `AGENTS.md`
- **`--on <event_type> --to <field>`** (events projects): the worker sends the mail.
  `worker/src/consumers/mail_<name>.rs` builds it from the event's snapshot and sends it through
  `send_once`, which keeps a `sent_mails` row per event — a redelivered event does not send it
  again. 5xx → dead letter, 4xx / refused / timeout → retried with the delivery policy. Wired in
  `registry.rs` on both transports with one `SmtpMailer` and one `PgSentMails`
- **`puerto-mail`**, a new runtime crate: `MailConfig::from_env` (never prints the password in
  `SMTP_URL`), `SmtpMailer` (lettre over rustls), `Templates`, `send_once`, and behind
  `test-utils` `RecordingMailer` / `InMemorySentMails`. `puerto-core` gains `Email`, `Mailer`,
  `MailError`, `SentMails`; `puerto-sqlx` gains `mail::PgSentMails` and `SENT_MAILS_MIGRATION`
- `puerto.toml` gains `[[mail]] { name, on }` (wiring only); `puerto validate` checks names,
  events and the mail's files; `puerto list` shows the mails
- `make test/mail` (the SMTP adapter against Mailpit); `make test/db` and `make test/kafka` run the
  mail end to end against Mailpit: sent once, skipped when redelivered, retried while SMTP is down

### Breaking

- An entity can no longer be named `Mail`: mails own the `mail` modules of `business` and
  `infrastructure`

### Migration Guide

No projects generated by 0.17 are known to be in use. To bring one forward: bump the runtime crates
to `0.18`, and rename an entity called `Mail` before running `puerto generate mail`.

### Release

- Publish order: `puerto-core` → `puerto-web` → `puerto-sqlx` → `puerto-events` →
  `puerto-kafka` → `puerto-mail` → `puerto`

## [0.17.1] - 2026-10-12

### 🐛 Bug Fixes

- `puerto new --db` declares `pub mod db;` in `infrastructure/src/lib.rs` right away. It used to
  wait for the first scaffold, so a project from `puerto new --db --events db|kafka` did not
  compile (the worker names `infrastructure::db`). Broken since 0.15; an existing project only
  needs the line added

### Release

- Publish order: `puerto-core` → `puerto-web` → `puerto-sqlx` → `puerto-events` →
  `puerto-kafka` → `puerto` (runtime crates unchanged, republished at the CLI's version)

## [0.17.0] - 2026-10-12

Developer experience: what a walkthrough of a fresh project found (PLAN Phase 15). The default
project now keeps what it is given, a startup failure explains itself, and the web form says what
went wrong next to the field.

### 🚀 Features

- **The in-memory repository keeps what it is given** — without `--db`, `POST` answered 201 and
  `GET /:id` then 404. `InMemory{Entity}Repository` now behaves like the Postgres adapter:
  deleted rows hidden, lists newest first and paged, a unique value held by another live row
  answers `Duplicate`, with generated unit tests for each. `make run` says the data is lost on
  restart
- **A startup failure is an error message, not a panic** — `build_app` / `build_worker` return
  `Result<_, String>` with a hint per cause (`DATABASE_URL` in `.env`, `make docker-compose/up`,
  the Kafka broker). `puerto-web` gains `App::try_serve` and `puerto-events` `Worker::try_run`:
  the error is logged and the process exits 1. `puerto_sqlx::DatabaseError` names
  `host:port/database` and the driver's cause, never the password, and a refused connection is
  reported at once instead of after the 30 s pool timeout
- **The web form says what went wrong, next to the field** — `domain/<entity>/messages.ts`,
  generated from the same codes as `errors.rs`, maps a code to a message and a field;
  `FieldError` shows it under the input (`aria-invalid`), other codes go to the alert
- **Snippets** for events projects (`uow-write`, `app-use-case-uow`, `consumer-arm`), custom
  endpoints (`poem-endpoint-action`, `poem-route-test`) and the frontend (`web-container`,
  `web-container-test`, `web-repo-method`, `web-form-field`, `web-route`) — Zed and VS Code
- `web/src/presentation/core/routes.tsx` (`customRoutes`): your own screens, rendered by the
  generated route table and never overwritten
- The web list keeps its page in the URL (`?page=N`): reload and back keep it
- `puerto list` shows the events transport, custom events, shared value objects and consumers

### 🐛 Bug Fixes

- `generate use-case` puts the custom use case's mock in the route tests' `Mocks`
- A custom use case no longer logs its params (user data); its generated test is
  `#[ignore = "write this test"]` ending in `todo!()` instead of an empty body that passed

### Breaking

- `puerto_sqlx::DatabaseError::ConnectionError` and `MigrationError` are now struct variants
  (`{ target, cause }`, `{ cause }`); `puerto_web::Error` gains `Startup`
- Generated `bootstrap.rs` / `registry.rs` return `Result`, and `main.rs` calls `try_serve` /
  `try_run`. `serve` and `run` are unchanged: a 0.16 `main.rs` compiles against the 0.17 runtime
  until `bootstrap.rs` is regenerated, then it needs `try_serve`
- The generated web form takes a `problem` prop; the generated list reads its page from the URL

### Migration Guide

No projects generated by 0.16 are known to be in use. To bring one forward: bump the runtime
crates to `0.17`, run `puerto generate bootstrap` (it also rewrites `worker/src/generated/registry.rs`),
replace `.serve(` with `.try_serve(` in
`presentation/src/main.rs` and `.run(` with `.try_run(` in `worker/src/main.rs`, and re-run
`puerto generate web <Entity> --force` for each entity's screens.

### Release

- Publish order: `puerto-core` → `puerto-web` → `puerto-sqlx` → `puerto-events` →
  `puerto-kafka` → `puerto`

## [0.16.0] - 2026-10-12

Fixes from a walkthrough of every command on five generated projects. Generated code is now
formatted as it is written, so a project's own `make format` passes.

### 🐛 Bug Fixes

- **Generated code passes `cargo fmt --check`** (ADR-0019) — every command that writes Rust ends
  with `cargo fmt --all` in the project; a failed format only warns. A fresh project had 3–7
  diffs, one with two scaffolded entities about 200
- `generate scaffold --force` on an entity that no longer has a local value object removes
  `value_objects.rs` and its `pub mod` — the stale file did not compile
- `generate presentation` before `application` / `repository` (API first) writes the routes and
  `tags.rs` but leaves `bootstrap.rs` alone, and names the next step — it used to write a
  bootstrap that did not compile and print "All layers wired"
- Generated Makefile: `docker compose up -d --wait` (the first `make sqlx/migrate` failed while
  Postgres started); `make run`, `make worker` and `make test/infrastructure` start the database;
  `test/infrastructure` defined once; colors print where `sh` is bash; `web/*` targets ask for
  `make web/install` instead of failing with exit 127
- The migration hint after a scaffold adds `make sqlx/prepare`; `generate consumer --help` says
  `--events`

### Breaking

- Generated output is reformatted (whitespace and import order only). No migration needed:
  `cargo fmt --all` brings an existing project to the same layout

### Release

- Publish order: `puerto-core` → `puerto-web` → `puerto-sqlx` → `puerto-events` →
  `puerto-kafka` → `puerto` (runtime crates unchanged, republished at the CLI's minor)

## [0.15.0] - 2026-10-12

Domain events (ADR-0018). In a `--db` project created with `--events db|kafka`, every write of a
CRUD entity saves the entity and records its event in an `outbox` table in one transaction, and a
second process, `worker/`, relays the outbox to a transport and runs the consumers. Projects
created without `--events` are generated exactly as in 0.14.

### 🚀 Features

- **`puerto new --db --events db|kafka`** — `[project] events`, the outbox migration, and per
  CRUD entity a generated `events.rs` (`{Entity}Snapshot`, `{Entity}Event`, `{ENTITY}_CREATED`…
  constants) and `unit_of_work.rs`. The repository port only reads: writes go
  `uow_factory.begin()` → `save` → `record` → `commit`, tested with `RecordingUnitOfWorkFactory`
- **`puerto generate event <Entity> <name>`** — a custom event beyond created / updated / deleted
- **`worker/`** — a second binary on the new runtime crate **`puerto-events`**: the outbox relay,
  one consume loop per consumer with the delivery policy (`Ack` / `Retry` with a 1 s → 300 s
  backoff / dead letter after `MAX_DELIVERIES`), `/health` + `/health/ready` on `WORKER_PORT`,
  graceful shutdown. `generated/registry.rs` is regenerated from `puerto.toml`; `make worker`,
  `make events/dead-letters`
- **`puerto generate consumer <name> --on <event_type>[,…]`** — `[[consumer]]` in `puerto.toml`,
  an idempotent `EventHandler` stub with its tests in `worker/src/consumers/<name>.rs`
- **`db` transport** (`puerto-sqlx`): deliveries are rows in Postgres (`event_deliveries`), no
  broker
- **`kafka` transport** — the new runtime crate **`puerto-kafka`** (rdkafka, needs `cmake`): one
  topic per aggregate keyed by its id (the events of one aggregate stay in order), one consumer
  group per consumer, offsets committed after the outcome, a `Retry` retried in process without
  reordering. `docker-compose.yml` gains Redpanda and `.env` `KAFKA_BROKERS`
- `puerto-core` gains the event envelope, `DomainEvent`, `EventHandler`, the delivery policy and
  the transport ports; `puerto validate` checks events and consumers

### 🐛 Bug Fixes

- Web import specifiers are sorted as Biome does (the upper-case letter first), so
  `bun run lint` passes on entities whose types and helpers share a letter

### Release

- Publish order: `puerto-core` → `puerto-web` → `puerto-sqlx` → `puerto-events` →
  `puerto-kafka` → `puerto`

## [0.14.0] - 2026-10-12

The code every generated project shared as a copy now lives in three runtime crates, released in
lockstep with the CLI (ADR-0017): a fix to the server, the health probes or the Postgres error
mapping reaches existing projects through `cargo update` instead of staying wrong in every
project generated before it. New infrastructure (auth, jobs, mailer, storage) lands there next.

### Breaking

- **`puerto-core`** — `RepositoryError` (now `#[non_exhaustive]`), `PageRequest`, `Page<T>`.
  `business/src/domain/shared/{pagination,repository_error}.rs` are no longer generated; imports
  move from `crate::domain::shared::…` to `puerto_core::…`. Every entity's
  `From<RepositoryError>` gains a `_` arm (→ `RepositoryError`, 500)
- **`puerto-web`** — the server (`App::serve`: tracing, CORS, banner, graceful shutdown),
  `Config::from_env`, the `/health` and `/health/ready` probes and `ErrorResponse`.
  `presentation/src/main.rs` is `Config::from_env()?` + `App::new(config).serve(build_app)`;
  `health.rs` is gone; `api/error.rs` keeps only the `IntoErrorResponse` trait (the orphan rule
  keeps it in the project); `build_app(config)` ends with `crate::app::configure(…)`
- **`puerto-sqlx`** (`--db` projects) — `create_postgres_pool`, `run_migrations`, `ping`,
  `map_sqlx_error`, `DatabaseError` (now `#[non_exhaustive]`). `infrastructure/src/db.rs` is
  `pub use puerto_sqlx::*;` plus the project's `MIGRATOR`, and `bootstrap.rs` calls
  `run_migrations(&pool, &infrastructure::db::MIGRATOR)`
- `HARBOR_BANNER` is now `PUERTO_BANNER`
- A set but invalid `SERVICE_PORT` or `PUERTO_BANNER` stops the server at startup instead of
  silently falling back to the default

### 🚀 Features

- Runtime requirements are declared once, in the root `Cargo.toml`'s `[workspace.dependencies]`
  on the CLI's minor (`puerto-core = "0.14"`), and inherited by each member with
  `{ workspace = true }`
- **`presentation/src/app.rs`**: the project's own hook, `configure(routes) -> impl Endpoint`,
  for middleware and extra routes. Written once by `puerto new`, never touched by a generator
- `puerto validate` warns when a runtime crate is on another minor than the CLI
- The generated root `AGENTS.md` names each runtime crate and what it owns

### Migration Guide

No project generated before 0.14.0 is in use, so the simplest path is to regenerate. For a project
you keep, hand this to your coding agent:

> Upgrade this Puerto project from 0.13 to 0.14. In the root `Cargo.toml` add
> `[workspace.dependencies]` with `puerto-core = "0.14"`, `puerto-web = "0.14"` and, if
> `infrastructure` uses sqlx, `puerto-sqlx = "0.14"`; add `<crate> = { workspace = true }` to
> `business`, `infrastructure` and `presentation` (`puerto-web` only in `presentation`,
> `puerto-sqlx` only in `infrastructure`). Delete `business/src/domain/shared/pagination.rs`,
> `shared/repository_error.rs` and `presentation/src/health.rs`, and replace every import of
> them with `puerto_core::{Page, PageRequest, RepositoryError}` or `puerto_web::ErrorResponse`;
> add a `_ => Self::RepositoryError` arm to each `From<RepositoryError>`. Copy
> `presentation/src/main.rs`, `presentation/src/app.rs`, `presentation/src/api/error.rs` and
> (with a database) `infrastructure/src/db.rs` from a fresh `puerto new` of the same kind, move
> any middleware you had in `main.rs` into `app.rs`, rename `HARBOR_BANNER` to `PUERTO_BANNER`
> in `.env`, then run `puerto generate bootstrap`, `puerto validate` and `make test`.

## [0.13.0] - 2026-10-11

Three backlog items that a production service needs on day one and cannot cheaply add on day 100:
ids that cannot be mixed up, one error type for every repository, and lists that never read a whole
table. All three change generated code, hence the minor bump.

### Breaking

- **Entity ids are newtypes.** `Product.id`, the get / update / delete params and
  `find_by_id` take `ProductId` (declared in `model.rs`) instead of `Uuid`. The wire format, the
  SQL column and `web/` are unchanged (ADR-0014)
- **Repositories return `RepositoryError`** (`business/src/domain/shared/repository_error.rs`)
  instead of the entity's error; every entity error gets `From<RepositoryError>`. The API's error
  codes are unchanged (ADR-0015)
- **`list_*` is paged.** `find_all(page: PageRequest) -> Page<Entity>`,
  `ListEntitiesParams { page }`, and `GET /entities?limit=&offset=` answers
  `{ items, total, limit, offset }` instead of a bare array (ADR-0016)
- Shared value objects are declared in `business/src/domain/shared.rs`; `shared/mod.rs` is no
  longer generated

### 🚀 Features

- **Typed ids:** `{Entity}Id::generate()`, `from_uuid`, `value()` and `Display`; passing another
  entity's id is a compile error
- **One driver-error mapping:** `infrastructure::db::map_sqlx_error` turns a `23505` unique
  violation into `Duplicate` (→ `409`) and anything else into `Unavailable`; a row the domain
  rejects is reported as `InvalidData` and logged with the reason. Pg repositories with a
  `unique` field ship an integration test for the duplicate
- **Paged lists:** `PageRequest` (default 20, capped at 100 in the domain — no route can bypass
  it) and `Page<T>`; Postgres reads `ORDER BY created_at DESC, id LIMIT/OFFSET` plus a `COUNT(*)`
- **Paged screens:** the web list screen asks for one page at a time and renders a new
  `Pagination` control ("1–20 of 45", Previous / Next)
- New generated tests: the `From<RepositoryError>` arms, a duplicate on create, an unavailable
  store on get, the page passed through the list use case and route, and the Pg page of a larger
  table

### Migration Guide

No project generated before 0.13.0 is in use, so the simplest path is to regenerate. For a project
you keep: copy `business/src/domain/shared.rs` and `shared/{pagination,repository_error}.rs` from a
fresh `puerto new`, declare `pub mod shared;` in the `domain` block of `business/src/lib.rs`
(replacing `shared/mod.rs` with `shared.rs` if you have shared value objects), then re-scaffold
each entity with `puerto generate scaffold <Name> --force` and `make web/sync`. Hand-written code
that called `find_all()` or `find_by_id(uuid)` needs `PageRequest::default()` and
`{Entity}Id::from_uuid(uuid)`; a mock returning `Err(EntityError::RepositoryError)` from a
repository returns `Err(RepositoryError::Unavailable)`.

## [0.12.0] - 2026-10-11

Full-stack: every project now ships a React frontend, and `scaffold` writes each CRUD entity's
screens next to its Rust layers — Rails-style, but with the same Dependency Rule on both sides and
the OpenAPI spec as the contract between them.

### 🚀 Features

- **`web/` in every new project** (`puerto new --no-web` skips it; the wizard asks): React 19 +
  daisyUI 5 on Bun, wouter, Vite with `/api` proxied to `:8080`, `bun test` with happy-dom and
  Testing Library, Biome, and dependency-cruiser checking `domain` ← `infrastructure` ←
  `presentation`. `[project] web = true` in puerto.toml; `make web/install`, `web/dev`,
  `web/test`, `web/lint`; `make test` and `make lint` include the frontend (ADR-0013)
- **The OpenAPI spec is exported** to `docs/api/openapi.json` by a test in `bootstrap.rs`, built
  from mocked use cases — no server, no database. `make web/sync` re-exports it, regenerates the
  frontend's wire types (openapi-typescript) and formats `web/`; until then `bun run typecheck`
  fails, which is the drift check
- **Screens per entity:** in a web project, `generate scaffold` writes the domain types, the
  repository port, an HTTP repository over openapi-fetch, list / detail / form (create + edit)
  containers and views, an Object Mother and an in-memory fake, all tested. The route table and
  the composition root (`web/src/presentation/core/generated/`) are regenerated from puerto.toml
  like `bootstrap.rs`
- **Every field type has its input:** text, number (`step="any"` for `f64`), checkbox,
  `datetime-local`, a select for enum value objects (a union type narrowed by `parse<Vo>()`), a
  —/Yes/No select for `Option<bool>`, comma-separated lists, a `key=value` textarea for maps; an
  empty optional input is `null`. Server validation is the authority: the form shows the code the
  API answers
- **`puerto generate web <Name> [--force]`**: the screens alone, for an entity already in
  puerto.toml — the last step of the layer-by-layer flow
- The overwrite guard covers the frontend files; `puerto validate` and `generate bootstrap` report
  a CRUD entity whose screens are missing

### 🐛 Fixed

- The `domain-use-case` IDE snippet ships the use case mock (`mocks::Mock{Uc}UseCase`)

### Changed

- A project created without `--no-web` needs [Bun](https://bun.sh) for `make test` and `make lint`

### 🧪 Internal

- The compile matrix installs, typechecks, lints (Biome before any formatting), tests and builds
  the generated frontend of every web scenario; new scenarios `web_crud` and `web_every_type`
- Generated TypeScript comes out Biome-clean: imports sorted and wrapped like Biome, routes wrapped
  by width; the per-field frontend decisions live in `types::web_field_ctx`

## [0.11.0] - 2026-10-11

The last batch of shape changes before the first projects are generated for real: the presentation
layer now depends on use case ports and every CRUD route ships with tests, tables and paths use real
plurals, and the list use case is named after the plural. Underneath, the generators finished their
move to Tera templates — a refactor proven byte-identical by new snapshots of every generated file.

### 🐛 Fixed

- **A failed generation step still printed `✓ Done. Zero manual wiring.`** — `scaffold` ignored the
  results of the `lib.rs` patchers, the Mother and shared VO writers and the puerto.toml / bootstrap
  update. Every step now propagates its error; render errors name the template, write errors name
  the path, and no generator panics on a render failure
- **Plurals:** `Category` was the table and path `categorys`

### 🚀 Features

- **Route tests in every project:** the CRUD `routes.rs` is generated with tests that drive the real
  `OpenApiService` through `poem::test::TestClient`, one mocked use case per test, one test per
  status path (create 201 / 422, get 200 / 404, list 200 / 500, update 200 / 404, delete 204 / 404);
  the demo `GreetingApi` gets 200 / 422
- **Use case mocks:** every use case trait ships `mocks::Mock{Uc}UseCase` behind
  `cfg(any(test, feature = "test-utils"))`, like the repository mocks; Object Mothers compile under
  the same gate, so other crates' tests can build entities
- **Real plurals** for SQL tables and REST paths: `categories`, `boxes`, `statuses`, `people`,
  `order_items`; uncountables (`data`, `series`, …) stay as they are

### 🧪 Internal

- **Snapshot of every generated file**, one per compile-matrix scenario (Postgres included), checked
  by `make test` on every push; `make test/snapshots` re-records them after an intended change
- **Generators render through Tera templates over a per-field `FieldCtx`** (ADR-0011): templates own
  the shape of the code, `types.rs` owns every per-field decision; no type name is hard-coded
  outside it. Snapshots unchanged throughout
- `make lint` covers test targets; the 6.6k-line `tests.rs` is split into one module per area
- Mutation testing: 0 survivors

### Breaking

Generated code changes shape:

- **`{Entity}Api` holds ports:** fields are `Arc<dyn {Uc}UseCaseTrait>` (were
  `Arc<{Uc}UseCaseImpl>`); `routes.rs` no longer imports `business::application::*` (ADR-0012).
  `presentation` dev-depends on `business` with `test-utils` and on `poem` with `test`
- **Tables and REST paths use real plurals** — `categorys` → `categories`, `/categorys` →
  `/categories`
- **The list use case is `list_{plural}`:** `list_product` → `list_products` (file, module,
  `ListProductsUseCaseTrait`, `ListProductsParams`, `ListProductsUseCaseImpl`,
  `ListProductsResponse`, `ProductApi.list_products`, puerto.toml)

### Migration Guide

No project generated with an earlier Puerto is known to be in use. For one that is:

1. In every `routes.rs`, change `Arc<{Uc}UseCaseImpl>` fields to `Arc<dyn {Uc}UseCaseTrait>` and
   import the trait from `business::domain::{entity}::use_cases::{uc}` instead of the impl. Add
   `business = { path = "../business", features = ["test-utils"] }` and
   `poem = { version = "3", features = ["test"] }` to `presentation`'s `[dev-dependencies]` if you
   want to add route tests.
2. For each entity, rename `list_{snake}` to `list_{plural}`: the use case files in
   `domain/{entity}/use_cases/` and `application/{entity}/`, their `pub mod` lines in
   `business/src/lib.rs`, the type names, the `{Entity}Api` field and the entry in puerto.toml.
   Then run `puerto generate bootstrap`.
3. Entities whose plural is irregular (`-y`, `-s`, `-x`, `-ch`, `-sh`, `person`, `child`, …):
   either rename the table with a migration (`ALTER TABLE categorys RENAME TO categories;`) and tell
   API clients about the new path, or keep the old name by hand in the repository queries and
   routes.

## [0.10.1] - 2026-10-10

### 🐛 Fixed

- **IDE snippets had drifted from the generated code**, with nothing tying them to it:
  `NaiveDateTime` where projects use `DateTime<Utc>` (`domain-model`, `persistence-entity`), DTOs
  without camelCase, a Pg repository that swallowed errors and never mapped `23505` → `Duplicate`,
  endpoints without tags or failure logs, an Object Mother with a different API, a `cfg-test` block
  whose `Arc` import failed `make lint`, a repository trait without `find_all`

### 🚀 Features

- **New snippets:** `inmemory-repo`, `poem-endpoint-get`, `app-use-case-error-test`,
  `poem-error-mapper-test`, `migration-unique-index` (partial), `sql-select-active`
- **Snippets are compiled in Puerto's test suite:** an entity is built from snippets alone and must
  pass clippy `-D warnings` and its tests — in memory (`make test/full`) and against Postgres,
  migration and integration tests included (`make test/db`)

### 📚 Docs

- **The crates.io README told people to `cargo install puerto-framework`** — the crate's old name —
  and documented a `scaffold --db` flag that does not exist. Rewritten for 0.10.
- **Install with `cargo install puerto --locked`** (README, crate README, website). Without
  `--locked`, cargo resolves the newest transitive dependencies, and `kstring 2.0.5` (via
  cargo-generate → liquid) now requires Rust 1.96 — so a plain `cargo install puerto` fails on 1.95.
- `puerto new my-app` examples corrected to `puerto new --name my-app`.

## [0.10.0] - 2026-10-10

An end-to-end review generated real projects with every option — `--db` against a live Postgres
included — and found output that did not compile or did not pass the project's own `make lint`.
This release fixes all of it, then adopts the conventions of a hand-written 60k-LOC backend built
on the same architecture (`document-api`). The compile matrix now runs clippy `-D warnings` in every
generated project and has a Postgres scenario (`make test/db`). 0.9.1 and 0.9.2 were tagged but never
reached crates.io; their changes ship here.

### 🐛 Fixed

- **A fresh `puerto new` failed its own `make lint`** — ~57 clippy errors in a project with value
  objects (`map_err` that returns its input, redundant field names, argument-less `format!`, an
  inherent `from_str` on enum VOs, unused test imports, Mothers without `Default`)
- **`generate use-case` on a scaffolded entity broke compilation** (bootstrap wired a field
  `routes.rs` did not have) and **silently replaced** a working implementation with a `todo!()`
  stub when the action already existed — including the CRUD ones
- **`--db` projects:** `HashMap` columns did not compile (now `sqlx::types::Json`); Pg repository
  tests missed imports, compared nanosecond timestamps with microsecond ones and seeded `unique`
  fields with constants; two scaffolds in the same second produced the same migration version;
  a field named `desc`/`order`/`user` broke the migration
- **Entity whose only `String` field is an enum VO:** its create test did not compile
- **Create use case logged the literal text `params.x`** instead of a value
- `puerto new` suggested `cargo run -p <name>` (the package is `presentation`)
- `.sqlx/` was git-ignored while builds run with `SQLX_OFFLINE=true`
- The AI rules shipped in every project described `mod.rs` files — the one thing the module
  convention forbids — and were not loaded by Claude Code (no root `CLAUDE.md`)

### 🚀 Features

- **Health and shutdown:** `GET /health` (liveness), `GET /health/ready` (readiness — `503` until
  the database answers), graceful shutdown on SIGTERM / Ctrl-C
- **Agent rules:** every project ships a root `AGENTS.md` + `CLAUDE.md` — architecture, commands,
  conventions, one commit per piece, risk tiers for human review — kept in sync by tests
- **Pinned toolchain:** `rust-toolchain.toml` (1.95.0), edition 2024, resolver 3
- **Validation at the command that writes:** `generate value-object` (name, type, duplicates),
  `generate use-case` (snake_case, existing actions), duplicate field names, SQL reserved words in
  `--db` projects, project names in `puerto new --name`
- `generate migration` writes the file itself (no `sqlx` CLI needed) and is refused without `--db`
- `make test/db` (Postgres scenario) and `make test/mutation` (cargo-mutants: 335 mutants, 0
  survivors)
- `docs/adr/` — ten Architecture Decision Records

### Breaking

Generated code changes shape:

- **No logger port.** `LoggerTrait`, `TracingLogger`, `business::domain::logger`, every `logger`
  field and `silent_logger()` mock are gone; code logs with `tracing` macros. Repository
  constructors take no logger (`InMemoryXRepository::new()`, `PgXRepository::new(pool)`)
- **Error contract.** `ErrorResponse.name` is the error code (`product.not_found`) — it was a
  generic `product_error` with the code in `message`. Domain validation and invalid value objects
  answer **422** (was 400); response enums carry `UnprocessableEntity` instead of `BadRequest`
- **Enum value objects implement `FromStr`** instead of an inherent `from_str`
- **Unique indexes are partial** (`WHERE deleted = false`)
- Entity names `Tracing` and `Db` are rejected; `generate use-case` is no longer idempotent (a
  second run is refused)

### Migration Guide

No project generated with an earlier Puerto is known to be in use. For one that is:

1. Delete `business/src/domain/logger.rs` and `infrastructure/src/logger.rs` and their `pub mod`
   lines; remove `logger` fields and arguments; replace `self.logger.info(&x)` with
   `tracing::info!(…)`; add `tracing = "0.1"` to `business` and `presentation`.
2. Run `puerto generate bootstrap`.
3. In each `error_mapper.rs`, build bodies with `ErrorResponse::from_code(self.to_string())` and map
   `ValidationError` / `Invalid*` to `StatusCode::UNPROCESSABLE_ENTITY`; in `responses.rs` replace
   the `400 BadRequest` variant with `422 UnprocessableEntity`. Tell API clients that the code is
   now in `name`.
4. Replace `Vo::from_str(&x)` with `x.parse::<Vo>()` (or import `std::str::FromStr`).
5. Recreate unique indexes as partial: `DROP INDEX t_f_key; CREATE UNIQUE INDEX t_f_key ON t (f)
   WHERE deleted = false;`

## [0.9.2] - 2026-08-15

Two rounds of work: making generated projects actually compile, and making the CLI honour what the
docs already promised. A compile matrix now gates both — it generates real projects, scaffolds into
them and runs `cargo test --workspace` inside, which is how the bugs below were found.

### 🐛 Fixed

- **`Option<VO>` and `Vec<VO>` emitted model tests that did not compile** — the test-props builders
  branched only on enum/plain VOs, so `Option<VO>` got `VO::new(None)` and `Vec<VO>` got
  `VO::new(vec![])`, both with the wrong inner type
- **`puerto new --no-demo` dropped `pub mod tags;`** from `presentation/src/api.rs`, breaking the
  first scaffold into an empty project
- **An entity with no use cases emitted syntactically invalid `bootstrap.rs`** (`EntityApi { , logger: … }`)
- **`DateTime<Utc>` / `Uuid` fields re-imported chrono and uuid in the model** (E0252)
- **`get` / `list` / `delete` test modules missed field-type imports** (E0433)
- **DTOs used `DateTime` / `HashMap` with no import**, no chrono dependency and no poem-openapi
  chrono feature
- **`unique = true` never reached the SQL migration.** It is documented in `AGENTS.md`, exposed as
  the `!` CLI suffix, and did nothing. Now emits `CREATE UNIQUE INDEX {table}_{field}_key` — a named
  index rather than an inline column `UNIQUE`, so a later migration can drop it by a predictable
  name. This also makes the `23505` → `EntityError::Duplicate` mapping in the Pg repository
  reachable for the first time
- **`puerto generate domain` could never receive typed fields.** A dead `find` guaranteed an empty
  field list, and the entity was registered with `fields: []` — so `application`, `repository` and
  `presentation`, which all read fields back from `puerto.toml`, were field-blind. The entire
  documented domain-first workflow could only ever produce the default `name: String` entity

### 🚀 Features

- **`puerto generate scaffold` no longer overwrites silently.** Re-scaffolding an entity that has
  generated files is refused: interactively it lists the files and asks, non-interactively it aborts
  without writing a byte. `--force` overwrites and updates the `[[entity]]` block in place, so the
  manifest keeps describing the code on disk — use cases added via `generate use-case` survive
- **`puerto generate domain <Name> -- fields`** takes the same field syntax as `scaffold` and
  persists the fields to `puerto.toml`, which is what makes the later layered commands field-aware
- **Manifest / filesystem drift detection.** `puerto validate` now errors when a declared
  `[[entity]]` has no code on disk (naming the missing paths and the command that fixes it) and
  warns on the inverse — a domain module with no `[[entity]]` block. `puerto generate bootstrap`
  refuses to write a bootstrap that will not compile; `--allow-missing` writes it anyway
- **`puerto --version`.** The flag was documented in the install instructions and did not exist —
  clap never generated it because `version` was absent from `#[command(...)]`
- **Stricter name validation**, applied identically by the CLI parser and `puerto validate`:
  system field names (`id`, `created_at`, `updated_at`, `deleted`, `deleted_at`), Rust keywords,
  entity names that collide with generated code (`Error`, `String`, `Logger`, `Type`, …), duplicate
  enum variants, and two fields declaring the same value object with different inner types

### 🚜 Refactor

- New `generators/conflict.rs` — the overwrite guard, checked before the first byte is written
- New `generators/consistency.rs` — the manifest/filesystem pass, covering exactly the files
  `bootstrap.rs` imports
- New `validation.rs` — one home for `SYSTEM_FIELDS`, `RUST_KEYWORDS`, reserved type and module
  names, and the name predicates. Called from `parse_field_arg`, from `run_validate` and before any
  scaffold write, so the two can no longer diverge
- The `-- fields` plumbing is a single `parse_cli_fields()` shared by `scaffold` and `domain`

### ⚙️ CI

- `make test/full` runs on every push and pull request, not only on tag push. It used to be
  tag-only, which is how three separate bugs that produced non-compiling projects reached `main`
- The compile matrix covers primitives, `Option`/`Vec` primitives, plain and unique value objects,
  `Option`/`Vec`/enum/shared value objects, multiple entities, `--no-demo`, and the domain-first
  layered flow with fields

### 📚 Documentation

- Swept the drift between the docs and the CLI: the `scaffold --db` flag that no longer exists, the
  old `name:Name[vo:String]` value object syntax, `crates/template/basic/`, `scaffold.rs` described
  as the home of the writers, and tests described as living in `main.rs`. Every `crates/`-relative
  path in `AGENTS.md` and `.claude/rules/*` is now verified to exist
- The landing docs now document that re-running `scaffold` is refused, and what `--force` does

### 💥 Breaking

- **Field names with a leading underscore are rejected.** `_private:String` used to parse. The
  predicate allowed it while its own error message said otherwise, and a leading underscore reads as
  "deliberately unused" to every Rust reader.
- **Re-running `puerto generate scaffold <Name>` on an existing entity is refused** instead of
  overwriting. Non-interactive callers (CI, scripts) now get a non-zero exit.
- **`puerto generate bootstrap` refuses** when `puerto.toml` declares an entity whose code is not on
  disk, instead of writing a file that does not compile.
- **`puerto validate` fails on inputs it used to accept**: system field names, Rust keywords,
  reserved entity names, duplicate enum variants, incoherent value objects, and declared-but-
  unscaffolded entities.

### Migration Guide

Existing projects need no file changes. The commands are stricter, so adjust any automation:

1. **Scripts that re-run `scaffold` to regenerate an entity** must pass `--force`:

   ```bash
   puerto generate scaffold Product --force -- name:String price:i64
   ```

   Without it the command exits non-zero and writes nothing.

2. **Run `puerto validate` once** and fix what it reports. The new checks catch manifests that were
   already producing code that does not compile:

   - a field named `id` / `created_at` / `updated_at` / `deleted` / `deleted_at` → rename it; every
     entity already has those
   - a field named after a Rust keyword (`type`, `match`, `move`, …) → rename it
   - a field name starting with `_` → rename it
   - an entity named `Error`, `String`, `Logger`, `Type`, … → rename it
   - an entity declared in `puerto.toml` but never scaffolded → run the command `validate` suggests,
     or delete the `[[entity]]` block

3. **If `puerto generate bootstrap` now refuses**, the manifest and the filesystem disagree. Fix the
   drift it names. `--allow-missing` restores the old behaviour if you genuinely want the file
   written anyway.

4. **SQL projects with `unique = true` fields**: the constraint was never generated, so existing
   tables do not have it. New scaffolds emit it. To add it to an existing table:

   ```sql
   CREATE UNIQUE INDEX products_sku_key ON products (sku);
   ```

## [0.8.0] - 2026-05-04

### 🚀 Features

- **Entity fields in `puerto.toml`** — define typed fields on entities via `[[entity.fields]]` blocks. Generated model structs, Props, Params, DTOs, repository rows, and SQL migrations all derive from the field list automatically
- **Type registry** — 13 Rust types supported out of the box: `String`, `i64`, `bool`, `f64`, `Uuid`, `DateTime<Utc>`, `Option<T>`, `Vec<T>`, `HashMap<String, String>`, and their nullable/array variants. Each type maps to SQL column types, OpenAPI formats, and default test values
- **Scaffold with fields** — `puerto generate scaffold Product name:String price:i64! sku:String` passes typed fields via CLI. Fields are persisted to `puerto.toml` and used across all layers
- **`puerto validate`** — new command that validates `puerto.toml`: entity names (PascalCase), field names (snake_case), field types (against the type registry), duplicate entities/fields, and warns about `Option` + `unique` combinations
- **Dynamic generators** — all layer generators now produce typed code from the field list. When `fields` is empty, the previous `name: String` default is preserved for backward compatibility
- **Field-aware Object Mother** — `ProductMother` generates builder methods for each custom field (`with_price()`, `with_empty_name()`, etc.) instead of just `with_name()`

### 🚜 Refactor

- Replaced string-constant generators with dynamic functions across all layers (`generate_model()`, `generate_mother()`, `generate_crud_dto()`, `generate_crud_routes()`, `generate_infra_entity()`, `generate_crud_infra_db_repository()`)
- Added `generators/types.rs` module with `TypeMapping` registry, `resolve_type()`, `validate_fields()`, `collect_imports()`
- Added `commands/validate.rs` module with full puerto.toml validation

## [0.7.2] - 2026-05-04

### Changed

- Refactor: split `main.rs` and `scaffold.rs` into dedicated modules (`commands`, `generators`, `patchers`, `tests`)

## [0.7.0] - 2026-05-03

### 💥 Rebranding — `puerto-framework` → `puerto`

This release marks the rename of the crate from `puerto-framework` to `puerto`.

The name Puerto was taken by many existing tools, making SEO and discoverability difficult. **Puerto** (Spanish for _port_) keeps the original nautical metaphor, is easy to pronounce in English, and has a unique presence on crates.io.

**What changed:**

- Crate name on crates.io: `puerto-framework` → `puerto`
- GitHub repo: `Guuri11/puerto` → `Guuri11/Puerto`
- Everything else is identical — CLI commands, generated project structure, `puerto.toml` schema

**Migrating:**

```toml
# Cargo.toml
[dependencies]
# before
puerto-framework = "0.6"
# after
puerto = "0.7"
```

The `puerto-framework` crate on crates.io is now deprecated. No further versions will be published under that name.

---

## [0.6.0] - 2026-05-03

### 🚀 Features

- Add `puerto generate domain <Name>` — scaffolds domain layer only (model, errors, repository trait, use cases, Object Mother) and adds entity to `puerto.toml`
- Add `puerto generate application <Name>` — scaffolds application layer only (use case impls) for an entity already in `puerto.toml`
- Add `puerto generate repository <Name>` — scaffolds infrastructure layer only (InMemory or Pg repository, inferred from `puerto.toml`)
- Add `puerto generate presentation <Name>` — scaffolds presentation layer only (routes, dto, responses, error_mapper) and regenerates `bootstrap.rs`
- Object Mother test factory (`{Entity}Mother`) is now generated by `puerto generate domain` and `puerto generate scaffold` — provides `random()`, `random_vec(n)`, builder chain, and `build_props()` helpers
- Generated project Makefiles overhauled: ANSI colour output, 20+ targets, split test targets (`test/domain`, `test/application`), `check`, `clean`, `audit`, `audit/fix`, `format/fix`, `generate/entity`, `generate/use-case`, `generate/bootstrap`
- DB project Makefiles now include a full SQLx suite: `sqlx/online`, `sqlx/offline`, `sqlx/migrate`, `sqlx/prepare`, `sqlx/check`, `generate/migration`; Docker helpers `docker-compose/up`, `docker-compose/down`, `db-up`, `db-down`, and a `reset-db` target with destroy confirmation
- Puerto root `Makefile` updated with ANSI colours, `format/fix`, `audit`, `audit/fix` targets
- Generated project `AGENTS.md` files updated with Object Mother docs and layer-by-layer command guidance

### 📚 Documentation

- `/docs` page: added "Layer Generators" section documenting all four new per-layer commands
- `AGENTS.md` (puerto root): CLI commands table updated with four new `puerto generate` commands
- Template `AGENTS.md` files updated to reference per-layer generators for AI-assisted development

## [0.5.0] - 2026-04-27

### 🚀 Features

- `puerto generate scaffold` now infers `--db` from `puerto.toml` (`project.db = true`) — no need to pass the flag when the project already uses SQLx
- Interactive `puerto new` demo prompt: shows a real project preview (`my-app`) before asking for the actual project name
- Bump to v0.5.0

## [0.4.0] - 2026-04-27

### 🚀 Features

- Generated projects now print a Puerto ASCII banner on startup (set `HARBOR_BANNER=false` to suppress)
- HTTP request logging via poem's `Tracing` middleware — every request/response is traced automatically
- `InMemoryRepository` receives the project logger; repository-level operations are now logged at `debug`
- `GreetingApi` (and all generated `*Api` structs) receive the logger; errors are logged at `warn`
- `uuid` and `chrono` template dependencies now include `serde` features for JSON serialisation out of the box
- `poem-openapi` template dependency now includes `uuid` feature for typed UUID path/query params

### 💥 Breaking

- `InMemoryGreetingRepository` is no longer a unit struct — constructor is now `InMemoryGreetingRepository::new(logger: Arc<dyn LoggerTrait>)`. Update `bootstrap.rs` in existing projects (or run `puerto generate bootstrap`).
- `GreetingApi` (and all scaffolded `*Api` structs) now require a `logger: Arc<dyn LoggerTrait>` field. Update `bootstrap.rs` in existing projects.
- `build_app()` in `generated/bootstrap.rs` is now `async` and returns `impl poem::Endpoint` (was `Route`). Update `main.rs` to `generated::bootstrap::build_app().await`.

### 🐛 Bug Fixes

- `puerto new --db` now correctly writes `project.db = true` to `puerto.toml` — was silently omitted, causing `puerto generate scaffold --db` to not detect db mode correctly

### ⚙️ Miscellaneous Tasks

- Test coverage: add `db_project_puerto_toml_has_project_db_true` and `no_db_project_puerto_toml_omits_project_db` structural tests

## [0.3.0] - 2026-04-25

### 🚀 Features

- Add `puerto generate snippets [--ide zed|vscode]` command — writes TextMate-format snippet files for Zed (`.zed/snippets/rust.json`) and VS Code (`.vscode/puerto.code-snippets`), compatible with nvim+LuaSnip
- `puerto new` now automatically writes snippet files to both IDEs on project creation
- 23 Puerto-adapted snippets covering all DDD layers: domain model, errors, repository trait, use case trait/impl, persistence entity/repo, tokio test, sqlx integration test, Object Mother, and more

### 🐛 Bug Fixes

- Fix `cargo fmt` violation in `scaffold.rs` (`apply_db_to_new_project` method chain formatting)

### 📚 Documentation

- Add IDE Snippets section to `/docs` page with snippet inventory, IDE setup instructions, and regeneration commands

## [0.2.0] - 2026-04-25

### 🚀 Features

- Add `LoggerTrait` domain port with `noop()` helper and mockall mock
- Add `TracingLogger` infrastructure adapter backed by the `tracing` crate
- Wire logger into all generated `UseCaseImpl` structs and `bootstrap.rs`
- Initialize `tracing_subscriber` with env-filter in generated `main.rs`
- Add `--no-db` flag to `puerto new` (explicit opt-out without prompting)
- Add `--destination` flag to `puerto new` (controls output directory)
- Generate `docker-compose.yml` and `.env` for `--db` projects
- Add db Makefile targets: `docker/up`, `sqlx/migrate`, `sqlx/prepare`, etc.
- Run migrations automatically on bootstrap startup (`run_migrations`)
- Add `uuid`, `chrono`, `serde`, `tracing`, `dotenvy` to template dependencies

### 💥 Breaking

- All generated `UseCaseImpl` structs now require a `logger: Arc<dyn LoggerTrait>` field. Existing projects must add this field manually and update `bootstrap.rs` (or run `puerto generate bootstrap`).

### 🐛 Bug Fixes

- Correct repo URL, install command, and Rust version in landing

### 🚜 Refactor

- Remove redundant crates/template, clean CLI output

### 📚 Documentation

- Update release.md crate name and AGENTS.md make commands
- Fix install command in README (puerto-framework)

### ⚙️ Miscellaneous Tasks

- Add CI and release GitHub Actions workflows

## [0.1.0] - 2026-04-12

### 🚀 Features

- Auto-wire DI via puerto.toml + generated bootstrap

### 🐛 Bug Fixes

- Rename template Cargo.toml to .liquid to fix crates.io packaging

### ⚙️ Miscellaneous Tasks

- Rename crate to puerto-framework for crates.io
