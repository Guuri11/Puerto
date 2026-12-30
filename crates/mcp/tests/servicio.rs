//! The endpoint as an MCP client uses it: over HTTP, with doubles behind it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use poem::http::StatusCode;
use poem::test::{TestClient, TestResponse};
use puerto_mcp::schemars::JsonSchema;
use puerto_mcp::{Efecto, Herramienta, Herramientas, servicio};
use puerto_nucleo::auth::dobles::MadrePrincipal;
use puerto_nucleo::claves::dobles::MockClavesPersonales;
use puerto_nucleo::claves::{
    ClavePersonal, ResultadoUso, UsoHerramienta, UsoNuevo, UsosHerramientas,
};
use puerto_nucleo::{ErrorAuth, ErrorRepositorio, Pagina, PeticionPagina, Principal};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

const HOY: &str = "2026-07-28";
const ANTIGUA: &str = "2025-06-18";

/// What happened, in order: `apuntar pendiente`, `ejecutar Comprar pan`, `terminar hecho`.
#[derive(Clone, Default)]
struct Registro(Arc<Mutex<Vec<String>>>);

impl Registro {
    fn anota(&self, que: impl Into<String>) {
        self.0.lock().unwrap().push(que.into());
    }
    fn todo(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "puerto_mcp::schemars")]
struct ArgumentosTarea {
    /// Su título, como lo escribió la persona.
    titulo: String,
}

/// Fails with `titulo: "imposible"`; its question, with `"desconocida"`.
struct SobreUnaTarea(Registro);

#[async_trait]
impl Herramienta for SobreUnaTarea {
    const DESCRIPCION: &'static str = "Hace algo con una tarea";
    type Argumentos = ArgumentosTarea;

    async fn ejecutar(&self, actor: &Principal, args: ArgumentosTarea) -> Result<String, String> {
        self.0.anota(format!("ejecutar {}", args.titulo));
        match args.titulo.as_str() {
            "imposible" => Err("No se puede con esa: prueba otra".into()),
            titulo => Ok(format!("{}: {titulo}", actor.nombre.as_deref().unwrap())),
        }
    }

    async fn pregunta(&self, _: &Principal, args: &ArgumentosTarea) -> Result<String, String> {
        match args.titulo.as_str() {
            "desconocida" => Err("No tienes esa tarea".into()),
            titulo => Ok(format!("¿Borrar «{titulo}»?")),
        }
    }
}

/// One that needs a yes and does not say what to ask.
struct SinPregunta;

#[async_trait]
impl Herramienta for SinPregunta {
    const DESCRIPCION: &'static str = "Vacía una lista";
    type Argumentos = ArgumentosTarea;

    async fn ejecutar(&self, _: &Principal, _: ArgumentosTarea) -> Result<String, String> {
        Ok("Vaciada".into())
    }
}

/// The record of uses, as the tests need it.
struct Usos {
    registro: Registro,
    id: Uuid,
    /// The database is down.
    caidos: bool,
    /// Whether the answer to a question is still worth something.
    vale: bool,
}

#[async_trait]
impl UsosHerramientas for Usos {
    async fn apuntar(
        &self,
        uso: &UsoNuevo,
        resultado: Option<ResultadoUso>,
    ) -> Result<Uuid, ErrorRepositorio> {
        if self.caidos {
            return Err(ErrorRepositorio::NoDisponible);
        }
        assert_eq!(uso.nombre_clave, "Portátil");
        self.registro.anota(format!(
            "apuntar {} {} {}",
            uso.herramienta,
            uso.argumentos,
            resultado.map_or("en marcha", ResultadoUso::as_str)
        ));
        Ok(self.id)
    }
    async fn terminar(&self, id: Uuid, resultado: ResultadoUso) -> Result<(), ErrorRepositorio> {
        assert_eq!(id, self.id);
        self.registro
            .anota(format!("terminar {}", resultado.as_str()));
        Ok(())
    }
    async fn responder(
        &self,
        id: Uuid,
        uso: &UsoNuevo,
        aceptada: bool,
        vigencia: Duration,
    ) -> Result<bool, ErrorRepositorio> {
        assert_eq!((id, vigencia), (self.id, Duration::from_secs(600)));
        self.registro.anota(format!(
            "responder {} {} {aceptada}",
            uso.herramienta, uso.argumentos
        ));
        Ok(self.vale)
    }
    async fn listar(
        &self,
        _: Uuid,
        _: PeticionPagina,
    ) -> Result<Pagina<UsoHerramienta>, ErrorRepositorio> {
        unreachable!("the endpoint lists nothing")
    }
}

