//! Local accounts (ADR-0021 § 2): the sessions `login` opens and the password hashes it checks.
//! Their tables are [`crate::MIGRACION_USUARIOS`] and [`crate::MIGRACION_AUTH`], which
//! `puerto new --auth local` writes into the project.
//!
//! A session is an opaque token — 32 random bytes, base64url — and its row keeps only the token's
//! SHA-256. Revoking is a `DELETE`; there is no signing key to keep or rotate, and a lookup per
//! request is the cost.

use std::time::Duration;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, TimeDelta, Utc};
use puerto_nucleo::ErrorRepositorio;
use puerto_nucleo::auth::{
    AlmacenCredenciales, AlmacenIntentos, AlmacenSesiones, AlmacenTokens, Autenticador, ErrorAuth,
    Principal, Sesion,
};
use sha2::{Digest, Sha256};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::mapear_error_sqlx;
use crate::programadas::existe;

/// How long a session lasts when `AUTH_SESSION_TTL` is not set.
pub const TTL_SESION_POR_DEFECTO: Duration = Duration::from_secs(30 * 24 * 3600);

/// A new session token: 256 random bits, base64url without padding (43 characters).
pub fn generar_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// What a session row keeps of its token.
pub fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

/// `AUTH_SESSION_TTL` — `30d`, `12h`, `90m` — or [`TTL_SESION_POR_DEFECTO`] when it is not set. A set
/// but invalid value is an error: a startup error, not a silent default.
pub fn ttl_sesion_from_env() -> Result<Duration, String> {
    let _ = dotenvy::dotenv();
    match std::env::var("AUTH_SESSION_TTL") {
        Err(_) => Ok(TTL_SESION_POR_DEFECTO),
        Ok(value) => parsear_ttl(&value).ok_or_else(|| {
            format!("AUTH_SESSION_TTL={value} no es una duración: usa días, horas o minutos (30d, 12h, 90m)")
        }),
    }
}

/// `<n>d`, `<n>h` or `<n>m`, `n` > 0.
pub fn parsear_ttl(value: &str) -> Option<Duration> {
    let value = value.trim();
    let unit = match value.chars().last()? {
        'd' => 24 * 3600,
        'h' => 3600,
        'm' => 60,
        _ => return None,
    };
    let n: u64 = value[..value.len() - 1].parse().ok()?;
    if n == 0 {
        return None;
    }
    n.checked_mul(unit).map(Duration::from_secs)
}

/// `sesiones`: an [`AlmacenSesiones`] for `login` and `logout`, and the [`Autenticador`] of a
/// local project — the presented token's hash, joined with its user. The roles are the
/// `usuarios.roles` column (`task auth:conceder`).
pub struct SesionesPostgres {
    pool: PgPool,
    ttl: TimeDelta,
}

impl SesionesPostgres {
    pub fn new(pool: PgPool, ttl: Duration) -> Self {
        Self {
            pool,
            ttl: TimeDelta::from_std(ttl).unwrap_or(TimeDelta::MAX),
        }
    }
}

/// What [`principal_de_fila`] reads: `usuarios` as `u` and, joined with a `LEFT JOIN`, `credenciales`
/// as `c`.
pub(crate) const COLUMNAS_PRINCIPAL: &str = "u.id AS id_usuario, u.sujeto, u.email, u.nombre, u.roles, \
     c.email_verificado_en IS NOT NULL AS email_verificado";

/// Who a session or a personal key belongs to.
pub(crate) fn principal_de_fila(fila: &PgRow) -> Result<Principal, sqlx::Error> {
    let mut principal = Principal::new(
        fila.try_get("id_usuario")?,
        fila.try_get::<String, _>("sujeto")?,
    )
    .con_roles(fila.try_get::<Vec<String>, _>("roles")?)
    .con_email_verificado(fila.try_get("email_verificado")?);
    principal.email = fila.try_get("email")?;
    principal.nombre = fila.try_get("nombre")?;
    Ok(principal)
}

/// A new random token, or `NoDisponible` (logged) when the system has no randomness to give.
pub(crate) fn token_nuevo(tabla: &str) -> Result<String, ErrorRepositorio> {
    generar_token().map_err(|err| {
        tracing::error!(error = %err, "{tabla}: no hay aleatoriedad para un token");
        ErrorRepositorio::NoDisponible
    })
}

