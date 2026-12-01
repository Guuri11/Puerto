# 0035 — El ciclo de la cuenta local: tokens de un solo uso y correos desde el caso de uso

**Estado:** Aceptada (2026-12-01). Especificación: `PLAN.md` § Fase 39. Completa la ADR-0021 § 2
(las cuentas locales) y resuelve, para estos dos correos, el envío desde un caso de uso que la
ADR-0020 § 3 dejó pendiente.

## Contexto

`--auth local` registraba, abría y cerraba sesiones, y nada más. La ADR-0021 lo dejó dicho: «later,
resets passwords and verifies addresses», a la espera de poder enviar un correo desde un caso de
uso. Faltaban cuatro cosas: restablecer una contraseña olvidada, saber si un email es de quien lo
registró, cambiar la contraseña y editar el perfil.

Cómo lo resuelven los generadores con los que se compara Puerto:

| | El token | Dónde vive | Vigencia | Al restablecer | Verificar el email |
|---|---|---|---|---|---|
| Phoenix (`mix phx.gen.auth`) | aleatorio; la fila guarda su hash | `users_tokens (token, context, sent_to)`, la misma tabla que las sesiones | 1 día restablecer, 7 confirmar | borra todos los tokens del usuario, sesiones incluidas | `confirmed_at`; no bloquea el login |
| Rails 8 (generador de auth) | firmado (`generates_token_for`), atado al hash de la contraseña | ninguna tabla | 15 min | 8.1: `sessions.destroy_all` | no lo trae |
| Laravel (Fortify) | aleatorio, hasheado | `password_reset_tokens (email, token)` | 60 min | opcional (`logoutOtherDevices`) | URL firmada temporal; el middleware `verified` protege rutas |
| Devise | aleatorio; la fila guarda su digest | columnas en `users` | 6 h | no | `confirmable`; por defecto bloquea el login |

Los cuatro responden lo mismo exista o no el email al pedir el restablecimiento («si tu email está
registrado, recibirás…»), y todos envían el correo desde la petición o lo encolan como un trabajo.

## Decisión

### 1. Tokens de un solo uso en una tabla, como las sesiones

`puerto_nucleo::auth::AlmacenTokens { emitir, canjear }` y `puerto_sqlx::auth::TokensPostgres`
sobre `tokens (hash_token, id_usuario, uso, creado_en, expira_en)`. El token son 256 bits
aleatorios y la fila guarda su SHA-256, igual que una sesión (ADR-0021 § 2): una copia de la tabla
no restablece ninguna contraseña. `uso` (`USO_RESTABLECER`, `USO_VERIFICAR`, o el que añada un
proyecto) es el `context` de Phoenix. `emitir` sustituye los tokens del mismo usuario y uso, así
que solo vale el último enlace enviado; `canjear` borra la fila, así que un enlace vale una vez.

Un token firmado (Rails) ahorraría la tabla y obligaría a guardar y rotar una clave, lo que la
ADR-0021 § 2 ya rechazó para las sesiones. Una tabla de restablecimientos por email (Laravel) no
sirve para verificar.

### 2. Los dos correos salen del caso de uso

`solicitar_restablecimiento` y `enviar_verificacion` reciben su `EnviadorCorreo<Nombre>` (dos
`[[correo]]` normales que `puerto nuevo --auth local` escribe, del usuario desde entonces) y envían
en la misma petición. La ADR-0020 § 3 lo dejó fuera porque `bootstrap.rs` se regenera y no podía
recibir una dependencia escrita a mano; los casos de uso de auth, en cambio, ya los construye
Puerto en `bootstrap.rs`, así que es Puerto quien les da el enviador.

Mandarlos por el worker obligaría a `--auth local` a pedir `--eventos`, y el token viajaría en
claro por el `outbox` hasta que alguien lo podara: justo lo que el hash de las sesiones evita.

### 3. Restablecer no dice qué emails existen

`POST /auth/restablecimiento` responde 204 haya cuenta o no, y también si el envío falla (se
registra con `error`). No se iguala el tiempo de las dos respuestas: el registro ya dice si un
email tiene cuenta (409), así que igualarlo aquí no cerraría nada.

### 4. La verificación solo se marca

`credenciales.email_verificado_en`, y `Principal.email_verificado: Option<bool>`: `Some` en una
cuenta local, `None` cuando quien autentica no lo sabe (OIDC, `Principal::sistema`). Quien no ha
verificado inicia sesión igual; un caso de uso que lo exige compara con `Some(true)`. Bloquear el
login (Devise) deja a la persona fuera por un correo que no llegó, y es una línea en el `login` del
proyecto. La columna va en `credenciales`, no en `usuarios`: es un dato de la cuenta local, y así
`usuarios`, su repositorio y la entidad siguen siendo los mismos en los dos modos.

### 5. Cambiar o restablecer la contraseña revoca todas las sesiones

`AlmacenSesiones::revocar_todas`, como Phoenix y Rails 8.1: quien cambia la contraseña porque
alguien entró en su cuenta lo saca. `cambiar_contrasena` abre después una sesión nueva y la
devuelve, así que quien la cambia sigue dentro. Una contraseña actual equivocada es un 422
(`usuario.validacion.contrasena_incorrecta`), no un 401: la web trata un 401 como una sesión caída
y manda a iniciar sesión.

### 6. El perfil es el nombre

`PUT /auth/perfil { nombre }`. El email es el sujeto de la cuenta local (ADR-0021 § 3): cambiarlo
pide verificar el nuevo antes de usarlo, y queda para otra fase.

## Alternativas rechazadas

- **Tokens firmados (Rails 8).** Ver § 1.
- **Los correos por el worker.** Ver § 2.
- **Bloquear el login hasta verificar (Devise).** Ver § 4.
- **El estado de verificación en `usuarios`.** Lo tendría también OIDC, que no lo rellena.

## Consecuencias

- `AlmacenSesiones` y `AlmacenCredenciales` ganan un método obligatorio: un adaptador propio deja de
  compilar hasta que lo implementa. Un método por defecto que no hiciera nada sería un fallo de
  seguridad silencioso.
- Un proyecto local de antes gana la columna y la tabla con una migración que le prepara la guía de
  `puerto actualizar`; los casos de uso, las rutas y la web nuevas no le llegan solos, porque esos
  ficheros son suyos. Mientras no los tenga, `bootstrap.rs` no los cablea (lo decide la existencia
  de `solicitar_restablecimiento.rs`), así que regenerarlo no le rompe la compilación.
- Los tokens caducados se quedan en `tokens` hasta que el proyecto los poda, como las sesiones.
- Sin límite de intentos, `POST /auth/restablecimiento` envía tantos correos como se le pidan.