/// An app with tools of each effect, one of them for `admin`, and the keys `lee` (reads), `cambia`
/// (changes too) and `admin` (its owner has the role).
struct App {
    registro: Registro,
    id_uso: Uuid,
    cliente: TestClient<poem::Route>,
}

fn app() -> App {
    app_con(|_| {})
}

fn app_con(ajustar: impl FnOnce(&mut Usos)) -> App {
    let registro = Registro::default();
    let id_uso = Uuid::now_v7();
    let mut usos = Usos {
        registro: registro.clone(),
        id: id_uso,
        caidos: false,
        vale: true,
    };
    ajustar(&mut usos);
    let tarea = || SobreUnaTarea(registro.clone());
    let herramientas = Herramientas::new()
        .herramienta("ver_tarea", Efecto::Leer, &[], tarea())
        .herramienta("cerrar_mes", Efecto::Cambiar, &["admin"], tarea())
        .herramienta("borrar_tarea", Efecto::Confirmar, &[], tarea())
        .herramienta("vaciar_lista", Efecto::Confirmar, &[], SinPregunta)
        .herramienta("apuntar_tarea", Efecto::Cambiar, &[], tarea());
    let mut claves = MockClavesPersonales::new();
    claves.expect_autenticar().returning(|token| {
        let clave = |puede_cambiar| ClavePersonal {
            id: Uuid::now_v7(),
            nombre: "Portátil".into(),
            puede_cambiar,
            creada_en: Utc::now(),
            expira_en: Utc::now(),
            usada_en: None,
        };
        let admin = MadrePrincipal::new().con_roles(["admin"]).construir();
        match token {
            "lee" => Ok((admin, clave(false))),
            "cambia" => Ok((MadrePrincipal::aleatorio(), clave(true))),
            "admin" => Ok((admin, clave(true))),
            "caduca" => Err(ErrorAuth::Expirado),
            "caida" => Err(ErrorAuth::NoDisponible),
            _ => Err(ErrorAuth::Invalido),
        }
    });
    let ruta = poem::Route::new().at(
        "/api/mcp",
        servicio(herramientas, Arc::new(claves), Arc::new(usos)),
    );
    App {
        registro,
        id_uso,
        cliente: TestClient::new(ruta),
    }
}

impl App {
    async fn enviar(
        &self,
        clave: Option<&str>,
        version: &str,
        metodo: &str,
        mut params: Value,
        sabe: Value,
    ) -> TestResponse {
        if version == HOY {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": HOY,
                "io.modelcontextprotocol/clientInfo": { "name": "prueba", "version": "1" },
                "io.modelcontextprotocol/clientCapabilities": sabe,
            });
        }
        let mut peticion = self
            .cliente
            .post("/api/mcp")
            .header("Accept", "application/json, text/event-stream")
            .header("Host", "app.example.com")
            .header("MCP-Protocol-Version", version)
            .header("Mcp-Method", metodo);
        if let Some(nombre) = params["name"].as_str() {
            peticion = peticion.header("Mcp-Name", nombre);
        }
        if let Some(clave) = clave {
            peticion = peticion.header("Authorization", format!("Bearer {clave}"));
        }
        peticion
            .body_json(&json!({ "jsonrpc": "2.0", "id": 1, "method": metodo, "params": params }))
            .send()
            .await
    }

    /// The JSON-RPC answer to Claude Code, by what it says it can do.
    async fn rpc(&self, clave: &str, metodo: &str, params: Value) -> Value {
        let sabe = json!({ "elicitation": { "form": {}, "url": {} } });
        let respuesta = self.enviar(Some(clave), HOY, metodo, params, sabe).await;
        cuerpo(respuesta).await
    }

    async fn llamar(&self, clave: &str, herramienta: &str, argumentos: Value) -> Value {
        let params = json!({ "name": herramienta, "arguments": argumentos });
        self.rpc(clave, "tools/call", params).await
    }

    /// The second call of a confirmation, with what the person did.
    async fn responder(&self, titulo: &str, accion: &str) -> Value {
        let params = json!({
            "name": "borrar_tarea",
            "arguments": { "titulo": titulo },
            "requestState": self.id_uso,
            "inputResponses": { "confirmar": { "action": accion } },
        });
        self.rpc("cambia", "tools/call", params).await
    }

    async fn nombres(&self, clave: &str) -> Vec<String> {
        let lista = self.rpc(clave, "tools/list", json!({})).await;
        lista["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["name"].as_str().unwrap().to_string())
            .collect()
    }
}