#[async_trait]
impl AlmacenSesiones for SesionesPostgres {
    async fn abrir(&self, user_id: Uuid) -> Result<Sesion, ErrorRepositorio> {
        let token = token_nuevo("sesiones")?;
        let expires_at = Utc::now() + self.ttl;
        sqlx::query("INSERT INTO sesiones (hash_token, id_usuario, expira_en) VALUES ($1, $2, $3)")
            .bind(&hash_token(&token)[..])
            .bind(user_id)
            .bind(expires_at)
            .execute(&self.pool)
            .await
            .map_err(|err| {
                tracing::error!(error = %err, %user_id, "sesiones: no se pudo abrir");
                mapear_error_sqlx(&err)
            })?;
        Ok(Sesion::new(token, expires_at))
    }

    async fn revocar(&self, token: &str) -> Result<(), ErrorRepositorio> {
        sqlx::query("DELETE FROM sesiones WHERE hash_token = $1")
            .bind(&hash_token(token)[..])
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|err| {
                tracing::error!(error = %err, "sesiones: no se pudo revocar");
                mapear_error_sqlx(&err)
            })
    }

    async fn revocar_todas(&self, user_id: Uuid) -> Result<(), ErrorRepositorio> {
        let failed = |err: sqlx::Error| {
            tracing::error!(error = %err, %user_id, "sesiones: no se pudieron revocar todas");
            mapear_error_sqlx(&err)
        };
        // One statement: whoever got into the account keeps neither a session nor a key.
        let sql = if existe(&self.pool, "claves_personales")
            .await
            .map_err(failed)?
        {
            "WITH claves AS (DELETE FROM claves_personales WHERE id_usuario = $1) \
             DELETE FROM sesiones WHERE id_usuario = $1"
        } else {
            "DELETE FROM sesiones WHERE id_usuario = $1"
        };
        sqlx::query(sql)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(failed)
    }
}

#[async_trait]
impl Autenticador for SesionesPostgres {
    async fn autenticar(&self, token: &str) -> Result<Principal, ErrorAuth> {
        let failed = |err: sqlx::Error| {
            tracing::error!(error = %err, "sesiones: falló la búsqueda");
            ErrorAuth::NoDisponible
        };
        let row = sqlx::query(&format!(
            "SELECT {COLUMNAS_PRINCIPAL}, s.expira_en \
             FROM sesiones s JOIN usuarios u ON u.id = s.id_usuario \
             LEFT JOIN credenciales c ON c.id_usuario = u.id WHERE s.hash_token = $1"
        ))
        .bind(&hash_token(token)[..])
        .fetch_optional(&self.pool)
        .await
        .map_err(failed)?
        .ok_or(ErrorAuth::Invalido)?;
        if row
            .try_get::<DateTime<Utc>, _>("expira_en")
            .map_err(failed)?
            <= Utc::now()
        {
            return Err(ErrorAuth::Expirado);
        }
        principal_de_fila(&row).map_err(failed)
    }
}

/// `credenciales`: one password hash per user.
pub struct CredencialesPostgres {
    pool: PgPool,
}

impl CredencialesPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AlmacenCredenciales for CredencialesPostgres {
    async fn hash_contrasena(&self, user_id: Uuid) -> Result<Option<String>, ErrorRepositorio> {
        sqlx::query_scalar("SELECT hash_contrasena FROM credenciales WHERE id_usuario = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|err| {
                tracing::error!(error = %err, %user_id, "credenciales: falló la lectura");
                mapear_error_sqlx(&err)
            })
    }

    async fn guardar_hash_contrasena(
        &self,
        user_id: Uuid,
        hash: &str,
    ) -> Result<(), ErrorRepositorio> {
        sqlx::query(
            "INSERT INTO credenciales (id_usuario, hash_contrasena) VALUES ($1, $2) \
             ON CONFLICT (id_usuario) DO UPDATE SET hash_contrasena = EXCLUDED.hash_contrasena, \
             actualizado_en = now()",
        )
        .bind(user_id)
        .bind(hash)
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(|err| {
            tracing::error!(error = %err, %user_id, "credenciales: falló la escritura");
            mapear_error_sqlx(&err)
        })
    }

    async fn marcar_email_verificado(&self, user_id: Uuid) -> Result<(), ErrorRepositorio> {
        sqlx::query(
            "UPDATE credenciales SET email_verificado_en = now() \
             WHERE id_usuario = $1 AND email_verificado_en IS NULL",
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(|err| {
            tracing::error!(error = %err, %user_id, "credenciales: no se pudo marcar el email");
            mapear_error_sqlx(&err)
        })
    }
}

/// `tokens`: the one-time tokens of the links a mail carries (ADR-0035 § 1). Like a session, the
/// row keeps only the token's SHA-256.
pub struct TokensPostgres {
    pool: PgPool,
}

