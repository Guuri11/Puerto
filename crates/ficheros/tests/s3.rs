//! The S3 adapter against a real S3-compatible store: `make test/ficheros` (a throwaway S3Mock).
//! Ignored by `cargo test`: it needs `PUERTO_TEST_S3_BUCKET` and the `AWS_*` variables.
#![cfg(feature = "s3")]

use puerto_ficheros::{AlmacenFicheros, AlmacenFicherosObjectStore, ConfigFicheros, ErrorFicheros};

fn almacen() -> AlmacenFicherosObjectStore {
    let bucket = std::env::var("PUERTO_TEST_S3_BUCKET").expect("PUERTO_TEST_S3_BUCKET");
    let config = ConfigFicheros::from_variables(|clave| {
        (clave == "FICHEROS_URL").then(|| format!("s3://{bucket}"))
    })
    .expect("una URL s3:// válida");
    AlmacenFicherosObjectStore::new(&config).expect("abre el bucket")
}

#[tokio::test]
#[ignore = "needs an S3: make test/ficheros"]
async fn should_save_read_and_delete_when_the_store_is_s3() {
    // Arrange
    let almacen = almacen();
    let clave = format!("producto/foto/{}", std::process::id());

    // Act
    let guardado = almacen.guardar(&clave, b"hola".to_vec()).await;
    let leido = almacen.leer(&clave).await;
    let borrado = almacen.borrar(&clave).await;
    let otra_vez = almacen.borrar(&clave).await;
    let tras_borrar = almacen.leer(&clave).await;

    // Assert
    assert_eq!(guardado, Ok(()));
    assert_eq!(leido, Ok(b"hola".to_vec()));
    assert_eq!(borrado, Ok(()));
    assert_eq!(otra_vez, Ok(()));
    assert_eq!(tras_borrar, Err(ErrorFicheros::NoEncontrado));
}
