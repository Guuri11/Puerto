# 0040 — Las comprobaciones: un comando, un hook al subir y ninguno mientras se trabaja

**Estado:** Aceptada (2026-12-28). Especificación: `PLAN.md` § Fase 48.

## Contexto

Un proyecto generado pedía en `AGENTS.md` cuatro comandos antes de terminar y que nadie editara los ficheros
generados. Nada lo comprobaba: `puerto validar` daba por bueno un `bootstrap.rs` editado, y el cambio se perdía en el
siguiente `generar`. Con agentes escribiendo la mayor parte del código, lo que no puede fallar lo tiene que decir una
herramienta, a quien sea que esté trabajando.

La pregunta es cuándo. Claude Code puede ejecutar un comando al terminar cada turno (el hook `Stop`) y devolver al agente
al trabajo si falla.

## Decisión

1. **Todo en `task comprobar`.** Un comando es lo mismo para una persona, para cualquier agente y para la CI; una lista
   de cuatro se cumple a medias.
2. **El hook, al hacer push y no al terminar cada turno.** El de cada turno pararía al agente cada poco y lanzaría
   clippy y tests a la vez que otros procesos de la máquina. Un push es el momento en el que lo a medias deja de valer,
   lo hace también una persona, y git está en todos los proyectos. Por lo mismo, ningún hook tras cada edición.
3. **El hook pasa `comprobar:rapido`**, sin contenedores ni web: un push que arranca Docker se acaba saltando con
   `--no-verify`. Si nada cambió desde el último verde, no ejecuta nada.
4. **Sin `task` en el PATH, avisa y deja subir.** Quien sube desde un editor gráfico está fuera de `devenv shell`, y no
   poder subir por eso enseña a saltarse el hook.
5. **Lo activa `devenv.nix`** con `core.hooksPath`: git no deja que un clon traiga hooks puestos, y entrar en el
   entorno ya es el primer paso de cualquiera. Si el repositorio, o la persona, ya tiene los suyos, no los toca. devenv
   tiene su propio módulo de hooks (`git-hooks`), que trae otro input y pre-commit para lanzar un comando.
6. **Los ficheros generados los vigila `puerto validar`, no una regla de permisos** de Claude Code: vale para cualquier
   agente y para una persona, y deja que Puerto los reescriba.
7. **La CI es el mismo `task comprobar`, dentro de `devenv shell`.** Un solo fichero para todos los proyectos: las
   herramientas de cada uno ya están en su `devenv.nix` (ADR-0031), así que ningún generador tiene que tocarlo al añadir
   una base de datos o Kafka. Con una acción por herramienta arrancaría antes, y habría dos listas que mantener. La CLI
   `puerto` se instala en la minor de los crates `puerto-*`: no hay otra versión que subir.
8. **Un recorrido por la API de verdad por historia, no por entidad.** El CRUD generado ya lo prueban los tests de cada
   capa y los e2e de Puerto; lo que nadie prueba es lo que cruza varios contextos, y es lo que una persona puede leer
   para saber si es lo que pidió. Con OIDC, quien comprueba los tokens entra como argumento, igual que el pool: la API
   pregunta al proveedor al arrancar, y un test que necesita Keycloak en marcha no se ejecuta.
9. **`.env` no se lee**, y lo dice `.claude/settings.json` porque es donde Claude Code lo impone. Solo el de la raíz:
   el de `web/` lleva valores que acaban en el navegador. No es una barrera (un `grep -r` lo encuentra): evita la
   lectura por descuido, que es la que ocurre.

## Consecuencias

- El hook mira la carpeta y no los commits que se suben: con cambios a medias puede fallar por ellos, o pasar gracias a
  ellos.
- Lo que el hook no mira (Postgres, la web) puede llegar en rojo al repositorio: lo dice la CI, que comprueba lo subido.
- La CI es de GitHub. En otro sitio son los mismos tres pasos: devenv, la CLI y `task comprobar`.
- `puerto validar` compara con lo que escribe la CLI instalada. Con el runtime en otra minor es un aviso; en la misma,
  un patch de Puerto que cambiara esos ficheros pondría en rojo cada proyecto, así que ese cambio va en una minor
  (skill `release`).
