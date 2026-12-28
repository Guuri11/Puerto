# 0043 — Varias entidades en un contexto: un módulo cada una

**Estado:** Aceptada (2026-12-28). Especificación: `PLAN.md` § Fase 51. Completa la ADR-0023, que dejó
fuera agrupar entidades.

## Contexto

Con la ADR-0023, una entidad es un contexto: cuatro crates. Para `Pedido` y `LineaPedido`, que cambian
juntas, son ocho, y una frontera que compila pero que nadie ha decidido: la línea ve de su pedido lo
que es público, y ninguna de las dos puede referirse a la otra.

## Decisión

1. **Se pide, no se deduce.** `--contexto pedido`, y `contexto = "pedido"` en su `[[entidad]]`. Sin él,
   cada entidad sigue siendo su contexto: un proyecto escrito antes no cambia.
2. **Un módulo por entidad, en los mismos crates**: `dominio_pedido::linea_pedido::modelo`. No un
   prefijo en cada fichero (`modelo_linea_pedido.rs`), que mezcla los de todas en una carpeta.
3. **La entidad que se llama como el contexto se queda en la raíz.** Llevarla también a su módulo
   sería más regular, pero añadir una línea a un pedido que ya existe movería todo lo escrito en él.
4. **Cargo sigue vigilando el mapa de contextos.** Entre dos contextos, crates y sin ciclos; dentro de
   uno, módulos: `crate::…`, y nada impide que se conozcan. Es lo que quiere decir ponerlas juntas.
   Aun así, Puerto rechaza un ciclo de referencias también dentro: ninguna de las dos tablas podría
   crearse, ni sembrarse en los tests, antes que la otra.
5. **El `Cargo.toml` y el `lib.rs` de un contexto con varias entidades solo ganan líneas.** Reescribirlos
   al llegar la segunda perdería lo que se añadió a mano para la primera. A cambio, una dependencia que
   ya nadie usa se queda.
6. **Lo que va por entidad sigue yendo por entidad**: el cableado, las rutas, las tablas, los eventos y la
   web. Agruparlos cambiaría la API y las pantallas por una decisión que es del código.

## Consecuencias

- En los generadores, dónde vive una entidad es un tipo (`layout::Place`), no su nombre: pedir una ruta
  o un crate con un `&str` no compila.
- Pasar una entidad a otro contexto es a mano (`git mv` y los `use`), con `contexto` puesto en
  `puerto.toml`; `puerto validar` dice qué falta.
- Compartir contexto no es compartir transacción: cada entidad tiene su repositorio y su unidad de
  trabajo.
