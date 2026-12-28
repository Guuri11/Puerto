# 0041 — Las instrucciones del agente: un raíz corto y el resto donde se usa

**Estado:** Aceptada (2026-12-28). Especificación: `PLAN.md` § Fase 49. Sigue a la
[ADR-0010](0010-generated-agent-rules-are-tested.md).

## Contexto

El `AGENTS.md` raíz de un proyecto se carga entero en cada sesión, y cada funcionalidad le añadía su sección. Un
proyecto con base de datos, eventos y cuentas propias nacía con 472 líneas (37 KB): el manual de los generadores, el
ciclo de la cuenta, las plantillas de correo. Claude Code recomienda menos de 200.

Las reglas que sí estaban junto al código no llegaban. Con un `CLAUDE.md` en la raíz, Claude Code no lee los `AGENTS.md`
de los subdirectorios (probado con la 2.1.337): `contextos/AGENTS.md` existía y ningún agente lo veía si no decidía
abrirlo.

## Decisión

1. **Un `CLAUDE.md` de una línea (`@AGENTS.md`) junto a cada `AGENTS.md`.** Claude Code lo carga al abrir un fichero de
   ese directorio. Quitar el de la raíz también lo arreglaría, con menos ficheros, pero pide la 2.1.277, y a quien se
   escriba un `CLAUDE.local.md` con sus notas se le apagarían todos sin avisar.
2. **El manual de los generadores es una skill**, `generar-con-puerto`: hace falta al generar, no al corregir un
   handler. El raíz da su ruta, así que la abre también un agente que no conoce las skills de Claude Code.
3. **`AGENTS.md` anidados y no `.claude/rules/` con `paths:`.** Las reglas se cargan igual de bien, pero solo las lee
   Claude Code.
4. **Ningún generador escribe en el raíz.** Auth, eventos y correo se explican en `contextos/`, `contextos/usuario/`,
   `contextos/correo/`, `presentacion/worker/` y `web/`. El raíz es el mismo en todos los proyectos, salvo las líneas de
   `web/`.
5. **Un límite con test**: 150 líneas el raíz y 200 los demás. Un límite que solo está escrito se pasa poco a poco, que es
   como se llegó a 472.

## Consecuencias

- El raíz pasa de 37 KB a 9 KB en ese proyecto. Lo que se quitó del todo, en el plan.
- Una sesión corta no sale más barata: el agente abre la skill y el `AGENTS.md` del contexto, y los paga entonces. Lo que
  se gana es que en una larga no pesa lo que no se usa, y que las reglas del directorio se leen.
- Un `AGENTS.md` nuevo pide su `CLAUDE.md`, y que el raíz lo nombre. Hay test de las dos cosas.
- Los proyectos que ya existen no cambian solos: su `AGENTS.md` es suyo. La guía de la 0.36 dice cómo.
