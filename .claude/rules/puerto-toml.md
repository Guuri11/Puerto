---
paths:
  - "crates/cli/src/puerto_toml.rs"
  - "crates/cli/src/validation.rs"
  - "crates/cli/src/main.rs"
  - "crates/cli/src/commands/**"
  - "crates/cli/src/generators/**"
  - "**/puerto.toml"
---

# puerto.toml — Esquema y derivación de identificadores

## Esquema

```toml
[proyecto]
nombre = "mi-app"        # nombre del proyecto (con guiones; es el nombre del binario)
web = true               # hay frontend web/ — lo pone `puerto nuevo`, ausente con --sin-web
db = true                # SQLx/Postgres — lo pone `puerto nuevo --db`
eventos = "db"           # eventos de dominio: "db" | "kafka"; ausente = ninguno. Exige db = true
auth = "oidc"            # auth (ADR-0021): "oidc" | "local"; ausente = ninguna. "local" exige db = true
portada = true           # un SaaS con portada pública en / (ADR-0028): `puerto nuevo --portada`. Exige web
ruta_app = "/panel"      # dónde va la app bajo la portada (`--ruta-app`); solo con portada
notificaciones = true    # la bandeja de cada usuario (Fase 41.4, `puerto generar notificaciones`).
                         # Exige auth y eventos

[[entidad]]
nombre = "Producto"      # nombre de la entidad en PascalCase
casos_de_uso = ["obtener_producto", "listar_productos"]   # acciones en snake_case. Con esos dos es una
                         # entidad CRUD (46.2); crear/actualizar/borrar, los que diga esta lista
                         # (`scaffold --sin borrar` lo deja fuera; se recupera añadiéndolo y --forzar)
db = true                # opcional — omitido: en memoria; true: SQLx/Postgres
eventos = ["producto_publicado"]   # opcional, proyectos con eventos: eventos propios además de los
                                   # CRUD creado/actualizado/borrado — snake_case, únicos, no CRUD
transiciones = ["cancelar"]      # opcional (27.12, `generar transicion`): verbos; cada uno es el método
                                 # dominio/src/<verbo>.rs, el caso de uso <verbo>_<entidad> (también en
                                 # casos_de_uso) y la ruta rest/src/<verbo>_<entidad>.rs con su Api<Caso>,
                                 # que bootstrap.rs monta junto a Api<Entidad> (sin campo en ella)
propietario = "comprador_id"     # opcional (27.18, `--propietario`, proyectos con auth): el Uuid de quien
                                 # es cada fila; crear lo pone (actor.id_usuario), obtener/actualizar/borrar
                                 # dejan pasar al propietario o a quien tiene los roles de la ruta (que
                                 # comprueba el caso de uso, no la ruta); listar (36.2) da las suyas, o
                                 # todas a quien tiene esos roles
solo_rol = ["actualizar_entrada"] # opcional (28.2, `--solo-rol`, con propietario): casos de uso que solo
                                 # alcanza su rol (en `roles`); el propietario no pasa y la ruta conserva
                                 # su #[requiere_rol]. obtener/listar/actualizar/borrar o una transición
                                 # con ruta
internos = ["agotar_producto"]   # opcional (27.13, `--interno`): casos de uso sin ruta — sus Params sin
                                 # actor, sin campo en Api<Entidad>, una transición sin Api<Caso> ni
                                 # botón; cableado los construye. Ni CRUD, ni publicos, ni roles
unicos = [["jugador_id", "partido_id"]]   # opcional: un único sobre varios campos (`--unico a,b`) →
                                 # CREATE UNIQUE INDEX <tabla>_<a>_<b>_key … WHERE borrado = false; el
                                 # repositorio en memoria también lo comprueba. Dos o más campos propios,
                                 # sin Option/Vec/HashMap. Un re-scaffold sin --unico conserva el del bloque
orden = ["-puntos", "nombre"]    # opcional: el orden de la lista (`--orden=-puntos,nombre`; `-`, descendente),
                                 # después `creado_en DESC, id`. Campos propios sin Vec/HashMap, ficheros ni
                                 # compuestos; las filas sin valor de un Option, al final en los dos
                                 # sentidos (52.4).
                                 # En memoria, el mismo orden (los textos, por bytes)
publicos = ["listar_productos"]    # opcional, proyectos con auth: rutas sin BearerAuth
roles = { crear_producto = ["admin"] }   # opcional, proyectos con auth: #[requiere_rol] por ruta.
                                 # Las claves son casos de uso de la entidad, nunca también
                                 # publicos; los roles casan con [a-z][a-z0-9_:-]*; dos roles en un
                                 # caso de uso: se exigen los dos. Es lo que escribió scaffold:
                                 # rutas.rs es del usuario desde entonces (`puerto validar` lo
                                 # comprueba de forma textual)

[[consumidor]]                   # proyectos con eventos: un consumidor del worker (ADR-0018 § 5)
nombre = "avisar_producto_nuevo" # snake_case, único → presentacion/worker/src/consumidores/avisar_producto_nuevo.rs
eventos = ["producto_creado", "producto_publicado"]   # cada uno declarado por alguna entidad (CRUD o propio)

[[correo]]                       # un correo (ADR-0020) — solo el cableado, su contenido está en sus ficheros
nombre = "bienvenida"            # snake_case, único → contextos/correo/{dominio,infraestructura}/src/bienvenida.rs
tras = ["cliente_creado"]        # opcional, proyectos con eventos: el worker lo envía tras estos eventos

[[tarea_programada]]             # proyectos con db: una tarea programada del worker (ADR-0036)
nombre = "recordar_pedidos"      # snake_case, único (ni un consumidor) → presentacion/worker/src/tareas_programadas/recordar_pedidos.rs
cron = "0 9 * * 1-5"             # 5 campos: minuto hora día mes día-de-la-semana
zona = "Europe/Madrid"           # opcional: la zona IANA en la que se lee el cron; sin ella, UTC

[[herramienta]]                  # proyectos con auth = "local": lo que un asistente puede hacer (ADR-0044)
nombre = "completar_tarea"       # snake_case, único → presentacion/api/src/herramientas/completar_tarea.rs
efecto = "cambiar"               # "leer" | "cambiar" | "confirmar"; "leer" no vale con un caso de uso que escribe
usa = ["listar_mis_tareas", "actualizar_tarea"]   # declarados por una sola entidad y no internos: de sus
                                 # rutas salen los roles que pide, en cada `generar bootstrap`

[[entidad.campos]]
nombre = "nombre"        # nombre del campo en snake_case
tipo = "String"          # tipo Rust del registro de tipos

[[entidad.campos]]
nombre = "precio"
tipo = "i64"

[[entidad.campos]]
nombre = "sku"
tipo = "String"
unico = true             # índice único en la base de datos
# por_defecto = "Pendiente"   # 27.17 (`--por-defecto campo=valor`): lo pone `crear` — fuera de
                         # PeticionCrear y ParamsCrear; actualizar lo cambia. Una variante o un literal
# generado = true        # 27.17 (`--generado campo`): un String único (o su VO, no enum) que inventa
                         # `<Entidad>::generar_<campo>()` (dominio/src/generados.rs); fuera de las dos
                         # peticiones, y actualizar lo conserva. Con `por_defecto` (50.3), de
                         # cualquier tipo que lo admita y no único: empieza en él y solo lo cambian
                         # los métodos de la entidad (un estado con transiciones)
# privado = true         # proyectos con auth, campos de texto (String, Option<String>, su objeto valor
                         # no enum): `Option` en Dto<Entidad>; una ruta pública recibe
                         # `auth: BearerAuthOpcional` y sin sesión responde from_dominio_publico (el
                         # campo, ausente). En la CLI, --privado email,telefono

[[entidad.campos]]
nombre = "descripcion"
tipo = "Option<String>"  # campo nullable
# ejemplo = "3"          # opcional (28.3, `scaffold --ejemplo campo=valor`): el valor válido de los tests
                         # de un campo con objeto valor local (String no vacío, i64, f64 o bool)
# etiqueta = "Resumen"   # opcional (27.5): lo que dicen las pantallas; sin ella, el nombre con sus
                         # tildes (`naming::etiqueta`: anio → Año, codigo_postal → Código postal).
                         # Sin comillas, `\` ni saltos de línea
# textos = { AlaVenta = "A la venta" }   # opcional, objetos valor enum (27.9; `scaffold --textos
                         # 'estado.AlaVenta=A la venta'`, 28.4; en web/src/generado/textos.ts): lo que se lee de cada
                         # variante; sin él, su nombre en palabras (EnRevision → En revisión)

