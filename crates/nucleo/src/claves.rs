//! Personal keys (ADR-0044): what lets an assistant act as someone, through the tools of their
//! project and nothing else. A key is not a session: no [`crate::Autenticador`] accepts one, so it
//! opens no REST route.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::{ErrorAuth, ErrorRepositorio, Pagina, PeticionPagina, Principal};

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

/// How a use of a tool ended. A use without one is running, or was cut halfway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultadoUso {
    /// Waits for the person's yes.
    Pendiente,
    Hecho,
    Error,
    /// The key or its owner's roles did not reach the tool.
    Denegado,
    /// Nobody said yes.
    Rechazado,
}

impl ResultadoUso {
    const TODOS: [Self; 5] = [
        Self::Pendiente,
        Self::Hecho,
        Self::Error,
        Self::Denegado,
        Self::Rechazado,
    ];

    /// As it is kept and answered: `hecho`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pendiente => "pendiente",
            Self::Hecho => "hecho",
            Self::Error => "error",
            Self::Denegado => "denegado",
            Self::Rechazado => "rechazado",
        }
    }

    pub fn from_codigo(codigo: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|r| r.as_str() == codigo)
    }
}

/// A use about to be recorded: whose, with which key, of which tool and with what.
#[derive(Debug, Clone, PartialEq)]
pub struct UsoNuevo {
    pub usuario: Uuid,
    pub id_clave: Uuid,
    /// Kept with the use: it still says which key it was once the key is gone.
    pub nombre_clave: String,
    pub herramienta: String,
    pub argumentos: Value,
}

/// A recorded use, as the key's owner reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct UsoHerramienta {
    pub id: Uuid,
    pub nombre_clave: String,
    pub herramienta: String,
    pub argumentos: Value,
    pub empezado_en: DateTime<Utc>,
    pub terminado_en: Option<DateTime<Utc>>,
    pub resultado: Option<ResultadoUso>,
}

/// The record of what is done with the keys: every change, before it is made.
#[async_trait]
pub trait UsosHerramientas: Send + Sync {
    /// Records it and returns its id: `None` when it is about to run, `Pendiente` when it waits for a
    /// yes, `Denegado` when it goes no further.
    async fn apuntar(
        &self,
        uso: &UsoNuevo,
        resultado: Option<ResultadoUso>,
    ) -> Result<Uuid, ErrorRepositorio>;
    async fn terminar(&self, id: Uuid, resultado: ResultadoUso) -> Result<(), ErrorRepositorio>;
    /// The person's answer to a pending use. `true` only once, and only if `id` is of this same key,
    /// tool and arguments and was asked within `vigencia`: only then may it run.
    async fn responder(
        &self,
        id: Uuid,
        uso: &UsoNuevo,
        aceptada: bool,
        vigencia: Duration,
    ) -> Result<bool, ErrorRepositorio>;
    /// The most recent first.
    async fn listar(
        &self,
        usuario: Uuid,
        pagina: PeticionPagina,
    ) -> Result<Pagina<UsoHerramienta>, ErrorRepositorio>;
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

    mock! {
        pub UsosHerramientas {}

        #[async_trait]
        impl UsosHerramientas for UsosHerramientas {
            async fn apuntar(
                &self,
                uso: &UsoNuevo,
                resultado: Option<ResultadoUso>,
            ) -> Result<Uuid, ErrorRepositorio>;
            async fn terminar(&self, id: Uuid, resultado: ResultadoUso) -> Result<(), ErrorRepositorio>;
            async fn responder(
                &self,
                id: Uuid,
                uso: &UsoNuevo,
                aceptada: bool,
                vigencia: Duration,
            ) -> Result<bool, ErrorRepositorio>;
            async fn listar(
                &self,
                usuario: Uuid,
                pagina: PeticionPagina,
            ) -> Result<Pagina<UsoHerramienta>, ErrorRepositorio>;
        }
    }
}
