//! The endpoint: who calls, what they reach, and what happens around each call.

use std::sync::Arc;
use std::time::{Duration, Instant};

use poem::endpoint::TowerCompatExt;
use poem::http::header::WWW_AUTHENTICATE;
use poem::{Endpoint, EndpointExt, IntoResponse, Request};
use puerto_nucleo::claves::{
    ClavePersonal, ClavesPersonales, ResultadoUso, UsoNuevo, UsosHerramientas,
};
use puerto_nucleo::{ErrorAuth, Principal};
use puerto_web::auth::{bearer_token, rechazo};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ElicitRequest,
    ElicitRequestParams, ElicitationSchema, Implementation, InputRequest, InputRequiredResult,
    ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerCapabilities, ServerConfig,
    Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::Value;
use uuid::Uuid;

use crate::{Efecto, Herramientas, Registrada};

/// How long the person has to say yes.
pub const VIGENCIA_CONFIRMACION: Duration = Duration::from_secs(600);

/// The question of a confirmation, among the ones a client can be asked.
const CONFIRMAR: &str = "confirmar";

const SIN_APUNTAR: &str = "Ahora mismo no se puede dejar constancia del cambio, así que no se ha hecho. \
     Prueba más tarde.";
const NO_PUEDE_PREGUNTAR: &str =
    "Esto pide confirmación y tu cliente no puede preguntarla: hazlo en la web.";
const HA_DICHO_QUE_NO: &str = "Se le ha preguntado a la persona y ha dicho que no: no se ha hecho nada. \
     No insistas.";
const NADIE_HA_CONFIRMADO: &str = "No se ha hecho nada: pide confirmación y nadie ha respondido a la \
     pregunta (la han cerrado, o no hay nadie delante). Díselo a la persona.";
const YA_NO_VALE: &str = "No se ha hecho nada: esa confirmación ya no vale. Llama otra vez para volver \
     a preguntar.";

