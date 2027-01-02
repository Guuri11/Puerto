# {{project-name}}

_Cuenta aquí, en dos líneas, qué hace esta aplicación y para quién._

Está hecha con [Puerto](https://puerto-rs.vercel.app): una API REST en Rust, con un módulo por cada cosa
<!-- web -->
de la que se ocupa, y una web en React que la usa.
<!-- /web -->
<!-- sin-web -->
de la que se ocupa.
<!-- /sin-web -->

## Arrancarla

Necesitas [devenv](https://devenv.sh), que instala las demás herramientas en las versiones del proyecto, y
Docker si hay un `docker-compose.yml`.

```bash
devenv shell              # las herramientas (o `direnv allow`, una vez)
cp -n .env.example .env   # tu configuración; no se sube al repositorio
<!-- db -->
task sqlx:migrate && task sqlx:prepare   # la base de datos: la primera vez, y al cambiar una migración o una consulta
<!-- /db -->
task run                  # la API, en http://localhost:8080
<!-- web -->
task web:dev              # en otra terminal: la web, en http://localhost:5173
<!-- /web -->
```

## El día a día

| Quiero… | Comando |
|---|---|
| ver todas las tareas | `task` |
| ver qué hay en el proyecto y generar desde un formulario | `puerto` |
| algo nuevo que guardar, con su API | `puerto generar scaffold Producto -- nombre:String precio:i64` |
| un campo más en algo que ya existe | `puerto generar campo Producto -- stock:i64` |
| una operación que no es crear, leer, cambiar ni borrar | `puerto generar caso-de-uso Producto publicar_producto` |
| saber qué cambiaría un comando, sin escribir nada | `puerto generar --simular …` |
| deshacer lo último que generaste | `puerto deshacer` |
<!-- web -->
| que la web vea un cambio de la API | `task web:sync` |
<!-- /web -->
<!-- sin-web -->
| actualizar el contrato de la API (`docs/api/openapi.json`) | `task api:openapi` |
<!-- /sin-web -->
| comprobarlo todo antes de subirlo | `task comprobar` |

Hay más, contado paso a paso, en [¿Qué quieres hacer?](https://puerto-rs.vercel.app/docs/start/recetas/).

## Dónde está cada cosa

- `contextos/<entidad>/`: casi todo lo que vas a tocar. Las reglas de negocio, en `dominio/src/modelo.rs`; cada
  operación, en un fichero de `aplicacion/src/`; las rutas, en `rest/src/rutas.rs`.
<!-- web -->
- `web/`: las pantallas. Las de cada entidad, en `web/src/contextos/<entidad>/`; los colores y el nombre, en
  `web/src/marca/`.
<!-- /web -->
<!-- db -->
- `migraciones/`: el SQL de la base de datos. Una migración aplicada no se cambia: se añade otra.
<!-- /db -->
- `presentacion/`: los programas que se arrancan y cómo se conecta todo.
- `puerto.toml`: la lista de lo que hay. La leen los generadores.

Un fichero que empieza con el aviso `GENERADO` lo reescribe Puerto: no lo edites. Lo demás es tuyo.

## Más

- [La documentación de Puerto](https://puerto-rs.vercel.app/docs/).
- `AGENTS.md`: las convenciones del proyecto. Están escritas para un agente, pero valen igual para ti.
- `puerto generar snippets --ide vscode` (o `zed`): atajos para tu editor.
- `puerto actualizar`: qué hacer para pasar a una versión nueva de Puerto.
