//! The server: what `main.rs` starts and `bootstrap.rs` builds the routes for.

use std::convert::Infallible;
use std::fmt::Display;
use std::time::Duration;

use poem::endpoint::{StaticFilesEndpoint, make_sync};
use poem::error::ReadBodyError;
use poem::http::{StatusCode, header};
use poem::{
    Endpoint, EndpointExt, IntoEndpoint, IntoResponse, Request, Route, Server,
    listener::TcpListener, middleware::Tracing,
};
use poem_openapi::payload::{Json, Payload};
use poem_openapi::{OpenApi, OpenApiService};

use crate::{Config, Error, RespuestaError, health, health::SondaDisponibilidad};

/// How long in-flight requests get to finish once a shutdown signal arrives. Keep it below the
/// orchestrator's kill timeout (`docker stop` waits 10s by default) so requests drain instead of
/// being cut.
pub const PLAZO_APAGADO: Duration = Duration::from_secs(8);

const BANNER: &str = r#"
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    ***********   ++++++++++++   =============
    %#*******##%%%#**********#%%%%++++++++++*%
    %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
   %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
   %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
    %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
    %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
     %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
     %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
      %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
      %%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%%
      ****###########%%%%%%%%%%%%%%%%%%%%%%%
  *****************************        ****
  ***********     ***********************
   *                     ***************
                                *****

    P  U  E  R  T  O"#;

/// The running application: tracing, the banner, the listener, CORS and graceful shutdown.
pub struct App {
    config: Config,
}

impl App {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Sets up tracing (`RUST_LOG`), prints the banner, builds the routes with `build` and serves
    /// them on `SERVICE_PORT` until Ctrl-C or SIGTERM, then drains in-flight requests for
    /// [`PLAZO_APAGADO`]. For a `build` that cannot fail; see [`App::intentar_servir`].
    pub async fn servir<F, Fut, E>(self, build: F) -> Result<(), Error>
    where
        F: FnOnce(Config) -> Fut,
        Fut: Future<Output = E>,
        E: IntoEndpoint + 'static,
        E::Endpoint: 'static,
    {
        self.intentar_servir(|config| async move { Ok::<_, Infallible>(build(config).await) })
            .await
    }

    /// [`App::servir`] with a `build` that can fail — the project's
    /// `api::generado::bootstrap::construir_app`, which connects to the database. Its error is logged and
    /// returned as [`Error::Arranque`]: `main` prints it and exits 1, nothing is bound.
    pub async fn intentar_servir<F, Fut, E, X>(self, build: F) -> Result<(), Error>
    where
        F: FnOnce(Config) -> Fut,
        Fut: Future<Output = Result<E, X>>,
        X: Display,
        E: IntoEndpoint + 'static,
        E::Endpoint: 'static,
    {
        iniciar_tracing();

        if self.config.banner() {
            println!("{BANNER}");
            println!("    puerto v{}\n", env!("CARGO_PKG_VERSION"));
        }

        let puerto = self.config.puerto();
        let built = build(self.config.clone()).await.map_err(|e| {
            let mensaje = e.to_string();
            tracing::error!(error = %mensaje, "el arranque falló");
            Error::Arranque(mensaje)
        })?;
        let endpoint = wrap(&self.config, built);
        Server::new(TcpListener::bind(format!("0.0.0.0:{puerto}")))
            .run_with_graceful_shutdown(endpoint, senal_apagado(), Some(PLAZO_APAGADO))
            .await?;
        Ok(())
    }
}

/// Logs to stdout, filtered by `RUST_LOG`. A subscriber the project installed itself wins.
pub fn iniciar_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();
}

/// What every request goes through, outermost last: the JSON maximum, request tracing, then CORS.
fn wrap<E: IntoEndpoint>(config: &Config, endpoint: E) -> impl Endpoint + use<E>
where
    E::Endpoint: 'static,
{
    let maximo = config.json_tamano_maximo();
    endpoint
        .into_endpoint()
        .before(move |request| limitar_json(request, maximo))
        .with(Tracing)
        .with(config.cors())
}

/// A JSON body over `maximo` bytes is a `413`, without waiting for the rest of it; poem reads any
/// body whole. Only JSON: an upload counts its own (`leer_subida`).
async fn limitar_json(mut request: Request, maximo: usize) -> poem::Result<Request> {
    let is_json = request
        .content_type()
        .is_some_and(Json::<RespuestaError>::check_content_type);
    if !is_json {
        return Ok(request);
    }
    let too_large = || {
        let error = RespuestaError::from_codigo("peticion.demasiado_grande");
        poem::Error::from_response(
            Json(error)
                .with_status(StatusCode::PAYLOAD_TOO_LARGE)
                .into_response(),
        )
    };
    let declared: Option<usize> = request
        .header(header::CONTENT_LENGTH)
        .and_then(|length| length.parse().ok());
    if declared.is_some_and(|length| length > maximo) {
        return Err(too_large());
    }
    let body = request.take_body().into_bytes_limit(maximo).await;
    request.set_body(body.map_err(|error| match error {
        ReadBodyError::PayloadTooLarge => too_large(),
        error => error.into(),
    })?);
    Ok(request)
}

