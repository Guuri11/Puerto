//! The [`AlmacenFicheros`] adapter over `object_store`: one type for every store `FICHEROS_URL`
//! can name.

use std::sync::Arc;

use async_trait::async_trait;
use object_store::local::LocalFileSystem;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::{ObjectStore, ObjectStoreExt, PutPayload};
use puerto_nucleo::ficheros::{AlmacenFicheros, ErrorFicheros};

use crate::config::{ConfigFicheros, ErrorConfigFicheros, Motor};

/// Keeps the bytes on disk, in memory or in S3, as [`ConfigFicheros`] says.
#[derive(Debug, Clone)]
pub struct AlmacenFicherosObjectStore {
    almacen: Arc<dyn ObjectStore>,
}

impl AlmacenFicherosObjectStore {
    /// Opens the store: creates the directory of a `file://` one, reads the `AWS_*` variables of
    /// an `s3://` one. Nothing is sent over the network yet.
    pub fn new(config: &ConfigFicheros) -> Result<Self, ErrorConfigFicheros> {
        let almacen: Arc<dyn ObjectStore> = match &config.motor {
            Motor::Disco(ruta) => {
                std::fs::create_dir_all(ruta)
                    .map_err(|e| ErrorConfigFicheros::Motor(format!("{ruta}: {e}")))?;
                Arc::new(
                    LocalFileSystem::new_with_prefix(ruta)
                        .map_err(|e| ErrorConfigFicheros::Motor(e.to_string()))?,
                )
            }
            Motor::Memoria => Arc::new(InMemory::new()),
            Motor::S3(bucket) => s3(bucket)?,
        };
        Ok(Self { almacen })
    }
}

#[cfg(feature = "s3")]
fn s3(bucket: &str) -> Result<Arc<dyn ObjectStore>, ErrorConfigFicheros> {
    // reqwest is built without a crypto provider (Cargo.toml): ring's, once per process. Another
    // already installed (by the project) is kept.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let s3 = object_store::aws::AmazonS3Builder::from_env()
        .with_bucket_name(bucket)
        .build()
        .map_err(|e| ErrorConfigFicheros::Motor(e.to_string()))?;
    Ok(Arc::new(s3))
}

#[cfg(not(feature = "s3"))]
fn s3(_bucket: &str) -> Result<Arc<dyn ObjectStore>, ErrorConfigFicheros> {
    Err(ErrorConfigFicheros::SinS3)
}

/// The store failed: logged here with its cause, once (the domain turns it into a code).
fn no_disponible(operacion: &str, clave: &str, error: object_store::Error) -> ErrorFicheros {
    tracing::error!(operacion, clave, error = %error, "el almacén de ficheros falló");
    ErrorFicheros::NoDisponible(error.to_string())
}

#[async_trait]
impl AlmacenFicheros for AlmacenFicherosObjectStore {
    async fn guardar(&self, clave: &str, contenido: Vec<u8>) -> Result<(), ErrorFicheros> {
        self.almacen
            .put(&Path::from(clave), PutPayload::from(contenido))
            .await
            .map(|_| ())
            .map_err(|e| no_disponible("guardar", clave, e))
    }

    async fn leer(&self, clave: &str) -> Result<Vec<u8>, ErrorFicheros> {
        let respuesta = match self.almacen.get(&Path::from(clave)).await {
            Ok(respuesta) => respuesta,
            Err(object_store::Error::NotFound { .. }) => return Err(ErrorFicheros::NoEncontrado),
            Err(error) => return Err(no_disponible("leer", clave, error)),
        };
        respuesta
            .bytes()
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(|e| no_disponible("leer", clave, e))
    }

    async fn borrar(&self, clave: &str) -> Result<(), ErrorFicheros> {
        match self.almacen.delete(&Path::from(clave)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(no_disponible("borrar", clave, error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en(url: &str) -> Result<AlmacenFicherosObjectStore, ErrorConfigFicheros> {
        let config = ConfigFicheros::from_variables(|clave| {
            (clave == "FICHEROS_URL").then(|| url.to_string())
        })?;
        AlmacenFicherosObjectStore::new(&config)
    }

    fn directorio(prueba: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("puerto-ficheros-{prueba}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    async fn ciclo(almacen: &AlmacenFicherosObjectStore) {
        // Act
        let guardado = almacen.guardar("producto/foto/1", vec![1, 2, 3]).await;
        let leido = almacen.leer("producto/foto/1").await;
        let sustituido = almacen.guardar("producto/foto/1", vec![4]).await;
        let releido = almacen.leer("producto/foto/1").await;
        let borrado = almacen.borrar("producto/foto/1").await;
        let otra_vez = almacen.borrar("producto/foto/1").await;
        let tras_borrar = almacen.leer("producto/foto/1").await;

        // Assert
        assert_eq!(guardado, Ok(()));
        assert_eq!(leido, Ok(vec![1, 2, 3]));
        assert_eq!(sustituido, Ok(()));
        assert_eq!(releido, Ok(vec![4]));
        assert_eq!(borrado, Ok(()));
        assert_eq!(otra_vez, Ok(()));
        assert_eq!(tras_borrar, Err(ErrorFicheros::NoEncontrado));
    }

    #[tokio::test]
    async fn should_save_read_and_delete_when_the_store_is_a_directory() {
        // Arrange
        let dir = directorio("disco");
        let almacen = en(&format!("file://{}", dir.display())).expect("abre el directorio");

        // Act / Assert
        ciclo(&almacen).await;
        assert!(dir.is_dir(), "crea el directorio");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn should_save_read_and_delete_when_the_store_is_in_memory() {
        ciclo(&en("memory://").expect("abre la memoria")).await;
    }

    #[tokio::test]
    async fn should_not_find_a_key_never_saved() {
        // Arrange
        let almacen = en("memory://").expect("abre la memoria");

        // Act
        let leido = almacen.leer("producto/foto/no-existe").await;

        // Assert
        assert_eq!(leido, Err(ErrorFicheros::NoEncontrado));
    }

    #[cfg(not(feature = "s3"))]
    #[test]
    fn should_say_which_feature_is_missing_when_the_url_is_s3() {
        assert_eq!(
            en("s3://mis-ficheros").err(),
            Some(ErrorConfigFicheros::SinS3)
        );
    }
}
