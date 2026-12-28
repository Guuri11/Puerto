# Instrucciones para agentes de IA

Un backend en Rust generado por [Puerto](https://github.com/Guuri11/Puerto): DDD + hexagonal
(puertos y adaptadores), un crate por contexto y capa, API REST con poem-openapi. Aquí está lo que
hace falta en cualquier sesión; el resto, donde se usa.

## Dónde está el detalle

Junto al código. Lee el que toque antes de cambiar algo en su directorio:

- `contextos/AGENTS.md`: los cuatro crates de un contexto, sus reglas y sus tests.
- `contextos/usuario/AGENTS.md` (con auth): las cuentas, los roles y quién llama.
- `contextos/correo/AGENTS.md` (con correos): los correos y sus plantillas.
- `presentacion/AGENTS.md`: el cableado, los binarios, el contrato de errores y la configuración.
- `presentacion/worker/AGENTS.md` (con eventos o tareas programadas): los consumidores y las tareas.
<!-- web -->
- `web/AGENTS.md`: el frontend, que es solo presentación: las reglas viven en el backend.
<!-- /web -->

Y los procedimientos, cuando los necesites:

- `.claude/skills/generar-con-puerto/SKILL.md`: **antes de crear o cambiar** una entidad, un campo, un
  caso de uso, un evento, un correo, una tarea programada o una migración. Qué comando lo escribe,
  sus opciones y la sintaxis de los campos.
- `.claude/skills/verify/SKILL.md`: usar un cambio que se nota desde fuera antes de darlo por
  terminado.
- `.claude/skills/actualizar-puerto/SKILL.md`: subir de versión, cuando lo pidan o cuando `puerto
  validar` avise de que el runtime es de otra.

## Arquitectura

```
nucleo/                 objetos valor compartidos — sin E/S
contextos/<c>/          un contexto por entidad de puerto.toml (o varias, `contexto`), cuatro crates cada uno:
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
entre entidades es una dependencia entre sus crates de dominio, así que nunca forman un ciclo.

**El runtime de Puerto** son crates, no código copiado: `puerto-nucleo` (los errores de repositorio y
las páginas; lo usa el dominio), `puerto-web` (el servidor, la configuración, las respuestas) y
`puerto-sqlx` (el pool, las migraciones, los errores del driver). No copies su código aquí: así un
arreglo suyo llega con `cargo update`.

**Las rutas se sirven bajo `/api`**: `#[oai(path = "/productos")]` responde en
`GET /api/productos`. La Swagger UI está en `/`, y las sondas, en `/health` y `/health/ready`.

## Lo generado y lo tuyo

`puerto.toml` es la fuente de verdad: describe cada entidad, sus campos y casos de uso, y las
funcionalidades del proyecto. La CLI `puerto` genera a partir de él el código y el cableado, y
`puerto validar` comprueba que siguen de acuerdo.

| | Ficheros | Se cambian |
|---|---|---|
| **Se reescriben en cada ejecución** | los que empiezan por un aviso de «generado»: el `lib.rs` de `cableado`, `generado/bootstrap.rs`, `eventos.rs`, `generado/registro.rs` | en `puerto.toml`, y después `puerto generar bootstrap`. Un cambio a mano se pierde: `puerto validar` falla y dice dónde va |
| **Parcheados**: ganan una línea y conservan el resto | los `Cargo.toml`, el `lib.rs` de cada crate de aplicación, `rutas.rs`, `cableado/src/<c>/casos.rs`, `puerto.toml` | a mano, sin quitar las líneas de Puerto |
| **De la entidad**: tuyos, salvo que uses `--forzar` | el resto de los cuatro crates de su contexto | a mano; `--forzar` los reescribe y pierde lo tuyo |
| **Se escriben una vez** | `presentacion/api/src/app.rs` (tus middleware y rutas), los casos de uso y las transiciones que añades, los consumidores, los correos, las migraciones, auth | a mano |

## Trabajar con Puerto

Primero genera; después escribe las reglas de negocio, empezando por el test. El cableado no se
escribe a mano: si un `lib.rs` o `Api<Entidad>` necesitan una línea, la escribe un comando. La
excepción es `presentacion/cableado/src/<contexto>/casos.rs`, donde se le da a un caso de uso una
dependencia más.

1. **Modélalo en el generador**, con la skill `generar-con-puerto`: una entidad (`scaffold`), un cambio
   de estado (`transicion`) o cualquier otra operación (`caso-de-uso`).
2. **Enumera los escenarios** antes del código: el camino feliz, la entrada vacía o inválida, los
   límites, los cambios de estado y la regresión que pida un arreglo. Si lo que pide la persona pasa
   por varios casos de uso o contextos («una clienta pide y el almacén lo prepara»), cuéntalo antes
   como un recorrido por la API entera en `presentacion/api/tests/recorridos.rs`: es el test que esa
   persona lee. Uno por historia, no por entidad.
3. **Rojo.** Escribe el test y míralo fallar.
4. **Verde.** Primero el dominio: los invariantes, en el `validar` del modelo o en un objeto valor.
   Después, el caso de uso.
5. **El endpoint, API primero:** `dto.rs`, el error nuevo en `errores.rs`, el handler en `rutas.rs` y
   un test de ruta por cada código de estado.
6. **Comprueba**, y haz un commit.

## Convenciones

- **TDD.** Nombres de test: `deberia_<resultado>_cuando_<escenario>`, con `// Preparar` /
  `// Actuar` / `// Comprobar`.
- **Los errores son códigos legibles por máquina** (`producto.no_encontrado`), nunca frases: el
  texto lo pone quien los enseña. Los fallos de validación del dominio son `422`.
- **Nunca registres el contenido de una petición**: son datos del usuario. Los logs van con
  `tracing`, y el span de un caso de uso lleva `skip_all`.
- **Nada de `unwrap()` / `expect()`** fuera de los tests.

## Entorno

Las herramientas las da devenv (`devenv.nix`): `devenv shell`, o `direnv allow` una vez y se cargan al
entrar en el directorio. Las tareas están en `Taskfile.yml` (`task` las lista), y los servicios, en
`docker-compose.yml`. `task sembrar` escribe los datos de ejemplo de `scripts/sembrar.sh`, que es tuyo.

`.env` tiene las claves de cada máquina y no se lee: una clave que llega a una conversación ya no se
recupera. Qué variables hay lo dice `.env.example`; si hay que cambiar una, pídeselo a la persona. En
Claude Code lo impone `.claude/settings.json`; con su sandbox activado la regla alcanza también a la
API que arranques desde ahí, que no podría leer `.env`: ejecútala fuera de él.

## Comprueba antes de terminar

```bash
task comprobar          # todo: puerto validar, formato, lint y tests; falla en el primer paso que no pasa
task comprobar:rapido   # lo que no necesita contenedores ni más que unos segundos, mientras trabajas
```

`git push` ejecuta antes `task comprobar:rapido` (`.githooks/pre-push`): si falla, no sube nada.
Arréglalo; `--no-verify` es decisión de una persona. En GitHub, `.github/workflows/comprobar.yml` lo
comprueba todo. Lo que se genera lo escribes tú antes, y va en el commit:

- `task format:fix`, si falla el formato. `task lint` no admite avisos.
<!-- web -->
- `task web:sync`, tras un scaffold o cualquier cambio de ruta o DTO: la especificación OpenAPI y los
  tipos del frontend. Hasta entonces fallan los tests.
<!-- /web -->
<!-- sin-web -->
- `task api:openapi`, tras un scaffold o cualquier cambio de ruta o DTO: `docs/api/openapi.json`, el
  contrato del que se genera un cliente de la API. Hasta entonces fallan los tests.
<!-- /sin-web -->
- Con `--db`, `task sqlx:migrate && task sqlx:prepare` tras cambiar una consulta o una migración
  (`.sqlx/`). `task test`, a solas, necesita los contenedores arrancados: `task docker-compose:up`.

## Cómo se trabaja aquí

**Un commit por pieza.** Termina un caso de uso (o un arreglo), deja `task comprobar` en verde, haz
un commit y empieza el siguiente: así una persona puede revisar cada paso.

**Dónde tiene que leer el diff una persona**, según lo que perdona el sistema si está mal:

- **Nivel 1: falla en silencio, despacio o caro.** Que los tests pasen no basta; una persona lo lee
  entero antes del commit: las migraciones SQL, el dinero y cualquier aritmética de la que dependa el
  negocio, la autenticación y la autorización, la unicidad y los datos que cruzan la frontera de un
  cliente.
- **Nivel 2: falla con ruido y se puede deshacer.** Bastan las comprobaciones: el mapeo de los DTO, los
  adaptadores con tests de integración, las consultas de solo lectura, la documentación.

Un cambio que toca los dos es de Nivel 1.

**Deja las decisiones por escrito.** Si una se apoya en algo que no está en el código, regístrala (una
ADR en `docs/adr/`, o el `AGENTS.md` que toque): la siguiente sesión hereda el motivo en vez de
volver a deducirlo o deshacerlo.
