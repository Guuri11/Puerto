//! Personal keys (ADR-0044): what lets an assistant act as someone, through the tools of their
//! project and nothing else. A key is not a session: no [`crate::Autenticador`] accepts one, so it
//! opens no REST route.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{ErrorAuth, ErrorRepositorio, Principal};

/// A key as its owner sees it: never its token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClavePersonal {
    pub id: Uuid,
    pub nombre: String,
    /// Whether it may use the tools that change something; otherwise, only the ones that read.
    pub puede_cambiar: bool,
    pub creada_en: DateTime<Utc>,
    pub expira_en: DateTime<Utc>,
    /// To the minute; `None` when it was never used.
    pub usada_en: Option<DateTime<Utc>>,
}

/// Everyone's keys. Each method but the last takes whose (`usuario`): no one sees or revokes another's.
#[async_trait]
pub trait ClavesPersonales: Send + Sync {
    /// The new key and its token, which is not kept: this is the only time it is seen.
    async fn crear(
        &self,
        usuario: Uuid,
        nombre: &str,
        puede_cambiar: bool,
        vigencia: Duration,
    ) -> Result<(ClavePersonal, String), ErrorRepositorio>;
    /// The most recent first, the expired ones too.
    async fn listar(&self, usuario: Uuid) -> Result<Vec<ClavePersonal>, ErrorRepositorio>;
    /// `false` when they have no key with that id.
    async fn revocar(&self, usuario: Uuid, id: Uuid) -> Result<bool, ErrorRepositorio>;
    /// The key's owner, with the roles they hold now, and the key.
    async fn autenticar(&self, token: &str) -> Result<(Principal, ClavePersonal), ErrorAuth>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use super::*;
    use mockall::mock;

    mock! {
        pub ClavesPersonales {}

        #[async_trait]
        impl ClavesPersonales for ClavesPersonales {
            async fn crear(
                &self,
                usuario: Uuid,
                nombre: &str,
                puede_cambiar: bool,
                vigencia: Duration,
            ) -> Result<(ClavePersonal, String), ErrorRepositorio>;
            async fn listar(&self, usuario: Uuid) -> Result<Vec<ClavePersonal>, ErrorRepositorio>;
            async fn revocar(&self, usuario: Uuid, id: Uuid) -> Result<bool, ErrorRepositorio>;
            async fn autenticar(&self, token: &str) -> Result<(Principal, ClavePersonal), ErrorAuth>;
        }
    }
}