/// The endpoint of the tools, for `/api/mcp`. It answers a request that brings a personal key; a
/// session's token is not one.
pub fn servicio(
    herramientas: Herramientas,
    claves: Arc<dyn ClavesPersonales>,
    usos: Arc<dyn UsosHerramientas>,
) -> impl Endpoint {
    let servidor = Servidor {
        herramientas: Arc::new(herramientas),
        usos,
    };
    // No sessions, so any replica answers any request. The `Host` check protects local servers without
    // credentials; here every request brings its key.
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .disable_allowed_hosts();
    StreamableHttpService::new(
        move || Ok(servidor.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    )
    .compat()
    .around(move |endpoint, mut request| {
        let claves = claves.clone();
        async move {
            let llamante = identificar(claves.as_ref(), &request).await?;
            request.extensions_mut().insert(llamante);
            endpoint.call(request).await
        }
    })
}

/// Whose key the request brings, or the 401 or 503 it is answered.
async fn identificar(claves: &dyn ClavesPersonales, request: &Request) -> poem::Result<Llamante> {
    let autenticado = match bearer_token(request) {
        Some(token) => claves.autenticar(token).await,
        None => Err(ErrorAuth::Invalido),
    };
    let (actor, clave) = autenticado.map_err(|err| {
        let (status, cuerpo) = rechazo(err);
        let respuesta = cuerpo
            .with_header(WWW_AUTHENTICATE, "Bearer")
            .with_status(status);
        poem::Error::from_response(respuesta.into_response())
    })?;
    Ok(Llamante { actor, clave })
}

#[derive(Clone)]
struct Llamante {
    actor: Principal,
    clave: ClavePersonal,
}

#[derive(Clone)]
struct Servidor {
    herramientas: Arc<Herramientas>,
    usos: Arc<dyn UsosHerramientas>,
}

impl ServerHandler for Servidor {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("puerto", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        contexto: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let Llamante { actor, clave } = llamante(&contexto)?;
        let alcanzadas = self
            .herramientas
            .por_nombre
            .iter()
            .filter(|(_, registrada)| registrada.alcanza(&actor, &clave))
            .map(|(nombre, registrada)| describir(nombre, registrada))
            .collect();
        Ok(ListToolsResult::with_all_items(alcanzadas))
    }

    async fn call_tool(
        &self,
        peticion: CallToolRequestParams,
        contexto: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let empezada = Instant::now();
        let Llamante { actor, clave } = llamante(&contexto)?;
        let desconocida = || {
            ErrorData::invalid_params(
                format!("No hay ninguna herramienta '{}'", peticion.name),
                None,
            )
        };
        let registrada = self
            .herramientas
            .por_nombre
            .get(peticion.name.as_ref())
            .ok_or_else(desconocida)?;
        let llamada = Llamada {
            registrada,
            actor: &actor,
            uso: UsoNuevo {
                usuario: actor.id_usuario,
                id_clave: clave.id,
                nombre_clave: clave.nombre.clone(),
                herramienta: peticion.name.to_string(),
                argumentos: Value::Object(peticion.arguments.clone().unwrap_or_default()),
            },
            usos: self.usos.as_ref(),
        };
        // Never the arguments: they are the person's.
        let traza = |resultado: &str| {
            let duracion_ms = empezada.elapsed().as_millis();
            tracing::info!(herramienta = %peticion.name, clave = %clave.id, resultado, duracion_ms, "herramienta");
        };
        if !registrada.alcanza(&actor, &clave) {
            // Refused all the same when it cannot be recorded; the adapter logged why.
            let _ = llamada.apuntar(Some(ResultadoUso::Denegado)).await;
            traza("denegado");
            return Err(desconocida());
        }
        let (respuesta, resultado) = llamada
            .atender(respuesta_de(&peticion), sabe_preguntar(&contexto))
            .await;
        traza(resultado);
        Ok(respuesta)
    }
}

/// The caller [`identificar`] left in the request.
fn llamante(contexto: &RequestContext<RoleServer>) -> Result<Llamante, ErrorData> {
    contexto
        .extensions
        .get::<http::request::Parts>()
        .and_then(|partes| partes.extensions.get::<Llamante>())
        .cloned()
        .ok_or_else(|| ErrorData::internal_error("la petición no trae a quien llama", None))
}

/// The hints are for the client to show: what a tool may do is decided in `Registrada::alcanza`.
fn describir(nombre: &'static str, registrada: &Registrada) -> Tool {
    let mut tool = Tool::new(nombre, registrada.descripcion, registrada.esquema.clone());
    tool.annotations = Some(
        ToolAnnotations::new()
            .read_only(registrada.efecto == Efecto::Leer)
            .destructive(registrada.efecto == Efecto::Confirmar),
    );
    tool
}

/// Whether the client can put a question to the person: it needs the protocol of 2026-07-28 and says,
/// in each request, that it shows forms. One that only says `elicitation` shows them too.
fn sabe_preguntar(contexto: &RequestContext<RoleServer>) -> bool {
    let version = contexto
        .protocol_version()
        .is_some_and(|v| v.as_str() >= ProtocolVersion::V_2026_07_28.as_str());
    let formularios = contexto
        .client_capabilities()
        .and_then(|sabe| sabe.elicitation)
        .is_some_and(|sabe| sabe.form.is_some() || sabe.url.is_none());
    version && formularios
}

/// What the person did with the question of a use.
enum Respuesta {
    Si,
    No,
    /// Closed without answering, or there was no one to ask.
    Nada,
}

/// The use the call answers for, and the answer. `None` when it is the first call, or when either is
/// missing: then it is asked again.
fn respuesta_de(peticion: &CallToolRequestParams) -> Option<(Uuid, Respuesta)> {
    let id = peticion.request_state.as_deref()?.parse().ok()?;
    let accion = peticion.input_responses.as_ref()?.get(CONFIRMAR)?;
    Some((
        id,
        match accion["action"].as_str()? {
            "accept" => Respuesta::Si,
            "decline" => Respuesta::No,
            _ => Respuesta::Nada,
        },
    ))
}

/// What the client is answered, and how it ended for the trace.
type Atendida = (CallToolResponse, &'static str);

fn bien(texto: String) -> CallToolResponse {
    CallToolResult::success(vec![ContentBlock::text(texto)]).into()
}

/// An error the model reads: it is told what to do, or what to tell the person.
fn mal(texto: impl Into<String>) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(texto.into())]).into()
}

/// A call to a tool its caller reaches.
struct Llamada<'a> {
    registrada: &'a Registrada,
    actor: &'a Principal,
    uso: UsoNuevo,
    usos: &'a dyn UsosHerramientas,
}

