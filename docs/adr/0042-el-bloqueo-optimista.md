# 0042 — El bloqueo optimista: `guardar` no escribe sobre una fila que cambió

**Estado:** Aceptada (2026-12-28). Especificación: `PLAN.md` § 50.2. Completa la ADR-0015 (los
repositorios) y la ADR-0018 § 2 (la unidad de trabajo).

## Contexto

Un caso de uso de escritura lee la entidad, la cambia y la guarda entera. Dos a la vez sobre la misma
fila leen lo mismo, y el segundo en guardar pisa al primero. Con un proyecto generado por la 0.36 y
Postgres, en 60 rondas de dos peticiones a la vez: un `PUT` y un `DELETE` dejaron la fila viva en
26–32, y dos transiciones iguales respondieron 200 las dos, con dos eventos, en 59.

## Decisión

1. **Optimista, no `SELECT … FOR UPDATE`.** Bloquear pide abrir la transacción antes de leer: cambia
   cada caso de uso, y los proyectos sin eventos no tienen unidad de trabajo. Comprobar al guardar
   cambia solo el adaptador, y vale igual en memoria.
2. **Se compara el `actualizado_en` con el que se leyó, no un contador.** La entidad lo recuerda en
   `leido_en`, que no es una columna. Un contador `version` pide una migración en cada proyecto que
   suba y un nombre de campo que muchas entidades querrían para ellas. Se compara por igualdad, así que
   los relojes de dos réplicas no tienen que ir a la par.
3. **Un `Conflicto` (409), sin reintentar.** Volver a ejecutar el caso de uso puede no ser lo que se
   quería: la regla de una transición ya no se cumple, la fila ya no está. Lo decide quien llama; el
   worker ya reintenta sus eventos.
4. **`guardar` sigue recibiendo `&entidad`.** Con `&mut` podría dejar puesto el nuevo `leido_en`, y
   guardar dos veces la misma lectura no sería un conflicto; pero cambia la llamada de todos los casos
   de uso, también los escritos a mano. El doble de la unidad de trabajo rechaza esa segunda vez, para
   que lo diga un test.
5. **Lo escrito antes no cambia hasta que se pide.** Que `modelo.rs` tenga `leido_en` decide cómo se
   genera la entidad; `puerto generar bloqueo-optimista` lo añade con la fusión de la ADR-0030.

## Consecuencias

- Un método de la entidad que no pone `actualizado_en` no se nota: el siguiente en guardar no ve el
  cambio. Los generados lo ponen todos. Lo mismo con un `UPDATE` escrito en SQL.
- No protege a dos personas con el mismo formulario abierto: cada `PUT` lee la fila de nuevo. Para eso la
  API tendría que devolver y pedir lo que se leyó (`If-Match`); con `leido_en` puesto, es el paso
  siguiente.
- `Usuario` no lo tiene: no es una entidad CRUD. Dos escrituras a la vez sobre la misma cuenta se
  pueden pisar el email, el nombre o los roles; la contraseña y la verificación van en otras tablas.