async fn cuerpo(respuesta: TestResponse) -> Value {
    let cuerpo = respuesta.0.into_body().into_string().await.unwrap();
    serde_json::from_str(&cuerpo).unwrap_or_else(|err| panic!("{err}: {cuerpo}"))
}

/// The text the model reads, and whether it is an error.
fn texto(respuesta: &Value) -> (&str, bool) {
    let resultado = &respuesta["result"];
    let texto = resultado["content"][0]["text"].as_str();
    (
        texto.unwrap_or_else(|| panic!("no text: {respuesta}")),
        resultado["isError"] == true,
    )
}

const NADA: [String; 0] = [];

// ── 1. The key ──────────────────────────────────────────────────────────

/// A session's token is one more that no key answers for: `ClavesPersonalesPostgres` refuses it.
#[tokio::test]
async fn should_refuse_a_request_without_a_valid_key_before_anything_else() {
    for clave in [None, Some("inventada"), Some("caduca")] {
        let respuesta = app()
            .enviar(clave, HOY, "tools/list", json!({}), json!({}))
            .await;

        respuesta.assert_status(StatusCode::UNAUTHORIZED);
        respuesta.assert_header("WWW-Authenticate", "Bearer");
        assert_eq!(cuerpo(respuesta).await["codigo"], "auth.no_autenticado");
    }
}

#[tokio::test]
async fn should_answer_503_when_the_key_cannot_be_checked() {
    let respuesta = app()
        .enviar(Some("caida"), HOY, "tools/list", json!({}), json!({}))
        .await;

    respuesta.assert_status(StatusCode::SERVICE_UNAVAILABLE);
}

// ── 2. The list ─────────────────────────────────────────────────────────

#[tokio::test]
async fn should_list_in_order_the_tools_the_key_and_the_roles_of_its_owner_reach() {
    let app = app();

    assert_eq!(app.nombres("lee").await, ["ver_tarea"]);
    assert_eq!(
        app.nombres("cambia").await,
        ["apuntar_tarea", "borrar_tarea", "vaciar_lista", "ver_tarea"]
    );
    assert_eq!(
        app.nombres("admin").await,
        [
            "apuntar_tarea",
            "borrar_tarea",
            "cerrar_mes",
            "vaciar_lista",
            "ver_tarea"
        ]
    );
}

#[tokio::test]
async fn should_describe_each_tool_its_arguments_and_its_effect() {
    let lista = app().rpc("cambia", "tools/list", json!({})).await;

    let tools = lista["result"]["tools"].as_array().unwrap();
    let pistas: Vec<_> = tools.iter().map(|t| t["annotations"].clone()).collect();
    assert_eq!(
        pistas,
        [
            json!({ "readOnlyHint": false, "destructiveHint": false }),
            json!({ "readOnlyHint": false, "destructiveHint": true }),
            json!({ "readOnlyHint": false, "destructiveHint": true }),
            json!({ "readOnlyHint": true, "destructiveHint": false }),
        ]
    );
    assert_eq!(tools[0]["description"], "Hace algo con una tarea");
    let esquema = &tools[0]["inputSchema"];
    assert_eq!(esquema["required"], json!(["titulo"]));
    assert_eq!(
        esquema["properties"]["titulo"]["description"],
        "Su título, como lo escribió la persona."
    );
}

// ── 3. The call ─────────────────────────────────────────────────────────

#[tokio::test]
async fn should_answer_the_same_for_a_tool_out_of_reach_as_for_one_that_does_not_exist() {
    for (clave, herramienta) in [
        ("lee", "apuntar_tarea"),
        ("lee", "borrar_tarea"),
        ("cambia", "cerrar_mes"),
    ] {
        let app = app();
        let argumentos = json!({ "titulo": "Comprar pan" });

        let fuera = app.llamar(clave, herramienta, argumentos.clone()).await;
        let inexistente = app.llamar(clave, "no_existe", argumentos).await;

        assert_eq!(
            fuera["error"].to_string(),
            inexistente["error"]
                .to_string()
                .replace("no_existe", herramienta)
        );
        assert!(fuera["error"]["code"].is_i64(), "{fuera}");
        // Only the one that exists is recorded, and it does not run.
        assert_eq!(
            app.registro.todo(),
            [format!(
                r#"apuntar {herramienta} {{"titulo":"Comprar pan"}} denegado"#
            )]
        );
    }
}

// ── 4. The arguments ────────────────────────────────────────────────────

