//! The notifications inbox in Postgres (ADR-0037 § 6): the tables of [`crate::MIGRACION_NOTIFICACIONES`].
//! A notification is new when it is later than its person's `bandejas.visto_hasta`.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use puerto_nucleo::en_vivo::{AvisoEnVivo, CANAL_EN_VIVO};
use puerto_nucleo::notificaciones::{Notificacion, NotificacionNueva, Notificaciones};
use puerto_nucleo::{ErrorRepositorio, Pagina, PeticionPagina};
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::mapear_error_sqlx;

/// What a notice of a new notification carries: the web reloads the inbox with
/// `useEnVivo("notificacion", …)` and shows the message.
const NOTIFICACION: &str = "notificacion";

/// Whether a row is newer than what its person saw; without a `bandejas` row, every one is.
const NUEVA: &str = "n.creada_en > COALESCE(b.visto_hasta, '-infinity')";

pub struct NotificacionesPostgres {
    pool: PgPool,
}

impl NotificacionesPostgres {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Logs what failed with the driver's cause, and maps it to the one repository error.
fn fallo(operacion: &'static str) -> impl FnOnce(sqlx::Error) -> ErrorRepositorio {
    move |err| {
        tracing::error!(error = %err, "notificaciones: falló {operacion}");
        mapear_error_sqlx(&err)
    }
}

fn notificacion(fila: &PgRow) -> Result<Notificacion, sqlx::Error> {
    Ok(Notificacion {
        id: fila.try_get("id")?,
        tipo: fila.try_get("tipo")?,
        mensaje: fila.try_get("mensaje")?,
        enlace: fila.try_get("enlace")?,
        creada_en: fila.try_get("creada_en")?,
        nueva: fila.try_get("nueva")?,
    })
}

#[async_trait]
impl Notificaciones for NotificacionesPostgres {
    async fn notificar(&self, nueva: NotificacionNueva) -> Result<Uuid, ErrorRepositorio> {
        let id = Uuid::now_v7();
        let aviso = AvisoEnVivo {
            tipo: NOTIFICACION.into(),
            agregado: Some(NOTIFICACION.into()),
            id: Some(id),
            mensaje: Some(nueva.mensaje.clone()),
            para: Some(nueva.usuario_id),
        };
        // One statement: the notice goes out only if the row is written.
        sqlx::query(
            "WITH nueva AS (INSERT INTO notificaciones (id, usuario_id, tipo, mensaje, enlace) \
             VALUES ($1, $2, $3, $4, $5)) \
             SELECT pg_notify($6, $7::text)",
        )
        .bind(id)
        .bind(nueva.usuario_id)
        .bind(&nueva.tipo)
        .bind(&nueva.mensaje)
        .bind(&nueva.enlace)
        .bind(CANAL_EN_VIVO)
        .bind(Json(&aviso))
        .execute(&self.pool)
        .await
        .map_err(fallo("notificar"))?;
        Ok(id)
    }

    async fn listar(
        &self,
        usuario: Uuid,
        pagina: PeticionPagina,
    ) -> Result<Pagina<Notificacion>, ErrorRepositorio> {
        let filas = sqlx::query(&format!(
            "SELECT n.id, n.tipo, n.mensaje, n.enlace, n.creada_en, {NUEVA} AS nueva \
             FROM notificaciones n LEFT JOIN bandejas b ON b.usuario_id = n.usuario_id \
             WHERE n.usuario_id = $1 ORDER BY n.creada_en DESC, n.id DESC LIMIT $2 OFFSET $3"
        ))
        .bind(usuario)
        .bind(i64::from(pagina.limite()))
        .bind(i64::from(pagina.desplazamiento()))
        .fetch_all(&self.pool)
        .await
        .map_err(fallo("listar"))?;
        let total: i64 =
            sqlx::query_scalar("SELECT count(*) FROM notificaciones WHERE usuario_id = $1")
                .bind(usuario)
                .fetch_one(&self.pool)
                .await
                .map_err(fallo("contar"))?;
        let elementos = filas
            .iter()
            .map(notificacion)
            .collect::<Result<_, _>>()
            .map_err(fallo("leer una fila"))?;
        Ok(Pagina::new(
            elementos,
            u64::try_from(total).unwrap_or_default(),
            pagina,
        ))
    }

    async fn contar_nuevas(&self, usuario: Uuid) -> Result<u64, ErrorRepositorio> {
        let nuevas: i64 = sqlx::query_scalar(&format!(
            "SELECT count(*) FROM notificaciones n \
             LEFT JOIN bandejas b ON b.usuario_id = n.usuario_id \
             WHERE n.usuario_id = $1 AND {NUEVA}"
        ))
        .bind(usuario)
        .fetch_one(&self.pool)
        .await
        .map_err(fallo("contar las nuevas"))?;
        Ok(u64::try_from(nuevas).unwrap_or_default())
    }

    async fn marcar_vistas(
        &self,
        usuario: Uuid,
        hasta: DateTime<Utc>,
    ) -> Result<(), ErrorRepositorio> {
        sqlx::query(
            "INSERT INTO bandejas (usuario_id, visto_hasta) VALUES ($1, $2) \
             ON CONFLICT (usuario_id) \
             DO UPDATE SET visto_hasta = GREATEST(bandejas.visto_hasta, EXCLUDED.visto_hasta)",
        )
        .bind(usuario)
        .bind(hasta)
        .execute(&self.pool)
        .await
        .map_err(fallo("marcar vistas"))?;
        Ok(())
    }

    async fn borrar(&self, usuario: Uuid, id: Uuid) -> Result<bool, ErrorRepositorio> {
        let borradas = sqlx::query("DELETE FROM notificaciones WHERE id = $1 AND usuario_id = $2")
            .bind(id)
            .bind(usuario)
            .execute(&self.pool)
            .await
            .map_err(fallo("borrar"))?;
        Ok(borradas.rows_affected() == 1)
    }

    async fn borrar_todas(&self, usuario: Uuid) -> Result<(), ErrorRepositorio> {
        sqlx::query("DELETE FROM notificaciones WHERE usuario_id = $1")
            .bind(usuario)
            .execute(&self.pool)
            .await
            .map_err(fallo("borrar todas"))?;
        Ok(())
    }
}
