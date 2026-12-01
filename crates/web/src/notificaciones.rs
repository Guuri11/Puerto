//! The notifications inbox over HTTP (ADR-0037 § 6): `/notificaciones`, every route for a caller
//! with a session and on their own inbox. The project's `bootstrap.rs` mounts [`ApiNotificaciones`]
//! over `puerto_sqlx::notificaciones::NotificacionesPostgres`.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use poem_openapi::param::{Path, Query};
use poem_openapi::payload::Json;
use poem_openapi::{ApiResponse, Object, OpenApi, Tags};
use puerto_nucleo::notificaciones::{Notificacion, Notificaciones};
use puerto_nucleo::{ErrorRepositorio, PeticionPagina};
use uuid::Uuid;

use crate::RespuestaError;
use crate::auth::BearerAuth;

/// The id is not one of the caller's notifications.
pub const NO_ENCONTRADA: &str = "notificacion.no_encontrada";
/// The inbox could not be read or written; the adapter logged why.
pub const REPOSITORIO: &str = "notificacion.repositorio";

#[derive(Tags)]
enum Etiquetas {
    /// La bandeja de notificaciones de quien llama.
    Notificaciones,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct DtoNotificacion {
    pub id: Uuid,
    pub tipo: String,
    pub mensaje: String,
    /// Where the web takes the caller when they open it.
    pub enlace: Option<String>,
    pub creada_en: DateTime<Utc>,
    /// Newer than the last one the caller saw.
    pub nueva: bool,
}

impl From<Notificacion> for DtoNotificacion {
    fn from(notificacion: Notificacion) -> Self {
        Self {
            id: notificacion.id,
            tipo: notificacion.tipo,
            mensaje: notificacion.mensaje,
            enlace: notificacion.enlace,
            creada_en: notificacion.creada_en,
            nueva: notificacion.nueva,
        }
    }
}

#[derive(Debug, Object)]
pub struct DtoPaginaNotificacion {
    pub elementos: Vec<DtoNotificacion>,
    pub total: u64,
    pub limite: u32,
    pub desplazamiento: u32,
}

#[derive(Debug, Object)]
pub struct DtoNotificacionesNuevas {
    pub total: u64,
}

#[derive(Debug, Object)]
pub struct PeticionNotificacionesVistas {
    /// The `creadaEn` of the most recent notification the caller was shown.
    pub hasta: DateTime<Utc>,
}

#[derive(ApiResponse)]
pub enum RespuestaListarNotificaciones {
    #[oai(status = 200)]
    Ok(Json<DtoPaginaNotificacion>),
    #[oai(status = 500)]
    ErrorInterno(Json<RespuestaError>),
}

#[derive(ApiResponse)]
pub enum RespuestaNotificacionesNuevas {
    #[oai(status = 200)]
    Ok(Json<DtoNotificacionesNuevas>),
    #[oai(status = 500)]
    ErrorInterno(Json<RespuestaError>),
}

#[derive(ApiResponse)]
pub enum RespuestaBandeja {
    #[oai(status = 204)]
    SinContenido,
    #[oai(status = 404)]
    NoEncontrada(Json<RespuestaError>),
    #[oai(status = 500)]
    ErrorInterno(Json<RespuestaError>),
}

pub struct ApiNotificaciones {
    pub notificaciones: Arc<dyn Notificaciones>,
}

#[OpenApi(tag = "Etiquetas::Notificaciones")]
impl ApiNotificaciones {
    /// Las notificaciones de quien llama, la más reciente primero.
    #[oai(path = "/notificaciones", method = "get")]
    async fn listar(
        &self,
        auth: BearerAuth,
        limite: Query<Option<u32>>,
        desplazamiento: Query<Option<u32>>,
    ) -> RespuestaListarNotificaciones {
        let pagina = PeticionPagina::new(limite.0, desplazamiento.0);
        match self.notificaciones.listar(auth.0.id_usuario, pagina).await {
            Ok(pagina) => RespuestaListarNotificaciones::Ok(Json(DtoPaginaNotificacion {
                elementos: pagina.elementos.into_iter().map(Into::into).collect(),
                total: pagina.total,
                limite: pagina.limite,
                desplazamiento: pagina.desplazamiento,
            })),
            Err(err) => RespuestaListarNotificaciones::ErrorInterno(error_interno(err)),
        }
    }

