//! Files (ADR-0034): what a `foto:fichero` field holds and the port that keeps the bytes. The row
//! keeps a [`Fichero`] (who it is, what the client called it, its type and size); the bytes live in
//! an [`AlmacenFicheros`] under [`Fichero::clave`]. The adapter (disk, S3) is `puerto-ficheros`'s.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// The types served inline (shown by the browser); every other one is served as a download
/// (`application/octet-stream`, `Content-Disposition: attachment`), so an uploaded HTML or SVG never
/// runs in the application's origin.
pub const TIPOS_EN_LINEA: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "application/pdf",
];

const NOMBRE_MAXIMO: usize = 255;
const NOMBRE_POR_DEFECTO: &str = "fichero";
const TIPO_POR_DEFECTO: &str = "application/octet-stream";

/// A stored file, as its row keeps it.
///
/// `#[non_exhaustive]`: built with [`Fichero::nuevo`] (or read back by serde), so a checksum later
/// breaks no one.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fichero {
    pub id: Uuid,
    /// What the client called it, cleaned: only ever shown, never part of the key.
    pub nombre: String,
    /// What the client said it is. Trusted only to pick between inline and download.
    pub tipo_contenido: String,
    /// In bytes.
    pub tamano: u64,
}

impl Fichero {
    /// A new file with a fresh id. The name keeps its last path component, without control
    /// characters, at most 255 bytes (`fichero` when nothing is left); an empty type is
    /// `application/octet-stream`.
    pub fn nuevo(nombre: &str, tipo_contenido: &str, tamano: u64) -> Self {
        Self {
            id: Uuid::now_v7(),
            nombre: limpiar_nombre(nombre),
            tipo_contenido: match tipo_contenido.trim() {
                "" => TIPO_POR_DEFECTO.to_string(),
                tipo => tipo.to_string(),
            },
            tamano,
        }
    }

    /// Where its bytes live in the [`AlmacenFicheros`]: `<contexto>/<campo>/<id>`.
    pub fn clave(&self, contexto: &str, campo: &str) -> String {
        format!("{contexto}/{campo}/{}", self.id)
    }

    /// The type to serve it inline with — one of [`TIPOS_EN_LINEA`], never the client's string —
    /// or `None` when it must be a download.
    pub fn tipo_en_linea(&self) -> Option<&'static str> {
        let esencia = self
            .tipo_contenido
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        TIPOS_EN_LINEA.iter().copied().find(|tipo| *tipo == esencia)
    }

    /// Whether the browser may show it (see [`TIPOS_EN_LINEA`]).
    pub fn en_linea(&self) -> bool {
        self.tipo_en_linea().is_some()
    }
}

fn limpiar_nombre(nombre: &str) -> String {
    let ultimo = nombre.rsplit(['/', '\\']).next().unwrap_or_default();
    let limpio: String = ultimo.chars().filter(|c| !c.is_control()).collect();
    let limpio = limpio.trim();
    if limpio.is_empty() || limpio == "." || limpio == ".." {
        return NOMBRE_POR_DEFECTO.to_string();
    }
    let mut fin = limpio.len().min(NOMBRE_MAXIMO);
    while !limpio.is_char_boundary(fin) {
        fin -= 1;
    }
    limpio[..fin].to_string()
}

/// Why the store did not do what it was asked.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorFicheros {
    #[error("ficheros.no_encontrado")]
    NoEncontrado,
    /// The store could not be reached or refused the operation; trying again may help.
    #[error("ficheros.no_disponible: {0}")]
    NoDisponible(String),
}

/// Keeps the bytes of each [`Fichero`], by key. `puerto_ficheros::AlmacenFicherosObjectStore` in a
/// project, [`dobles::AlmacenFicherosEnMemoria`] in its tests.
#[async_trait]
pub trait AlmacenFicheros: Send + Sync {
    /// Writes `contenido` under `clave`, replacing what was there.
    async fn guardar(&self, clave: &str, contenido: Vec<u8>) -> Result<(), ErrorFicheros>;
    async fn leer(&self, clave: &str) -> Result<Vec<u8>, ErrorFicheros>;
    /// Deleting a key that is not there is not an error.
    async fn borrar(&self, clave: &str) -> Result<(), ErrorFicheros>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use mockall::mock;

