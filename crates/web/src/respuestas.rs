//! The responses of a generated CRUD route (ADR-0039): `Result<éxito, error>`, with the error
//! statuses of each operation in one type, so the OpenAPI document says which ones it answers.
//!
//! ```ignore
//! async fn crear(&self, cuerpo: Json<…>) -> Result<Creado<DtoProducto>, ErrorCrear> {
//!     let producto = self.crear_producto.ejecutar(…).await.map_err(a_respuesta_error)?;
//!     Ok(Creado::Creado(Json(DtoProducto::from_dominio(&producto))))
//! }
//! ```
//!
//! A `200` is poem-openapi's own `Json<T>`. A route with other statuses declares its own
//! `#[derive(ApiResponse)]` enum, with `from_status` if it takes `#[requiere_rol]`.

use poem::http::StatusCode;
use poem_openapi::{
    ApiResponse,
    payload::Json,
    types::{ParseFromJSON, ToJSON},
};

use crate::RespuestaError;

#[derive(ApiResponse, Debug)]
pub enum Creado<T: ParseFromJSON + ToJSON + Send + Sync> {
    #[oai(status = 201)]
    Creado(Json<T>),
}

#[derive(ApiResponse, Debug)]
pub enum SinContenido {
    #[oai(status = 204)]
    SinContenido,
}

/// An error response with the statuses it documents, from what `a_respuesta_error` answers. Any
/// other status is a `500`.
macro_rules! error_de_ruta {
    ($(#[$doc:meta])* $nombre:ident { $($(#[$variant_doc:meta])* $variante:ident = $status:tt,)+ }) => {
        $(#[$doc])*
        #[derive(ApiResponse, Debug)]
        pub enum $nombre {
            $($(#[$variant_doc])* #[oai(status = $status)] $variante(Json<RespuestaError>),)+
            /// No se pudo comprobar el token (el proveedor o la base de datos no responden) o un
            /// servicio del que depende la ruta.
            #[oai(status = 503)]
            NoDisponible(Json<RespuestaError>),
            #[oai(status = 500)]
            ErrorInterno(Json<RespuestaError>),
        }

        impl From<(StatusCode, Json<RespuestaError>)> for $nombre {
            fn from((status, error): (StatusCode, Json<RespuestaError>)) -> Self {
                match status.as_u16() {
                    $($status => Self::$variante(error),)+
                    503 => Self::NoDisponible(error),
                    _ => Self::ErrorInterno(error),
                }
            }
        }
    };
}

error_de_ruta! {
    ErrorCrear {
        NoProcesable = 422,
        NoAutorizado = 401,
        Prohibido = 403,
        Conflicto = 409,
    }
}

error_de_ruta! {
    /// Obtener una entidad por su id.
    ErrorObtener {
        NoAutorizado = 401,
        Prohibido = 403,
        NoEncontrado = 404,
    }
}

error_de_ruta! {
    /// Borrar una entidad: un conflicto si otro la cambió desde que se leyó (ADR-0042).
    ErrorBorrar {
        NoAutorizado = 401,
        Prohibido = 403,
        NoEncontrado = 404,
        Conflicto = 409,
    }
}

error_de_ruta! {
    ErrorListar {
        NoAutorizado = 401,
        Prohibido = 403,
    }
}

error_de_ruta! {
    /// Actualizar una entidad, y cualquier otra operación sobre una que ya existe: una transición, un
    /// caso de uso propio.
    ErrorActualizar {
        NoProcesable = 422,
        NoAutorizado = 401,
        Prohibido = 403,
        NoEncontrado = 404,
        Conflicto = 409,
    }
}

#[cfg(test)]
mod tests {
    use poem::IntoResponse;

    use super::*;

    fn error(status: StatusCode) -> (StatusCode, Json<RespuestaError>) {
        (status, Json(RespuestaError::from_codigo("producto.codigo")))
    }

    /// The statuses `E` documents, after checking that it answers each of them as itself and any
    /// other as a 500.
    fn statuses<E>() -> Vec<u16>
    where
        E: ApiResponse + IntoResponse + From<(StatusCode, Json<RespuestaError>)>,
    {
        let mut documented: Vec<u16> = E::meta()
            .responses
            .iter()
            .filter_map(|r| r.status)
            .collect();
        documented.sort_unstable();
        for code in 400..600 {
            let status = StatusCode::from_u16(code).unwrap();
            let expected = if documented.contains(&code) {
                code
            } else {
                500
            };
            let answered = E::from(error(status)).into_response().status();
            assert_eq!(answered.as_u16(), expected);
        }
        documented
    }

    #[test]
    fn should_answer_the_statuses_each_operation_documents_and_500_for_any_other() {
        assert_eq!(statuses::<ErrorCrear>(), [401, 403, 409, 422, 500, 503]);
        assert_eq!(statuses::<ErrorObtener>(), [401, 403, 404, 500, 503]);
        assert_eq!(statuses::<ErrorBorrar>(), [401, 403, 404, 409, 500, 503]);
        assert_eq!(statuses::<ErrorListar>(), [401, 403, 500, 503]);
        assert_eq!(
            statuses::<ErrorActualizar>(),
            [401, 403, 404, 409, 422, 500, 503]
        );
    }
}