[[entidad.campos]]
nombre = "etiquetas"
tipo = "Vec<String>"     # campo array

[[entidad.campos]]
nombre = "cliente_id"
tipo = "Uuid"            # "Option<Uuid>" para una referencia opcional; "Vec<Uuid>" para un conjunto
                         # (Fase 32, etiquetas:vec:ref:Etiqueta: la tabla intermedia pedidos_etiquetas)
referencia = "Cliente"   # ADR-0022: otra entidad CRUD declarada, esta si es opcional (Fase 29:
                         # padre_id:ref:opt:Categoria) o, en proyectos con auth, Usuario (Fase 30:
                         # responsable_id:ref:Usuario; ni Me ni Auth), sin objeto_valor; en la CLI cliente_id:ref:Cliente,
                         # revisor_id:ref:opt:Cliente. scaffold la rechaza hasta que el objetivo tiene
                         # código, y si cierra un ciclo entre contextos o
                         # entre entidades de uno
```

Los objetos valor (`objeto_valor`, `clase_objeto_valor`, `variantes`, `[[objeto_valor]]`), en
`value_objects.md`.

- Un bloque `[[entidad]]` por entidad DDD; cada una es un contexto (`contextos/<snake>/`) salvo con
  `contexto = "pedido"` (`scaffold`/`dominio --contexto pedido`, ADR-0043): va en un módulo de los crates
  de ese contexto. Si es su propio nombre, no se escribe. No se mueve con un re-scaffold; `puerto
  validar` lo comprueba (el nombre, los módulos que chocan, los ciclos entre contextos)
- `nombre` es el PascalCase canónico — todos los demás identificadores salen de él
- Las entradas de `casos_de_uso` son acciones en snake_case — coinciden con el nombre del fichero y
  del módulo
- `db = true` → `RepositorioProductoPostgres` + `fila.rs`; ausente/false →
  `RepositorioProductoEnMemoria`
- `[[entidad.campos]]` es una lista opcional de campos con tipo. Si falta o está vacía, la entidad
  lleva por defecto `nombre: String`
- El `nombre` de un campo es snake_case válido (minúsculas, dígitos y guiones bajos; no empieza por
  dígito)
- El `tipo` de un campo tiene que estar en el registro de tipos — `puerto validar` lo comprueba
- `unico = true` genera un índice único **parcial** (`… WHERE borrado = false`, solo SQL): las
  filas se borran de forma lógica, así que una fila borrada no retiene su valor. No se combina con
  `Option<T>` (`puerto validar` avisa)
- En proyectos `--db` se rechazan los nombres de campo que son palabras reservadas de PostgreSQL
  (`desc`, `order`, `user`, `select`, …): son nombres de columna sin comillas. También los nombres
  de campo duplicados
- `HashMap<String, String>` es una columna `JSONB`; el campo de `Fila<Entidad>` es
  `sqlx::types::Json<HashMap<String, String>>` y el `SELECT` del repositorio sobrescribe su tipo
- Lo gestiona la CLI de Puerto — no añadas entidades a mano salvo que luego ejecutes
  `puerto generar bootstrap`

### Sintaxis de los campos en la CLI

```bash
puerto generar scaffold Producto -- nombre:String precio:i64! sku:String
```

- Los campos van como argumentos tras `--`, en formato `nombre:Tipo`
- Un `!` tras el tipo marca el campo como `unico = true` (p. ej. `sku:String!`)
- Los analiza `parse_field_arg()` en `puerto_toml.rs`
- Se validan contra el registro de tipos antes de que scaffold siga

---

## Registro de tipos

| Tipo Rust | Tipo SQL | OpenAPI | Por defecto (tests) |
|-----------|----------|---------|---------------------|
| `String` | `TEXT` | `string` | `"example"` |
| `i64` | `BIGINT` | `integer(int64)` | `42` |
| `bool` | `BOOLEAN` | `boolean` | `true` |
| `f64` | `DOUBLE` | `number(double)` | `1.5` |
| `Uuid` | `UUID` | `string(uuid)` | `Uuid::new_v4()` |
| `DateTime<Utc>` | `TIMESTAMPTZ` | `string(date-time)` | `Utc::now()` |
| `Option<String>` | `TEXT` (nullable) | `string?` | `None` |
| `Option<i64>` | `BIGINT` (nullable) | `integer(int64)?` | `None` |
| `Option<bool>` | `BOOLEAN` (nullable) | `boolean?` | `None` |
| `Option<f64>` | `DOUBLE` (nullable) | `number(double)?` | `None` |
| `Option<Uuid>` | `UUID` (nullable) | `string(uuid)?` | `None` |
| `Option<DateTime<Utc>>` | `TIMESTAMPTZ` (nullable) | `string(date-time)?` | `None` |
| `Vec<String>` | `TEXT[]` | `array[string]` | `vec![]` |
| `Vec<i64>` | `BIGINT[]` | `array[integer]` | `vec![]` |
| `HashMap<String, String>` | `JSONB` | `object` | `HashMap::new()` |
| `Option<Fichero>` | `JSONB` (nullable) | `DtoFichero?` | `None` — solo `foto:fichero` (Fase 38) |
| `Vec<Fichero>` | `JSONB NOT NULL DEFAULT '[]'` | `array[DtoFichero]` | `vec![]` — solo `anexos:vec:fichero` |

### Campos de sistema (siempre presentes)

Toda entidad los lleva — **no** se añaden a `campos`:

```rust
pub id: IdProducto,        // el newtype del id de la entidad sobre un Uuid — ver architecture.md § Ids tipados
pub creado_en: DateTime<Utc>,
pub actualizado_en: DateTime<Utc>,
pub borrado: bool,
pub borrado_en: Option<DateTime<Utc>>,
pub leido_en: Option<DateTime<Utc>>,   // no es una columna: el actualizado_en con el que se leyó (ADR-0042)
```

En el JSON, `creadoEn`, `actualizadoEn`…

### Resolución de tipos

`resolve_type(field_type: &str) -> Result<&TypeMapping, Error>` en `generators/types.rs`:
- Busca el tipo en el registro
- Devuelve un `TypeMapping` con `rust_type`, `sql_type`, `sql_nullable`, `openapi_type`,
  `openapi_format`, `default_expr`, `needs_import`
- Un tipo desconocido da un error que lista todos los tipos válidos

`validate_fields(fields: &[Field]) -> Result<(), Vec<String>>` valida todos los campos de una vez.

`literal_import(field) -> Option<&'static str>` devuelve el import que necesita un *literal* del
campo (`chrono::Utc` para `Utc::now()`), a diferencia de `TypeMapping::needs_import`, que es lo que
necesita nombrar el *tipo* del campo.

