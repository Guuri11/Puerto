//! The file store configuration, read once at startup from the environment (and `.env`).
//!
//! | Variable | | |
//! |---|---|---|
//! | `FICHEROS_URL` | required | `file://./ficheros` (a directory, relative to the working one), `memory://`, `s3://<bucket>` (feature `s3`, with the `AWS_*` variables) |
//! | `FICHEROS_TAMANO_MAXIMO` | optional | the largest upload, in bytes; 10 MiB by default |

/// The largest upload when `FICHEROS_TAMANO_MAXIMO` is not set: 10 MiB.
pub const TAMANO_MAXIMO_POR_DEFECTO: u64 = 10 * 1024 * 1024;

const URL_ESPERADA: &str = "file://<directorio>, memory:// o s3://<bucket>";

/// A file store variable that is missing or set to a value the store cannot use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ErrorConfigFicheros {
    #[error("{clave} no está definida: defínela en .env (.env.example tiene una)")]
    Falta { clave: &'static str },
    #[error("{clave} no es válida: se esperaba {esperado}")]
    Invalido {
        clave: &'static str,
        esperado: &'static str,
    },
    #[error(
        "FICHEROS_URL es s3://, y puerto-ficheros se compiló sin la feature `s3`: \
         `puerto-ficheros = {{ workspace = true, features = [\"s3\"] }}`"
    )]
    SinS3,
    /// The store could not be opened: the directory could not be created, S3 is misconfigured.
    #[error("el almacén de ficheros no se pudo abrir: {0}")]
    Motor(String),
}

/// Where the bytes go, from `FICHEROS_URL`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Motor {
    /// A directory on disk.
    Disco(String),
    /// A map in the process: gone when it stops.
    Memoria,
    /// An S3 bucket.
    S3(String),
}

/// Built by [`ConfigFicheros::from_env`], or [`ConfigFicheros::from_variables`] (tests).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConfigFicheros {
    pub motor: Motor,
    /// The largest upload, in bytes.
    pub tamano_maximo: u64,
}

impl ConfigFicheros {
    /// Loads `.env` when there is one, then reads the process environment.
    pub fn from_env() -> Result<Self, ErrorConfigFicheros> {
        dotenvy::dotenv().ok();
        Self::from_variables(|key| std::env::var(key).ok())
    }

    /// Reads the configuration from any variable source; an empty value counts as unset.
    pub fn from_variables(
        var: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ErrorConfigFicheros> {
        let leer = |clave: &str| {
            var(clave)
                .map(|valor| valor.trim().to_string())
                .filter(|valor| !valor.is_empty())
        };
        let url = leer("FICHEROS_URL").ok_or(ErrorConfigFicheros::Falta {
            clave: "FICHEROS_URL",
        })?;
        let invalida = ErrorConfigFicheros::Invalido {
            clave: "FICHEROS_URL",
            esperado: URL_ESPERADA,
        };
        let motor = match url.split_once("://") {
            Some(("file", ruta)) if !ruta.is_empty() => Motor::Disco(ruta.to_string()),
            Some(("memory", "")) => Motor::Memoria,
            Some(("s3", bucket)) if !bucket.is_empty() && !bucket.contains('/') => {
                Motor::S3(bucket.to_string())
            }
            _ => return Err(invalida),
        };
        let tamano_maximo = match leer("FICHEROS_TAMANO_MAXIMO") {
            None => TAMANO_MAXIMO_POR_DEFECTO,
            Some(valor) => valor.parse::<u64>().ok().filter(|bytes| *bytes > 0).ok_or(
                ErrorConfigFicheros::Invalido {
                    clave: "FICHEROS_TAMANO_MAXIMO",
                    esperado: "un número de bytes mayor que 0, como 10485760",
                },
            )?,
        };
        Ok(Self {
            motor,
            tamano_maximo,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(variables: &[(&str, &str)]) -> Result<ConfigFicheros, ErrorConfigFicheros> {
        ConfigFicheros::from_variables(|clave| {
            variables
                .iter()
                .find(|(k, _)| *k == clave)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn should_fail_when_the_url_is_missing() {
        assert_eq!(
            config(&[]),
            Err(ErrorConfigFicheros::Falta {
                clave: "FICHEROS_URL"
            })
        );
        assert_eq!(
            config(&[("FICHEROS_URL", "  ")]),
            Err(ErrorConfigFicheros::Falta {
                clave: "FICHEROS_URL"
            })
        );
    }

    #[test]
    fn should_pick_the_store_from_the_url_scheme() {
        let motor = |url| config(&[("FICHEROS_URL", url)]).map(|c| c.motor);
        assert_eq!(
            motor("file://./ficheros"),
            Ok(Motor::Disco("./ficheros".into()))
        );
        assert_eq!(
            motor("file:///var/lib/app"),
            Ok(Motor::Disco("/var/lib/app".into()))
        );
        assert_eq!(motor("memory://"), Ok(Motor::Memoria));
        assert_eq!(
            motor("s3://mis-ficheros"),
            Ok(Motor::S3("mis-ficheros".into()))
        );
    }

    #[test]
    fn should_reject_an_unknown_scheme_or_an_empty_location() {
        for url in [
            "ftp://x",
            "./ficheros",
            "file://",
            "s3://",
            "s3://bucket/prefijo",
            "gs://b",
        ] {
            assert_eq!(
                config(&[("FICHEROS_URL", url)]),
                Err(ErrorConfigFicheros::Invalido {
                    clave: "FICHEROS_URL",
                    esperado: URL_ESPERADA,
                }),
                "{url}"
            );
        }
    }

    #[test]
    fn should_allow_ten_mebibytes_when_no_maximum_is_set() {
        assert_eq!(
            config(&[("FICHEROS_URL", "memory://")]).map(|c| c.tamano_maximo),
            Ok(10 * 1024 * 1024)
        );
        assert_eq!(
            config(&[
                ("FICHEROS_URL", "memory://"),
                ("FICHEROS_TAMANO_MAXIMO", "1024")
            ])
            .map(|c| c.tamano_maximo),
            Ok(1024)
        );
    }

    #[test]
    fn should_fail_when_the_maximum_is_not_a_positive_number() {
        for valor in ["diez", "-1", "0"] {
            assert!(matches!(
                config(&[
                    ("FICHEROS_URL", "memory://"),
                    ("FICHEROS_TAMANO_MAXIMO", valor)
                ]),
                Err(ErrorConfigFicheros::Invalido {
                    clave: "FICHEROS_TAMANO_MAXIMO",
                    ..
                })
            ));
        }
    }
}
