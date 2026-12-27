# 0039 — Las respuestas de la API, compartidas en `puerto-web`

**Estado:** Aceptada (2026-12-27). Especificación: `PLAN.md` § 46.3. Sustituye a la ADR-0002 (el
`allow(clippy::large_enum_variant)` de `respuestas.rs`) en las entidades nuevas.

## Contexto

Cada entidad escribía en `respuestas.rs` cinco enums `ApiResponse` con su `from_status`, unas 170
líneas, y cada transición otro más. De una entidad a otra solo cambiaba el nombre: los estados son los
mismos porque los decide `errores.rs`, que es exhaustivo. Cada handler repetía además el mismo `match`
para convertir el error.

## Decisión

1. **Un handler responde `Result<éxito, error>`.** El éxito es `Json<T>` (200), `Creado<T>` (201) o
   `SinContenido` (204); el error, un tipo por operación: `ErrorCrear`, `ErrorObtener` (y
   `ErrorBorrar`, el mismo), `ErrorListar`, `ErrorActualizar` (también las transiciones). Viven en
   `puerto_web::respuestas`. El cuerpo del handler es una llamada con `.map_err(a_respuesta_error)?`.
2. **Un tipo por operación, no uno para todas.** Con uno solo, la especificación OpenAPI diría que
   listar responde 404 o 409. poem-openapi junta en el documento los estados de los dos lados del
   `Result`.
3. **`a_respuesta_error` no cambia** y sigue en la entidad: qué error es qué estado es del proyecto.
   Cada tipo se construye de su `(StatusCode, Json<RespuestaError>)`; un estado que no documenta es 500,
   como antes con `from_status`.
4. **Una ruta con otros estados declara su propio enum**, con `from_status` si lleva
   `#[requiere_rol]`, que entiende las dos formas. Es lo que hace el demo `Saludo`, y lo que siguen
   haciendo las entidades de antes de la 0.35.
5. **El 503 se documenta siempre**, también en las rutas públicas (antes, solo en las protegidas): es lo
   que responde un servicio del que depende la ruta, y así no hace falta un enum propio para eso.

## Consecuencias

- Unas 170 líneas menos por entidad y 45 menos por transición.
- Un error sale del handler como `Err`. Los middleware de `puerto-web` lo tratan igual (CORS pone sus
  cabeceras, hay un test); uno propio que solo mire el `Ok` no lo vería.
- En las trazas, una respuesta de error se registra con el mensaje `error` en lugar de `response`, al mismo
  nivel y con su estado.
- `generar campo` sigue fusionando una entidad de antes: el cambio está en los dos lados de la fusión.
