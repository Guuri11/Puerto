// GENERADO por puerto. Edita puerto.toml y después ejecuta `puerto generar bootstrap`.
//! Los repositorios, unidades de trabajo y casos de uso de cada contexto, construidos para los
//! binarios (ADR-0023 § 7 de Puerto). Aquí no hay HTTP: `api` monta sus rutas sobre estos casos de
//! uso. Cómo se construye cada caso de uso es tuyo: `src/<contexto>/casos.rs` (ADR-0029 de Puerto).

pub mod saludo {
    use std::sync::Arc;

    use aplicacion_saludo::obtener_saludo::ObtenerSaludo;
    use dominio_saludo::repositorio::RepositorioSaludo;
    use infra_saludo::repositorio::RepositorioSaludoEnMemoria;

    /// Cómo se construye cada caso de uso de `saludo`: tuyo, en `src/saludo/casos.rs`.
    pub mod casos;

    /// Lo que Puerto sabe construir para los casos de uso de `saludo`.
    pub struct Dependencias {
        pub repositorio: Arc<dyn RepositorioSaludo>,
    }

    /// Los casos de uso de `saludo`, sobre sus adaptadores.
    pub struct CasosDeUso {
        pub obtener_saludo: Arc<dyn ObtenerSaludo>,
    }

    pub fn construir() -> CasosDeUso {
        let dependencias = Dependencias {
            repositorio: Arc::new(RepositorioSaludoEnMemoria::new()),
        };
        CasosDeUso {
            obtener_saludo: casos::obtener_saludo(&dependencias),
        }
    }
}