---

## Tabla de derivación

Con `nombre = "LineaPedido"` y `casos_de_uso = ["crear_linea_pedido", "listar_lineas_pedido"]`:

| Identificador     | Valor                               | Dónde se usa                               |
| ----------------- | ----------------------------------- | ------------------------------------------ |
| `pascal`          | `LineaPedido`                       | Nombres de structs                         |
| `snake`           | `linea_pedido`                      | Contexto, ficheros, módulos, variables     |
| `plural`          | `lineas_pedido`                     | Tabla SQL, rutas REST (`/lineas_pedido`)   |
| `plural_pascal`   | `LineasPedido`                      | Comentarios, tipos `ListarLineasPedido…`   |
| contexto          | `contextos/linea_pedido/`           | Los cuatro crates del contexto             |
| crates            | `dominio_linea_pedido`, `aplicacion_linea_pedido`, `infra_linea_pedido`, `rest_linea_pedido` | `[workspace.dependencies]`, `use` |
| `uc`              | `crear_linea_pedido`                | Campo del caso de uso, nombre del fichero  |
| `uc_pascal`       | `CrearLineaPedido`                  | El trait del caso de uso                   |
| impl              | `CrearLineaPedidoImpl`              | Implementación (aplicación)                |
| params            | `ParamsCrearLineaPedido`            | Struct de entrada                          |
| doble             | `MockCrearLineaPedido`              | `aplicacion_<c>::<uc>::dobles`             |
| id                | `IdLineaPedido`                     | El id tipado                               |
| props / error     | `PropsLineaPedido`, `ErrorLineaPedido` | Modelo, errores                         |
| repositorio       | `RepositorioLineaPedido`            | Puerto del dominio                         |
| adaptadores       | `RepositorioLineaPedidoEnMemoria`, `RepositorioLineaPedidoPostgres` | Infraestructura |
| fila              | `FilaLineaPedido`                   | `infra_<c>/src/fila.rs`                    |
| madre             | `MadreLineaPedido`                  | `dominio_<c>::pruebas::madres`             |
| api / dto         | `ApiLineaPedido`, `DtoLineaPedido`, `DtoPaginaLineaPedido` | REST              |
| petición         | `PeticionCrearLineaPedido`          | REST                                       |
| eventos           | `EventoLineaPedido`, `SnapshotLineaPedido`, `linea_pedido_creado`, `LINEA_PEDIDO_CREADO` | Proyectos con eventos |

