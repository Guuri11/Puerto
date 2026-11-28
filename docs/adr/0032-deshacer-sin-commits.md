# 0032 — Deshacer sin commits: el antes y el después en `.puerto/`

**Estado:** Aceptada (2026-11-28). Especificación: `PLAN.md` § Fase 37.6.

## Contexto

Todo lo que hace la CLI es aditivo: no hay `quitar campo`, ni `eliminar entidad`, ni vuelta atrás de
un `scaffold` con el nombre o los campos mal puestos. La vía obvia era git: un commit por comando y
`git revert` para deshacerlo. Sergio la descartó: revisa lo que tiene en local con `git diff` antes
de commitear (un commit de Puerto lo esconde) y un commit ejecuta sus hooks, que en un proyecto con
lint y tests son segundos por cada generador.

## Decisión

- **Puerto no hace commits.** `puerto nuevo` deja el `git init` de cargo-generate y nada más.
- **Cada `puerto generar …` que cambia algo deja una ficha** en `.puerto/historial/<nnnn>/`:
  `operacion.toml` (el comando y la versión de la CLI) y el antes y el después de cada fichero que
  tocó (`antes/<ruta>`, `despues/<ruta>`; uno nuevo no tiene `antes`, uno borrado no tiene
  `despues`). Se sabe qué tocó comparando una foto del proyecto antes y después del comando (las
  exclusiones de `generar campo`: `target`, `node_modules`, `.git`…), así que vale para cualquier
  generador sin que cada uno declare lo que escribe. También si falla a medias. Solo dentro de un
  proyecto (con `puerto.toml`): la foto lee el directorio entero.
- **`.puerto/` es local**: lleva su propio `.gitignore` (`*`), como `target/`. No hace falta tocar
  la plantilla y vale en un proyecto de antes de la 0.33.
- **`puerto deshacer` revierte la última ficha** y la borra; otra vez, la anterior (una pila: una
  ficha vieja puede depender de las que vinieron después). Por fichero: si sigue como lo dejó el
  comando, vuelve a su `antes`; si lo cambiaste después, fusión a tres bandas con diffy (base, el
  `despues`; la del `generar campo` de la ADR-0030), que quita lo del comando y deja lo tuyo.
- **Si algo no se puede fusionar, no se toca nada** y se dice qué y por qué: un fichero que creó y
  cambiaste (deshacer es borrarlo), uno binario, una fusión con conflicto. `--forzar` deshace el
  resto, deja las marcas de conflicto y no borra lo que creó y cambiaste. Nunca se pierde lo
  escrito a mano.
- La base de datos no se toca: deshacer una migración ya aplicada lo avisa.

## Consecuencias

- Deshacer es genérico: un `scaffold`, un `campo`, un `transicion` o un `bootstrap` se revierten
  igual, sin un inverso por comando.
- `.puerto/historial/` crece con cada comando (solo los ficheros que tocó). No se poda: un
  `rm -rf .puerto` lo vacía.
- Rehacer y deshacer una ficha que no es la última quedan fuera.
- Un cambio hecho fuera de Puerto entre dos comandos (un `cargo fmt`, un editor) no está en
  ninguna ficha: deshacer lo trata como un cambio tuyo y lo conserva.