#[tokio::test]
async fn should_tell_the_model_what_is_wrong_with_its_arguments_without_running_anything() {
    for herramienta in ["ver_tarea", "apuntar_tarea", "borrar_tarea"] {
        let app = app();

        let respuesta = app
            .llamar("cambia", herramienta, json!({ "nombre": "Comprar pan" }))
            .await;

        let (texto, es_error) = texto(&respuesta);
        assert!(es_error);
        assert!(texto.contains("titulo"), "{texto}");
        assert_eq!(app.registro.todo(), NADA);
    }
}

// ── 5. Reading and changing ─────────────────────────────────────────────

#[tokio::test]
async fn should_run_a_tool_that_reads_as_the_owner_of_the_key_and_record_nothing() {
    let app = app();

    let respuesta = app
        .llamar("lee", "ver_tarea", json!({ "titulo": "Comprar pan" }))
        .await;

    assert_eq!(texto(&respuesta), ("Ada Lovelace: Comprar pan", false));
    assert_eq!(app.registro.todo(), ["ejecutar Comprar pan"]);
}

#[tokio::test]
async fn should_record_a_change_before_making_it_and_how_it_ended() {
    let app = app();

    let bien = app
        .llamar("cambia", "apuntar_tarea", json!({ "titulo": "Pan" }))
        .await;
    let mal = app
        .llamar("cambia", "apuntar_tarea", json!({ "titulo": "imposible" }))
        .await;

    assert_eq!(texto(&bien), ("Ada Lovelace: Pan", false));
    assert_eq!(texto(&mal), ("No se puede con esa: prueba otra", true));
    assert_eq!(
        app.registro.todo(),
        [
            r#"apuntar apuntar_tarea {"titulo":"Pan"} en marcha"#,
            "ejecutar Pan",
            "terminar hecho",
            r#"apuntar apuntar_tarea {"titulo":"imposible"} en marcha"#,
            "ejecutar imposible",
            "terminar error",
        ]
    );
}

#[tokio::test]
async fn should_not_change_anything_it_cannot_record() {
    let app = app_con(|usos| usos.caidos = true);

    for herramienta in ["apuntar_tarea", "borrar_tarea"] {
        let respuesta = app
            .llamar("cambia", herramienta, json!({ "titulo": "Pan" }))
            .await;

        assert!(texto(&respuesta).1, "{respuesta}");
    }
    assert_eq!(app.registro.todo(), NADA);
}

// ── 6. Asking first ─────────────────────────────────────────────────────