    use super::*;

    /// An [`AlmacenFicheros`] in a map, for a project's tests.
    #[derive(Debug, Default)]
    pub struct AlmacenFicherosEnMemoria {
        ficheros: Mutex<HashMap<String, Vec<u8>>>,
        fallo: Option<ErrorFicheros>,
    }

    impl AlmacenFicherosEnMemoria {
        pub fn new() -> Self {
            Self::default()
        }

        /// Every call answers `ErrorFicheros::NoDisponible`.
        pub fn no_disponible() -> Self {
            Self {
                fallo: Some(ErrorFicheros::NoDisponible(
                    "almacén de pruebas caído".into(),
                )),
                ..Self::default()
            }
        }

        /// The keys it holds, sorted.
        pub fn claves(&self) -> Vec<String> {
            let mut claves: Vec<String> = self.bloqueo().keys().cloned().collect();
            claves.sort();
            claves
        }

        fn bloqueo(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<u8>>> {
            self.ficheros.lock().unwrap_or_else(|e| e.into_inner())
        }

        fn comprobar(&self) -> Result<(), ErrorFicheros> {
            match &self.fallo {
                Some(error) => Err(error.clone()),
                None => Ok(()),
            }
        }
    }

    #[async_trait]
    impl AlmacenFicheros for AlmacenFicherosEnMemoria {
        async fn guardar(&self, clave: &str, contenido: Vec<u8>) -> Result<(), ErrorFicheros> {
            self.comprobar()?;
            self.bloqueo().insert(clave.to_string(), contenido);
            Ok(())
        }

        async fn leer(&self, clave: &str) -> Result<Vec<u8>, ErrorFicheros> {
            self.comprobar()?;
            self.bloqueo()
                .get(clave)
                .cloned()
                .ok_or(ErrorFicheros::NoEncontrado)
        }

        async fn borrar(&self, clave: &str) -> Result<(), ErrorFicheros> {
            self.comprobar()?;
            self.bloqueo().remove(clave);
            Ok(())
        }
    }

    mock! {
        pub AlmacenFicheros {}

        #[async_trait]
        impl AlmacenFicheros for AlmacenFicheros {
            async fn guardar(&self, clave: &str, contenido: Vec<u8>) -> Result<(), ErrorFicheros>;
            async fn leer(&self, clave: &str) -> Result<Vec<u8>, ErrorFicheros>;
            async fn borrar(&self, clave: &str) -> Result<(), ErrorFicheros>;
        }
    }

    /// Un fichero para los tests: `foto.png`, `image/png`, 4 bytes.
    pub struct MadreFichero;

    impl MadreFichero {
        /// Los bytes que dice tener.
        pub const CONTENIDO: [u8; 4] = [0x89, b'P', b'N', b'G'];

