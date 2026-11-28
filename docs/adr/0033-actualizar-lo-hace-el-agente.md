# 0033 — Subir de versión lo hace el agente, con lo que le prepara la CLI

**Estado:** Aceptada (2026-11-28). Especificación: `PLAN.md` § Fase 37.7.

## Contexto

Cada minor de Puerto puede cambiar la forma de lo generado (`!` en el changelog), y el CHANGELOG
trae una `Migration Guide` por versión. Subir un proyecto era leerlas a mano, en orden, y aplicarlas
sobre un código que el usuario ya ha cambiado: la mitad de cada paso es «si sigue como lo escribió
Puerto, `--forzar`; si es tuyo, a mano». Un `puerto actualizar` que reescribiera el código tendría
que distinguir lo generado de lo escrito a mano en cada fichero, versión a versión. Un agente lo
hace bien: lee la guía, lee el código y decide. Sergio: «debería ser a través del agente, sí o sí».

## Decisión

- **`puerto actualizar` no toca código.** Lee la minor del runtime en el `Cargo.toml` raíz, la
  compara con la de la CLI e imprime los pasos y, de la más antigua a la más nueva, las secciones
  `Breaking` y `Migration Guide` de cada versión posterior a la del proyecto. Al día, lo dice; un
  proyecto más nuevo que la CLI, pide actualizar antes la CLI.
- **El CHANGELOG va dentro de la CLI** (`include_str!`; `crates/cli/CHANGELOG.md` es un enlace al de
  la raíz, que `cargo package` empaqueta): la guía es la de la versión instalada, sin red.
- **El proyecto generado trae la skill** `.claude/skills/actualizar-puerto/SKILL.md` (cuándo se usa
  y los pasos: la CLI, `puerto actualizar`, cada guía, los `puerto-*`, `generar bootstrap`,
  `validar`, `task test`, `task lint`, sin commits) y su `AGENTS.md` la nombra, para cualquier
  agente. En la plantilla se llama `SKILL.md.liquid`: cargo-generate le quita la extensión, y así
  Claude Code no la descubre como skill del repositorio de Puerto.
- `puerto actualizar` no ejecuta al agente: no ata Puerto a ninguno.

## Consecuencias

- La calidad de una subida es la de su `Migration Guide`: el `/release` la escribe para que la
  lea un agente (qué fichero, qué cambio, cómo saber si es tuyo).
- Un proyecto de antes de la 0.33 no tiene la skill: el informe de `puerto actualizar` basta.
