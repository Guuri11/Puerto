//! The personal keys over HTTP (ADR-0044): `/claves` and what was done with them, every route for a
//! caller with a session and on their own keys. The `bootstrap.rs` of a project with tools mounts
//! [`ApiClaves`] over `puerto_sqlx::claves`.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use poem::http::StatusCode;
use poem_openapi::param::{Path, Query};
use poem_openapi::payload::Json;
use poem_openapi::{Object, OpenApi, Tags};
use puerto_nucleo::claves::{ClavePersonal, ClavesPersonales, UsoHerramienta, UsosHerramientas};
use puerto_nucleo::{ErrorRepositorio, PeticionPagina};
use uuid::Uuid;

use crate::RespuestaError;
use crate::auth::BearerAuth;
use crate::respuestas::{Creado, ErrorBorrar, ErrorCrear, ErrorListar, SinContenido};

/// The id is not one of the caller's keys.
pub const NO_ENCONTRADA: &str = "clave.no_encontrada";
pub const NOMBRE_VACIO: &str = "clave.validacion.nombre_vacio";
/// Outside 1 to [`DIAS_MAXIMOS`]: there is no key without an expiry.
pub const DIAS_INVALIDOS: &str = "clave.validacion.dias_invalidos";
/// The keys could not be read or written; the adapter logged why.
pub const REPOSITORIO: &str = "clave.repositorio";

pub const DIAS_MAXIMOS: u32 = 365;

#[derive(Tags)]
enum Etiquetas {
    /// Las claves personales de quien llama: con ellas, un asistente usa sus herramientas.
    Claves,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct DtoClave {
    pub id: Uuid,
    pub nombre: String,
    /// Whether it may use the tools that change something.
    pub puede_cambiar: bool,
    pub creada_en: DateTime<Utc>,
    pub expira_en: DateTime<Utc>,
    pub usada_en: Option<DateTime<Utc>>,
}

impl From<ClavePersonal> for DtoClave {
    fn from(clave: ClavePersonal) -> Self {
        Self {
            id: clave.id,
            nombre: clave.nombre,
            puede_cambiar: clave.puede_cambiar,
            creada_en: clave.creada_en,
            expira_en: clave.expira_en,
            usada_en: clave.usada_en,
        }
    }
}

#[derive(Debug, Object)]
pub struct DtoClaveCreada {
    pub clave: DtoClave,
    /// The only time it is answered: Puerto keeps its hash.
    pub token: String,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct PeticionClave {
    pub nombre: String,
    /// Without it, the key only reads.
    #[oai(default)]
    pub puede_cambiar: bool,
    /// How long it lasts: 1 to 365.
    pub dias: u32,
}

/// One thing done, or attempted, with one of the caller's keys.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct DtoUso {
    pub id: Uuid,
    pub nombre_clave: String,
    pub herramienta: String,
    /// What the assistant called it with.
    pub argumentos: serde_json::Value,
    pub empezado_en: DateTime<Utc>,
    pub terminado_en: Option<DateTime<Utc>>,
    /// `pendiente`, `hecho`, `error`, `denegado` or `rechazado`; without it, it is running or was cut
    /// halfway.
    pub resultado: Option<String>,
}

impl From<UsoHerramienta> for DtoUso {
    fn from(uso: UsoHerramienta) -> Self {
        Self {
            id: uso.id,
            nombre_clave: uso.nombre_clave,
            herramienta: uso.herramienta,
            argumentos: uso.argumentos,
            empezado_en: uso.empezado_en,
            terminado_en: uso.terminado_en,
            resultado: uso.resultado.map(|r| r.as_str().to_string()),
        }
    }
}

#[derive(Debug, Object)]
pub struct DtoPaginaUso {
    pub elementos: Vec<DtoUso>,
    pub total: u64,
    pub limite: u32,
    pub desplazamiento: u32,
}

pub struct ApiClaves {
    pub claves: Arc<dyn ClavesPersonales>,
    pub usos: Arc<dyn UsosHerramientas>,
}

#[OpenApi(tag = "Etiquetas::Claves")]
impl ApiClaves {
    /// Las claves de quien llama, la más reciente primero.
    #[oai(path = "/claves", method = "get")]
    async fn listar(&self, auth: BearerAuth) -> Result<Json<Vec<DtoClave>>, ErrorListar> {
        let claves = self
            .claves
            .listar(auth.0.id_usuario)
            .await
            .map_err(error_interno)?;
        Ok(Json(claves.into_iter().map(Into::into).collect()))
    }

