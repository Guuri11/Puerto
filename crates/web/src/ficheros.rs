//! Files over HTTP (ADR-0034): what the routes of a `fichero` field share. The upload is the file
//! itself as the request body (`Content-Type` its type, `?nombre=` its name), read with
//! [`leer_subida`] up to the maximum; the download is a [`Descarga`], whose headers keep an uploaded
//! HTML or SVG from running in the application's origin.

use poem::http::header;
use poem::{Body, IntoResponse, Request, Response};
use poem_openapi::Object;
use poem_openapi::payload::Payload;
use poem_openapi::registry::{MetaSchema, MetaSchemaRef};
use puerto_nucleo::ficheros::Fichero;
use uuid::Uuid;

/// A stored file, as the API shows it: never its bytes, never its key.
#[derive(Object, Debug, Clone, PartialEq, Eq)]
#[oai(rename_all = "camelCase")]
pub struct DtoFichero {
    pub id: Uuid,
    pub nombre: String,
    pub tipo_contenido: String,
    /// In bytes.
    pub tamano: u64,
}

impl DtoFichero {
    pub fn from_dominio(fichero: &Fichero) -> Self {
        Self {
            id: fichero.id,
            nombre: fichero.nombre.clone(),
            tipo_contenido: fichero.tipo_contenido.clone(),
            tamano: fichero.tamano,
        }
    }
}

/// Why an upload's body was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorSubida {
    /// More bytes than the maximum (413): reading stopped there.
    DemasiadoGrande,
    /// The body could not be read: the client went away mid-upload (400).
    Ilegible,
}

/// The whole body of an upload, refusing it as soon as it passes `tamano_maximo` bytes: what is
/// counted is what arrives, with or without a `Content-Length`.
pub async fn leer_subida(cuerpo: Body, tamano_maximo: u64) -> Result<Vec<u8>, ErrorSubida> {
    let limite = usize::try_from(tamano_maximo).unwrap_or(usize::MAX);
    cuerpo
        .into_bytes_limit(limite)
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|error| match error {
            poem::error::ReadBodyError::PayloadTooLarge => ErrorSubida::DemasiadoGrande,
            _ => ErrorSubida::Ilegible,
        })
}

/// The type the client says the upload is: its `Content-Type`, `""` without one (then
/// `Fichero::nuevo` makes it `application/octet-stream`).
pub fn tipo_de(peticion: &Request) -> String {
    peticion
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|valor| valor.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

/// A download: the bytes of a [`Fichero`], inline only when its type is one of
/// `puerto_nucleo::ficheros::TIPOS_EN_LINEA` (and then with that type, never the client's string),
/// as `application/octet-stream` and `attachment` otherwise. Always `nosniff` and `private`.
pub struct Descarga {
    fichero: Fichero,
    contenido: Vec<u8>,
}

impl Descarga {
    pub fn new(fichero: Fichero, contenido: Vec<u8>) -> Self {
        Self { fichero, contenido }
    }
}

impl Payload for Descarga {
    const CONTENT_TYPE: &'static str = "application/octet-stream";

    fn schema_ref() -> MetaSchemaRef {
        MetaSchemaRef::Inline(Box::new(MetaSchema {
            format: Some("binary"),
            ..MetaSchema::new("string")
        }))
    }
}

impl IntoResponse for Descarga {
    fn into_response(self) -> Response {
        let (tipo, disposicion) = match self.fichero.tipo_en_linea() {
            Some(tipo) => (tipo, "inline"),
            None => (Self::CONTENT_TYPE, "attachment"),
        };
        Response::builder()
            .content_type(tipo)
            .header(
                header::CONTENT_DISPOSITION,
                format!(
                    "{disposicion}; filename*=UTF-8''{}",
                    codificar_nombre(&self.fichero.nombre)
                ),
            )
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::CACHE_CONTROL, "private")
            .body(self.contenido)
    }
}

