# 0044 — Las herramientas de un asistente: un fichero tuyo, un efecto y una clave personal

**Estado:** Aceptada (2026-12-30). Especificación: `PLAN.md` § Fase 53. Se apoya en la ADR-0021 (auth)
y la ADR-0017 (los crates del runtime).

## Contexto

Quien usa Claude Code, Claude o ChatGPT quiere pedirles cosas de su app («da por hecha la de comprar
pan»). Hoy cada proyecto lo resuelve a mano: Radagast necesitó un script, un emparejamiento y una skill
solo para leer una lista. MCP es el protocolo que ya hablan esos clientes. El modelo lo paga quien lo
usa, no la app.

## Decisión

1. **Una herramienta no es un caso de uso.** Es un fichero del usuario en `api` que llama a uno o a
   varios. Publicarlos todos de forma automática daría al modelo cinco herramientas por entidad que
   piden un UUID; lo que se pide con una frase («la de Ana, hecha») es buscar y cambiar. Puerto no
   publica ninguna por su cuenta: se elige qué se ofrece.
2. **Tres efectos: `leer`, `cambiar`, `confirmar`.** Con `cambiar` hace falta una clave que pueda hacer
   cambios, y queda apuntado antes de hacerse; con `confirmar`, además, la persona dice que sí cada vez.
   Lo hace cumplir `puerto-mcp`, no la descripción ni el modelo: las pistas de MCP (`readOnlyHint`) las
   puede ignorar el cliente. Se guarda en `puerto.toml`, donde se ve en el diff y lo comprueba `validar`.
3. **Los roles salen de las rutas.** El rol está en la ruta REST (ADR-0021 § 4) y una herramienta no
   pasa por ella. `[[herramienta]] usa` se guarda para que `bootstrap.rs` pida todos los de sus casos de
   uso, recalculados en cada regeneración. Una herramienta con un problema (un caso de uso que ya no
   existe, o interno, que no sabe quién lo llama) no se sirve: sin saber qué roles pide, la salida es no
   ofrecerla. Lo que comprueba el caso de uso (el propietario) vale igual.
4. **Una clave personal que solo abre `/api/mcp`.** Si la aceptara la API REST, quien la tenga se
   saltaría los efectos y el registro. De solo lectura salvo que se diga, con caducidad (365 días como
   mucho), y se guarda su SHA-256. Cambiar o restablecer la contraseña las anula todas, como las
   sesiones: quien entró en la cuenta pudo crear una. No es un token de sesión con otro nombre: una
   sesión tampoco abre `/api/mcp`.
5. **La confirmación es una fila, no un secreto.** La pregunta deja un uso `pendiente` y su id viaja como
   `requestState`; la respuesta lo gasta con un `UPDATE … WHERE` si es la misma clave, la misma
   herramienta, los mismos argumentos y no han pasado 10 minutos. Vale una vez, en cualquier réplica, y
   sin firmar nada. Un cliente que no sabe preguntar no puede usarla.
6. **Lo apuntado incluye los argumentos**, porque sin ellos «borró una tarea» no dice cuál, y se borra a
   los 30 días. Lo borra también apuntar uno nuevo: un proyecto con cuentas locales puede no tener
   worker. Nunca van a los logs.
7. **`rmcp`, dentro de `puerto-mcp`.** Es el SDK oficial y habla la versión sin sesiones de MCP
   (2026-07-28), que sirve cualquier réplica. `poem-mcpserver` va con sesiones y lleva parado desde
   2025-10. Un proyecto no ve ninguno de los dos: su contrato es el trait `Herramienta`.
8. **Solo `--auth local`.** Con un proveedor OIDC la cuenta es suya, y lo correcto es OAuth, no una clave
   nuestra. Queda fuera, con claude.ai y ChatGPT, que además piden un servidor público.

## Consecuencias

- El modelo elige bien (20 de 20 frases en la prueba de la 53.5), pero no dice las palabras exactas: una
  herramienta que no encuentra algo tiene que enumerar lo que hay. Lo dice el fichero generado.
- `api` depende de `aplicacion_<c>` y `dominio_<c>` de lo que usan sus herramientas.
- Un modelo puede repetir una llamada con otros argumentos, y ninguna clave de idempotencia lo evita:
  mejor «dar por hecha» que «cambiar el estado».
- No hay límite de usos por clave. Hará falta cuando el modelo lo pague la app.
