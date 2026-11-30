//! Puerto's file runtime (ADR-0034): where the bytes of a project's `fichero` fields go. The
//! domain keeps a [`puerto_nucleo::ficheros::Fichero`] in its row and the bytes through the
//! [`AlmacenFicheros`] port; [`AlmacenFicherosObjectStore`] implements it on disk, in memory or in
//! S3, as [`ConfigFicheros`] (`FICHEROS_URL`) says.

pub mod config;
pub mod object_store;

pub use config::{ConfigFicheros, ErrorConfigFicheros, Motor, TAMANO_MAXIMO_POR_DEFECTO};
pub use object_store::AlmacenFicherosObjectStore;
pub use puerto_nucleo::ficheros::{AlmacenFicheros, ErrorFicheros, Fichero};
