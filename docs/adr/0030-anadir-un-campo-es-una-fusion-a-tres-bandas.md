# 0030 — Añadir un campo es una fusión a tres bandas

**Estado:** Aceptada (2026-11-26); ampliada el 2026-12-29 con los añadidos en el mismo sitio. Especificación: `PLAN.md` §
Fase 33.3 y 52.2.

## Contexto

Un campo de una entidad aparece en ~14 ficheros de cuatro crates y de la web: los props y la
entidad, la madre, los Params de crear y actualizar, la fila, el SQL del repositorio, los DTO, las
rutas, el formulario, el detalle, la lista. Añadir uno a una entidad con código propio obligaba a
elegir entre `scaffold --forzar`, que pisa todo lo escrito a mano en esos ficheros, y hacerlo a mano
en todos, migración incluida. En Rails cuesta una migración: el modelo no enumera sus columnas, las
lee de la base de datos al arrancar. Rust no puede: los campos de un struct se conocen al compilar.

Había dos salidas. Una era separar lo mecánico (la lista de campos) en ficheros que siempre se
regeneran, como `eventos.rs`, y dejar el resto para el usuario: casi todas las plantillas cambian de
forma y la frontera entre lo mecánico y lo propio no es limpia (una regla de negocio vive junto a
los campos que valida). La otra, tratar los ficheros de la entidad como lo que son: código que
Puerto escribió y el usuario cambió, como hace git con dos ramas.

## Decisión

- **`puerto generar campo <Entidad> -- <campos…>` fusiona a tres bandas.** En dos copias temporales
  del proyecto se genera la entidad como la describe `puerto.toml` (la base) y con los campos nuevos
  (la suya); cada fichero que cambia entre las dos se fusiona con el del proyecto (el nuestro) con la
  crate `diffy`. Sin cambios a mano el resultado es el de un `scaffold`; con cambios lejos del campo,
  se conservan; si el campo cae sobre una línea cambiada, el fichero queda con marcas de conflicto y
  el comando falla diciendo cuáles. Un fichero borrado a mano no vuelve.
- **Dos añadidos en el mismo sitio se quedan los dos** (52.2), lo del usuario primero. Git los marca; en
  Comiditas eran 4 de los 10 conflictos de un campo, todos una variante de error o un test al final de una lista, donde el
  orden da igual. Si no da igual, lo dice el compilador; el comando nombra los ficheros.
- **Lo que la entidad ya no tiene no cuenta** (52.2). Una sin `obtener` o `listar` se genera como si los tuviera, en las
  dos copias, y su bloque y el cableado se reponen después: lo que falta está igual en las dos y no llega al proyecto.
- **La base sale de la versión de Puerto que se ejecuta**, no de la que generó el proyecto: lo que
  cambiara entre las dos cuenta como un cambio del usuario y se conserva. Las copias se formatean con
  `cargo fmt`, como los ficheros del proyecto (ADR-0019); si no, todo diferiría.
- **Las filas que ya existen reciben un valor por tipo** (decidido con Sergio): `''`, `0`, `FALSE`,
  `NOW()`, el uuid nulo, un `DEFAULT` que la misma migración quita después, y un comentario arriba
  que lo dice para cambiarlo antes de aplicarla. Un objeto valor recibe el valor válido que usan sus
  tests (un enum, su primera variante): `TryFrom<Fila>` reconstruye los objetos valor con su `new`, y
  una fila con un valor que su `new` rechaza ya no se podría leer. Un `opt:` es `NULL`.
- **Se rechazan un campo único y, con `--db`, una referencia obligatoria**: no hay un valor que dar
  a todas las filas que ya existen sin romper el índice o la clave foránea.

## Consecuencias

- Añadir un campo no pisa nada, y lo que escribe es lo mismo que escribiría un `scaffold`: no hay
  dos formas de lo generado que mantener.
- Un conflicto es posible y lo resuelve el usuario, como en git; el compilador señala lo que quede
  mal.
- Quitar o renombrar un campo y cambiar su tipo siguen siendo `scaffold --forzar` o a mano: la misma
  fusión serviría, pero la migración (perder datos, convertirlos) pide decisiones que un valor por
  tipo no cubre.
- La crate `diffy` entra en la CLI; los proyectos generados no la ven.
