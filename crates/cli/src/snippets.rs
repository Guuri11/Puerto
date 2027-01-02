use std::{fs, path::Path};

// ── Snippet JSON ──────────────────────────────────────────────────────────────
//
// Zed and VS Code share the TextMate format: what changes is the file, and the `scope` VS Code wants.
//
// Escape notes inside the JSON body strings:
//   \"  → literal double-quote (JSON escape)
//   \\$ → literal dollar sign so snippet engines don't treat SQL $1/$2 as tab stops
//   \t  → tab character (indentation)

pub const SNIPPETS_JSON: &str = r##"{
  "Aplicación — <accion>.rs: contrato": {
    "prefix": "domain-use-case",
    "body": [
      "use async_trait::async_trait;",
      "",
      "use dominio_${1:entidad}::{errores::Error${2:Entidad}, modelo::${2:Entidad}};",
      "",
      "#[derive(Debug, Clone)]",
      "pub struct Params${3:Accion}${2:Entidad} {",
      "\tpub nombre: String,",
      "\t$0",
      "}",
      "",
      "#[async_trait]",
      "pub trait ${3:Accion}${2:Entidad}: Send + Sync {",
      "\tasync fn ejecutar(&self, params: Params${3:Accion}${2:Entidad}) -> Result<${2:Entidad}, Error${2:Entidad}>;",
      "}",
      "",
      "#[cfg(any(test, feature = \"pruebas\"))]",
      "pub mod dobles {",
      "\tuse mockall::mock;",
      "",
      "\tuse super::*;",
      "",
      "\tmock! {",
      "\t\tpub ${3:Accion}${2:Entidad} {}",
      "",
      "\t\t#[async_trait]",
      "\t\timpl ${3:Accion}${2:Entidad} for ${3:Accion}${2:Entidad} {",
      "\t\t\tasync fn ejecutar(&self, params: Params${3:Accion}${2:Entidad}) -> Result<${2:Entidad}, Error${2:Entidad}>;",
      "\t\t}",
      "\t}",
      "}"
    ],
    "description": "El contrato con el que empieza el fichero de un caso de uso en el crate de aplicación: struct Params + el trait del caso de uso + su doble de mockall en pub mod dobles (lo usan los tests de rutas y la exportación de la spec). La impl y sus tests siguen en el mismo fichero (app-use-case)."
  },
  "Aplicación — impl del caso de uso + tests": {
    "prefix": "app-use-case",
    "body": [
      "use std::sync::Arc;",
      "",
      "use async_trait::async_trait;",
      "",
      "use dominio_${1:entidad}::{",
      "\terrores::Error${2:Entidad},",
      "\tmodelo::{${2:Entidad}, Props${2:Entidad}},",
      "\trepositorio::Repositorio${2:Entidad},",
      "};",
      "",
      "pub struct ${4:Accion}${2:Entidad}Impl {",
      "\tpub repositorio: Arc<dyn Repositorio${2:Entidad}>,",
      "}",
      "",
      "#[async_trait]",
      "impl ${4:Accion}${2:Entidad} for ${4:Accion}${2:Entidad}Impl {",
      "\t#[tracing::instrument(name = \"${3:accion}\", skip_all, err(level = \"warn\"))]",
      "\tasync fn ejecutar(&self, params: Params${4:Accion}${2:Entidad}) -> Result<${2:Entidad}, Error${2:Entidad}> {",
      "\t\tlet entidad = ${2:Entidad}::new(Props${2:Entidad} { nombre: params.nombre })?;",
      "\t\tself.repositorio.guardar(&entidad).await?;",
      "\t\tOk(entidad)",
      "\t}",
      "}",
      "",
      "#[cfg(test)]",
      "mod tests {",
      "\tuse super::*;",
      "\tuse dominio_${1:entidad}::repositorio::dobles::MockRepositorio${2:Entidad};",
      "",
      "\t#[tokio::test]",
      "\tasync fn deberia_crear_${1:entidad}_cuando_el_nombre_es_valido() {",
      "\t\t// Preparar",
      "\t\tlet mut repositorio_doble = MockRepositorio${2:Entidad}::new();",
      "\t\trepositorio_doble.expect_guardar().returning(|_| Ok(()));",
      "\t\tlet caso_de_uso = ${4:Accion}${2:Entidad}Impl {",
      "\t\t\trepositorio: Arc::new(repositorio_doble),",
      "\t\t};",
      "",
      "\t\t// Actuar",
      "\t\tlet resultado = caso_de_uso",
      "\t\t\t.ejecutar(Params${4:Accion}${2:Entidad} { nombre: \"example\".into() })",
      "\t\t\t.await;",
      "",
      "\t\t// Comprobar",
      "\t\tassert!(resultado.is_ok());",
      "\t\tassert_eq!(resultado.unwrap().nombre, \"example\");",
      "\t}",
      "}"
    ],
    "description": "Impl de un caso de uso: el repositorio inyectado, el span de tracing que registra su error (sin los parámetros) + un test unitario."
  },
  "Test — camino de error del caso de uso": {
    "prefix": "app-use-case-error-test",
    "body": [
      "#[tokio::test]",
      "async fn deberia_devolver_error_de_repositorio_cuando_no_se_puede_guardar_${1:entidad}() {",
      "\t// Preparar",
      "\tlet mut repositorio_doble = MockRepositorio${2:Entidad}::new();",
      "\trepositorio_doble",
      "\t\t.expect_guardar()",
      "\t\t.returning(|_| Err(puerto_nucleo::ErrorRepositorio::NoDisponible));",
      "\tlet caso_de_uso = ${4:Accion}${2:Entidad}Impl {",
      "\t\trepositorio: Arc::new(repositorio_doble),",
      "\t};",
      "",
      "\t// Actuar",
      "\tlet resultado = caso_de_uso",
      "\t\t.ejecutar(Params${4:Accion}${2:Entidad} { nombre: \"example\".into() })",
      "\t\t.await;",
      "",
      "\t// Comprobar",
      "\tassert_eq!(resultado.unwrap_err().to_string(), \"${1:entidad}.repositorio\");",
      "}"
    ],
    "description": "Test del camino de fallo de un caso de uso: el repositorio doble falla y el código se propaga."
  },
  "Dominio — método de la entidad que emite un evento (eventos)": {
    "prefix": "domain-event",
    "body": [
      "/// ${1:Publica} el ${2:entidad} y emite `${3:Publicado}`.",
      "pub fn ${4:publicar}(&mut self) -> Evento${5:Entidad} {",
      "\tself.actualizado_en = chrono::Utc::now();",
      "\t$0",
      "\tEvento${5:Entidad}::${3:Publicado}(Snapshot${5:Entidad}::from_entidad(self))",
      "}"
    ],
    "description": "Proyectos con eventos: un método de la entidad que cambia su estado y devuelve el evento que provoca (declarado con `puerto generar evento`). El caso de uso lo guarda con uow_factory.guardar(&entidad, evento)."
  },
  "Aplicación — varias escrituras en una unidad de trabajo (eventos)": {
    "prefix": "uow-write",
    "body": [
      "let mut uow = self.uow_factory.begin().await?;",
      "uow.guardar(&entidad).await?;",
      "uow.registrar(${1:evento}).await?;",
      "$0",
      "uow.commit().await?;"
    ],
    "description": "Proyectos con eventos: más de una escritura en una transacción — begin, guardar, registrar, commit. Soltarla sin commit la deshace. Para una sola, uow_factory.guardar(&entidad, evento)."
  },
  "Aplicación — impl del caso de uso sobre la unidad de trabajo (eventos)": {
    "prefix": "app-use-case-uow",
    "body": [
      "use std::sync::Arc;",
      "",
      "use async_trait::async_trait;",
      "",
      "use dominio_${1:entidad}::{",
      "\terrores::Error${2:Entidad},",
      "\tmodelo::${2:Entidad},",
      "\trepositorio::Repositorio${2:Entidad},",
      "\tunit_of_work::UnitOfWorkFactory${2:Entidad},",
      "};",
      "",
      "pub struct ${4:Accion}${2:Entidad}Impl {",
      "\tpub repositorio: Arc<dyn Repositorio${2:Entidad}>,",
      "\tpub uow_factory: Arc<dyn UnitOfWorkFactory${2:Entidad}>,",
      "}",
      "",
      "#[async_trait]",
      "impl ${4:Accion}${2:Entidad} for ${4:Accion}${2:Entidad}Impl {",
      "\t#[tracing::instrument(name = \"${3:accion}\", skip_all, fields(id = %params.id), err(level = \"warn\"))]",
      "\tasync fn ejecutar(&self, params: Params${4:Accion}${2:Entidad}) -> Result<${2:Entidad}, Error${2:Entidad}> {",
      "\t\tlet mut entidad = self.repositorio.buscar_por_id(params.id).await?.ok_or(Error${2:Entidad}::NoEncontrado)?;",
      "\t\tlet evento = entidad.${5:publicar}();",
      "\t\tself.uow_factory.guardar(&entidad, evento).await?;",
      "\t\tOk(entidad)",
      "\t}",
      "}",
      "",
      "#[cfg(test)]",
      "mod tests {",
      "\tuse super::*;",
      "\tuse dominio_${1:entidad}::{",
      "\t\tmodelo::Id${2:Entidad}, repositorio::dobles::MockRepositorio${2:Entidad},",
      "\t\tunit_of_work::dobles::UnitOfWorkFactoryGrabadora,",
      "\t};",
      "\tuse dominio_${1:entidad}::pruebas::madres::Madre${2:Entidad};",
      "\tuse puerto_nucleo::EventoDominio;",
      "",
      "\t#[tokio::test]",
      "\tasync fn deberia_registrar_${6:evento}_cuando_${1:entidad}_existe() {",
      "\t\t// Preparar",
      "\t\tlet entidad = Madre${2:Entidad}::aleatorio();",
      "\t\tlet id = entidad.id;",
      "\t\tlet mut repositorio_doble = MockRepositorio${2:Entidad}::new();",
      "\t\trepositorio_doble.expect_buscar_por_id().returning(move |_| Ok(Some(entidad.clone())));",
      "\t\tlet uow_factory = UnitOfWorkFactoryGrabadora::new();",
      "\t\tlet caso_de_uso = ${4:Accion}${2:Entidad}Impl {",
      "\t\t\trepositorio: Arc::new(repositorio_doble),",
      "\t\t\tuow_factory: Arc::new(uow_factory.clone()),",
      "\t\t};",
      "",
      "\t\t// Actuar",
      "\t\tlet resultado = caso_de_uso.ejecutar(Params${4:Accion}${2:Entidad} { id }).await;",
      "",
      "\t\t// Comprobar",
      "\t\tassert!(resultado.is_ok());",
      "\t\tlet grabado = uow_factory.grabado();",
      "\t\tassert!(grabado.confirmado);",
      "\t\tassert_eq!(grabado.eventos.len(), 1);",
      "\t\tassert_eq!(grabado.eventos[0].tipo_evento(), \"${6:evento}\");",
      "\t}",
      "",
      "\t#[tokio::test]",
      "\tasync fn deberia_devolver_no_encontrado_sin_registrar_nada_cuando_${1:entidad}_no_existe() {",
      "\t\t// Preparar",
      "\t\tlet mut repositorio_doble = MockRepositorio${2:Entidad}::new();",
      "\t\trepositorio_doble.expect_buscar_por_id().returning(|_| Ok(None));",
      "\t\tlet uow_factory = UnitOfWorkFactoryGrabadora::new();",
      "\t\tlet caso_de_uso = ${4:Accion}${2:Entidad}Impl {",
      "\t\t\trepositorio: Arc::new(repositorio_doble),",
      "\t\t\tuow_factory: Arc::new(uow_factory.clone()),",
      "\t\t};",
      "",
      "\t\t// Actuar",
      "\t\tlet resultado = caso_de_uso",
      "\t\t\t.ejecutar(Params${4:Accion}${2:Entidad} { id: Id${2:Entidad}::generar() })",
      "\t\t\t.await;",
      "",
      "\t\t// Comprobar",
      "\t\tassert_eq!(resultado.unwrap_err().to_string(), \"${1:entidad}.no_encontrado\");",
      "\t\tassert!(uow_factory.grabado().eventos.is_empty());",
      "\t}",
      "}"
    ],
    "description": "Proyectos con eventos: un caso de uso sobre una entidad que ya existe — lee por el repositorio, escribe por la unidad de trabajo y registra el evento; tests con UnitOfWorkFactoryGrabadora."
  },
  "Presentación — dto.rs: DTO de petición": {
    "prefix": "poem-request-dto",
    "body": [
      "#[derive(Debug, Object)]",
      "#[oai(rename_all = \"camelCase\")]",
      "pub struct Peticion${1:Accion}${2:Entidad} {",
      "\tpub nombre: String,",
      "\t$0",
      "}"
    ],
    "description": "Struct del DTO de petición de OpenAPI (JSON en camelCase)."
  },
  "Presentación — respuestas.rs: enum ApiResponse": {
    "prefix": "poem-response-enum",
    "body": [
      "use poem::http::StatusCode;",
      "use poem_openapi::{ApiResponse, payload::Json};",
      "use puerto_web::RespuestaError;",
      "",
      "use crate::dto::Dto${2:Entidad};",
      "",
      "#[derive(ApiResponse)]",
      "pub enum Respuesta${3:Accion}${2:Entidad} {",
      "\t#[oai(status = ${4:201})]",
      "\t${5:Creado}(Json<Dto${2:Entidad}>),",
      "\t#[oai(status = 422)]",
      "\tNoProcesable(Json<RespuestaError>),",
      "\t#[oai(status = 404)]",
      "\tNoEncontrado(Json<RespuestaError>),",
      "\t#[oai(status = 409)]",
      "\tConflicto(Json<RespuestaError>),",
      "\t#[oai(status = 500)]",
      "\tErrorInterno(Json<RespuestaError>),",
      "}",
      "",
      "impl Respuesta${3:Accion}${2:Entidad} {",
      "\tpub fn from_status(status: StatusCode, error: Json<RespuestaError>) -> Self {",
      "\t\tmatch status {",
      "\t\t\tStatusCode::UNPROCESSABLE_ENTITY => Self::NoProcesable(error),",
      "\t\t\tStatusCode::NOT_FOUND => Self::NoEncontrado(error),",
      "\t\t\tStatusCode::CONFLICT => Self::Conflicto(error),",
      "\t\t\t_ => Self::ErrorInterno(error),",
      "\t\t}",
      "\t}",
      "}"
    ],
    "description": "Un enum ApiResponse propio, para una ruta con estados que no tiene ninguno de puerto_web::respuestas; from_status() la hace valer con #[requiere_rol]."
  },
  "Test — un brazo del mapeo de errores": {
    "prefix": "poem-error-mapper-test",
    "body": [
      "#[test]",
      "fn deberia_mapear_${1:no_encontrado}_a_${2:404}_con_su_codigo() {",
      "\t// Actuar",
      "\tlet (status, Json(cuerpo)) = a_respuesta_error(Error${3:Entidad}::${4:NoEncontrado});",
      "",
      "\t// Comprobar",
      "\tassert_eq!(status, StatusCode::${5:NOT_FOUND});",
      "\tassert_eq!(cuerpo.codigo, \"${6:entidad}.${1:no_encontrado}\");",
      "}"
    ],
    "description": "Un test por brazo del mapeo de errores: el estado y el código legible por máquina (ADR-0007)."
  },
  "Presentación — un handler de endpoint": {
    "prefix": "poem-endpoint",
    "body": [
      "/// ${1:descripcion}",
      "#[oai(path = \"/${2:entidad}s\", method = \"${3:post}\", tag = \"ApiTags::${6:Entidad}\")]",
      "async fn ${4:accion}(&self, cuerpo: Json<Peticion${5:Accion}${6:Entidad}>) -> Result<Creado<Dto${6:Entidad}>, ErrorCrear> {",
      "\tlet entidad = self",
      "\t\t.${4:accion}",
      "\t\t.ejecutar(Params${5:Accion}${6:Entidad} { nombre: cuerpo.nombre.clone() })",
      "\t\t.await",
      "\t\t.map_err(a_respuesta_error)?;",
      "\tOk(Creado::Creado(Json(Dto${6:Entidad}::from_dominio(&entidad))))",
      "}"
    ],
    "description": "Handler de endpoint #[oai]: ejecutar → 201 o el error mapeado (puerto_web::respuestas)."
  },
  "Presentación — endpoint GET por id": {
    "prefix": "poem-endpoint-get",
    "body": [
      "/// ${1:Entidad} por id",
      "#[oai(path = \"/${2:entidad}s/:id\", method = \"get\", tag = \"ApiTags::${1:Entidad}\")]",
      "async fn obtener(&self, id: Path<Uuid>) -> Result<Json<Dto${1:Entidad}>, ErrorObtener> {",
      "\tlet entidad = self",
      "\t\t.obtener_${2:entidad}",
      "\t\t.ejecutar(ParamsObtener${1:Entidad} { id: Id${1:Entidad}::from_uuid(id.0) })",
      "\t\t.await",
      "\t\t.map_err(a_respuesta_error)?;",
      "\tOk(Json(Dto${1:Entidad}::from_dominio(&entidad)))",
      "}"
    ],
    "description": "Endpoint GET /entidades/:id: Path<Uuid> → IdEntidad → 200 o el error mapeado."
  },
  "Presentación — endpoint de acción sobre una entidad": {
    "prefix": "poem-endpoint-action",
    "body": [
      "/// ${1:Accion}: ${2:Entidad}",
      "#[oai(path = \"/${3:entidades}/:id/${4:verbo}\", method = \"post\", tag = \"ApiTags::${2:Entidad}\")]",
      "async fn ${5:accion}(&self, id: Path<Uuid>) -> Result<Json<Dto${2:Entidad}>, ErrorActualizar> {",
      "\tlet entidad = self",
      "\t\t.${5:accion}",
      "\t\t.ejecutar(Params${1:Accion}${2:Entidad} { id: Id${2:Entidad}::from_uuid(id.0) })",
      "\t\t.await",
      "\t\t.map_err(a_respuesta_error)?;",
      "\tOk(Json(Dto${2:Entidad}::from_dominio(&entidad)))",
      "}"
    ],
    "description": "POST /entidades/:id/<verbo> para un caso de uso propio: Path<Uuid> → IdEntidad → caso de uso → 200 o el error mapeado."
  },
  "Test — test de ruta": {
    "prefix": "poem-route-test",
    "body": [
      "#[tokio::test]",
      "async fn deberia_responder_${1:200}_cuando_${2:entidad}_${3:se_publica}() {",
      "\t// Preparar",
      "\tlet mut dobles = Dobles::default();",
      "\tdobles",
      "\t\t.${4:accion}",
      "\t\t.expect_ejecutar()",
      "\t\t.returning(|_| Ok(Madre${5:Entidad}::aleatorio()));",
      "",
      "\t// Actuar",
      "\tlet respuesta = dobles",
      "\t\t.cliente()",
      "\t\t.post(format!(\"/${6:entidades}/{}/${7:verbo}\", Uuid::new_v4()))",
      "\t\t.send()",
      "\t\t.await;",
      "",
      "\t// Comprobar",
      "\trespuesta.assert_status(StatusCode::${8:OK});",
      "}"
    ],
    "description": "Test de ruta entre los tests de rutas.rs: TestClient sobre el OpenApiService real, un caso de uso doble (`dobles.<accion>`) y una comprobación del estado (ADR-0012)."
  },
  "Worker — brazo de un consumidor": {
    "prefix": "consumer-arm",
    "body": [
      "${1:ENTIDAD}_${2:VERBO} => match evento.decodificar::<Snapshot${3:Entidad}>() {",
      "\tOk(${4:entidad}) => {",
      "\t\ttracing::info!(",
      "\t\t\tid_evento = %evento.id,",
      "\t\t\tid_${4:entidad} = %${4:entidad}.id,",
      "\t\t\t\"${5:consumidor}: ${6:evento}\"",
      "\t\t);",
      "\t\t$0",
      "\t\tResultadoManejo::Ack",
      "\t}",
      "\tErr(err) => ResultadoManejo::descartar(MOTIVO_PAYLOAD_INVALIDO, err.detalle),",
      "},"
    ],
    "description": "Un brazo del `match evento.tipo_evento` de un consumidor: decodifica el snapshot, actúa de forma idempotente (con evento.id como clave) y descarta un payload que no se decodifica."
  },
  "Worker — notificar a un usuario": {
    "prefix": "worker-notify",
    "body": [
      "// use puerto_nucleo::notificaciones::{NotificacionNueva, Notificaciones};",
      "// El campo `notificaciones: Arc<dyn Notificaciones>`, que `construir` llena con",
      "// Arc::new(puerto_sqlx::notificaciones::NotificacionesPostgres::new(pool.clone())).",
      "procesar_una_vez(&*self.procesados, \"${1:consumidor}\", evento.id, async {",
      "\tlet nueva = NotificacionNueva::new(${2:entidad}.${3:usuario_id}, \"${4:tipo}\", \"${5:Mensaje}\")",
      "\t\t.con_enlace(format!(\"/${6:entidades}/{}\", ${2:entidad}.id));",
      "\tmatch self.notificaciones.notificar(nueva).await {",
      "\t\tOk(_) => ResultadoManejo::Ack,",
      "\t\tErr(error) => {",
      "\t\t\ttracing::warn!(id_evento = %evento.id, %error, \"${1:consumidor}: la bandeja no está disponible\");",
      "\t\t\tResultadoManejo::Reintentar",
      "\t\t}",
      "\t}",
      "})",
      ".await$0"
    ],
    "description": "Una notificación en la bandeja de un usuario desde un consumidor, una vez por evento (procesar_una_vez); también le llega en vivo. `puerto generar notificacion` escribe el consumidor entero."
  },
  "Worker — avisar en vivo a un usuario": {
    "prefix": "worker-live-notice",
    "body": [
      "// use puerto_nucleo::en_vivo::{AvisoEnVivo, AvisosEnVivo};",
      "// El campo `avisos: Arc<dyn AvisosEnVivo>`, que `construir` llena con",
      "// Arc::new(puerto_sqlx::en_vivo::AvisosEnVivoPostgres::new(pool.clone())).",
      "if let Err(error) = self",
      "\t.avisos",
      "\t.avisar(AvisoEnVivo::para(${1:id_usuario}, \"${2:tipo}\", \"${3:Mensaje}\"))",
      "\t.await",
      "{",
      "\ttracing::warn!(%error, \"no se pudo avisar en vivo\");",
      "}$0"
    ],
    "description": "Un aviso para una persona mientras usa la app (la web lo enseña unos segundos); si no la tiene abierta, se pierde. Lo que tiene que quedarse es una notificación (worker-notify)."
  },
  "Worker — tarea programada": {
    "prefix": "scheduled-task",
    "body": [
      "// use puerto_nucleo::programadas::TareaProgramada;",
      "#[async_trait]",
      "impl TareaProgramada for ${1:Tarea} {",
      "\t/// `programada_para` es la hora del disparo, no la de ahora.",
      "\tasync fn ejecutar(",
      "\t\t&self,",
      "\t\tprogramada_para: DateTime<Utc>,",
      "\t) -> Result<(), Box<dyn Error + Send + Sync>> {",
      "\t\ttracing::info!(%programada_para, \"${2:tarea}\");",
      "\t\t$0",
      "\t\tOk(())",
      "\t}",
      "}"
    ],
    "description": "El cuerpo de una tarea programada del worker: una réplica ejecuta cada disparo; uno que falla no se reintenta. `puerto generar tarea-programada` escribe el fichero, su test y su línea en el registro."
  },
  "Test — bloque cfg(test)": {
    "prefix": "cfg-test",
    "body": [
      "#[cfg(test)]",
      "mod tests {",
      "\tuse super::*;",
      "",
      "\t$0",
      "}"
    ],
    "description": "Módulo de tests con los imports habituales."
  },
  "Test — test asíncrono de tokio (AAA)": {
    "prefix": "should-do-test",
    "body": [
      "#[tokio::test]",
      "async fn deberia_${1:resultado}_cuando_${2:escenario}() {",
      "\t// Preparar",
      "\t$0",
      "",
      "\t// Actuar",
      "",
      "\t// Comprobar",
      "}"
    ],
    "description": "Test asíncrono de tokio con el patrón AAA y un nombre que describe el negocio."
  },
  "Test — test de integración con SQLx": {
    "prefix": "sqlx-test",
    "body": [
      "#[sqlx::test(migrator = \"migrador::MIGRADOR\")]",
      "async fn deberia_${1:resultado}_cuando_${2:escenario}(pool: PgPool) {",
      "\t// Preparar",
      "\tlet repositorio = Repositorio${3:Entidad}Postgres::new(pool.clone());",
      "\t$0",
      "",
      "\t// Actuar",
      "",
      "\t// Comprobar",
      "}"
    ],
    "description": "Test de integración #[sqlx::test] contra un pool de Postgres real, migrado por el MIGRADOR compartido."
  },
  "Dominio — valores.rs: objeto valor String": {
    "prefix": "vo-string",
    "body": [
      "#[derive(Debug, Clone, PartialEq)]",
      "pub struct ${1:Nombre} {",
      "\tvalor: String,",
      "}",
      "",
      "impl ${1:Nombre} {",
      "\tpub fn new(valor: String) -> Result<Self, Error${2:Entidad}> {",
      "\t\tlet recortado = valor.trim().to_string();",
      "\t\tif recortado.is_empty() {",
      "\t\t\treturn Err(Error${2:Entidad}::${1:Nombre}Invalido);",
      "\t\t}",
      "\t\tOk(Self { valor: recortado })",
      "\t}",
      "",
      "\tpub fn valor(&self) -> &str {",
      "\t\t&self.valor",
      "\t}",
      "}",
      "$0"
    ],
    "description": "Objeto valor String: campo privado, recorta y rechaza el vacío, valor() → &str."
  },
  "Dominio — valores.rs: objeto valor numérico": {
    "prefix": "vo-numeric",
    "body": [
      "#[derive(Debug, Clone, Copy, PartialEq)]",
      "pub struct ${1:Nombre}(${2:i64});",
      "",
      "impl ${1:Nombre} {",
      "\tpub fn new(valor: ${2:i64}) -> Result<Self, Error${3:Entidad}> {",
      "\t\tOk(Self(valor))",
      "\t}",
      "",
      "\tpub fn valor(&self) -> ${2:i64} {",
      "\t\tself.0",
      "\t}",
      "}",
      "$0"
    ],
    "description": "Objeto valor numérico (i64 / f64): struct tupla, new() que lo acepta tal cual, valor() por copia."
  },
  "Dominio — valores.rs: objeto valor enum": {
    "prefix": "vo-enum",
    "body": [
      "#[derive(Debug, Clone, PartialEq)]",
      "pub enum ${1:Nombre} {",
      "\t${2:Variante1},",
      "\t${3:Variante2},",
      "\t$0",
      "}",
      "",
      "impl std::str::FromStr for ${1:Nombre} {",
      "\ttype Err = Error${4:Entidad};",
      "",
      "\tfn from_str(s: &str) -> Result<Self, Self::Err> {",
      "\t\tmatch s {",
      "\t\t\t\"${2:Variante1}\" => Ok(Self::${2:Variante1}),",
      "\t\t\t\"${3:Variante2}\" => Ok(Self::${3:Variante2}),",
      "\t\t\t_ => Err(Error${4:Entidad}::${1:Nombre}Invalido),",
      "\t\t}",
      "\t}",
      "}",
      "",
      "impl ${1:Nombre} {",
      "\tpub fn as_str(&self) -> &str {",
      "\t\tmatch self {",
      "\t\t\tSelf::${2:Variante1} => \"${2:Variante1}\",",
      "\t\t\tSelf::${3:Variante2} => \"${3:Variante2}\",",
      "\t\t}",
      "\t}",
      "}"
    ],
    "description": "Objeto valor enum: FromStr (`s.parse::<Nombre>()`) para construirlo, as_str() para extraerlo."
  },
  "Aplicación — construir un Option<objeto valor>": {
    "prefix": "vo-option-construct",
    "body": [
      "let ${1:campo} = params.${1:campo}.map(${2:ObjetoValor}::new).transpose()?;"
    ],
    "description": "Construir Option<objeto valor> desde Option<primitivo>: map + transpose."
  },
  "Aplicación — construir un Vec<objeto valor>": {
    "prefix": "vo-vec-construct",
    "body": [
      "let ${1:campo} = params.${1:campo}.into_iter().map(${2:ObjetoValor}::new).collect::<Result<Vec<_>, _>>()?;"
    ],
    "description": "Construir Vec<objeto valor> desde Vec<primitivo>: map + collect a Result."
  }
}"##;