### Reglas de derivación

```
pascal    = PascalCase(nombre)                     // "LineaPedido"
snake     = pascal_to_snake(pascal)                // "linea_pedido"
plural    = pluralize(snake)                       // "lineas_pedido"
uc        = casos_de_uso[i]                        // "crear_linea_pedido"
uc_pascal = PascalCase(uc)                         // "CrearLineaPedido"
```

`PascalCase` parte por `_` y `-`, pone en mayúscula cada palabra y las une:

- `"linea_pedido"` → `"LineaPedido"`
- `"crear-producto"` → `"CrearProducto"`

`pluralize` (`generators/naming.rs`) pluraliza en castellano y flexiona la **primera** palabra, el
núcleo de un nombre castellano (`linea_pedido` → `lineas_pedido`): `z` → `ces`
(`lapices`); `l`, `r`, `n`, `d`, `j`, `s`, `x`, `y`, `ch` → `es` (`ciudades`, `leyes`, `paises`); vocal u otra
consonante → `s` (`productos`, `chats`);
una tabla de invariables (`analisis`, `crisis`, `lunes`…). `naming::crud_use_case` da nombre a los
casos de uso del scaffold — `listar` con el plural (`listar_lineas_pedido`), el resto con la entidad
(`crear_`, `obtener_`, `actualizar_`, `borrar_linea_pedido`). `naming::entity_ctx` pone `pascal`,
`snake`, `plural` y `plural_pascal` en el contexto de cada plantilla.