        pub fn aleatorio() -> Fichero {
            Fichero::nuevo("foto.png", "image/png", Self::CONTENIDO.len() as u64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dobles::{AlmacenFicherosEnMemoria, MadreFichero};
    use super::*;

    #[test]
    fn should_keep_only_the_last_path_component_when_the_name_is_a_path() {
        assert_eq!(Fichero::nuevo("../../etc/passwd", "", 1).nombre, "passwd");
        assert_eq!(
            Fichero::nuevo("C:\\Users\\ana\\foto.png", "", 1).nombre,
            "foto.png"
        );
    }

    #[test]
    fn should_drop_control_characters_when_the_name_has_them() {
        assert_eq!(Fichero::nuevo("foto\r\n.png", "", 1).nombre, "foto.png");
    }

    #[test]
    fn should_cut_the_name_at_255_bytes_on_a_char_boundary_when_it_is_longer() {
        // Arrange: 200 two-byte chars (400 bytes).
        let largo = "ñ".repeat(200);

        // Act
        let nombre = Fichero::nuevo(&largo, "", 1).nombre;

        // Assert
        assert_eq!(nombre.len(), 254);
        assert!(nombre.chars().all(|c| c == 'ñ'));
    }

    #[test]
    fn should_name_it_fichero_when_nothing_is_left_of_the_name() {
        assert_eq!(Fichero::nuevo("", "", 1).nombre, "fichero");
        assert_eq!(Fichero::nuevo("dir/", "", 1).nombre, "fichero");
        assert_eq!(Fichero::nuevo("..", "", 1).nombre, "fichero");
    }

    #[test]
    fn should_be_octet_stream_when_the_client_sends_no_type() {
        assert_eq!(
            Fichero::nuevo("a", "  ", 1).tipo_contenido,
            "application/octet-stream"
        );
    }

    #[test]
    fn should_give_each_file_its_own_id_and_key() {
        // Act
        let uno = Fichero::nuevo("a.png", "image/png", 1);
        let otro = Fichero::nuevo("a.png", "image/png", 1);

        // Assert
        assert_ne!(uno.id, otro.id);
        assert_eq!(
            uno.clave("producto", "foto"),
            format!("producto/foto/{}", uno.id)
        );
    }

    #[test]
    fn should_serve_inline_only_the_safe_types() {
        assert_eq!(
            Fichero::nuevo("a", "image/PNG; charset=x", 1).tipo_en_linea(),
            Some("image/png")
        );
        assert!(Fichero::nuevo("a", "application/pdf", 1).en_linea());
        assert!(!Fichero::nuevo("a", "image/svg+xml", 1).en_linea());
        assert!(!Fichero::nuevo("a", "text/html", 1).en_linea());
        assert!(!Fichero::nuevo("a", "", 1).en_linea());
    }

    #[test]
    fn should_round_trip_through_json_when_a_row_stores_it() {
        // Arrange
        let fichero = MadreFichero::aleatorio();

        // Act
        let json = serde_json::to_string(&fichero).unwrap_or_default();
        let leido: Result<Fichero, _> = serde_json::from_str(&json);

        // Assert
        assert_eq!(leido.ok(), Some(fichero));
    }

    #[test]
    fn should_keep_error_codes_stable_when_logged() {
        assert_eq!(
            ErrorFicheros::NoEncontrado.to_string(),
            "ficheros.no_encontrado"
        );
        assert_eq!(
            ErrorFicheros::NoDisponible("s3 caído".into()).to_string(),
            "ficheros.no_disponible: s3 caído"
        );
    }

    #[tokio::test]
    async fn should_save_read_and_delete_when_the_store_is_in_memory() {
        // Arrange
        let almacen = AlmacenFicherosEnMemoria::new();

        // Act
        let guardado = almacen.guardar("p/foto/1", vec![1, 2, 3]).await;
        let leido = almacen.leer("p/foto/1").await;
        let claves = almacen.claves();
        let borrado = almacen.borrar("p/foto/1").await;
        let otra_vez = almacen.borrar("p/foto/1").await;

        // Assert
        assert_eq!(guardado, Ok(()));
        assert_eq!(leido, Ok(vec![1, 2, 3]));
        assert_eq!(claves, vec!["p/foto/1".to_string()]);
        assert_eq!(borrado, Ok(()));
        assert_eq!(otra_vez, Ok(()));
        assert_eq!(
            almacen.leer("p/foto/1").await,
            Err(ErrorFicheros::NoEncontrado)
        );
    }

    #[tokio::test]
    async fn should_answer_no_disponible_when_the_store_is_down() {
        // Arrange
        let almacen = AlmacenFicherosEnMemoria::no_disponible();

        // Act
        let resultado = almacen.guardar("p/foto/1", vec![1]).await;

        // Assert
        assert!(matches!(resultado, Err(ErrorFicheros::NoDisponible(_))));
    }
}
