# 0037 — En vivo: un aviso por SSE, repartido con `pg_notify`

**Estado:** Propuesta (2026-12-01). Especificación: `PLAN.md` § Fase 41. Se apoya en la ADR-0018
(el outbox y el worker) y la ADR-0021 (auth).

## Contexto

Un proyecto generado no tiene tiempo real: una lista no se entera de que otro la cambió, un
consumidor del worker no puede decirle nada a quien usa la app y no hay notificaciones.

Cómo lo resuelven los marcos con los que se compara Puerto:

| | Rails | Laravel | loco.rs | digitalia (`ant_backend`) |
|---|---|---|---|---|
| Transporte | WebSocket (Action Cable) | WebSocket (Reverb, Pusher, Ably) | ninguno propio desde la 1.0 (antes, socket.io con socketioxide) | SSE (`EventStream` de poem-openapi) |
| Entre procesos | un adaptador pub/sub: Redis, Postgres (`LISTEN`/`NOTIFY`) o Solid Cable (una tabla sondeada) | la cola: un trabajo publica en el servidor de WebSocket | — | ninguno: un `broadcast` de tokio en el mismo proceso que los handlers |
| Qué viaja | Turbo 8 `broadcasts_refreshes`: «recarga», y la página se vuelve a pedir | `broadcastWith()`: los datos del evento | — | un `<F>BackofficeEvent` por feature: una foto pensada para la pantalla |
| Autorización | nombres de stream firmados al pintar la página | `routes/channels.php`: una función por canal privado | — | filtra por la empresa del token |
| Notificaciones | — (gemas) | `database` + `broadcast`: una tabla y su canal privado por usuario | — | la bandeja `notification`: una proyección de los eventos, sin tiempo real |

En Puerto el API y el worker son dos procesos (ADR-0018 § 5): lo que pasa en un consumidor no lo ve
un `broadcast` del API, así que la solución de digitalia no basta.

## Decisión

1. **SSE, no WebSocket.** Solo hace falta ir del servidor al navegador: el navegador ya escribe
   por REST. Es HTTP (pasa por proxies y aprovecha HTTP/2), poem-openapi lo pone en
   `openapi.json` (`EventStream`), y reconectar es volver a pedir una URL. Un WebSocket pediría
   su protocolo, sus pings y su reconexión a mano para no usar la mitad que añade.
2. **Viaja un aviso, no los datos.** `{ tipo, agregado, id }` (y `mensaje` en un aviso a un
   usuario): la pantalla vuelve a pedir lo que enseña por REST, como `broadcasts_refreshes`. Así
   no hay un segundo sitio que filtrar: los campos `--privado`, el `--propietario` y los roles los
   sigue aplicando la API. Cuesta una petición por aviso y pantalla.
3. **Cruza de proceso con `pg_notify`, en la transacción del outbox.** `registrar_sobre` notifica
   en la misma sentencia que inserta en el outbox; Postgres solo entrega lo que hace commit. Cada
   réplica del API escucha con un `PgListener` (una conexión por proceso, no por navegador, al
   revés que Solid Cable) y reparte a sus navegadores con un `broadcast` de tokio. Funciona con los
   dos transportes de eventos, sin infraestructura nueva. Por eso en vivo pide `--eventos`.
4. **Un aviso perdido se arregla reconectando.** El `broadcast` corta el flujo de un navegador que
   se queda atrás; la web reconecta y recarga lo que enseña. Lo que se notifica mientras el
   `PgListener` reconecta se pierde sin que el navegador lo sepa: hasta su siguiente aviso o su
   siguiente recarga, una pantalla puede quedarse vieja. Es el mismo trato que Action Cable.
5. **Una conexión por pestaña, por el cliente tipado.** `EventSource` no deja poner la cabecera
   `Authorization`, y un token en la query acaba en los logs. La web abre `/en-vivo` con
   `openapi-fetch` (`parseAs: "stream"`), así pasa por el middleware bearer, y lee el SSE a mano.
6. **La bandeja es del runtime, no un contexto generado.** El texto lo escribe quien notifica (un
   consumidor), así que listar, contar, marcar vistas y borrar es igual en todo proyecto. Una marca
   de agua por usuario (`visto_hasta`) decide qué es nuevo, como en digitalia; la mueve la web al
   pintar la bandeja, nunca un `GET`.

## Alternativas descartadas

- **WebSocket** (Rails, Laravel, loco). Ver la decisión 1.
- **Mandar el snapshot del evento** (Laravel, digitalia). Ahorra una petición, pero obliga a
  filtrar por suscriptor los campos privados, el propietario y los roles, y a mantener ese filtro
  junto al de la API.
- **Un `broadcast` en el API, como digitalia.** No ve lo que hace el worker.
- **Que el API sondee el outbox**, como Solid Cable su tabla. `secuencia` no sigue el orden de los
  commits (una transacción con una secuencia menor puede confirmar después), así que el sondeo
  perdería eventos o necesitaría una ventana hacia atrás.
- **Redis o un broker para repartir.** Una pieza más que desplegar para lo que Postgres ya hace.
- **La bandeja como contexto generado** (como `usuario`). Unos veinte ficheros por proyecto sin
  regla de negocio propia, que además no se actualizan con el runtime.

## Consecuencias

- Toda escritura de un proyecto con eventos hace `NOTIFY`, haya o no alguien escuchando. Postgres
  serializa los commits que notifican (un lock global al confirmar): con muchas escrituras por
  segundo, es el primer cuello de botella. Entonces, un broker (la fila «Fuera de alcance» de la
  Fase 41).
- Un aviso de una entidad llega a toda sesión, también los de una con `--propietario`: se sabe que
  un id cambió, no qué tiene. Filtrarlo por dueño es trabajo futuro.
- Con HTTP/1.1 un navegador abre como mucho seis conexiones por origen; cada pestaña gasta una en
  `/en-vivo`. En producción, detrás de HTTP/2, no cuenta.
- El payload de `NOTIFY` tiene un límite de 8000 bytes: un aviso con un `mensaje` muy largo falla
  al avisar.