    /// Crea una clave. Su token solo se responde aquí.
    #[oai(path = "/claves", method = "post")]
    async fn crear(
        &self,
        auth: BearerAuth,
        peticion: Json<PeticionClave>,
    ) -> Result<Creado<DtoClaveCreada>, ErrorCrear> {
        let PeticionClave {
            nombre,
            puede_cambiar,
            dias,
        } = peticion.0;
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err(rechazo(StatusCode::UNPROCESSABLE_ENTITY, NOMBRE_VACIO).into());
        }
        if !(1..=DIAS_MAXIMOS).contains(&dias) {
            return Err(rechazo(StatusCode::UNPROCESSABLE_ENTITY, DIAS_INVALIDOS).into());
        }
        let vigencia = Duration::from_secs(u64::from(dias) * 24 * 3600);
        let (clave, token) = self
            .claves
            .crear(auth.0.id_usuario, nombre, puede_cambiar, vigencia)
            .await
            .map_err(error_interno)?;
        Ok(Creado::Creado(Json(DtoClaveCreada {
            clave: clave.into(),
            token,
        })))
    }

    /// Lo que se ha hecho con las claves de quien llama, lo más reciente primero.
    #[oai(path = "/claves/usos", method = "get")]
    async fn usos(
        &self,
        auth: BearerAuth,
        limite: Query<Option<u32>>,
        desplazamiento: Query<Option<u32>>,
    ) -> Result<Json<DtoPaginaUso>, ErrorListar> {
        let pagina = self
            .usos
            .listar(
                auth.0.id_usuario,
                PeticionPagina::new(limite.0, desplazamiento.0),
            )
            .await
            .map_err(error_interno)?;
        Ok(Json(DtoPaginaUso {
            elementos: pagina.elementos.into_iter().map(Into::into).collect(),
            total: pagina.total,
            limite: pagina.limite,
            desplazamiento: pagina.desplazamiento,
        }))
    }

    /// Revoca una de sus claves: deja de valer al momento.
    #[oai(path = "/claves/:id", method = "delete")]
    async fn revocar(&self, auth: BearerAuth, id: Path<Uuid>) -> Result<SinContenido, ErrorBorrar> {
        match self.claves.revocar(auth.0.id_usuario, id.0).await {
            Ok(true) => Ok(SinContenido::SinContenido),
            Ok(false) => Err(rechazo(StatusCode::NOT_FOUND, NO_ENCONTRADA).into()),
            Err(err) => Err(error_interno(err).into()),
        }
    }
}

fn rechazo(status: StatusCode, codigo: &str) -> (StatusCode, Json<RespuestaError>) {
    (status, Json(RespuestaError::from_codigo(codigo)))
}

