//! The notifications inbox (ADR-0037 § 6): what stays for someone until they delete it, unlike a
//! live notice ([`crate::en_vivo`]). Whoever notifies writes the text, so the inbox is the same in
//! every project; a worker's consumer is what usually notifies.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{ErrorRepositorio, Pagina, PeticionPagina};

/// One notification of someone's inbox, as they read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notificacion {
    pub id: Uuid,
    pub tipo: String,
    pub mensaje: String,
    /// Where the web takes them when they open it: `/pedidos/<id>`.
    pub enlace: Option<String>,
    pub creada_en: DateTime<Utc>,
    /// Newer than the last one they saw (`marcar_vistas`).
    pub nueva: bool,
}

/// A notification for `usuario_id` (their `id_usuario`): `NotificacionNueva::new(id, "pedido_enviado",
/// "Tu pedido va de camino").con_enlace(format!("/pedidos/{pedido}"))`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificacionNueva {
    pub usuario_id: Uuid,
    pub tipo: String,
    pub mensaje: String,
    pub enlace: Option<String>,
}

impl NotificacionNueva {
    pub fn new(usuario_id: Uuid, tipo: impl Into<String>, mensaje: impl Into<String>) -> Self {
        Self {
            usuario_id,
            tipo: tipo.into(),
            mensaje: mensaje.into(),
            enlace: None,
        }
    }

    pub fn con_enlace(mut self, enlace: impl Into<String>) -> Self {
        self.enlace = Some(enlace.into());
        self
    }
}

/// Everyone's inbox. Each method takes whose (`usuario`): no one reads or deletes another's.
#[async_trait]
pub trait Notificaciones: Send + Sync {
    /// Keeps it and tells them live (a notice with its message): returns its id.
    async fn notificar(&self, nueva: NotificacionNueva) -> Result<Uuid, ErrorRepositorio>;
    /// The most recent first.
    async fn listar(
        &self,
        usuario: Uuid,
        pagina: PeticionPagina,
    ) -> Result<Pagina<Notificacion>, ErrorRepositorio>;
    async fn contar_nuevas(&self, usuario: Uuid) -> Result<u64, ErrorRepositorio>;
    /// Up to `hasta` (the `creada_en` of the most recent one they were shown); never backwards.
    async fn marcar_vistas(
        &self,
        usuario: Uuid,
        hasta: DateTime<Utc>,
    ) -> Result<(), ErrorRepositorio>;
    /// `false` when they have no notification with that id.
    async fn borrar(&self, usuario: Uuid, id: Uuid) -> Result<bool, ErrorRepositorio>;
    async fn borrar_todas(&self, usuario: Uuid) -> Result<(), ErrorRepositorio>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use super::*;
    use mockall::mock;

    mock! {
        pub Notificaciones {}

        #[async_trait]
        impl Notificaciones for Notificaciones {
            async fn notificar(&self, nueva: NotificacionNueva) -> Result<Uuid, ErrorRepositorio>;
            async fn listar(
                &self,
                usuario: Uuid,
                pagina: PeticionPagina,
            ) -> Result<Pagina<Notificacion>, ErrorRepositorio>;
            async fn contar_nuevas(&self, usuario: Uuid) -> Result<u64, ErrorRepositorio>;
            async fn marcar_vistas(
                &self,
                usuario: Uuid,
                hasta: DateTime<Utc>,
            ) -> Result<(), ErrorRepositorio>;
            async fn borrar(&self, usuario: Uuid, id: Uuid) -> Result<bool, ErrorRepositorio>;
            async fn borrar_todas(&self, usuario: Uuid) -> Result<(), ErrorRepositorio>;
        }
    }
}
