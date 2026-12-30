//! Auth (ADR-0021): who is calling and the port that says so. A route sees a [`Principal`], never a
//! token; where the token was checked — an OIDC provider, a local session — is the
//! [`Autenticador`]'s business. The adapters are `puerto-auth`'s and `puerto-sqlx`'s, the HTTP
//! side (`BearerAuth`, `#[requiere_rol]`) `puerto-web`'s.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::ErrorRepositorio;

/// The authenticated caller.
///
/// `id_usuario` is the local `User` row every caller has (ADR-0021 § 3); `sujeto` is who the
/// provider says it is. `roles` decide `#[requiere_rol]`; rules that depend on data take the
/// principal in their params and decide in the use case.
///
/// `#[non_exhaustive]`: built with [`Principal::new`] and the `with_*` methods, so a new field
/// later breaks no one.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub id_usuario: Uuid,
    pub sujeto: String,
    pub email: Option<String>,
    pub nombre: Option<String>,
    pub roles: Vec<String>,
    /// Whether the account proved it owns `email` (ADR-0035 § 4): `Some` in a local account, `None`
    /// when the authenticator does not know (OIDC, [`Principal::sistema`]). Nothing is refused on it;
    /// a use case that requires it compares with `Some(true)`.
    pub email_verificado: Option<bool>,
}

impl Principal {
    pub fn new(id_usuario: Uuid, sujeto: impl Into<String>) -> Self {
        Self {
            id_usuario,
            sujeto: sujeto.into(),
            email: None,
            nombre: None,
            roles: Vec::new(),
            email_verificado: None,
        }
    }

    /// Who acts when no one called: the worker, a job. `id_usuario` is nil (no `User` row), the
    /// subject `sistema:<nombre>`, and no roles — roles guard routes, and this caller takes none.
    /// A consumer passes it as the `actor` of the protected use cases it calls (27.14).
    pub fn sistema(nombre: &str) -> Self {
        Self::new(Uuid::nil(), format!("sistema:{nombre}"))
    }

    pub fn con_id_usuario(mut self, id_usuario: Uuid) -> Self {
        self.id_usuario = id_usuario;
        self
    }

    pub fn con_email(mut self, email: impl Into<String>) -> Self {
        self.email = Some(email.into());
        self
    }

    pub fn con_nombre(mut self, nombre: impl Into<String>) -> Self {
        self.nombre = Some(nombre.into());
        self
    }

    pub fn con_roles<I, S>(mut self, roles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.roles = roles.into_iter().map(Into::into).collect();
        self
    }

    pub fn con_email_verificado(mut self, email_verificado: bool) -> Self {
        self.email_verificado = Some(email_verificado);
        self
    }

    /// Whether the caller holds `role` — compared exactly, as the provider or the `roles` column
    /// spells it.
    pub fn tiene_rol(&self, role: &str) -> bool {
        self.roles.iter().any(|held| held == role)
    }
}

/// Why a token did not become a [`Principal`]. The first two are the caller's (401), the last is
/// ours (503): the adapter logs the cause, the API answers the code.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ErrorAuth {
    /// Malformed, badly signed, for another issuer or audience, or an unknown session.
    #[error("auth.invalido")]
    Invalido,
    /// Was valid once: the token or the session expired.
    #[error("auth.expirado")]
    Expirado,
    /// Could not be checked: the provider or the database is unreachable.
    #[error("auth.no_disponible")]
    NoDisponible,
}

/// Turns a bearer token into the caller. `bootstrap.rs` registers one on the routes;
/// `puerto_web::auth::BearerAuth` asks it on every protected request.
#[async_trait]
pub trait Autenticador: Send + Sync {
    async fn autenticar(&self, token: &str) -> Result<Principal, ErrorAuth>;
}

// ── Local mode (ADR-0021 § 2): the API is the identity provider ─────────────────

/// Hashing a password failed — ours, not the caller's (500).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("auth.hash_fallido")]
pub struct ErrorHash;

/// Turns passwords into stored hashes and checks them. `puerto_auth::HasherArgon2` in a project;
/// the generated `register_user` and `login` use cases see only this port.
#[async_trait]
pub trait HasherContrasena: Send + Sync {
    async fn hash(&self, password: &str) -> Result<String, ErrorHash>;

    /// Whether `password` matches `hash`. `None` — an unknown email — still does the work against
    /// a fixed hash and answers `false`: the caller cannot tell the two cases apart by the time
    /// the answer takes.
    async fn verificar(&self, password: &str, hash: Option<String>) -> bool;
}

