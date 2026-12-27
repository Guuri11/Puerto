# 0038 — Los intentos del login: por email, en Postgres y con la regla en el proyecto

**Estado:** Aceptada (2026-12-27). Especificación: `PLAN.md` § 46.1. Completa la ADR-0021 § 2 (las
cuentas locales).

## Contexto

`POST /auth/login` admitía tantos intentos como cupieran. El hash argon2id los frena y los 12
caracteres mínimos descartan las contraseñas cortas, pero una filtrada de otro sitio se prueba igual.

Cómo lo limitan los generadores con los que se compara Puerto:

| | Por qué se cuenta | El límite | Dónde |
|---|---|---|---|
| Rails 8 (generador de auth) | la IP | 10 en 3 minutos | la caché (`rate_limit`) |
| Laravel (Fortify) | el email y la IP juntos | 5 por minuto | la caché |
| Devise (`lockable`) | la cuenta | 20, y se desbloquea por correo o a la hora | columnas en `users` |
| Phoenix (`mix phx.gen.auth`) | nada | — | — |

## Decisión

1. **Por email.** La API de un proyecto generado casi siempre está detrás de un proxy: la IP que ve es
   la del proxy, y la de `X-Forwarded-For` la escribe quien quiera si el proxy no la limpia. Puerto no
   sabe cuál de los dos casos es, y equivocarse deja el límite sin efecto o echa a todo el mundo a la
   vez. Contar por email e IP juntos no para a quien reparte los intentos entre muchas IP.
2. **Los emails sin cuenta cuentan igual**, así que el 429 no dice cuáles la tienen (como el 401 y el
   señuelo de la ADR-0021 § 2).
3. **En Postgres, en una sentencia y antes de comprobar la contraseña.** Una cuenta en memoria se
   pierde al reiniciar y no la comparten dos réplicas. Contar después de comprobar dejaría pasar todas las
   peticiones que lleguen a la vez.
4. **La ventana es fija y empieza con el primer intento** (10 en 15 minutos): insistir no la alarga.
5. **La regla vive en `login.rs`, del proyecto; el runtime solo cuenta** (`AlmacenIntentos`). Otro
   límite, u otra respuesta, se cambia ahí, sin una variable de entorno por cada número.

## Consecuencias

- Quien sepa un email puede dejarlo sin login 15 minutos, y volver a hacerlo. Las sesiones ya abiertas
  siguen valiendo (duran 30 días), y restablecer la contraseña no lo salta. Es el precio de no fiarse de
  la IP; quien controle su proxy puede limitar ahí por IP, además.
- No para a quien prueba una contraseña con muchos emails distintos: cada uno tiene su cuenta.
- La tabla `intentos_login` guarda una fila por email probado, con su SHA-256. `limpiar_registros` la
  poda, donde haya worker.
- Un proyecto de antes no lo recibe al subir: `login.rs` es suyo. La guía de la 0.35 da los pasos, y
  `bootstrap.rs` lo cablea cuando `login.rs` usa `AlmacenIntentos`.
