//! Personal keys and what is done with them, in Postgres (ADR-0044): `claves_personales` and
//! `usos_herramientas`, of [`crate::MIGRACION_HERRAMIENTAS`]. A key's token is made and kept as a
//! session's ([`crate::auth`]): the row has only its SHA-256.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use puerto_nucleo::claves::{
    ClavePersonal, ClavesPersonales, ResultadoUso, UsoHerramienta, UsoNuevo, UsosHerramientas,
};
use puerto_nucleo::{ErrorAuth, ErrorRepositorio, Pagina, PeticionPagina, Principal};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::auth::{COLUMNAS_PRINCIPAL, hash_token, principal_de_fila, token_nuevo};
use crate::mapear_error_sqlx;

const COLUMNAS_CLAVE: &str =
    "k.id, k.nombre AS nombre_clave, k.puede_cambiar, k.creada_en, k.expira_en, k.usada_en";

/// How often a key that is being used says so: a call is not a write.
const CADA_CUANTO_SE_APUNTA: TimeDelta = TimeDelta::minutes(1);

pub struct ClavesPersonalesPostgres {
    pool: PgPool,
}

impl ClavesPersonalesPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// A key that works is not refused because the date could not be written.
    async fn apuntar_uso(&self, clave: &ClavePersonal, ahora: DateTime<Utc>) {
        if clave
            .usada_en
            .is_some_and(|usada_en| ahora - usada_en < CADA_CUANTO_SE_APUNTA)
        {
            return;
        }
        let apuntado = sqlx::query("UPDATE claves_personales SET usada_en = $2 WHERE id = $1")
            .bind(clave.id)
            .bind(ahora)
            .execute(&self.pool)
            .await;
        if let Err(err) = apuntado {
            tracing::warn!(error = %err, clave = %clave.id, "claves_personales: no se pudo apuntar el uso");
        }
    }
}

/// Logs what failed with the driver's cause, and maps it to the one repository error.
fn fallo(operacion: &'static str) -> impl FnOnce(sqlx::Error) -> ErrorRepositorio {
    move |err| {
        tracing::error!(error = %err, "claves: falló {operacion}");
        mapear_error_sqlx(&err)
    }
}

fn clave(fila: &PgRow) -> Result<ClavePersonal, sqlx::Error> {
    Ok(ClavePersonal {
        id: fila.try_get("id")?,
        nombre: fila.try_get("nombre_clave")?,
        puede_cambiar: fila.try_get("puede_cambiar")?,
        creada_en: fila.try_get("creada_en")?,
        expira_en: fila.try_get("expira_en")?,
        usada_en: fila.try_get("usada_en")?,
    })
}

#[async_trait]
impl ClavesPersonales for ClavesPersonalesPostgres {
    async fn crear(
        &self,
        usuario: Uuid,
        nombre: &str,
        puede_cambiar: bool,
        vigencia: Duration,
    ) -> Result<(ClavePersonal, String), ErrorRepositorio> {
        let token = token_nuevo("claves_personales")?;
        let fila = sqlx::query(&format!(
            "INSERT INTO claves_personales AS k (id, id_usuario, nombre, hash_token, puede_cambiar, expira_en) \
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING {COLUMNAS_CLAVE}"
        ))
        .bind(Uuid::now_v7())
        .bind(usuario)
        .bind(nombre)
        .bind(&hash_token(&token)[..])
        .bind(puede_cambiar)
        .bind(Utc::now() + TimeDelta::from_std(vigencia).unwrap_or(TimeDelta::MAX))
        .fetch_one(&self.pool)
        .await
        .map_err(fallo("crear una clave"))?;
        Ok((clave(&fila).map_err(fallo("leer una fila"))?, token))
    }

    async fn listar(&self, usuario: Uuid) -> Result<Vec<ClavePersonal>, ErrorRepositorio> {
        sqlx::query(&format!(
            "SELECT {COLUMNAS_CLAVE} FROM claves_personales k WHERE k.id_usuario = $1 \
             ORDER BY k.creada_en DESC, k.id DESC"
        ))
        .bind(usuario)
        .fetch_all(&self.pool)
        .await
        .map_err(fallo("listar las claves"))?
        .iter()
        .map(clave)
        .collect::<Result<_, _>>()
        .map_err(fallo("leer una fila"))
    }

    async fn revocar(&self, usuario: Uuid, id: Uuid) -> Result<bool, ErrorRepositorio> {
        let borradas =
            sqlx::query("DELETE FROM claves_personales WHERE id = $1 AND id_usuario = $2")
                .bind(id)
                .bind(usuario)
                .execute(&self.pool)
                .await
                .map_err(fallo("revocar una clave"))?;
        Ok(borradas.rows_affected() == 1)
    }

    async fn autenticar(&self, token: &str) -> Result<(Principal, ClavePersonal), ErrorAuth> {
        let no_disponible = |err: sqlx::Error| {
            tracing::error!(error = %err, "claves_personales: falló la búsqueda");
            ErrorAuth::NoDisponible
        };
        let fila = sqlx::query(&format!(
            "SELECT {COLUMNAS_PRINCIPAL}, {COLUMNAS_CLAVE} \
             FROM claves_personales k JOIN usuarios u ON u.id = k.id_usuario \
             LEFT JOIN credenciales c ON c.id_usuario = u.id WHERE k.hash_token = $1"
        ))
        .bind(&hash_token(token)[..])
        .fetch_optional(&self.pool)
        .await
        .map_err(no_disponible)?
        .ok_or(ErrorAuth::Invalido)?;
        let clave = clave(&fila).map_err(no_disponible)?;
        let ahora = Utc::now();
        if clave.expira_en <= ahora {
            return Err(ErrorAuth::Expirado);
        }
        let principal = principal_de_fila(&fila).map_err(no_disponible)?;
        self.apuntar_uso(&clave, ahora).await;
        Ok((principal, clave))
    }
}