/// Where each user's password hash is kept, apart from the user (`User` carries no secret).
#[async_trait]
pub trait AlmacenCredenciales: Send + Sync {
    async fn hash_contrasena(&self, id_usuario: Uuid) -> Result<Option<String>, ErrorRepositorio>;
    /// Sets or replaces the user's hash.
    async fn guardar_hash_contrasena(
        &self,
        id_usuario: Uuid,
        hash: &str,
    ) -> Result<(), ErrorRepositorio>;
    /// The user proved they own their email (ADR-0035 § 4). Marking twice keeps the first date.
    async fn marcar_email_verificado(&self, id_usuario: Uuid) -> Result<(), ErrorRepositorio>;
}

/// A session `login` opened: the opaque token the client sends back as a bearer token, and when
/// it stops being accepted.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sesion {
    pub token: String,
    pub expira_en: DateTime<Utc>,
}

impl Sesion {
    pub fn new(token: impl Into<String>, expira_en: DateTime<Utc>) -> Self {
        Self {
            token: token.into(),
            expira_en,
        }
    }
}

/// Opens and revokes sessions. `puerto_sqlx::auth::PgSessions` keeps them, and is the
/// [`Autenticador`] of a local project too.
#[async_trait]
pub trait AlmacenSesiones: Send + Sync {
    async fn abrir(&self, id_usuario: Uuid) -> Result<Sesion, ErrorRepositorio>;
    /// Revokes the session `token` opened; an unknown token is already revoked.
    async fn revocar(&self, token: &str) -> Result<(), ErrorRepositorio>;
    /// Revokes every session of the user, and their personal keys if the project has them
    /// ([`crate::claves`]): what changing or resetting a password does (ADR-0035 § 5, ADR-0044).
    async fn revocar_todas(&self, id_usuario: Uuid) -> Result<(), ErrorRepositorio>;
}

/// The `uso` of the token a password reset link carries.
pub const USO_RESTABLECER: &str = "restablecer_contrasena";
/// The `uso` of the token an email verification link carries.
pub const USO_VERIFICAR: &str = "verificar_email";

/// One-time tokens (ADR-0035 § 1): what a link in a mail carries. `puerto_sqlx::auth::TokensPostgres`
/// keeps only their hash, like a session's.
#[async_trait]
pub trait AlmacenTokens: Send + Sync {
    /// A new token for `uso`, valid for `vigencia`. It replaces the user's previous tokens for the same
    /// `uso`: only the last link sent works.
    async fn emitir(
        &self,
        id_usuario: Uuid,
        uso: &str,
        vigencia: Duration,
    ) -> Result<String, ErrorRepositorio>;
    /// Spends `token`: its user the first time, `None` after that — and for an unknown token, one
    /// of another `uso` or an expired one.
    async fn canjear(&self, token: &str, uso: &str) -> Result<Option<Uuid>, ErrorRepositorio>;
}

/// How many times someone tried to log in to each email (ADR-0038): what `login` limits. An email
/// without an account counts too, so the limit does not tell which ones have it.
/// `puerto_sqlx::auth::IntentosPostgres` keeps them.
#[async_trait]
pub trait AlmacenIntentos: Send + Sync {
    /// Counts one more attempt on `email` and answers how many it has, this one included, since the
    /// first of the last `ventana`. Counted before the password is checked: attempts at the same
    /// time do not slip past the limit.
    async fn registrar(&self, email: &str, ventana: Duration) -> Result<u32, ErrorRepositorio>;
    /// The login went through: the next attempt is the first again.
    async fn borrar(&self, email: &str) -> Result<(), ErrorRepositorio>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use super::*;
    use mockall::mock;

    /// Quien llama, para los tests (ADR-0021): un usuario con sesión y un id nuevo, con o sin
    /// roles.
    #[derive(Debug, Default)]
    pub struct MadrePrincipal {
        roles: Vec<String>,
    }

    impl MadrePrincipal {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn con_roles<I, S>(mut self, roles: I) -> Self
        where
            I: IntoIterator<Item = S>,
            S: Into<String>,
        {
            self.roles = roles.into_iter().map(Into::into).collect();
            self
        }

        pub fn construir(self) -> Principal {
            let id_usuario = Uuid::now_v7();
            Principal::new(id_usuario, format!("sujeto-{id_usuario}"))
                .con_email(format!("{}@example.com", id_usuario.simple()))
                .con_nombre("Ada Lovelace")
                .con_roles(self.roles)
        }

        /// Alguien con sesión y sin ningún rol.
        pub fn aleatorio() -> Principal {
            Self::new().construir()
        }
    }

    mock! {
        pub Autenticador {}

        #[async_trait]
        impl Autenticador for Autenticador {
            async fn autenticar(&self, token: &str) -> Result<Principal, ErrorAuth>;
        }
    }

