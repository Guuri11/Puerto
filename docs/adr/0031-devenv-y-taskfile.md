# 0031 — Las herramientas con devenv, las tareas con Taskfile

**Estado:** Aceptada (2026-11-27). Especificación: `PLAN.md` § Fase 34.

## Contexto

Un proyecto generado traía un `Makefile` con sus tareas y un target `setup` que instalaba con
`cargo install` lo que esas tareas necesitan (cargo-nextest, cargo-audit, sqlx-cli). Bun, Docker, la
toolchain de `rust-toolchain.toml` y, con Kafka, cmake y las cabeceras de curl, se los buscaba cada
uno. Make tampoco es un buen lenguaje de tareas: los colores pedían escapes que `sh` no interpreta
igual en todas partes, un parámetro se comprobaba a mano en cada receta, `.env` se cargaba con
`set -a; . ./.env` en las que lo necesitaban y añadirle un requisito a un target de la plantilla
desde un generador (`run: docker-compose/up`) dependía de que Make junte dos líneas con el mismo
target. `~/digitalia-dev`, el otro proyecto de Sergio, ya resuelve las dos cosas: devenv da las
herramientas y Taskfile las tareas.

## Decisión

- **`Taskfile.yml` sustituye al `Makefile`.** Las mismas tareas, con `:` en vez de `/`
  (`task test:dominio`, `task web:sync`). Lo que Make hacía a mano lo hace Task: `requires: vars`
  para los parámetros, `dotenv` donde se lee `.env`, `preconditions` con su mensaje, `deps` para lo
  que antes era un requisito y `prompt:` para lo destructivo (`task --yes db:reiniciar` no pregunta;
  sustituye a `CONFIRM=DESTRUIR`). `task auth:token` toma la cuenta después de `--`, no de una
  variable: Task expone el entorno de la shell como variables, y un `EMAIL` puesto no es la cuenta
  que se pide.
- **Los generadores añaden tareas al final de `tasks:`**, que es la última clave del fichero, como
  antes añadían targets al final del `Makefile`: es texto, no se reescribe el YAML (se perderían los
  comentarios). Un requisito nuevo de una tarea es una línea `deps: [docker-compose:up]`, una sola
  vez aunque lo pidan `--db` y auth. Las tareas solo de web van entre los marcadores del `AGENTS.md`
  (`# <!-- web -->`), y `--sin-web` las quita.
- **devenv da las herramientas, no los servicios.** `devenv.nix` instala la toolchain que fija
  `rust-toolchain.toml` (`languages.rust.toolchainFile`, sobre rust-overlay: la versión sigue en un
  solo sitio, ADR-0009), `go-task`, cargo-nextest, cargo-audit y, según el proyecto, bun, sqlx-cli y
  lo que pide librdkafka. Postgres, Mailpit, Keycloak y Redpanda siguen en `docker-compose.yml`: los
  tests de Puerto contra ellos (`make test/db`, `make test/auth`), las pistas de arranque y el
  `docker compose exec` de `auth:conceder` dependen de compose, y moverlos a `services.*` de devenv
  no aporta nada que justifique ese cambio. `.envrc` carga el entorno con direnv.
- **El repositorio de Puerto no cambia**: su `Makefile` y sus targets (`make test/full`…) se quedan.

## Consecuencias

- Quien no usa nix necesita Task y lo demás por su cuenta, como antes necesitaba make; el binario se
  llama `go-task` en Arch y Fedora (donde `task` es Taskwarrior). Las tareas que llaman a otra usan
  `task:` dentro del Taskfile, nunca `task` desde la shell; `scripts/sembrar.sh` sí llama a `task`,
  que es el nombre que da devenv.
- Los tests de Puerto ejecutan Task (`go-task` o `task`, el que haya) y CI lo instala.
- Un proyecto de una versión anterior conserva su `Makefile`; nada lo migra (no hay proyectos
  generados en uso).