/// The adapter already logged the cause: the caller only learns that the keys failed.
fn error_interno(_err: ErrorRepositorio) -> (StatusCode, Json<RespuestaError>) {
    rechazo(StatusCode::INTERNAL_SERVER_ERROR, REPOSITORIO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use poem::EndpointExt;
    use poem::test::{TestClient, TestResponse};
    use poem_openapi::OpenApiService;
    use puerto_nucleo::auth::dobles::{MadrePrincipal, MockAutenticador};
    use puerto_nucleo::claves::ResultadoUso;
    use puerto_nucleo::claves::dobles::{MockClavesPersonales, MockUsosHerramientas};
    use puerto_nucleo::{Autenticador, Pagina, Principal};
    use serde_json::{Value, json};

    /// The routes over `claves`, where every token is `ana`'s.
    fn cliente(claves: MockClavesPersonales, ana: &Principal) -> TestClient<impl poem::Endpoint> {
        cliente_con_usos(claves, MockUsosHerramientas::new(), ana)
    }

    fn cliente_con_usos(
        claves: MockClavesPersonales,
        usos: MockUsosHerramientas,
        ana: &Principal,
    ) -> TestClient<impl poem::Endpoint> {
        let ana = ana.clone();
        let mut autenticador = MockAutenticador::new();
        autenticador
            .expect_autenticar()
            .returning(move |_| Ok(ana.clone()));
        let autenticador: Arc<dyn Autenticador> = Arc::new(autenticador);
        let api = ApiClaves {
            claves: Arc::new(claves),
            usos: Arc::new(usos),
        };
        TestClient::new(
            poem::Route::new()
                .nest("/", OpenApiService::new(api, "app", "1.0"))
                .data(autenticador),
        )
    }

    const TOKEN: &str = "Bearer token-de-ana";

    fn clave(nombre: &str, puede_cambiar: bool) -> ClavePersonal {
        ClavePersonal {
            id: Uuid::now_v7(),
            nombre: nombre.into(),
            puede_cambiar,
            creada_en: "2026-12-30T10:00:00Z".parse().unwrap(),
            expira_en: "2027-01-29T10:00:00Z".parse().unwrap(),
            usada_en: None,
        }
    }

    async fn crear(claves: MockClavesPersonales, ana: &Principal, cuerpo: Value) -> TestResponse {
        cliente(claves, ana)
            .post("/claves")
            .header("Authorization", TOKEN)
            .body_json(&cuerpo)
            .send()
            .await
    }

    #[tokio::test]
    async fn should_list_the_callers_own_keys() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let portatil = clave("Portátil", true);
        let id = portatil.id;
        let mut claves = MockClavesPersonales::new();
        claves
            .expect_listar()
            .withf(move |usuario| *usuario == id_ana)
            .returning(move |_| Ok(vec![portatil.clone()]));

        // Act
        let respuesta = cliente(claves, &ana)
            .get("/claves")
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status_is_ok();
        respuesta
            .assert_json(json!([{
                "id": id,
                "nombre": "Portátil",
                "puedeCambiar": true,
                "creadaEn": "2026-12-30T10:00:00+00:00",
                "expiraEn": "2027-01-29T10:00:00+00:00",
                "usadaEn": null,
            }]))
            .await;
    }

    #[tokio::test]
    async fn should_answer_the_token_of_a_new_key_that_only_reads_unless_it_is_asked_for_more() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let mut claves = MockClavesPersonales::new();
        claves
            .expect_crear()
            .withf(move |usuario, nombre, puede_cambiar, vigencia| {
                *usuario == id_ana
                    && nombre == "Portátil"
                    && !puede_cambiar
                    && *vigencia == Duration::from_secs(30 * 24 * 3600)
            })
            .returning(|_, nombre, puede_cambiar, _| {
                Ok((clave(nombre, puede_cambiar), "token-nuevo".into()))
            });

        // Act
        let respuesta = crear(claves, &ana, json!({ "nombre": "  Portátil ", "dias": 30 })).await;

        // Assert
        respuesta.assert_status(StatusCode::CREATED);
        let cuerpo = respuesta.json().await;
        let cuerpo = cuerpo.value().object();
        cuerpo.get("token").assert_string("token-nuevo");
        let creada = cuerpo.get("clave").object();
        creada.get("nombre").assert_string("Portátil");
        creada.get("puedeCambiar").assert_bool(false);
    }

    #[tokio::test]
    async fn should_create_a_key_that_changes_things_for_a_year_when_it_is_asked_for() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let mut claves = MockClavesPersonales::new();
        claves
            .expect_crear()
            .withf(|_, _, puede_cambiar, vigencia| {
                *puede_cambiar && *vigencia == Duration::from_secs(365 * 24 * 3600)
            })
            .returning(|_, nombre, puede_cambiar, _| {
                Ok((clave(nombre, puede_cambiar), "token-nuevo".into()))
            });

        // Act
        let cuerpo = json!({ "nombre": "Portátil", "puedeCambiar": true, "dias": 365 });
        let respuesta = crear(claves, &ana, cuerpo).await;

        // Assert
        respuesta.assert_status(StatusCode::CREATED);
    }

    #[tokio::test]
    async fn should_refuse_a_key_without_a_name_or_with_an_expiry_out_of_range() {
        for (cuerpo, codigo) in [
            (json!({ "nombre": "  ", "dias": 30 }), NOMBRE_VACIO),
            (json!({ "nombre": "Portátil", "dias": 0 }), DIAS_INVALIDOS),
            (json!({ "nombre": "Portátil", "dias": 366 }), DIAS_INVALIDOS),
        ] {
            // Act: without expectations, creating anything panics.
            let ana = MadrePrincipal::aleatorio();
            let respuesta = crear(MockClavesPersonales::new(), &ana, cuerpo).await;

            // Assert
            respuesta.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
            respuesta
                .assert_json(json!({ "codigo": codigo, "mensaje": codigo }))
                .await;
        }
    }

    #[tokio::test]
    async fn should_revoke_one_of_the_callers_keys_and_answer_404_for_another() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let suya = Uuid::now_v7();
        let mut claves = MockClavesPersonales::new();
        claves
            .expect_revocar()
            .withf(move |usuario, _| *usuario == id_ana)
            .returning(move |_, id| Ok(id == suya));
        let cliente = cliente(claves, &ana);
        let revocar = |id: Uuid| {
            cliente
                .delete(format!("/claves/{id}"))
                .header("Authorization", TOKEN)
                .send()
        };

        // Act
        let hecho = revocar(suya).await;
        let de_otro = revocar(Uuid::now_v7()).await;

        // Assert
        hecho.assert_status(StatusCode::NO_CONTENT);
        de_otro.assert_status(StatusCode::NOT_FOUND);
        de_otro
            .assert_json(json!({ "codigo": NO_ENCONTRADA, "mensaje": NO_ENCONTRADA }))
            .await;
    }

    #[tokio::test]
    async fn should_list_what_was_done_with_the_callers_keys_a_page_at_a_time() {
        // Arrange
        let ana = MadrePrincipal::aleatorio();
        let id_ana = ana.id_usuario;
        let id = Uuid::now_v7();
        let mut usos = MockUsosHerramientas::new();
        usos.expect_listar()
            .withf(move |usuario, pagina| {
                *usuario == id_ana && pagina.limite() == 2 && pagina.desplazamiento() == 4
            })
            .returning(move |_, pagina| {
                let uso = UsoHerramienta {
                    id,
                    nombre_clave: "Portátil".into(),
                    herramienta: "borrar_tarea".into(),
                    argumentos: json!({ "titulo": "Comprar pan" }),
                    empezado_en: "2026-12-30T10:00:00Z".parse().unwrap(),
                    terminado_en: Some("2026-12-30T10:00:01Z".parse().unwrap()),
                    resultado: Some(ResultadoUso::Rechazado),
                };
                Ok(Pagina::new(vec![uso], 5, pagina))
            });

        // Act
        let respuesta = cliente_con_usos(MockClavesPersonales::new(), usos, &ana)
            .get("/claves/usos")
            .query("limite", &2)
            .query("desplazamiento", &4)
            .header("Authorization", TOKEN)
            .send()
            .await;

        // Assert
        respuesta.assert_status_is_ok();
        respuesta
            .assert_json(json!({
                "elementos": [{
                    "id": id,
                    "nombreClave": "Portátil",
                    "herramienta": "borrar_tarea",
                    "argumentos": { "titulo": "Comprar pan" },
                    "empezadoEn": "2026-12-30T10:00:00+00:00",
                    "terminadoEn": "2026-12-30T10:00:01+00:00",
                    "resultado": "rechazado",
                }],
                "total": 5,
                "limite": 2,
                "desplazamiento": 4,
            }))
            .await;
    }

    #[tokio::test]
    async fn should_answer_500_when_the_keys_cannot_be_read() {
        // Arrange
        let mut claves = MockClavesPersonales::new();
        claves
            .expect_listar()
            .returning(|_| Err(ErrorRepositorio::NoDisponible));

        // Act
        let respuesta = cliente(claves, &MadrePrincipal::aleatorio())
            .get("/claves")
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
    async fn should_refuse_the_keys_without_a_session() {
        // Act
        let respuesta = cliente(MockClavesPersonales::new(), &MadrePrincipal::aleatorio())
            .get("/claves")
            .send()
            .await;

        // Assert
        respuesta.assert_status(StatusCode::UNAUTHORIZED);
    }
}