    mock! {
        pub HasherContrasena {}

        #[async_trait]
        impl HasherContrasena for HasherContrasena {
            async fn hash(&self, password: &str) -> Result<String, ErrorHash>;
            async fn verificar(&self, password: &str, hash: Option<String>) -> bool;
        }
    }

    mock! {
        pub AlmacenCredenciales {}

        #[async_trait]
        impl AlmacenCredenciales for AlmacenCredenciales {
            async fn hash_contrasena(&self, id_usuario: Uuid) -> Result<Option<String>, ErrorRepositorio>;
            async fn guardar_hash_contrasena(&self, id_usuario: Uuid, hash: &str) -> Result<(), ErrorRepositorio>;
            async fn marcar_email_verificado(&self, id_usuario: Uuid) -> Result<(), ErrorRepositorio>;
        }
    }

    mock! {
        pub AlmacenSesiones {}

        #[async_trait]
        impl AlmacenSesiones for AlmacenSesiones {
            async fn abrir(&self, id_usuario: Uuid) -> Result<Sesion, ErrorRepositorio>;
            async fn revocar(&self, token: &str) -> Result<(), ErrorRepositorio>;
            async fn revocar_todas(&self, id_usuario: Uuid) -> Result<(), ErrorRepositorio>;
        }
    }

    mock! {
        pub AlmacenTokens {}

        #[async_trait]
        impl AlmacenTokens for AlmacenTokens {
            async fn emitir(&self, id_usuario: Uuid, uso: &str, vigencia: Duration) -> Result<String, ErrorRepositorio>;
            async fn canjear(&self, token: &str, uso: &str) -> Result<Option<Uuid>, ErrorRepositorio>;
        }
    }

