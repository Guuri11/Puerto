//! En vivo (ADR-0037): `GET /en-vivo`, a Server-Sent Events stream with one `data:` JSON per
//! [`AvisoEnVivo`]. The project's `bootstrap.rs` feeds the [`canal`] from Postgres
//! (`puerto_sqlx::en_vivo::escuchar`) and mounts [`ApiEnVivo`], or [`ApiEnVivoConSesion`] with auth.

use std::time::Duration;

use futures_util::{StreamExt, stream::BoxStream};
use poem_openapi::{Object, OpenApi, payload::EventStream};
use puerto_nucleo::en_vivo::AvisoEnVivo;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::app::senal_apagado;
use crate::auth::BearerAuth;

/// How many notices a browser may fall behind before its stream ends.
const CAPACIDAD: usize = 256;

/// The comment line that keeps an idle connection open through proxies.
const LATIDO: Duration = Duration::from_secs(15);

/// The notices each process hands out to its browsers.
pub fn canal() -> broadcast::Sender<AvisoEnVivo> {
    broadcast::channel(CAPACIDAD).0
}

/// What the stream sends: [`AvisoEnVivo`] in the spec.
#[derive(Debug, Object)]
#[oai(rename = "AvisoEnVivo")]
pub struct DtoAvisoEnVivo {
    pub tipo: String,
    pub agregado: Option<String>,
    pub id: Option<Uuid>,
    /// What the web shows: «Tu exportación está lista».
    pub mensaje: Option<String>,
}

/// Who the notice is for stays on the server: the stream only sends it to that person.
impl From<AvisoEnVivo> for DtoAvisoEnVivo {
    fn from(aviso: AvisoEnVivo) -> Self {
        Self {
            tipo: aviso.tipo,
            agregado: aviso.agregado,
            id: aviso.id,
            mensaje: aviso.mensaje,
        }
    }
}

/// `GET /en-vivo` for anyone: a project without auth.
pub struct ApiEnVivo {
    emisor: broadcast::Sender<AvisoEnVivo>,
}

impl ApiEnVivo {
    pub fn new(emisor: broadcast::Sender<AvisoEnVivo>) -> Self {
        Self { emisor }
    }
}

#[OpenApi]
impl ApiEnVivo {
    /// What changes, as it changes: one notice per event, while the connection lasts.
    #[oai(path = "/en-vivo", method = "get")]
    async fn en_vivo(&self) -> EventStream<BoxStream<'static, DtoAvisoEnVivo>> {
        flujo(&self.emisor, None)
    }
}

/// `GET /en-vivo` for a caller with a session (`401 auth.no_autenticado` without one).
pub struct ApiEnVivoConSesion {
    emisor: broadcast::Sender<AvisoEnVivo>,
}

impl ApiEnVivoConSesion {
    pub fn new(emisor: broadcast::Sender<AvisoEnVivo>) -> Self {
        Self { emisor }
    }
}

#[OpenApi]
impl ApiEnVivoConSesion {
    /// What changes, as it changes: one notice per event, while the connection lasts.
    #[oai(path = "/en-vivo", method = "get")]
    async fn en_vivo(&self, auth: BearerAuth) -> EventStream<BoxStream<'static, DtoAvisoEnVivo>> {
        flujo(&self.emisor, Some(auth.0.id_usuario))
    }
}