pub const SQL_SNIPPETS_JSON: &str = r##"{
  "Puerto — Crear tabla": {
    "prefix": "migration-create-table",
    "scope": "sql",
    "body": [
      "CREATE TABLE ${1:entidades} (",
      "    id UUID PRIMARY KEY,",
      "    nombre TEXT NOT NULL,",
      "    creado_en TIMESTAMPTZ NOT NULL DEFAULT NOW(),",
      "    actualizado_en TIMESTAMPTZ NOT NULL DEFAULT NOW(),",
      "    borrado BOOLEAN NOT NULL DEFAULT FALSE,",
      "    borrado_en TIMESTAMPTZ",
      ");",
      "$0"
    ],
    "description": "CREATE TABLE con las columnas estándar de Puerto (id, nombre, fechas, borrado lógico)."
  },
  "Puerto — Añadir columna": {
    "prefix": "migration-add-column",
    "scope": "sql",
    "body": [
      "ALTER TABLE ${1:entidades} ADD COLUMN ${2:nombre_columna} ${3:TEXT} NOT NULL${4: DEFAULT ''};",
      "$0"
    ],
    "description": "ALTER TABLE ADD COLUMN."
  },
  "Puerto — Índice único (parcial)": {
    "prefix": "migration-unique-index",
    "scope": "sql",
    "body": [
      "-- Parcial: una fila borrada no debe seguir ocupando su valor (ADR-0003).",
      "CREATE UNIQUE INDEX ${1:entidades}_${2:columna}_key ON ${1:entidades} (${2:columna}) WHERE borrado = false;",
      "$0"
    ],
    "description": "Índice único parcial con nombre, que ignora las filas borradas."
  },
  "Puerto — Insertar": {
    "prefix": "sql-insert",
    "scope": "sql",
    "body": [
      "INSERT INTO ${1:entidades} (id, nombre, creado_en, actualizado_en, borrado, borrado_en)",
      "VALUES (\\$1, \\$2, \\$3, \\$4, \\$5, \\$6)",
      "ON CONFLICT (id) DO UPDATE",
      "    SET nombre = \\$2, actualizado_en = \\$4;",
      "$0"
    ],
    "description": "INSERT con las columnas estándar de Puerto + upsert."
  },
  "Puerto — Seleccionar filas vivas": {
    "prefix": "sql-select-active",
    "scope": "sql",
    "body": [
      "SELECT id, creado_en, actualizado_en, borrado, borrado_en, ${2:nombre}",
      "FROM ${1:entidades}",
      "WHERE borrado = false",
      "ORDER BY creado_en DESC;",
      "$0"
    ],
    "description": "Selecciona las filas vivas (no borradas)."
  },
  "Puerto — Actualizar": {
    "prefix": "sql-update",
    "scope": "sql",
    "body": [
      "UPDATE ${1:entidades}",
      "SET ${2:nombre} = \\$2, actualizado_en = NOW()",
      "WHERE id = \\$1 AND borrado = false;",
      "$0"
    ],
    "description": "UPDATE con la guarda de borrado lógico de Puerto."
  },
  "Puerto — Borrado lógico": {
    "prefix": "sql-soft-delete",
    "scope": "sql",
    "body": [
      "UPDATE ${1:entidades}",
      "SET borrado = true, borrado_en = NOW(), actualizado_en = NOW()",
      "WHERE id = \\$1 AND borrado = false;",
      "$0"
    ],
    "description": "Borrado lógico por id: pone borrado = true y borrado_en."
  }
}"##;

