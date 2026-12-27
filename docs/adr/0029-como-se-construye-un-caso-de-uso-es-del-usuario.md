# 0029 — Cómo se construye cada caso de uso es del usuario

**Estado:** Aceptada (2026-11-26). Especificación: `PLAN.md` § Fase 33.2. Matiza la ADR-0023 § 7:
`cableado` sigue siendo la raíz de composición generada, salvo un fichero por contexto.

## Contexto

`cableado/src/lib.rs` se genera entero desde `puerto.toml` y construía cada caso de uso con un
struct literal: `Arc::new(CrearProductoImpl { repositorio: Arc::clone(&repositorio) })`. Así,
la forma de un `Impl` (que es del usuario: un caso de uso propio se escribe una vez) quedaba fijada
en un fichero que el usuario no puede editar. Darle a un caso de uso una dependencia más (un
reloj, una pasarela de pago, el repositorio de otro contexto) era un E0063 en `cableado`, sin
arreglo: regenerar escribe lo mismo, y editarlo a mano se pierde en el siguiente scaffold.

Los consumidores del worker ya resolvían esto: `registro.rs` (generado) llama a
`<Consumidor>::construir(&pool)`, que es del usuario. Pero el patrón no se copia tal cual: un caso
de uso vive en `aplicacion_<c>`, que no puede depender de `infra_*` (ADR-0023 § 3), así que no puede
construir sus propios adaptadores. Lo que lo construye tiene que estar en un crate que ve la
infraestructura: `cableado`.

## Decisión

- **`presentacion/cableado/src/<contexto>/casos.rs` es del usuario**: una función por caso de uso,
  `pub fn <caso>(dependencias: &Dependencias) -> Arc<dyn <Caso>>`, que construye su `Impl`.
- **`lib.rs` sigue generado** y ya no nombra ningún `Impl`: arma las `Dependencias` del contexto
  (lo que Puerto sabe construir: el repositorio, la unidad de trabajo, el pool) y llama a
  `casos::<caso>(&dependencias)`. La firma de `construir` no cambia: `bootstrap.rs` y los
  consumidores siguen igual.
- **Se escribe una vez y solo crece por el final.** La regeneración del cableado (que llaman
  `bootstrap`, `scaffold`, `caso-de-uso`, `transicion`, `presentacion`) lo escribe si falta y, si
  está, añade al final la función de un caso de uso que no la tiene (busca `fn <caso>(`). Añadir al
  final no necesita encontrar un sitio dentro del código del usuario, que es lo que hace frágil a
  un patcher. Las funciones nombran sus tipos por la ruta (`aplicacion::<caso>::<Caso>Impl`, con
  `use aplicacion_<c> as aplicacion;`), así que una función nueva no toca los `use` de arriba.
- **`scaffold --forzar` no lo toca**: la forma de un `Impl` CRUD solo depende de si el proyecto
  tiene eventos, y eso no cambia.

## Consecuencias

- Dar una dependencia más a un caso de uso es un campo en su `Impl`, su adaptador en `infra_<c>` y
  una línea en `casos.rs`, y el error de compilación cae ahí y en los tests del caso de uso: en
  ficheros del usuario.
- Borrar un caso de uso deja su función en `casos.rs`, que deja de compilar sin su `Impl`: se borra
  a mano. Es el precio de no reescribir nunca el fichero.
- Un proyecto de una versión anterior gana sus `casos.rs` con `puerto generar bootstrap`, con lo
  que hacía el cableado de antes.
- Queda fuera un `construir` que falla (`Result`), en los casos de uso y en los consumidores: un
  adaptador que necesita configuración aún no puede devolver un error de arranque.
- **El `Cargo.toml` de `cableado` también es del usuario** (2026-12-27, `PLAN.md` § 44.8; cambia la
  ADR-0023 § 7, que lo generaba entero para no parchear ningún fichero del usuario). Una línea de
  `casos.rs` que construye un adaptador nuevo pide su crate, y la regeneración lo quitaba: `cableado`
  dejaba de compilar. Ahora se parchea como los de `api` y `worker`. El precio: los crates de un contexto
  nuevo van al final y no en el orden de `puerto.toml`, y la cabecera de un proyecto que ya existe sigue
  diciendo GENERADO.