/// The notices for everyone, and those `para` the caller (`quien`, their `id_usuario`). Subscribes
/// now, so a notice sent once the handler returns is not lost. The stream ends when the browser
/// falls behind (`Lagged`): it connects again and reloads what it shows. It also ends on shutdown,
/// so graceful shutdown does not wait out `PLAZO_APAGADO` for every open browser.
fn flujo(
    emisor: &broadcast::Sender<AvisoEnVivo>,
    quien: Option<Uuid>,
) -> EventStream<BoxStream<'static, DtoAvisoEnVivo>> {
    let avisos = futures_util::stream::unfold(emisor.subscribe(), move |mut avisos| async move {
        loop {
            let aviso = avisos.recv().await.ok()?;
            if aviso.para.is_none() || aviso.para == quien {
                return Some((DtoAvisoEnVivo::from(aviso), avisos));
            }
        }
    });
    EventStream::new(avisos.take_until(senal_apagado()).boxed()).keep_alive(LATIDO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use poem::EndpointExt;
    use poem::test::{TestClient, TestResponse};
    use poem_openapi::OpenApiService;
    use puerto_nucleo::auth::dobles::{MadrePrincipal, MockAutenticador};
    use puerto_nucleo::{Autenticador, Principal};

    fn aviso(tipo: &str) -> AvisoEnVivo {
        AvisoEnVivo {
            tipo: tipo.into(),
            agregado: Some("producto".into()),
            id: Some(Uuid::now_v7()),
            mensaje: None,
            para: None,
        }
    }

    /// Routes whose `BearerAuth` lets `quien` in, whatever the token.
    fn con_sesion(
        emisor: broadcast::Sender<AvisoEnVivo>,
        quien: Principal,
    ) -> TestClient<impl poem::Endpoint> {
        let mut autenticador = MockAutenticador::new();
        autenticador
            .expect_autenticar()
            .returning(move |_| Ok(quien.clone()));
        let autenticador: Arc<dyn Autenticador> = Arc::new(autenticador);
        TestClient::new(
            poem::Route::new()
                .nest(
                    "/",
                    OpenApiService::new(ApiEnVivoConSesion::new(emisor), "app", "1.0"),
                )
                .data(autenticador),
        )
    }

    fn cliente<T: OpenApi + 'static>(api: T) -> TestClient<poem::Route> {
        TestClient::new(poem::Route::new().nest("/", OpenApiService::new(api, "app", "1.0")))
    }

    /// The next chunk of a stream that is still open, as text.
    async fn siguiente(respuesta: TestResponse) -> String {
        let mut cuerpo = respuesta.0.into_body().into_bytes_stream();
        let trozo = tokio::time::timeout(Duration::from_secs(5), cuerpo.next())
            .await
            .expect("the stream sent nothing")
            .expect("the stream ended")
            .expect("the stream failed");
        String::from_utf8_lossy(&trozo).into_owned()
    }

    #[tokio::test]
    async fn should_stream_a_notice_published_after_connecting() {
        // Arrange
        let emisor = canal();
        let cliente = cliente(ApiEnVivo::new(emisor.clone()));
        let respuesta = cliente.get("/en-vivo").send().await;
        respuesta.assert_status_is_ok();
        let aviso = aviso("producto_creado");

        // Act
        emisor.send(aviso.clone()).unwrap();

        // Assert
        let trozo = siguiente(respuesta).await;
        let datos = trozo.strip_prefix("data: ").expect("an SSE data line");
        let recibido: serde_json::Value = serde_json::from_str(datos.trim()).unwrap();
        assert_eq!(recibido["tipo"], "producto_creado");
        assert_eq!(recibido["agregado"], "producto");
        assert_eq!(recibido["id"], aviso.id.unwrap().to_string());
    }

    #[tokio::test]
    async fn should_refuse_a_live_stream_without_a_session() {
        // Arrange
        let cliente = cliente(ApiEnVivoConSesion::new(canal()));

        // Act
        let respuesta = cliente.get("/en-vivo").send().await;

        // Assert
        respuesta.assert_status(poem::http::StatusCode::UNAUTHORIZED);
        respuesta
            .assert_json(serde_json::json!({
                "codigo": "auth.no_autenticado",
                "mensaje": "auth.no_autenticado"
            }))
            .await;
    }

    #[tokio::test]
    async fn should_send_a_notice_for_one_person_only_to_them() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let emisor = canal();
        let cliente = con_sesion(emisor.clone(), ana.clone());
        let respuesta = cliente
            .get("/en-vivo")
            .header("Authorization", "Bearer token-de-ana")
            .send()
            .await;
        respuesta.assert_status_is_ok();

        // Act
        emisor
            .send(AvisoEnVivo::para(
                Uuid::now_v7(),
                "exportacion_lista",
                "Para Luis",
            ))
            .unwrap();
        emisor
            .send(AvisoEnVivo::para(
                ana.id_usuario,
                "exportacion_lista",
                "Para Ana",
            ))
            .unwrap();

        // Assert
        let trozo = siguiente(respuesta).await;
        assert!(trozo.contains(r#""mensaje":"Para Ana""#), "{trozo}");
        assert!(!trozo.contains("Para Luis"), "{trozo}");
        assert!(!trozo.contains("para"), "the person never travels: {trozo}");
    }

    #[tokio::test]
    async fn should_send_a_stream_without_session_only_the_notices_for_everyone() {
        // Arrange
        let emisor = canal();
        let cliente = cliente(ApiEnVivo::new(emisor.clone()));
        let respuesta = cliente.get("/en-vivo").send().await;

        // Act
        emisor
            .send(AvisoEnVivo::para(
                Uuid::now_v7(),
                "exportacion_lista",
                "Para Luis",
            ))
            .unwrap();
        emisor.send(aviso("producto_creado")).unwrap();

        // Assert
        let trozo = siguiente(respuesta).await;
        assert!(trozo.contains("producto_creado"), "{trozo}");
        assert!(!trozo.contains("Para Luis"), "{trozo}");
    }

    #[tokio::test]
    async fn should_end_the_stream_of_a_browser_that_fell_behind() {
        // Arrange: room for one notice, and two sent before the browser reads any.
        let (emisor, _) = broadcast::channel(1);
        let cliente = cliente(ApiEnVivo::new(emisor.clone()));
        let respuesta = cliente.get("/en-vivo").send().await;
        emisor.send(aviso("producto_creado")).unwrap();
        emisor.send(aviso("producto_actualizado")).unwrap();

        // Act
        let cuerpo =
            tokio::time::timeout(Duration::from_secs(5), respuesta.0.into_body().into_bytes())
                .await;

        // Assert: it ends, so the browser connects again and reloads what it shows.
        assert!(cuerpo.expect("the stream did not end").is_ok());
    }

    #[test]
    fn should_list_the_stream_in_the_spec() {
        let spec = OpenApiService::new(ApiEnVivo::new(canal()), "app", "1.0").spec();

        assert!(spec.contains("\"/en-vivo\""));
        assert!(spec.contains("text/event-stream"));
        assert!(spec.contains("\"AvisoEnVivo\""));
    }
}