/// The routes every project serves: its API under `/api`, the health probes at `/health` and
/// `/health/ready`, and at `/` the Swagger UI or, with `WEB_DIR`, the compiled frontend, whose
/// `index.html` answers for every screen. `api` is built by the project, which knows its own name and
/// version.
pub fn rutas<T: OpenApi + 'static>(
    api: OpenApiService<T, ()>,
    config: &Config,
    ready: SondaDisponibilidad,
) -> Route {
    let api = api.server(format!("http://localhost:{}/api", config.puerto()));
    let ui = api.swagger_ui();
    let routes = health::montar(Route::new(), ready).nest("/api", api);
    let Some(web) = config.web_dir() else {
        return routes.nest("/", ui);
    };
    let web = StaticFilesEndpoint::new(web)
        .index_file("index.html")
        .fallback_to_index()
        .no_cache_index();
    routes
        .at("/health/*", make_sync(|_| StatusCode::NOT_FOUND))
        .nest("/", web)
}

/// Resolves on Ctrl-C or SIGTERM — what `docker stop` and Kubernetes send. The listener then stops
/// accepting and in-flight requests get `PLAZO_APAGADO` to finish. The worker
/// (`puerto-events`) drains its loops on the same signal.
pub async fn senal_apagado() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("señal de apagado recibida, vaciando");
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;
    use poem::test::{TestClient, TestResponse};
    use poem::{Body, handler};

    use super::*;
    use crate::health::{siempre_disponible, sondear};
    use crate::respuestas::ErrorObtener;

    #[handler]
    fn hello() -> &'static str {
        "hello"
    }

    fn allowing(origin: &str) -> Config {
        Config::default().con_origenes_cors_permitidos(vec![origin.to_string()])
    }

    #[tokio::test]
    async fn should_stop_with_the_build_error_when_the_app_cannot_be_built() {
        // Arrange
        let app = App::new(Config::default());

        // Act
        let result = app
            .intentar_servir(|_| async { Err::<Route, _>("the database is down") })
            .await;

        // Assert: `main` prints the error with `Debug` and exits 1.
        let error = result.unwrap_err();
        assert!(matches!(error, Error::Arranque(_)), "{error:?}");
        assert_eq!(format!("{error:?}"), "the database is down");
    }

    #[tokio::test]
    async fn should_allow_a_preflight_when_the_origin_is_configured() {
        // Arrange
        let client = TestClient::new(wrap(
            &allowing("http://localhost:5173"),
            Route::new().at("/api/x", poem::get(hello)),
        ));

        // Act
        let response = client
            .options("/api/x")
            .header("Origin", "http://localhost:5173")
            .header("Access-Control-Request-Method", "GET")
            .send()
            .await;

        // Assert
        response.assert_status_is_ok();
        response.assert_header("access-control-allow-origin", "http://localhost:5173");
    }

    #[tokio::test]
    async fn should_refuse_a_preflight_when_the_origin_is_not_configured() {
        // Arrange
        let client = TestClient::new(wrap(
            &allowing("http://localhost:5173"),
            Route::new().at("/api/x", poem::get(hello)),
        ));

        // Act
        let response = client
            .options("/api/x")
            .header("Origin", "https://evil.example.com")
            .header("Access-Control-Request-Method", "GET")
            .send()
            .await;

        // Assert
        response.assert_status(StatusCode::FORBIDDEN);
        response.assert_header_is_not_exist("access-control-allow-origin");
    }

    /// A handler answers its failures as an `Err` (46.3): without these headers, the browser would
    /// hide the status and the code from a web on another origin.
    #[tokio::test]
    async fn should_let_an_allowed_origin_read_an_error_response() {
        // Arrange
        #[handler]
        fn missing() -> poem::Result<()> {
            let error = RespuestaError::from_codigo("producto.no_encontrado");
            Err(ErrorObtener::from((StatusCode::NOT_FOUND, Json(error))).into())
        }
        let client = TestClient::new(wrap(
            &allowing("http://localhost:5173"),
            Route::new().at("/api/x", poem::get(missing)),
        ));

        // Act
        let response = client
            .get("/api/x")
            .header("Origin", "http://localhost:5173")
            .send()
            .await;

        // Assert
        response.assert_status(StatusCode::NOT_FOUND);
        response.assert_header("access-control-allow-origin", "http://localhost:5173");
        let body = response.json().await;
        let code = body.value().object().get("codigo").string().to_string();
        assert_eq!(code, "producto.no_encontrado");
    }

    /// Posts `body` to a route that answers how many bytes it got, under a JSON maximum of 10. A
    /// body that is waited for in vain fails the test instead of hanging it.
    async fn post(content_type: &str, length: Option<usize>, body: Body) -> TestResponse {
        #[handler]
        async fn size(body: Body) -> poem::Result<String> {
            Ok(body.into_bytes().await?.len().to_string())
        }
        let client = TestClient::new(wrap(
            &allowing("http://localhost:5173").con_json_tamano_maximo(10),
            Route::new().at("/api/x", poem::post(size)),
        ));
        let mut request = client
            .post("/api/x")
            .header("Origin", "http://localhost:5173")
            .content_type(content_type)
            .body(body);
        if let Some(length) = length {
            request = request.header("Content-Length", length.to_string());
        }
        tokio::time::timeout(Duration::from_secs(5), request.send())
            .await
            .expect("the body is read past the maximum")
    }

    /// `chunks`, and then nothing more, ever.
    fn unfinished(chunks: &[&'static str]) -> Body {
        let chunks: Vec<_> = chunks.iter().map(|c| Ok::<_, std::io::Error>(*c)).collect();
        Body::from_bytes_stream(
            futures_util::stream::iter(chunks).chain(futures_util::stream::pending()),
        )
    }

    #[tokio::test]
    async fn should_refuse_a_json_body_over_the_maximum_without_waiting_for_the_rest() {
        for (content_type, length, body) in [
            // Its length says so: nothing is read.
            ("application/json", Some(11), unfinished(&[])),
            ("application/problem+json", Some(11), unfinished(&[])),
            // It does not say (chunked), or it lies.
            (
                "application/json; charset=utf-8",
                None,
                unfinished(&["123456", "78901"]),
            ),
            (
                "application/json",
                Some(5),
                unfinished(&["123456", "78901"]),
            ),
        ] {
            // Act
            let response = post(content_type, length, body).await;

            // Assert: and a web on another origin can read why.
            response.assert_status(StatusCode::PAYLOAD_TOO_LARGE);
            response.assert_header("access-control-allow-origin", "http://localhost:5173");
            let body = response.json().await;
            let code = body.value().object().get("codigo").string().to_string();
            assert_eq!(code, "peticion.demasiado_grande");
        }
    }

    #[tokio::test]
    async fn should_hand_over_whole_a_body_that_fits_or_is_not_json() {
        for (content_type, length, body) in [
            ("application/json", None, "1234567890"),
            ("application/json", Some(10), "1234567890"),
            // An upload has a maximum of its own (`FICHEROS_TAMANO_MAXIMO`).
            ("image/png", Some(11), "12345678901"),
        ] {
            // Act
            let response = post(content_type, length, Body::from(body)).await;

            // Assert
            response.assert_status_is_ok();
            response.assert_text(body.len().to_string()).await;
        }
    }

    #[tokio::test]
    async fn should_serve_the_health_probes_next_to_the_api() {
        // Arrange
        let rutas = rutas(
            OpenApiService::new((), "app", "1.0"),
            &Config::default(),
            sondear(|| async { false }),
        );
        let client = TestClient::new(rutas);

        // Act
        let live = client.get("/health").send().await;
        let ready = client.get("/health/ready").send().await;

        // Assert
        live.assert_status_is_ok();
        ready.assert_status(StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn should_serve_the_swagger_ui_at_the_root() {
        // Arrange
        let client = TestClient::new(rutas(
            OpenApiService::new((), "app", "1.0"),
            &Config::default(),
            siempre_disponible(),
        ));

        // Act
        let response = client.get("/").send().await;

        // Assert
        response.assert_status_is_ok();
        response.assert_content_type("text/html; charset=utf-8");
    }

    /// 52.5: a screen opens by its address, and what the API or the probes do not have stays a 404:
    /// a mistyped probe answering `200` would tell the orchestrator that all is well.
    #[tokio::test]
    async fn should_serve_the_compiled_frontend_without_hiding_the_api() {
        // Arrange
        let web = std::env::temp_dir().join(format!("puerto-app-web-{}", std::process::id()));
        std::fs::create_dir_all(web.join("assets")).unwrap();
        std::fs::write(web.join("index.html"), "la web").unwrap();
        std::fs::write(web.join("assets/app.js"), "el js").unwrap();
        struct Api;
        #[OpenApi]
        impl Api {
            #[oai(path = "/platos", method = "get")]
            async fn platos(&self) -> Json<String> {
                Json("los platos".to_string())
            }
        }
        let client = TestClient::new(rutas(
            OpenApiService::new(Api, "app", "1.0"),
            &Config::default().con_web_dir(&web),
            siempre_disponible(),
        ));

        for (path, body) in [
            ("/", "la web"),
            ("/platos/1", "la web"),
            ("/assets/app.js", "el js"),
            ("/api/platos", "\"los platos\""),
            ("/health", "ok"),
            ("/health/ready", "ready"),
        ] {
            // Act
            let response = client.get(path).send().await;

            // Assert
            response.assert_status_is_ok();
            if body == "la web" {
                response.assert_header("cache-control", "no-cache");
            }
            response.assert_text(body).await;
        }
        for path in ["/api", "/api/", "/api/nada", "/health/redy"] {
            // Act
            let response = client.get(path).send().await;

            // Assert
            assert_eq!(response.0.status(), StatusCode::NOT_FOUND, "{path}");
        }
        std::fs::remove_dir_all(&web).unwrap();
    }
}