// ── Frontend snippets (web projects) ─────────────────────────────────────────
//
// Zed reads them per language (`tsx.json`); VS Code from one file, each entry scoped to it. The
// screens call the API from their containers (ADR-0025): there is no `.ts` layer to snippet. They
// name what the generated frontend names, in Spanish (Fase 22).

pub const WEB_TSX_SNIPPETS_JSON: &str = r##"{
  "Web — contenedor + vista": {
    "prefix": "web-container",
    "body": [
      "import type { Esquemas } from \"../../../api/cliente\";",
      "import { desenvolver } from \"../../../api/http\";",
      "import { AlertaError } from \"../../../compartido/ui/alerta-error\";",
      "import { useCarga } from \"../../../compartido/use-carga\";",
      "import { useDependencias } from \"../../../dependencias\";",
      "",
      "export function Contenedor${3:Resumen}${1:Entidad}({ id }: { id: string }) {",
      "\tconst { api } = useDependencias();",
      "\tconst ${4:entidad} = useCarga(",
      "\t\t() => desenvolver(api.GET(\"/${5:entidades}/{id}\", { params: { path: { id } } })),",
      "\t\t[api, id],",
      "\t);",
      "",
      "\treturn (",
      "\t\t<section className=\"space-y-4\">",
      "\t\t\t{${4:entidad}.estado === \"cargando\" && <span className=\"loading loading-spinner\" />}",
      "\t\t\t{${4:entidad}.estado === \"error\" && <AlertaError error={${4:entidad}.error} />}",
      "\t\t\t{${4:entidad}.estado === \"listo\" && <Vista${3:Resumen}${1:Entidad} ${4:entidad}={${4:entidad}.datos} />}",
      "\t\t</section>",
      "\t);",
      "}",
      "",
      "/** Solo props. Pásala a `vistas/` cuando crezca: los contenedores cargan, las vistas pintan. */",
      "function Vista${3:Resumen}${1:Entidad}({ ${4:entidad} }: { ${4:entidad}: Esquemas[\"Dto${1:Entidad}\"] }) {",
      "\treturn <p>{${4:entidad}.id}</p>;$0",
      "}"
    ],
    "description": "Un contenedor (contextos/<entidad>/contenedores/): llama a la API con useDependencias() + useCarga + desenvolver, y pinta cargando / error / su vista."
  },
  "Web — test de contenedor": {
    "prefix": "web-container-test",
    "body": [
      "import { describe, expect, test } from \"bun:test\";",
      "import { screen } from \"@testing-library/react\";",
      "import { apiFalsa } from \"../../../pruebas/api-falsa\";",
      "import { coleccion${1:Entidad}, Madre${1:Entidad} } from \"../../../pruebas/${2:nombre-entidad}\";",
      "import { renderizarPantalla } from \"../../../pruebas/renderizar\";",
      "import { Contenedor${3:Resumen}${1:Entidad} } from \"./${6:resumen}-${2:nombre-entidad}\";",
      "",
      "describe(\"Contenedor${3:Resumen}${1:Entidad}\", () => {",
      "\ttest(\"debería mostrar ${7:qué} cuando existe\", async () => {",
      "\t\t// Preparar",
      "\t\tconst sembrado = Madre${1:Entidad}.aleatorio();",
      "\t\tconst api = apiFalsa([coleccion${1:Entidad}([sembrado])]);",
      "\t\tconst pantalla = <Contenedor${3:Resumen}${1:Entidad} id={sembrado.id} />;",
      "",
      "\t\t// Actuar",
      "\t\trenderizarPantalla(pantalla, { api });",
      "",
      "\t\t// Comprobar",
      "\t\texpect(await screen.findByText(sembrado.id)).toBeTruthy();",
      "\t});",
      "});"
    ],
    "description": "Un test de contenedor: lo pinta contra la API falsa (pruebas/api-falsa.ts) y comprueba lo que ve el usuario."
  },
  "Web — campo de formulario": {
    "prefix": "web-form-field",
    "body": [
      "<label className=\"fieldset\">",
      "\t<span className=\"fieldset-legend\">${1:Etiqueta}</span>",
      "\t<input",
      "\t\tclassName=\"input w-full\"",
      "\t\ttype=\"${2:text}\"",
      "\t\trequired",
      "\t\taria-invalid={problema?.campo === \"${3:campo}\"}",
      "\t\tvalue={valores.${3:campo}}",
      "\t\tonChange={(event) => alCambiar({ ...valores, ${3:campo}: event.target.value })}",
      "\t/>",
      "</label>",
      "<ErrorCampo problema={problema} campo=\"${3:campo}\" />"
    ],
    "description": "Un input de daisyUI unido a los valores de la vista de formulario (vistas/formulario-<entidad>.tsx), con el mensaje de la API debajo; añade el campo a ValoresFormulario<Entidad> y a sus dos conversiones."
  },
  "Web — pantalla en vivo": {
    "prefix": "web-live",
    "body": [
      "import { useEnVivo } from \"../../../compartido/en-vivo\";",
      "",
      "useEnVivo(\"${1:entidad}\", ${2:carga}.refrescar${3:, id});$0"
    ],
    "description": "Un contenedor que se recarga solo cuando otro cambia lo que enseña (proyectos con eventos): con cada aviso de su agregado, refrescar() vuelve a pedirlo sin pasar por «cargando»."
  },
  "Web — ruta": {
    "prefix": "web-route",
    "body": [
      "<Route key=\"${1:/entidades/:id/resumen}\" path=\"${1:/entidades/:id/resumen}\">",
      "\t{(params) => <Contenedor${3:Resumen}${2:Entidad} id={params.id} />}",
      "</Route>,"
    ],
    "description": "Una ruta en rutasPropias (src/rutas.tsx, tuyo; generado/rutas.tsx se reescribe)."
  }
}"##;