    /// Cuántas son nuevas: las posteriores a las que vio.
    #[oai(path = "/notificaciones/nuevas", method = "get")]
    async fn nuevas(&self, auth: BearerAuth) -> RespuestaNotificacionesNuevas {
        match self.notificaciones.contar_nuevas(auth.0.id_usuario).await {
            Ok(total) => RespuestaNotificacionesNuevas::Ok(Json(DtoNotificacionesNuevas { total })),
            Err(err) => RespuestaNotificacionesNuevas::ErrorInterno(error_interno(err)),
        }
    }

    /// Las vio hasta `hasta`: las anteriores dejan de ser nuevas. Nunca hacia atrás.
    #[oai(path = "/notificaciones/vistas", method = "post")]
    async fn vistas(
        &self,
        auth: BearerAuth,
        peticion: Json<PeticionNotificacionesVistas>,
    ) -> RespuestaBandeja {
        let hecho = self
            .notificaciones
            .marcar_vistas(auth.0.id_usuario, peticion.0.hasta)
            .await;
        sin_contenido(hecho.map(|()| true))
    }

    /// Borra una de sus notificaciones.
    #[oai(path = "/notificaciones/:id", method = "delete")]
    async fn borrar(&self, auth: BearerAuth, id: Path<Uuid>) -> RespuestaBandeja {
        sin_contenido(self.notificaciones.borrar(auth.0.id_usuario, id.0).await)
    }

