# 0022 — References between entities are typed ids, checked by foreign keys

**Status:** Accepted (2026-10-13). Spec: `PLAN.md` § Phase 18. Amends ADR-0014 (its "there is no
relation syntax" consequence) and builds on ADR-0015 (one `RepositoryError`) and ADR-0007 (the
error contract).

## Context

An `Order` that belongs to a `Customer` had to be declared `customer_id:Uuid`: a bare `Uuid` in
the domain (ADR-0014 typed the entity's own id, not the ids it holds), a `UUID` column with no
foreign key, and nothing between the API and the table that says the customer exists. An order
for a customer that never existed was stored, and a `CustomerId` could be passed where a
`ProductId` was meant, which is exactly what ADR-0014 set out to make impossible.

## Decision

- **A reference is an aggregate holding another aggregate's id — never the aggregate.** There is
  no navigation (`order.customer.name`), no lazy loading, no ORM: a use case that needs the
  customer asks the customer's repository. Aggregates stay the unit of consistency and of loading.
- **Syntax.** `customer_id:ref:Customer`, nullable `reviewer_id:ref:opt:Customer`. In `puerto.toml`
  the field is `type = "Uuid"` (or `"Option<Uuid>"`) with `references = "Customer"`: the registry
  type stays what the row and the wire hold, `references` says whose id it is.
- **The domain holds the target's newtype.** `pub customer_id: CustomerId`, imported from
  `crate::domain::customer::model`. Params, the repository port, the Object Mother and the tests
  use it; the edges (`{Entity}Db`, DTOs, the events snapshot) hold a `Uuid`, as with the entity's
  own id (ADR-0014).
- **The database checks that the target exists.** A relational database is there to keep this
  kind of invariant: the column is `UUID NOT NULL REFERENCES customers (id)` under a named
  constraint (`orders_customer_id_fkey`), with an index on it. The use case does not look the
  customer up first: that would couple one aggregate's write to another's repository, cost a
  query, and still race with a concurrent delete. Postgres rejects the write atomically.
- **The rejection is a validation error, 422.** `puerto-core` gains
  `RepositoryError::MissingReference(&'static str)`, the field the store could not resolve (it
  stays `Copy`). `puerto-sqlx` maps SQLSTATE `23503` to it through the entity's own table of
  constraint names (`map_sqlx_error_with(err, REFERENCES)`); an unknown constraint is
  `Unavailable`, as before. The entity's `From<RepositoryError>` turns it into
  `ValidationError("customer_id_not_found")` — the code `order.validation_error.customer_id_not_found`,
  which the error mapper already answers with 422 and the web form shows under the field. No new
  error variant per field: the error enum is the same whatever the entity references.
- **Soft deletes do not cascade and are not refused.** Rows are never removed (`deleted = true`),
  so the foreign key keeps pointing at a row that exists: an order keeps its deleted customer.
  Refusing the delete (409) or cascading through events are behaviour a project decides; neither is
  generated.
- **The target must exist before the reference.** `scaffold` refuses a `ref:` to an entity that is
  not a CRUD entity with code on disk: its `create_<snake>_table` migration then has an earlier
  version, so the `REFERENCES` resolves when migrations run in order.
- **Projects without `--db` accept references too** — the typed id is worth having — but nothing
  checks that the target exists: the in-memory repository is a placeholder, not a store.

## Alternatives considered

- **Check existence in the use case** through a port of the target. Works in memory too, but is
  a second source of truth next to the foreign key, is racy, and makes every write of `Order`
  depend on `Customer`'s repository.
- **A bare `Uuid` with a foreign key.** Keeps the database honest but not the code: ids of two
  entities stay interchangeable.
- **One error variant per reference** (`OrderError::CustomerNotFound`). Readable, but the error
  enum, its mapper and their tests would change with every reference added, and two references to
  the same entity would need field names anyway.
- **`ON DELETE CASCADE` / `RESTRICT`.** Meaningless under soft deletes: the row is never deleted.

## Consequences

- Seeding a row in a Pg integration test needs its targets: the generated tests seed them first,
  through the targets' own repository (or unit of work), transitively.
- Many-to-many (`vec:ref:`, a join table), expanding a reference in a response, and an owner
  filled from the caller's `Principal` are not part of this decision — each is a later spec
  (many-to-many: Fase 32, below; the owner: 27.18).
- A filter by reference on the list (`GET /orders?customerId=`) is generated: it is the one query
  every reference is wanted for, and its `WHERE` is the indexed column.

## Autorreferencias (Fase 29, 2026-11-20)

Una entidad puede apuntar a otra fila suya (`padre_id:ref:opt:Categoria`), siempre opcional: la
primera fila no tiene a quién apuntar, y así ni la madre ni la siembra de los tests necesitan una
fila anterior. Es la excepción a «el objetivo existe antes que la referencia»: la clave foránea va
en el mismo `CREATE TABLE`, que Postgres admite. Las consultas de árbol y los ciclos en los datos
(A → B → A) siguen siendo del proyecto.

## Referencias al usuario (Fase 30, 2026-11-20)

En un proyecto con auth, `responsable_id:ref:Usuario` apunta a la fila `Usuario` del contexto que
escribe `puerto nuevo --auth`: no es un `[[entidad]]`, así que `scaffold` no pide su código ni su
migración. Para el propietario sigue `--propietario` (27.18); esto es asignar a otro. Decidido con
Sergio:

- **Con OIDC, sin login no hay fila.** El usuario nace en su primera petición; apuntar a quien
  nunca ha entrado lo rechaza la clave foránea (el 422 de siempre), igual que cualquier referencia
  a una fila que no existe. No se crea un usuario «pendiente».
- **`GET /usuarios` lo lee cualquiera con sesión**, emails incluidos: el `<select>` del formulario
  lo necesita, y una herramienta interna con OIDC es el caso de uso. La ruta es del proyecto: quien
  tiene registro abierto (`--auth local`) le pone un `#[requiere_rol]`.

La web no enlaza a un usuario (no tiene página) y busca su etiqueta, el email, en la primera
página de `/usuarios`, sin un `GET /usuarios/{id}`: con más de `LIMITE_PAGINA_MAXIMO` usuarios,
uno de fuera de esa página sale con su id, como en el `<select>`.

## Muchos a muchos (Fase 32, 2026-11-25)

`etiquetas:vec:ref:Etiqueta` guarda los ids de un conjunto de filas de otra entidad (de la propia o,
con auth, de `Usuario`): `Vec<IdEtiqueta>` en el dominio, `Vec<Uuid>` en la fila, el DTO y el
snapshot. Decidido con Sergio:

- **Una tabla intermedia, no un `UUID[]`.** Postgres no pone claves foráneas en los elementos de un
  array, y la integridad es el motivo de esta ADR. `pedidos_etiquetas (pedido_id, etiqueta_id)`,
  con las dos claves foráneas, la clave primaria compuesta y un índice sobre el objetivo; en una
  autorreferencia las columnas son `origen_id` y `destino_id`, que no piden sacar el singular del
  campo. La fila no tiene columna: los `SELECT` leen el conjunto con un `ARRAY(…)` ordenado por id,
  y escribir es una transacción — el upsert, el `DELETE` de los enlaces y un `INSERT … unnest` (la
  del repositorio sin eventos, o la de la unidad de trabajo).
- **Un conjunto.** Sin orden ni repetidos: un repetido es `<campo>_repetido` (422), y más de
  `LIMITE_PAGINA_MAXIMO` ids, `<campo>_demasiados` — la petición es una frontera de confianza, y
  es lo que el formulario puede ofrecer. Los comprueba la entidad, en `validar`.
- **El filtro de la lista**, `?etiquetas=<uuid>`, es un `EXISTS` sobre la tabla intermedia.

Un enlace con datos propios (una cantidad, una fecha) sigue siendo una entidad intermedia. La web
ofrece una casilla por opción (los primeros `LIMITE_PAGINA_MAXIMO`, como el `<select>`), y el
detalle y la lista, un enlace por id.