#[tokio::test]
async fn should_ask_the_person_before_running_a_tool_that_needs_a_yes() {
    let app = app();

    let respuesta = app
        .llamar("cambia", "borrar_tarea", json!({ "titulo": "Pan" }))
        .await;

    let resultado = &respuesta["result"];
    assert_eq!(resultado["resultType"], "input_required");
    assert_eq!(resultado["requestState"], json!(app.id_uso));
    let pregunta = &resultado["inputRequests"]["confirmar"];
    assert_eq!(pregunta["method"], "elicitation/create");
    assert_eq!(pregunta["params"]["message"], "¿Borrar «Pan»?");
    assert_eq!(
        app.registro.todo(),
        [r#"apuntar borrar_tarea {"titulo":"Pan"} pendiente"#]
    );
}

/// What a client that shows forms says since they are not the only kind, and what it said before.
#[tokio::test]
async fn should_ask_every_client_that_shows_forms() {
    let params = json!({ "name": "borrar_tarea", "arguments": { "titulo": "Pan" } });
    for sabe in [
        json!({}),
        json!({ "form": {} }),
        json!({ "form": {}, "url": {} }),
    ] {
        let sabe = json!({ "elicitation": sabe });

        let respuesta = app()
            .enviar(Some("cambia"), HOY, "tools/call", params.clone(), sabe)
            .await;

        let respuesta = cuerpo(respuesta).await;
        assert_eq!(
            respuesta["result"]["resultType"], "input_required",
            "{respuesta}"
        );
    }
}

#[tokio::test]
async fn should_run_it_once_the_person_says_yes() {
    let app = app();

    let respuesta = app.responder("Pan", "accept").await;

    assert_eq!(texto(&respuesta), ("Ada Lovelace: Pan", false));
    assert_eq!(
        app.registro.todo(),
        [
            r#"responder borrar_tarea {"titulo":"Pan"} true"#,
            "ejecutar Pan",
            "terminar hecho",
        ]
    );
}

/// `cancel` is also what a client answers when there is no one to ask: the model must not read a no.
#[tokio::test]
async fn should_not_run_it_without_a_yes_and_say_whether_it_was_a_no() {
    let mut respuestas = vec![];
    for accion in ["decline", "cancel"] {
        let app = app();

        let respuesta = app.responder("Pan", accion).await;

        assert_eq!(
            app.registro.todo(),
            [r#"responder borrar_tarea {"titulo":"Pan"} false"#]
        );
        respuestas.push(texto(&respuesta).0.to_string());
    }
    assert_ne!(respuestas[0], respuestas[1]);
}

#[tokio::test]
async fn should_not_run_it_when_the_yes_was_for_something_else_late_or_already_spent() {
    let app = app_con(|usos| usos.vale = false);

    let respuesta = app.responder("Pan", "accept").await;

    assert!(texto(&respuesta).1);
    assert_eq!(
        app.registro.todo(),
        [r#"responder borrar_tarea {"titulo":"Pan"} true"#]
    );
}

/// A state that is not one of ours, or one without an answer, is a new question.
#[tokio::test]
async fn should_ask_again_when_the_answer_is_missing_or_its_state_is_not_an_id() {
    let si = json!({ "confirmar": { "action": "accept" } });
    for respondida in [
        json!({ "requestState": "inventado", "inputResponses": si }),
        json!({ "requestState": Uuid::now_v7() }),
        json!({ "inputResponses": si }),
    ] {
        let app = app();
        let mut params = respondida;
        params["name"] = json!("borrar_tarea");
        params["arguments"] = json!({ "titulo": "Pan" });

        let respuesta = app.rpc("cambia", "tools/call", params).await;

        assert_eq!(
            respuesta["result"]["resultType"], "input_required",
            "{respuesta}"
        );
        assert_eq!(app.registro.todo().len(), 1);
    }
}

#[tokio::test]
async fn should_answer_the_model_when_there_is_nothing_to_ask_about() {
    let app = app();

    let respuesta = app
        .llamar("cambia", "borrar_tarea", json!({ "titulo": "desconocida" }))
        .await;

    assert_eq!(texto(&respuesta), ("No tienes esa tarea", true));
    assert_eq!(app.registro.todo(), NADA);
}

#[tokio::test]
async fn should_never_ask_an_empty_question() {
    let respuesta = app()
        .llamar("cambia", "vaciar_lista", json!({ "titulo": "Compra" }))
        .await;

    let pregunta = &respuesta["result"]["inputRequests"]["confirmar"]["params"]["message"];
    let pregunta = pregunta.as_str().unwrap();
    assert!(pregunta.contains("vaciar_lista"), "{pregunta}");
    assert!(pregunta.contains("Compra"), "{pregunta}");
}

#[tokio::test]
async fn should_send_the_person_to_the_web_when_the_client_cannot_ask() {
    let params = json!({ "name": "borrar_tarea", "arguments": { "titulo": "Pan" } });
    for (version, sabe) in [
        (HOY, json!({})),
        (HOY, json!({ "elicitation": { "url": {} } })),
        (ANTIGUA, json!({ "elicitation": {} })),
    ] {
        let app = app();

        let respuesta = app
            .enviar(Some("cambia"), version, "tools/call", params.clone(), sabe)
            .await;

        let respuesta = cuerpo(respuesta).await;
        let (texto, es_error) = texto(&respuesta);
        assert!(es_error);
        assert!(texto.contains("web"), "{texto}");
        assert_eq!(app.registro.todo(), NADA);
    }
}

// ── The clients of before ───────────────────────────────────────────────

#[tokio::test]
async fn should_serve_a_client_of_the_previous_protocol_without_a_session() {
    let app = app();
    let hola = json!({
        "protocolVersion": ANTIGUA,
        "capabilities": {},
        "clientInfo": { "name": "antiguo", "version": "1" },
    });

    let saludo = app
        .enviar(Some("cambia"), ANTIGUA, "initialize", hola, json!({}))
        .await;
    saludo.assert_status_is_ok();
    let saludo = cuerpo(saludo).await;
    assert_eq!(saludo["result"]["protocolVersion"], ANTIGUA);
    assert!(saludo["result"]["capabilities"]["tools"].is_object());

    let params = json!({ "name": "apuntar_tarea", "arguments": { "titulo": "Pan" } });
    let llamada = app
        .enviar(Some("cambia"), ANTIGUA, "tools/call", params, json!({}))
        .await;
    assert_eq!(texto(&cuerpo(llamada).await).0, "Ada Lovelace: Pan");
}