    /// Borra todas sus notificaciones.
    #[oai(path = "/notificaciones", method = "delete")]
    async fn borrar_todas(&self, auth: BearerAuth) -> RespuestaBandeja {
        let hecho = self.notificaciones.borrar_todas(auth.0.id_usuario).await;
        sin_contenido(hecho.map(|()| true))
    }
}

/// The adapter already logged the cause: the caller only learns that the inbox failed.
fn error_interno(_err: ErrorRepositorio) -> Json<RespuestaError> {
    Json(RespuestaError::from_codigo(REPOSITORIO))
}

/// `204` when it was done, `404` when the caller had nothing to do it on (`false`).
fn sin_contenido(hecho: Result<bool, ErrorRepositorio>) -> RespuestaBandeja {
    match hecho {
        Ok(true) => RespuestaBandeja::SinContenido,
        Ok(false) => {
            RespuestaBandeja::NoEncontrada(Json(RespuestaError::from_codigo(NO_ENCONTRADA)))
        }
        Err(err) => RespuestaBandeja::ErrorInterno(error_interno(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use poem::EndpointExt;
    use poem::http::StatusCode;
    use poem::test::TestClient;
    use poem_openapi::OpenApiService;
    use puerto_nucleo::auth::dobles::{MadrePrincipal, MockAutenticador};
    use puerto_nucleo::notificaciones::dobles::MockNotificaciones;
    use puerto_nucleo::{Autenticador, Pagina, Principal};
    use serde_json::json;

    /// The routes over `notificaciones`, where every token is `ana`'s.
    fn cliente(
        notificaciones: MockNotificaciones,
        ana: &Principal,
    ) -> TestClient<impl poem::Endpoint> {
        let ana = ana.clone();
        let mut autenticador = MockAutenticador::new();
        autenticador
            .expect_autenticar()
            .returning(move |_| Ok(ana.clone()));
        let autenticador: Arc<dyn Autenticador> = Arc::new(autenticador);
        let api = ApiNotificaciones {
            notificaciones: Arc::new(notificaciones),
        };
        TestClient::new(
            poem::Route::new()
                .nest("/", OpenApiService::new(api, "app", "1.0"))
                .data(autenticador),
        )
    }

    const TOKEN: &str = "Bearer token-de-ana";

    fn notificacion(mensaje: &str, nueva: bool) -> Notificacion {
        Notificacion {
            id: Uuid::now_v7(),
            tipo: "pedido_enviado".into(),
            mensaje: mensaje.into(),
            enlace: Some("/pedidos/1".into()),
            creada_en: Utc::now(),
            nueva,
        }
    }

    #[tokio::test]
    async fn should_list_the_callers_own_inbox_a_page_at_a_time() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let mut notificaciones = MockNotificaciones::new();
        notificaciones
            .expect_listar()
            .withf(move |usuario, pagina| {
                *usuario == id_ana && pagina.limite() == 2 && pagina.desplazamiento() == 4
            })
            .returning(|_, pagina| {
                Ok(Pagina::new(
                    vec![notificacion("Tu pedido va de camino", true)],
                    5,
                    pagina,
                ))
            });

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .get("/notificaciones")
            .query("limite", &2)
            .query("desplazamiento", &4)
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status_is_ok();
        let cuerpo = respuesta.json().await;
        let cuerpo = cuerpo.value().object();
        cuerpo.get("total").assert_i64(5);
        let primera = cuerpo.get("elementos").array().get(0).object();
        primera
            .get("mensaje")
            .assert_string("Tu pedido va de camino");
        primera.get("enlace").assert_string("/pedidos/1");
        primera.get("nueva").assert_bool(true);
        assert!(primera.get_opt("creadaEn").is_some());
    }

    #[tokio::test]
    async fn should_count_the_callers_new_notifications() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let mut notificaciones = MockNotificaciones::new();
        notificaciones
            .expect_contar_nuevas()
            .withf(move |usuario| *usuario == id_ana)
            .returning(|_| Ok(3));

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .get("/notificaciones/nuevas")
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status_is_ok();
        respuesta.assert_json(json!({ "total": 3 })).await;
    }

    #[tokio::test]
    async fn should_mark_the_callers_inbox_seen_up_to_what_they_were_shown() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let hasta: DateTime<Utc> = "2026-12-01T10:00:00Z".parse().unwrap();
        let mut notificaciones = MockNotificaciones::new();
        notificaciones
            .expect_marcar_vistas()
            .withf(move |usuario, visto| *usuario == id_ana && *visto == hasta)
            .times(1)
            .returning(|_, _| Ok(()));

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .post("/notificaciones/vistas")
            .header("Authorization", TOKEN)
            .body_json(&json!({ "hasta": "2026-12-01T10:00:00Z" }))
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn should_delete_one_of_the_callers_notifications() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let id = Uuid::now_v7();
        let mut notificaciones = MockNotificaciones::new();
        notificaciones
            .expect_borrar()
            .withf(move |usuario, borrada| *usuario == id_ana && *borrada == id)
            .returning(|_, _| Ok(true));

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .delete(format!("/notificaciones/{id}"))
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn should_answer_404_when_the_notification_is_not_the_callers() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let mut notificaciones = MockNotificaciones::new();
        notificaciones.expect_borrar().returning(|_, _| Ok(false));

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .delete(format!("/notificaciones/{}", Uuid::now_v7()))
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::NOT_FOUND);
        respuesta
            .assert_json(json!({ "codigo": NO_ENCONTRADA, "mensaje": NO_ENCONTRADA }))
            .await;
    }

    #[tokio::test]
    async fn should_delete_every_notification_of_the_caller() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let mut notificaciones = MockNotificaciones::new();
        notificaciones
            .expect_borrar_todas()
            .withf(move |usuario| *usuario == id_ana)
            .times(1)
            .returning(|_| Ok(()));

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .delete("/notificaciones")
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn should_answer_500_when_the_inbox_fails() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let mut notificaciones = MockNotificaciones::new();
        notificaciones
            .expect_contar_nuevas()
            .returning(|_| Err(ErrorRepositorio::NoDisponible));

        // Act
        let respuesta = cliente(notificaciones, &ana)
            .get("/notificaciones/nuevas")
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::INTERNAL_SERVER_ERROR);
        respuesta
            .assert_json(json!({ "codigo": REPOSITORIO, "mensaje": REPOSITORIO }))
            .await;
    }

    #[tokio::test]
    async fn should_refuse_an_inbox_without_a_session() {
        // Act
        let respuesta = cliente(MockNotificaciones::new(), &MadrePrincipal::aleatorio())
            .get("/notificaciones")
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::UNAUTHORIZED);
    }
}