    mock! {
        pub AlmacenIntentos {}

        #[async_trait]
        impl AlmacenIntentos for AlmacenIntentos {
            async fn registrar(&self, email: &str, ventana: Duration) -> Result<u32, ErrorRepositorio>;
            async fn borrar(&self, email: &str) -> Result<(), ErrorRepositorio>;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dobles::{
        MockAlmacenCredenciales, MockAlmacenSesiones, MockAlmacenTokens, MockAutenticador,
        MockHasherContrasena,
    };
    use super::*;

    #[test]
    fn should_build_a_fresh_caller_with_the_roles_it_is_given() {
        // Act
        let admin = dobles::MadrePrincipal::new()
            .con_roles(["admin"])
            .construir();
        let otro = dobles::MadrePrincipal::aleatorio();

        // Assert
        assert!(admin.tiene_rol("admin"));
        assert!(otro.roles.is_empty());
        assert_ne!(admin.id_usuario, otro.id_usuario);
    }

    #[test]
    fn should_hold_no_role_or_profile_when_built_from_an_id_and_a_subject() {
        // Arrange
        let id_usuario = Uuid::now_v7();

        // Act
        let principal = Principal::new(id_usuario, "auth0|ada");

        // Assert
        assert_eq!(principal.id_usuario, id_usuario);
        assert_eq!(principal.sujeto, "auth0|ada");
        assert_eq!(principal.email, None);
        assert_eq!(principal.nombre, None);
        assert!(principal.roles.is_empty());
        assert_eq!(principal.email_verificado, None);
    }

    #[test]
    fn should_say_whether_the_email_is_verified_when_the_authenticator_knows() {
        // Act
        let verificado = Principal::new(Uuid::nil(), "ada").con_email_verificado(true);
        let sin_verificar = Principal::new(Uuid::nil(), "ada").con_email_verificado(false);

        // Assert
        assert_eq!(verificado.email_verificado, Some(true));
        assert_eq!(sin_verificar.email_verificado, Some(false));
    }

    #[test]
    fn should_carry_the_profile_when_given_one() {
        // Arrange
        let id_usuario = Uuid::now_v7();

        // Act
        let principal = Principal::new(Uuid::nil(), "ada")
            .con_id_usuario(id_usuario)
            .con_email("ada@example.com")
            .con_nombre("Ada Lovelace")
            .con_roles(["admin", "editor"]);

        // Assert
        assert_eq!(principal.id_usuario, id_usuario);
        assert_eq!(principal.email.as_deref(), Some("ada@example.com"));
        assert_eq!(principal.nombre.as_deref(), Some("Ada Lovelace"));
        assert_eq!(principal.roles, vec!["admin", "editor"]);
    }

    #[test]
    fn should_name_the_system_caller_with_a_nil_id_and_no_roles() {
        // Act
        let principal = Principal::sistema("control_aforo");

        // Assert
        assert_eq!(principal.id_usuario, Uuid::nil());
        assert_eq!(principal.sujeto, "sistema:control_aforo");
        assert!(principal.roles.is_empty());
        assert_eq!((principal.email, principal.nombre), (None, None));
        assert_eq!(principal.email_verificado, None);
    }

    #[test]
    fn should_have_a_role_only_when_it_holds_exactly_that_role() {
        // Arrange
        let principal = Principal::new(Uuid::nil(), "ada").con_roles(["admin"]);

        // Act / Assert
        assert!(principal.tiene_rol("admin"));
        assert!(!principal.tiene_rol("Admin"));
        assert!(!principal.tiene_rol("adm"));
        assert!(!principal.tiene_rol("editor"));
    }

    #[test]
    fn should_keep_error_codes_stable_when_logged() {
        assert_eq!(ErrorAuth::Invalido.to_string(), "auth.invalido");
        assert_eq!(ErrorAuth::Expirado.to_string(), "auth.expirado");
        assert_eq!(ErrorAuth::NoDisponible.to_string(), "auth.no_disponible");
    }

    #[test]
    fn should_keep_the_token_and_its_expiry_when_a_session_is_built() {
        // Arrange
        let expira_en = chrono::Utc::now();

        // Act
        let session = Sesion::new("opaque", expira_en);

        // Assert
        assert_eq!(session.token, "opaque");
        assert_eq!(session.expira_en, expira_en);
        assert_eq!(ErrorHash.to_string(), "auth.hash_fallido");
    }

    #[tokio::test]
    async fn should_drive_the_local_ports_when_mocked() {
        // Arrange
        let id_usuario = Uuid::now_v7();
        let mut hasher = MockHasherContrasena::new();
        hasher
            .expect_verificar()
            .returning(|password, hash| hash.as_deref() == Some("h") && password == "secret");
        let mut credentials = MockAlmacenCredenciales::new();
        credentials
            .expect_hash_contrasena()
            .returning(|_| Ok(Some("h".to_string())));
        let mut sessions = MockAlmacenSesiones::new();
        sessions
            .expect_abrir()
            .returning(|_| Ok(Sesion::new("t", chrono::Utc::now())));
        let (hasher, credentials, sessions): (
            &dyn HasherContrasena,
            &dyn AlmacenCredenciales,
            &dyn AlmacenSesiones,
        ) = (&hasher, &credentials, &sessions);

        // Act
        let hash = credentials.hash_contrasena(id_usuario).await;
        let accepted = hasher.verificar("secret", Some("h".to_string())).await;
        let unknown = hasher.verificar("secret", None).await;
        let session = sessions.abrir(id_usuario).await;

        // Assert
        assert_eq!(hash, Ok(Some("h".to_string())));
        assert!(accepted);
        assert!(!unknown);
        assert_eq!(session.map(|s| s.token), Ok("t".to_string()));
    }

    #[tokio::test]
    async fn should_spend_a_one_time_token_once_when_mocked() {
        // Arrange
        let id_usuario = Uuid::now_v7();
        let mut tokens = MockAlmacenTokens::new();
        tokens
            .expect_emitir()
            .withf(|_, uso, vigencia| {
                uso == USO_RESTABLECER && *vigencia == std::time::Duration::from_secs(3600)
            })
            .returning(|_, _, _| Ok("t".to_string()));
        let mut canjeado = false;
        tokens.expect_canjear().returning(move |token, uso| {
            let valido = token == "t" && uso == USO_RESTABLECER && !canjeado;
            canjeado = true;
            Ok(valido.then_some(id_usuario))
        });
        let tokens: &dyn AlmacenTokens = &tokens;

        // Act
        let token = tokens
            .emitir(
                id_usuario,
                USO_RESTABLECER,
                std::time::Duration::from_secs(3600),
            )
            .await;
        let primera = tokens.canjear("t", USO_RESTABLECER).await;
        let segunda = tokens.canjear("t", USO_RESTABLECER).await;

        // Assert
        assert_eq!(token, Ok("t".to_string()));
        assert_eq!(primera, Ok(Some(id_usuario)));
        assert_eq!(segunda, Ok(None));
        assert_ne!(USO_RESTABLECER, USO_VERIFICAR);
    }

    #[tokio::test]
    async fn should_answer_what_the_test_programs_when_mocked() {
        // Arrange
        let mut authenticator = MockAutenticador::new();
        authenticator
            .expect_autenticar()
            .returning(|token| match token {
                "good" => Ok(Principal::new(Uuid::nil(), "ada")),
                _ => Err(ErrorAuth::Expirado),
            });
        let authenticator: &dyn Autenticador = &authenticator;

        // Act
        let accepted = authenticator.autenticar("good").await;
        let rejected = authenticator.autenticar("old").await;

        // Assert
        assert_eq!(accepted.map(|p| p.sujeto), Ok("ada".to_string()));
        assert_eq!(rejected, Err(ErrorAuth::Expirado));
    }
}