pub struct UsosHerramientasPostgres {
    pool: PgPool,
}

impl UsosHerramientasPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Whether a use with this result has ended: a pending one waits, one without it runs.
fn terminado(resultado: Option<ResultadoUso>) -> bool {
    !matches!(resultado, None | Some(ResultadoUso::Pendiente))
}

fn uso(fila: &PgRow) -> Result<UsoHerramienta, sqlx::Error> {
    let resultado = fila
        .try_get::<Option<String>, _>("resultado")?
        .map(|codigo| {
            ResultadoUso::from_codigo(&codigo)
                .ok_or_else(|| sqlx::Error::Decode(format!("resultado: {codigo}").into()))
        })
        .transpose()?;
    Ok(UsoHerramienta {
        id: fila.try_get("id")?,
        nombre_clave: fila.try_get("nombre_clave")?,
        herramienta: fila.try_get("herramienta")?,
        argumentos: fila.try_get("argumentos")?,
        empezado_en: fila.try_get("empezado_en")?,
        terminado_en: fila.try_get("terminado_en")?,
        resultado,
    })
}

#[async_trait]
impl UsosHerramientas for UsosHerramientasPostgres {
    async fn apuntar(
        &self,
        uso: &UsoNuevo,
        resultado: Option<ResultadoUso>,
    ) -> Result<Uuid, ErrorRepositorio> {
        let id = Uuid::now_v7();
        // A project without a worker has no `limpiar_registros`: the arguments still go in time.
        sqlx::query(
            "WITH antiguos AS (DELETE FROM usos_herramientas WHERE empezado_en < now() - interval '30 days') \
             INSERT INTO usos_herramientas \
             (id, id_usuario, id_clave, nombre_clave, herramienta, argumentos, resultado, terminado_en) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $8 THEN now() END)",
        )
        .bind(id)
        .bind(uso.usuario)
        .bind(uso.id_clave)
        .bind(&uso.nombre_clave)
        .bind(&uso.herramienta)
        .bind(&uso.argumentos)
        .bind(resultado.map(ResultadoUso::as_str))
        .bind(terminado(resultado))
        .execute(&self.pool)
        .await
        .map_err(fallo("apuntar un uso"))?;
        Ok(id)
    }

    async fn terminar(&self, id: Uuid, resultado: ResultadoUso) -> Result<(), ErrorRepositorio> {
        sqlx::query(
            "UPDATE usos_herramientas SET resultado = $2, terminado_en = now() WHERE id = $1",
        )
        .bind(id)
        .bind(resultado.as_str())
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(fallo("terminar un uso"))
    }

    async fn responder(
        &self,
        id: Uuid,
        uso: &UsoNuevo,
        aceptada: bool,
        vigencia: Duration,
    ) -> Result<bool, ErrorRepositorio> {
        let resultado = (!aceptada).then_some(ResultadoUso::Rechazado);
        // One statement: two answers at once wait for the row, and the second no longer finds it pending.
        let respondido = sqlx::query(
            "UPDATE usos_herramientas \
             SET resultado = $6, terminado_en = CASE WHEN $7 THEN now() END \
             WHERE id = $1 AND id_clave = $2 AND herramienta = $3 AND argumentos = $4 \
             AND resultado = 'pendiente' AND empezado_en > now() - make_interval(secs => $5)",
        )
        .bind(id)
        .bind(uso.id_clave)
        .bind(&uso.herramienta)
        .bind(&uso.argumentos)
        .bind(vigencia.as_secs_f64())
        .bind(resultado.map(ResultadoUso::as_str))
        .bind(terminado(resultado))
        .execute(&self.pool)
        .await
        .map_err(fallo("responder a un uso"))?;
        Ok(respondido.rows_affected() == 1)
    }

    async fn listar(
        &self,
        usuario: Uuid,
        pagina: PeticionPagina,
    ) -> Result<Pagina<UsoHerramienta>, ErrorRepositorio> {
        let filas = sqlx::query(
            "SELECT id, nombre_clave, herramienta, argumentos, empezado_en, terminado_en, resultado \
             FROM usos_herramientas WHERE id_usuario = $1 \
             ORDER BY empezado_en DESC, id DESC LIMIT $2 OFFSET $3",
        )
        .bind(usuario)
        .bind(i64::from(pagina.limite()))
        .bind(i64::from(pagina.desplazamiento()))
        .fetch_all(&self.pool)
        .await
        .map_err(fallo("listar los usos"))?;
        let total: i64 =
            sqlx::query_scalar("SELECT count(*) FROM usos_herramientas WHERE id_usuario = $1")
                .bind(usuario)
                .fetch_one(&self.pool)
                .await
                .map_err(fallo("contar los usos"))?;
        let elementos = filas
            .iter()
            .map(uso)
            .collect::<Result<_, _>>()
            .map_err(fallo("leer una fila"))?;
        Ok(Pagina::new(
            elementos,
            u64::try_from(total).unwrap_or_default(),
            pagina,
        ))
    }
}