impl TokensPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AlmacenTokens for TokensPostgres {
    async fn emitir(
        &self,
        user_id: Uuid,
        uso: &str,
        vigencia: Duration,
    ) -> Result<String, ErrorRepositorio> {
        let token = token_nuevo("tokens")?;
        let expires_at = Utc::now() + TimeDelta::from_std(vigencia).unwrap_or(TimeDelta::MAX);
        // One statement: the previous tokens of this use go with the same write that adds the new one.
        sqlx::query(
            "WITH anteriores AS (DELETE FROM tokens WHERE id_usuario = $2 AND uso = $3) \
             INSERT INTO tokens (hash_token, id_usuario, uso, expira_en) VALUES ($1, $2, $3, $4)",
        )
        .bind(&hash_token(&token)[..])
        .bind(user_id)
        .bind(uso)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %user_id, uso, "tokens: no se pudo emitir");
            mapear_error_sqlx(&err)
        })?;
        Ok(token)
    }

    async fn canjear(&self, token: &str, uso: &str) -> Result<Option<Uuid>, ErrorRepositorio> {
        let row: Option<(Uuid, DateTime<Utc>)> = sqlx::query_as(
            "DELETE FROM tokens WHERE hash_token = $1 AND uso = $2 RETURNING id_usuario, expira_en",
        )
        .bind(&hash_token(token)[..])
        .bind(uso)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, uso, "tokens: no se pudo canjear");
            mapear_error_sqlx(&err)
        })?;
        Ok(row
            .filter(|(_, expires_at)| *expires_at > Utc::now())
            .map(|(user_id, _)| user_id))
    }
}

/// `intentos_login`: the login attempts of each email (ADR-0038). Like a token, the row keeps only the
/// email's SHA-256.
pub struct IntentosPostgres {
    pool: PgPool,
}

impl IntentosPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AlmacenIntentos for IntentosPostgres {
    async fn registrar(&self, email: &str, ventana: Duration) -> Result<u32, ErrorRepositorio> {
        // One statement: the row lock puts simultaneous attempts in line, each with its own count.
        let attempts: i32 = sqlx::query_scalar(
            "INSERT INTO intentos_login AS i (hash_email) VALUES ($1) \
             ON CONFLICT (hash_email) DO UPDATE SET \
             intentos = CASE WHEN i.empezado_en <= now() - make_interval(secs => $2) \
                        THEN 1 ELSE i.intentos + 1 END, \
             empezado_en = CASE WHEN i.empezado_en <= now() - make_interval(secs => $2) \
                           THEN now() ELSE i.empezado_en END \
             RETURNING intentos",
        )
        .bind(&hash_token(email)[..])
        .bind(ventana.as_secs_f64())
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "intentos_login: no se pudo registrar");
            mapear_error_sqlx(&err)
        })?;
        Ok(attempts.unsigned_abs())
    }

    async fn borrar(&self, email: &str) -> Result<(), ErrorRepositorio> {
        sqlx::query("DELETE FROM intentos_login WHERE hash_email = $1")
            .bind(&hash_token(email)[..])
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|err| {
                tracing::error!(error = %err, "intentos_login: no se pudo borrar");
                mapear_error_sqlx(&err)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_make_a_new_url_safe_token_of_256_bits_each_time() {
        // Act
        let first = generar_token().unwrap();
        let second = generar_token().unwrap();

        // Assert
        assert_eq!(first.len(), 43);
        assert!(
            first
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(first, second);
    }

    #[test]
    fn should_hash_a_token_the_same_way_every_time() {
        assert_eq!(hash_token("abc"), hash_token("abc"));
        assert_ne!(hash_token("abc"), hash_token("abd"));
    }

    #[test]
    fn should_read_days_hours_and_minutes() {
        assert_eq!(
            parsear_ttl("30d"),
            Some(Duration::from_secs(30 * 24 * 3600))
        );
        assert_eq!(parsear_ttl("12h"), Some(Duration::from_secs(12 * 3600)));
        assert_eq!(parsear_ttl(" 90m "), Some(Duration::from_secs(90 * 60)));
    }

    #[test]
    fn should_refuse_a_ttl_without_a_unit_a_zero_or_an_overflow() {
        for value in [
            "30",
            "0d",
            "-1d",
            "d",
            "",
            "1w",
            "1.5d",
            "99999999999999999999d",
        ] {
            assert_eq!(parsear_ttl(value), None, "{value}");
        }
    }
}