impl Llamada<'_> {
    async fn atender(
        &self,
        respuesta: Option<(Uuid, Respuesta)>,
        sabe_preguntar: bool,
    ) -> Atendida {
        if let Err(falta) = self.registrada.herramienta.comprobar(&self.uso.argumentos) {
            return (mal(falta), "argumentos");
        }
        match (self.registrada.efecto, respuesta) {
            (Efecto::Leer, _) => {
                let (respuesta, resultado) = self.ejecutar().await;
                (respuesta, resultado.as_str())
            }
            (Efecto::Cambiar, _) => match self.apuntar(None).await {
                Some(id) => self.ejecutar_apuntada(id).await,
                None => (mal(SIN_APUNTAR), "sin_apuntar"),
            },
            (Efecto::Confirmar, Some((id, respuesta))) => self.responder(id, respuesta).await,
            (Efecto::Confirmar, None) if sabe_preguntar => self.preguntar().await,
            (Efecto::Confirmar, None) => (mal(NO_PUEDE_PREGUNTAR), "sin_preguntar"),
        }
    }

    /// The id of the recorded use; `None` when it could not be (the adapter logged why).
    async fn apuntar(&self, resultado: Option<ResultadoUso>) -> Option<Uuid> {
        self.usos.apuntar(&self.uso, resultado).await.ok()
    }

    async fn ejecutar(&self) -> (CallToolResponse, ResultadoUso) {
        let hecho = self
            .registrada
            .herramienta
            .invocar(self.actor, &self.uso.argumentos)
            .await;
        match hecho {
            Ok(texto) => (bien(texto), ResultadoUso::Hecho),
            Err(texto) => (mal(texto), ResultadoUso::Error),
        }
    }

    async fn ejecutar_apuntada(&self, id: Uuid) -> Atendida {
        let (respuesta, resultado) = self.ejecutar().await;
        // Made is made: a use that cannot be closed stays open, and the adapter logged why.
        let _ = self.usos.terminar(id, resultado).await;
        (respuesta, resultado.as_str())
    }

    /// Records the use as pending and asks the person: its id comes back with their answer.
    async fn preguntar(&self) -> Atendida {
        let pregunta = self
            .registrada
            .herramienta
            .preguntar(self.actor, &self.uso.argumentos)
            .await;
        let pregunta = match pregunta {
            Ok(pregunta) if pregunta.trim().is_empty() => {
                format!("¿{} con {}?", self.uso.herramienta, self.uso.argumentos)
            }
            Ok(pregunta) => pregunta,
            Err(texto) => return (mal(texto), ResultadoUso::Error.as_str()),
        };
        let Some(id) = self.apuntar(Some(ResultadoUso::Pendiente)).await else {
            return (mal(SIN_APUNTAR), "sin_apuntar");
        };
        // Without fields: accepting it is the yes.
        let formulario = ElicitRequest::new(ElicitRequestParams::FormElicitationParams {
            meta: None,
            message: pregunta,
            requested_schema: ElicitationSchema::new(Default::default()),
        });
        let preguntas = [(CONFIRMAR.into(), InputRequest::Elicitation(formulario))].into();
        let pregunta = InputRequiredResult::new(Some(preguntas), Some(id.to_string()));
        (pregunta.into(), ResultadoUso::Pendiente.as_str())
    }

    async fn responder(&self, id: Uuid, respuesta: Respuesta) -> Atendida {
        let aceptada = matches!(respuesta, Respuesta::Si);
        let vale = self
            .usos
            .responder(id, &self.uso, aceptada, VIGENCIA_CONFIRMACION)
            .await;
        match (respuesta, vale) {
            (Respuesta::Si, Ok(true)) => self.ejecutar_apuntada(id).await,
            (Respuesta::Si, Ok(false)) => (mal(YA_NO_VALE), "caducada"),
            (Respuesta::Si, Err(_)) => (mal(SIN_APUNTAR), "sin_apuntar"),
            (Respuesta::No, _) => (mal(HA_DICHO_QUE_NO), ResultadoUso::Rechazado.as_str()),
            (Respuesta::Nada, _) => (mal(NADIE_HA_CONFIRMADO), ResultadoUso::Rechazado.as_str()),
        }
    }
}