`pascal_to_snake` inserta `_` antes de cada mayúscula (salvo la primera) y lo pasa todo a minúsculas:

- `"LineaPedido"` → `"linea_pedido"`
- `"Producto"` → `"producto"`

---

## Rutas que salen de una entidad

Con `nombre = "Producto"` y los casos de uso CRUD (las rutas se piden a `generators/layout.rs`):

```
contextos/producto/dominio/Cargo.toml
contextos/producto/dominio/src/{lib,modelo,errores,repositorio}.rs   (+ valores.rs, eventos.rs, unit_of_work.rs)
contextos/producto/dominio/src/pruebas/madres.rs
contextos/producto/aplicacion/src/{crear_producto,obtener_producto,listar_productos,actualizar_producto,borrar_producto}.rs
contextos/producto/infraestructura/src/repositorio.rs                (+ fila.rs, unit_of_work.rs, pruebas/siembra.rs con --db)
contextos/producto/rest/src/{rutas,dto,errores}.rs
migraciones/<versión>_<nombre>.sql                                   (--db)
```

Cada crate tiene su `Cargo.toml` y su `lib.rs` plano; no hay `mod.rs`.

---

## Lógica de generación de `cableado` y `bootstrap.rs`

`presentacion/cableado/` y `presentacion/api/src/generado/bootstrap.rs` se generan desde la lista
entera de entidades:

1. `cableado/Cargo.toml` depende de `dominio_<c>`, `aplicacion_<c>` e `infra_<c>` de cada contexto: se
   añaden los que faltan y se conserva lo demás; solo se quitan los de un contexto borrado (44.8)
2. `cableado/src/lib.rs`, un módulo por contexto: `pub mod casos;`, `pub struct Dependencias`,
   `pub struct CasosDeUso { pub <uc>: Arc<dyn <UcPascal>>, … }` y `pub fn construir(…) ->
   CasosDeUso`, que construye las `Dependencias` una vez y llama a `casos::<uc>(&dependencias)` por
   caso de uso (`casos.rs` es del usuario — ADR-0029; si falta, se escribe; si le falta la función
   de un caso de uso, se le añade al final):
   - `db = false` → `RepositorioProductoEnMemoria::new()`, `construir()` sin argumentos
   - `db = true` → `RepositorioProductoPostgres::new(pool.clone())`, `construir(&pool)`
   - proyectos con eventos → además, `UnitOfWorkFactoryProductoPostgres`
3. `bootstrap.rs` importa `rest_<c>::rutas::Api<Entidad>` y monta cada una con
   `cableado::<c>::construir(…)`. `construir_app(config)` es siempre `async` y devuelve
   `Result<impl Endpoint, String>`; con `--db` (también sin ninguna entidad en Postgres) lee
   `DATABASE_URL`, crea el pool, ejecuta las migraciones de `migrador::MIGRADOR` y llama a
   `construir_app_con_pool(config, pool)`, que es lo que usan los recorridos (48.5)