/// A name as RFC 5987 writes it in `filename*`: every byte outside its `attr-char` set,
/// percent-encoded. So no quote, `;` or line break of the name reaches the header.
fn codificar_nombre(nombre: &str) -> String {
    let mut codificado = String::with_capacity(nombre.len());
    for byte in nombre.bytes() {
        if byte.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&byte) {
            codificado.push(char::from(byte));
        } else {
            codificado.push_str(&format!("%{byte:02X}"));
        }
    }
    codificado
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descarga(nombre: &str, tipo: &str) -> Response {
        Descarga::new(Fichero::nuevo(nombre, tipo, 3), vec![1, 2, 3]).into_response()
    }

    fn cabecera(respuesta: &Response, nombre: header::HeaderName) -> String {
        respuesta
            .headers()
            .get(nombre)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn should_serve_a_safe_image_inline_with_its_own_type() {
        // Act
        let respuesta = descarga("foto.png", "image/PNG");

        // Assert
        assert_eq!(cabecera(&respuesta, header::CONTENT_TYPE), "image/png");
        assert_eq!(
            cabecera(&respuesta, header::CONTENT_DISPOSITION),
            "inline; filename*=UTF-8''foto.png"
        );
        assert_eq!(
            cabecera(&respuesta, header::X_CONTENT_TYPE_OPTIONS),
            "nosniff"
        );
        assert_eq!(cabecera(&respuesta, header::CACHE_CONTROL), "private");
    }

    #[test]
    fn should_serve_html_and_svg_as_a_download_when_they_were_uploaded() {
        for tipo in ["text/html", "image/svg+xml", ""] {
            // Act
            let respuesta = descarga("pagina.html", tipo);

            // Assert
            assert_eq!(
                cabecera(&respuesta, header::CONTENT_TYPE),
                "application/octet-stream",
                "{tipo}"
            );
            assert!(
                cabecera(&respuesta, header::CONTENT_DISPOSITION).starts_with("attachment;"),
                "{tipo}"
            );
            assert_eq!(
                cabecera(&respuesta, header::X_CONTENT_TYPE_OPTIONS),
                "nosniff"
            );
        }
    }

    #[test]
    fn should_document_a_download_as_binary_in_the_spec() {
        // Act
        let schema = <Descarga as Payload>::schema_ref();

        // Assert
        let MetaSchemaRef::Inline(schema) = schema else {
            panic!("a download is an inline schema");
        };
        assert_eq!(schema.ty, "string");
        assert_eq!(schema.format, Some("binary"));
    }

    #[test]
    fn should_percent_encode_the_name_so_nothing_breaks_the_header() {
        assert_eq!(
            codificar_nombre("año \"1\";x.pdf"),
            "a%C3%B1o%20%221%22%3Bx.pdf"
        );
    }

    #[test]
    fn should_show_a_file_without_its_key_when_turned_into_a_dto() {
        // Arrange
        let fichero = Fichero::nuevo("informe.pdf", "application/pdf", 1024);

        // Act
        let dto = DtoFichero::from_dominio(&fichero);

        // Assert
        assert_eq!(dto.id, fichero.id);
        assert_eq!(dto.nombre, "informe.pdf");
        assert_eq!(dto.tipo_contenido, "application/pdf");
        assert_eq!(dto.tamano, 1024);
    }

    #[tokio::test]
    async fn should_read_an_upload_up_to_the_maximum() {
        assert_eq!(
            leer_subida(Body::from(vec![7u8; 10]), 10).await,
            Ok(vec![7u8; 10])
        );
    }

    #[tokio::test]
    async fn should_refuse_an_upload_one_byte_over_the_maximum() {
        assert_eq!(
            leer_subida(Body::from(vec![7u8; 11]), 10).await,
            Err(ErrorSubida::DemasiadoGrande)
        );
    }

    #[test]
    fn should_take_the_type_from_the_content_type_header() {
        // Arrange
        let con = Request::builder()
            .header(header::CONTENT_TYPE, "image/png")
            .finish();
        let sin = Request::builder().finish();

        // Act / Assert
        assert_eq!(tipo_de(&con), "image/png");
        assert_eq!(tipo_de(&sin), "");
    }
}
