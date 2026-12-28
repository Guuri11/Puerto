# Instrucciones para agentes de IA

Un backend en Rust generado por [Puerto](https://github.com/Guuri11/Puerto): DDD + hexagonal
(puertos y adaptadores), un crate por contexto y capa, API REST con poem-openapi. Este fichero es
la puerta de entrada de cualquier agente de código (`CLAUDE.md` lo importa).

## Dónde está el detalle

Junto al código. Lee el que toque antes de cambiar algo en su directorio:

- `contextos/AGENTS.md`: los cuatro crates de un contexto, sus reglas y sus tests.
- `contextos/usuario/AGENTS.md` (con auth): las cuentas, los roles y quién llama.
- `contextos/correo/AGENTS.md` (con correos): los correos y sus plantillas.
- `presentacion/AGENTS.md`: el cableado, los binarios, el contrato de errores y la configuración.
- `presentacion/worker/AGENTS.md` (con eventos o tareas programadas): los consumidores y las tareas.
<!-- web -->
- `web/AGENTS.md`: el frontend.
<!-- /web -->

Y los procedimientos, cuando los necesites:

- `.claude/skills/generar-con-puerto/SKILL.md`: antes de generar o cambiar una entidad.
- `.claude/skills/verify/SKILL.md`: usar un cambio antes de darlo por terminado.
- `.claude/skills/actualizar-puerto/SKILL.md`: subir el proyecto de versión.

## Arquitectura

```
nucleo/                 objetos valor compartidos — sin E/S
contextos/<c>/          un contexto por entidad de puerto.toml, cuatro crates cada uno:
  dominio/              → dominio_<c>      modelos, objetos valor, errores, puertos de repositorio
  aplicacion/           → aplicacion_<c>   un fichero por caso de uso: params, trait, impl, tests
  infraestructura/      → infra_<c>        adaptadores: repositorios en memoria o de Postgres
  rest/                 → rest_<c>         HTTP: rutas, DTO, respuestas, mapeo de errores
presentacion/
  cableado/             GENERADO: construye los repositorios y casos de uso de cada contexto
  api/                  el binario: sondas de salud, el bootstrap generado, tu `app.rs`
migraciones/, migrador/ el SQL de toda la base de datos y su único `MIGRADOR` (proyectos `--db`)
```

Las dependencias solo apuntan hacia dentro, y Cargo las hace cumplir: `rest → aplicacion → dominio
→ nucleo`, `infraestructura → dominio`; solo `presentacion/*` depende de `infra_*`. Una referencia
entre entidades es una dependencia entre sus crates de dominio, así que las referencias nunca
forman un ciclo.

| Crate | Contiene | Nunca |
|---|---|---|
| `dominio_<c>` | el modelo, su tipo de id, los objetos valor, los errores, el puerto del repositorio | importa un driver de base de datos, un framework HTTP o un adaptador |
| `aplicacion_<c>` | los casos de uso: el contrato de cada uno y su implementación | sabe de HTTP o de almacenamiento |
| `infra_<c>` | los adaptadores que implementan los puertos del dominio | contiene reglas de negocio |
| `rest_<c>` | rutas, DTO, respuestas, mapeo de errores | expone un modelo de dominio en una respuesta |

**El runtime de Puerto.** Lo que comparten todos los proyectos de Puerto no se copia en ellos: es
un crate, declarado una vez en el `Cargo.toml` raíz (`[workspace.dependencies]`, en la misma minor
que la CLI `puerto`) y que cada miembro hereda con `{ workspace = true }`.

| Crate | Es dueño de | Lo importan |
|---|---|---|
| `puerto-nucleo` | `ErrorRepositorio` (con lo que falla todo puerto de repositorio), `PeticionPagina` / `Pagina<T>` (listas paginadas, límite máximo de 100) | todos los crates: `use puerto_nucleo::{Pagina, PeticionPagina, ErrorRepositorio};` |
| `puerto-web` | el servidor (`App`: tracing, CORS, apagado ordenado), `Config` (leída del entorno y de `.env`), las sondas `/health` y `/health/ready`, `RespuestaError`, las respuestas comunes (`respuestas`) | `rest_*` y `presentacion/api` |
| `puerto-sqlx` (proyectos `--db`) | el pool de Postgres, las migraciones en el arranque, el `ping` de disponibilidad, `mapear_error_sqlx` (error del driver → `ErrorRepositorio`) | `infra_*` y los binarios |

`puerto-nucleo` solo depende de `thiserror`, así que el dominio puede usarlo; `puerto-web` arrastra
poem y se queda en los crates REST y en el binario; `puerto-sqlx` arrastra sqlx y se queda en los
crates de infraestructura y en los binarios. No copies su código en el proyecto; actualízalos con
la CLI `puerto` (`puerto validar` avisa cuando se desfasan). Tus propios middleware y rutas van en
`presentacion/api/src/app.rs`, que ningún generador toca.

**Las rutas se sirven bajo `/api`**: `#[oai(path = "/productos")]` responde en
`GET /api/productos`. La Swagger UI está en `/` y las sondas en `/health` y `/health/ready`, sin
prefijo.

**El `lib.rs` de cada crate es plano**: un `pub mod` por fichero, sin `mod.rs`. Añadir un caso de
uso es una línea en el `lib.rs` del crate de aplicación más su fichero, y `puerto generar
caso-de-uso` escribe las dos cosas.

## `puerto.toml` es la fuente de verdad

Describe cada entidad, sus campos y casos de uso, y las funcionalidades del proyecto. La CLI
`puerto` genera a partir de él el código y el cableado, y `puerto validar` comprueba que los dos
siguen de acuerdo. **Antes de crear o cambiar una entidad, un campo, un caso de uso, un evento, un
correo, una tarea programada o una migración, lee `.claude/skills/generar-con-puerto/SKILL.md`**: qué
comando lo escribe, con qué opciones y la sintaxis de los campos.

### Lo generado y lo tuyo

| | Ficheros | Se cambian |
|---|---|---|
| **Se reescriben en cada ejecución**: no los edites a mano (`puerto validar` falla) | `presentacion/cableado/src/lib.rs`, `presentacion/api/src/generado/bootstrap.rs`, `contextos/<c>/dominio/src/eventos.rs`, `presentacion/worker/src/generado/registro.rs` | editando `puerto.toml` y ejecutando después el comando que los escribe (`generar bootstrap`, `generar evento`, `generar consumidor`) |
| **Los ficheros de la entidad**: son tuyos, pero `scaffold --forzar` (y `generar aplicacion\|repositorio\|presentacion --forzar`, los de su capa) los reescribe | los cuatro crates de un contexto: los casos de uso CRUD, el modelo, los errores, el repositorio, las rutas, los DTO, los mapeos, la madre, y sus `Cargo.toml` y `lib.rs` | editándolos; `--forzar` solo mientras sigan siendo lo que escribió el generador |
| **Parcheados**: se añade una línea y se conserva el resto | el `Cargo.toml` raíz (miembros, `[workspace.dependencies]`), `presentacion/{api,worker,cableado}/Cargo.toml` (los crates de un contexto), el `lib.rs` del crate de aplicación, `rutas.rs` (los campos de `Api<Entidad>`), `presentacion/worker/src/consumidores.rs`, `puerto.toml`, `presentacion/cableado/src/<contexto>/casos.rs` (cómo se construye cada caso de uso: una función más por caso de uso nuevo) | editándolos libremente; conserva las líneas que añadió Puerto |
| **Se escriben una vez**: tuyos desde el principio | `presentacion/api/src/app.rs` (tus middleware y rutas), la impl de un `generar caso-de-uso`, los ficheros de una transición (su método, su caso de uso, su ruta, su botón), los consumidores, los correos y sus plantillas, las migraciones, los ficheros de auth | editándolos |

<!-- web -->
Con `web/`: `web/src/generado/*`, `web/src/api/esquema.d.ts` y `docs/api/openapi.json` también se
reescriben (`generar bootstrap`, `task web:sync`); las pantallas de una entidad son ficheros suyos
como los demás; `web/src/rutas.tsx` (tus propias pantallas) es tuyo. El detalle, en
`web/AGENTS.md`.
<!-- /web -->

## Trabajar con Puerto

Primero genera; después escribe las reglas de negocio, empezando por el test. No escribas nunca el
cableado a mano: si el cableado, un `lib.rs` o `Api<Entidad>` necesitan una línea, la escribe un
comando. La excepción es `presentacion/cableado/src/<contexto>/casos.rs`, tuyo: ahí se le da a un
caso de uso una dependencia más (un campo en su `Impl` y la línea que lo construye; en sus tests,
la de `fn caso_de_uso`, que es el único sitio donde lo construyen). El crate que necesite, en el
`Cargo.toml` de `cableado`: Puerto lo conserva.

1. **Modélalo en el generador.** Una entidad nueva: `puerto generar scaffold <Nombre> -- …` con sus
   campos, objetos valor y enums. Un cambio de estado (cancelar, publicar, archivar):
   `puerto generar transicion <Entidad> <verbo>`, que solo deja por escribir la regla. Cualquier
   otra operación sobre una entidad: `puerto generar caso-de-uso <Entidad> <accion>`.
2. **Enumera los escenarios** antes del código: el camino feliz, la entrada vacía o inválida, los
   límites, los cambios de estado y la regresión que pida un arreglo. Si lo que pide la persona pasa
   por varios casos de uso o contextos («una clienta pide y el almacén lo prepara»), cuéntalo antes
   como un recorrido por la API entera en `presentacion/api/tests/recorridos.rs`: es el test que esa
   persona lee. Uno por historia, no por entidad.
3. **Rojo.** Una entidad generada con `scaffold` ya tiene tests de lo que generó; añade los tuyos al
   lado. `generar caso-de-uso` deja la impl en `todo!()`, unos `Params` de relleno y un test marcado
   `#[ignore = "escribe este test"]` en `contextos/<c>/aplicacion/src/<accion>.rs`: quita el
   `ignore`, escribe el test y míralo fallar.
4. **Verde.** Primero el dominio: los invariantes en el `validar` del modelo (lo llaman `new` y
   `actualizar`) o en un objeto valor (`contextos/<c>/dominio/`); si uno rechaza un valor por
   defecto de la madre, cámbialo en la madre: los tests generados toman de ahí sus valores. Después
   los `Params`, el trait y la impl del caso de uso, en un solo fichero.
5. **El endpoint, API primero.** `generar caso-de-uso` pone el caso de uso en `Api<Entidad>` pero no
   añade ninguna ruta: escribe `dto.rs`, el brazo de `errores.rs` de cada error
   nuevo (con su test), después el handler en `rutas.rs` y un test de ruta por cada código de estado
   (`contextos/AGENTS.md`).
6. **Comprueba.** Todo lo de *Comprueba antes de terminar*, y después un commit.

## Frontend (`web/`)

Una app React + daisyUI sobre Bun que habla con la API bajo `/api`. Es solo presentación: los
contenedores llaman a la API con su cliente tipado y las vistas pintan lo que reciben; las reglas
viven en el backend. `task web:lint` comprueba que una vista no llama a la API. Sus reglas
(carpetas, ficheros generados, tests) están en `web/AGENTS.md`.

La spec OpenAPI es el contrato entre las dos mitades: `docs/api/openapi.json`, exportada por un test
de `generado/bootstrap.rs`. **Después de un scaffold y después de tocar una ruta o un DTO, ejecuta
`task web:sync`** (vuelve a exportar la spec, regenera los tipos de red del frontend y formatea
`web/`) y haz commit de las dos cosas. Hasta entonces `task test` falla: ese fallo es la
comprobación de desfase.

## Convenciones

- **TDD.** Escribe primero el test que falla, y después el código mínimo. Nombres de test:
  `deberia_<resultado>_cuando_<escenario>`, con `// Preparar` / `// Actuar` / `// Comprobar`.
- **Los errores son códigos legibles por máquina** (`producto.no_encontrado`,
  `producto.validacion.titulo_vacio`), nunca frases. La API los devuelve en
  `RespuestaError.codigo`; los fallos de validación del dominio son `422`.
- **Logs:** `tracing` directamente, sin logger inyectado. El `ejecutar` de un caso de uso lleva
  `#[tracing::instrument(name = "<caso_de_uso>", skip_all, err(level = "warn"))]`: el span da
  nombre a los logs de lo que llama y registra su error una vez. No escribas líneas de inicio ni de
  fin, y nunca registres el contenido de una petición (son datos del usuario: por eso `skip_all`).
- **Nada de `unwrap()` / `expect()`** fuera de los tests.
- **API primero:** cambia `rutas.rs` + `dto.rs` (el contrato) antes que la implementación.

## Datos de ejemplo

`scripts/sembrar.sh` es tuyo: escribe ahí, con sus helpers (`peticion`, `crear` y, con auth,
`sesion`), las filas con las que quieres probar la app, y siémbralas con `task sembrar` con la API
en marcha.

## Actualizar Puerto

Cuando el usuario pide subir de versión, o `puerto validar` avisa de que el runtime es de otra:
sigue `.claude/skills/actualizar-puerto/SKILL.md`. Empieza por `puerto actualizar`, que no toca
código: dice los pasos y las guías de migración de cada versión.

## Entorno

Las herramientas (la toolchain de `rust-toolchain.toml`, `task` y lo que usan sus tareas) las da
devenv, en `devenv.nix`: `devenv shell`, o `direnv allow` una vez y se cargan al entrar en el
directorio. Las tareas están en `Taskfile.yml`: `task` las lista. Los servicios (la base de datos,
el correo, el proveedor de auth) corren en `docker-compose.yml`.

`.env` tiene las claves de cada máquina y no se lee: una clave que llega a una conversación ya no se
recupera. Qué variables hay lo dice `.env.example`; si hay que cambiar una, pídeselo a la persona. En
Claude Code lo impone `.claude/settings.json`; con su sandbox activado la regla alcanza también a la
API que arranques desde ahí, que no podría leer `.env`: ejecútala fuera de él.

## Comprueba antes de terminar

```bash
task comprobar          # todo: puerto validar, formato, lint y tests
task comprobar:rapido   # lo que no necesita contenedores ni más que unos segundos, mientras trabajas
```

`git push` ejecuta antes `task comprobar:rapido` (`.githooks/pre-push`, que activa `devenv shell`): si
falla, no sube nada. Arréglalo; `--no-verify` es decisión de una persona. En GitHub,
`.github/workflows/comprobar.yml` ejecuta `task comprobar` en cada push a `main` y en cada PR.

Un cambio que se nota desde fuera, además, se usa: `.claude/skills/verify/SKILL.md` dice cómo
arrancarlo, recorrerlo y enseñarlo.

`task comprobar` falla en el primer paso que no pasa, y dice cuál. No arregla nada ni escribe lo que
se genera: eso es tuyo, antes:

- `task format:fix`, si falla el formato.
<!-- web -->
- **Con `web/`:** `task web:sync` tras un scaffold o cualquier cambio de ruta o DTO, y commit de lo
  que escribió; hasta entonces fallan los tests por el desfase.
<!-- /web -->
<!-- sin-web -->
- **Tras un scaffold o cualquier cambio de ruta o DTO:** `task api:openapi`, y commit de
  `docs/api/openapi.json`, el contrato del que se genera un cliente de la API; hasta entonces
  fallan los tests por el desfase.
<!-- /sin-web -->
- **En un proyecto `--db`:** `task sqlx:migrate && task sqlx:prepare` tras cambiar una consulta o una
  migración, y commit de `.sqlx/`. `task comprobar` arranca los contenedores y aplica las migraciones
  pendientes; `task test`, a solas, los necesita arrancados (`task docker-compose:up`).

`rust-toolchain.toml` fija la versión de Rust: clippy gana lints entre versiones, así que una
toolchain fijada es lo que hace que `task lint` dé la misma respuesta en todas las máquinas.

## Cómo se trabaja aquí

**Haz un commit por pieza.** Termina un caso de uso (o un arreglo), deja `task comprobar` en verde,
haz commit y empieza el siguiente. Una regla como «pasos pequeños» que no está atada a
nada comprobable no se cumple; un commit por pieza se ve en `git log`.

**Dónde tiene que leer el diff una persona**: calibra según lo que perdona el sistema cuando el
código está mal:

- **Nivel 1: falla en silencio, despacio o caro.** Un juego de tests en verde no basta; una persona
  lee el diff entero antes del commit: las migraciones SQL (sobre todo las destructivas), todo lo
  que toque dinero u otra aritmética de la que dependa el negocio, las comprobaciones de
  autenticación y autorización, las reglas de unicidad o deduplicación, los datos que cruzan la
  frontera de un inquilino o de un cliente.
- **Nivel 2: falla de forma ruidosa y reversible.** Bastan las comprobaciones de arriba: el mapeo
  DTO ↔ dominio, los adaptadores cubiertos por tests de integración reales, las consultas de solo
  lectura, la documentación.

Un cambio que toca los dos niveles es de Nivel 1.

**Deja las decisiones por escrito.** Cuando una decisión de diseño se apoya en un contexto que no
está en el código, regístralo (una ADR en `docs/adr/` o un cambio en estos ficheros) para que la
siguiente sesión herede el motivo en vez de volver a deducirlo o de deshacerlo.