4. El argumento de `servicio_openapi(...)` — el único sitio donde se llama a `OpenApiService::new`:
   - **Una entidad**: `saludo_api`
   - **Varias**: `(saludo_api, producto_api, ...)`
5. Un test `#[cfg(test)]` `la_spec_openapi_coincide_con_docs_api_openapi_json`, con y sin web,
   construye cada `Api<Entidad>` con los `Mock<Caso>` (todo caso de uso trae uno; `api` declara los
   `aplicacion_*` con `features = ["pruebas"]` en `[dev-dependencies]`) y compara
   `servicio_openapi(...).spec()` con `docs/api/openapi.json`: si falta → se escribe;
   `UPDATE_OPENAPI=1` → se reescribe; distinto → falla (`task web:sync`; sin web, `task
   api:openapi`). Cada API importa sus dobles en su bloque: dos contextos pueden llamar igual a un
   caso de uso (43.1). Sin servidor ni base de datos.

---

## Lo que cada comando escribe en puerto.toml

Lo que rechaza cada uno está en su `--help`, en su generador y en sus tests; lo que comprueba
`puerto validar`, en `crates/cli/src/commands/validate.rs`.

| Comando | En `puerto.toml` |
| ------- | ---------------- |
| `puerto nuevo` | Lo crea desde la plantilla, con el Saludo salvo `--sin-demo`; `[proyecto]` `db`, `web` (salvo `--sin-web`), `eventos` (necesita `db`), `auth` (`local` necesita `db`; el caso de uso del Saludo, en `publicos`), `portada` y `ruta_app` (`/panel`; necesita web) |
| `generar scaffold`, `generar dominio` | Inserta o actualiza el `[[entidad]]` con sus campos (`dominio` también, para que las capas siguientes los vean), y las opciones: `publicos`, `roles`, `propietario`, `solo_rol`, `unicos`, `orden`; por campo, `unico`, `por_defecto`, `generado`, `privado`, `ejemplo`, `textos`. `--sin` deja casos fuera de `casos_de_uso`. Un re-scaffold sin ellas conserva lo del bloque |
| `generar campo` | Los campos nuevos, al bloque de una entidad con código, sea CRUD o no (52.2); `por_defecto` y `generado`, en los que nombran `--por-defecto` y `--generado`, nuevos o no |
| `generar caso-de-uso` | La acción en `casos_de_uso` (con `--interno`, también en `internos`) |
| `generar transicion` | El verbo en `transiciones`, su caso de uso en `casos_de_uso`, `--evento` en `eventos`, `--rol` en `roles`, `--solo-rol` en `solo_rol`, `--interno` en `internos` |
| `generar objeto-valor` | Un `[[objeto_valor]]`: `tipo`, `ejemplo` y `clase` (`email`, `dinero`), o sus `[[objeto_valor.campos]]` sin `tipo` (un compuesto) |
| `generar evento` | El nombre en el `eventos` de la entidad |
| `generar consumidor` | Un `[[consumidor]]` (`nombre`, `eventos`; `--usa` no se guarda) |
| `generar correo` | Un `[[correo]]` (`nombre`, `tras`) |
| `generar tarea-programada` | Un `[[tarea_programada]]` (`nombre`, `cron`, `zona`; `--usa` no se guarda); sin worker, también `limpiar_registros` |
| `generar herramienta` | Un `[[herramienta]]` (`nombre`, `efecto`, `usa`) |
| `nuevo --eventos` | Además, el `[[tarea_programada]]` `limpiar_registros` (`0 3 * * *`) |
| `generar notificaciones` | `[proyecto] notificaciones = true` |
| `generar notificacion` | Un `[[consumidor]]` `notificar_<nombre>` (sus `eventos`; `--para` no se guarda); sin la bandeja, también `[proyecto] notificaciones = true` |
| `generar ciclo-cuenta` | Los `[[correo]]` `restablecer_contrasena` y `verificar_email`, si faltan |
| `deshacer` | Lo que cambió el último `puerto generar …` (su ficha de `.puerto/historial/`), de vuelta |
| `bootstrap`, `web`, `web-bloque`, `migracion`, `snippets`, `listar`, `validar`, `actualizar`, `generar --simular` | Nada: lo leen o no lo usan |

`db` es un ajuste **del proyecto** (`[proyecto] db`), elegido una vez con `puerto nuevo --db`:
`generar scaffold` no tiene `--db`.
