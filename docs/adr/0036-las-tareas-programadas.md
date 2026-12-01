# 0036 — Las tareas programadas: un bucle del worker y una fila por disparo

**Estado:** Propuesta (2026-12-01). Especificación: `PLAN.md` § Fase 40. Amplía la ADR-0018 § 5 (el
worker): deja de ser solo de los eventos.

## Contexto

Un proyecto generado no tiene cómo hacer algo a una hora: un resumen cada lunes, recordar lo que
vence mañana o podar lo que crece sin límite (las sesiones y los tokens caducados de
`--auth local`, que `auth.sql` deja «cosa tuya», y el outbox ya publicado).

Cómo lo resuelven los marcos con los que se compara Puerto (poem-worker no entra: a pesar del
nombre, es el adaptador de poem para Cloudflare Workers):

| | loco.rs | Rails (Solid Queue) | Laravel |
|---|---|---|---|
| Dónde se declaran | `config/scheduler.yaml` | `config/recurring.yml` | `Schedule::…` en código |
| Sintaxis | cron de 7 campos (con segundos) o frases en inglés | cron o frases (fugit), con zona | métodos (`->dailyAt('9:00')`), `->cron()`, `->timezone()` |
| Qué ejecuta | un subproceso por disparo: una `Task` o una orden de shell | encola un trabajo; lo ejecutan los workers, con sus reintentos | una orden, un trabajo o un closure |
| El proceso | `cargo loco scheduler` o `start --all` | el planificador de `bin/jobs` | el cron del sistema lanza `schedule:run` cada minuto |
| Varias réplicas | nada: todas disparan | `recurring_executions` con índice único `(task_key, run_at)`, insertada en la transacción que encola | `onOneServer()`: un lock atómico en la caché |
| Solaparse | — | — | `withoutOverlapping()` (un lock que caduca a las 24 h) |
| Disparos perdidos | no se recuperan | no se recuperan | no se recuperan |

## Decisión

1. **Corren en el worker, como un bucle más** (`Bucles::tarea_programada`), no en un proceso aparte
   ni desde el cron del sistema. El worker ya tiene las sondas de salud, el apagado ordenado, el
   `.env` y su sitio en el despliegue. Por eso el worker deja de exigir `--eventos`: un proyecto
   `--db` sin eventos lo recibe con su primera tarea programada.
2. **Una fila por disparo** (`ejecuciones_programadas`, clave `(tarea, programada_para)`), como
   Solid Queue: la réplica que la inserta lo ejecuta y las demás no. Se descartó el lock de líder
   del relay: concentra todas las tareas en una réplica, retiene una conexión y no deja rastro. La
   fila sí lo deja (`task programadas:ejecuciones`).
3. **Ni se recuperan los disparos perdidos ni se reintenta lo que falla**, como en los tres. Un
   trabajo que necesita reintentos emite un evento y lo hace un consumidor: el modelo de Solid
   Queue, en el que el planificador solo encola.
4. **cron de 5 campos, en UTC salvo `zona`** (IANA, por tarea), sin segundos ni frases: las frases
   de loco y Solid Queue están en inglés y no se traducen bien. El cambio de hora en una zona lo
   resuelve `croner`; un test fija qué hace.
5. **En una réplica no se solapa** (el bucle salta los disparos que pasan mientras ejecuta); entre
   réplicas no se garantiza, como en Solid Queue. Un lock que caduca, como el de Laravel, bloquea
   la tarea un día entero si el worker muere a mitad.
6. **`limpiar_registros` es una tarea programada más**, con su bloque y su fichero, del usuario:
   sirve de ejemplo vivo, y cambiarle la hora o la retención, o quitarla, no pide nada especial.

## Consecuencias

- Un proyecto `--eventos` gana `limpiar_registros` y la tabla `ejecuciones_programadas`; uno de
  antes la añade con `puerto generar tarea-programada limpiar_registros` (la guía de
  `puerto actualizar`).
- `puerto-eventos` es ahora el runtime del worker, con eventos o sin ellos; el nombre se queda.
- Un proyecto `--auth local` sin worker sigue sin podar sus sesiones caducadas hasta que añade una
  tarea programada.
- Fuera, por ahora: ejecutar una tarea a mano, tareas creadas en ejecución, no solaparse entre
  réplicas y recuperar disparos.