// ── Writers ───────────────────────────────────────────────────────────────────

fn write_file(path: &Path, content: &str) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}

/// The editors there are snippets for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Ide {
    Zed,
    Vscode,
}

/// `puerto generar snippets --ide <ide>`
pub fn run(base: &Path, ide: Ide) -> Result<(), Box<dyn std::error::Error>> {
    let web = base.join("web").is_dir();
    match ide {
        Ide::Zed => {
            let dir = base.join(".zed/snippets");
            write_file(&dir.join("rust.json"), SNIPPETS_JSON)?;
            write_file(&dir.join("sql.json"), SQL_SNIPPETS_JSON)?;
            if web {
                write_file(&dir.join("tsx.json"), WEB_TSX_SNIPPETS_JSON)?;
            }
            // It does not read a project's (`SnippetProvider::new` with no directories, 1.30).
            println!(
                "✓ .zed/snippets/\n  Zed solo lee los de ~/.config/zed/snippets/: cópialos ahí. Si ya \
                 tienes un rust.json, añade estos al tuyo en vez de pisarlo."
            );
        }
        Ide::Vscode => {
            let dir = base.join(".vscode");
            write_file(
                &dir.join("puerto.code-snippets"),
                &scoped(SNIPPETS_JSON, "rust")?,
            )?;
            write_file(
                &dir.join("puerto.sql.code-snippets"),
                &scoped(SQL_SNIPPETS_JSON, "sql")?,
            )?;
            if web {
                write_file(
                    &dir.join("puerto.ts.code-snippets"),
                    &scoped(WEB_TSX_SNIPPETS_JSON, "typescriptreact")?,
                )?;
            }
            println!(
                "✓ .vscode/puerto*.code-snippets  (VS Code los carga solo)\n  En nvim con LuaSnip, uno \
                 por fichero: require(\"luasnip.loaders.from_vscode\").load_standalone({{ path = \
                 \".vscode/puerto.code-snippets\" }})"
            );
        }
    }
    Ok(())
}

/// `snippets`, each only for `language`: in a `.code-snippets`, one without `scope` is for all.
fn scoped(snippets: &str, language: &str) -> Result<String, serde_json::Error> {
    let mut all: serde_json::Map<String, serde_json::Value> = serde_json::from_str(snippets)?;
    for snippet in all.values_mut() {
        snippet["scope"] = language.into();
    }
    Ok(serde_json::to_string_pretty(&all)? + "\n")
}
