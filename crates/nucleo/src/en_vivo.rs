//! En vivo (ADR-0037): the notice a browser gets when something changed. It says what changed, not
//! how it looks now — the screen asks the API again, and the API still applies its permissions. A
//! consumer can also tell one person something ([`AvisosEnVivo`]): «Tu exportación está lista».

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ErrorRepositorio, SobreEvento};

/// The `LISTEN`/`NOTIFY` channel the notices cross processes on: the worker and every API replica.
pub const CANAL_EN_VIVO: &str = "puerto_en_vivo";

/// That something changed: `{ "tipo": "producto_actualizado", "agregado": "producto", "id": "…" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvisoEnVivo {
    pub tipo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agregado: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid>,
    /// What the web shows, for a few seconds. Without one, the notice only reloads screens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mensaje: Option<String>,
    /// Only for this person (their `id_usuario`). It crosses processes, never reaches a browser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub para: Option<Uuid>,
}

impl AvisoEnVivo {
    /// The notice of a domain event: its type, its aggregate and that aggregate's id.
    pub fn de_evento(sobre: &SobreEvento) -> Self {
        Self {
            tipo: sobre.tipo_evento.clone(),
            agregado: Some(sobre.tipo_agregado.clone()),
            id: Some(sobre.id_agregado),
            mensaje: None,
            para: None,
        }
    }

    /// A notice for one person, with what the web shows them.
    pub fn para(usuario: Uuid, tipo: impl Into<String>, mensaje: impl Into<String>) -> Self {
        Self {
            tipo: tipo.into(),
            agregado: None,
            id: None,
            mensaje: Some(mensaje.into()),
            para: Some(usuario),
        }
    }
}

/// Tells the browsers that are listening: what a worker's consumer uses to tell one person.
#[async_trait]
pub trait AvisosEnVivo: Send + Sync {
    async fn avisar(&self, aviso: AvisoEnVivo) -> Result<(), ErrorRepositorio>;
}

#[cfg(any(test, feature = "pruebas"))]
pub mod dobles {
    use super::*;
    use mockall::mock;

    mock! {
        pub AvisosEnVivo {}

        #[async_trait]
        impl AvisosEnVivo for AvisosEnVivo {
            async fn avisar(&self, aviso: AvisoEnVivo) -> Result<(), ErrorRepositorio>;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EventoDominio;
    use serde_json::{Value, json};

    struct ProductUpdated(Uuid);

    impl EventoDominio for ProductUpdated {
        fn tipo_evento(&self) -> &'static str {
            "producto_actualizado"
        }
        fn tipo_agregado(&self) -> &'static str {
            "producto"
        }
        fn id_agregado(&self) -> Uuid {
            self.0
        }
        fn version_esquema(&self) -> u16 {
            1
        }
        fn payload(&self) -> Value {
            json!({ "nombre": "Silla" })
        }
    }

    #[test]
    fn should_say_which_aggregate_changed_and_how_without_its_data() {
        // Arrange
        let id = Uuid::now_v7();
        let sobre = SobreEvento::new(&ProductUpdated(id));

        // Act
        let aviso = AvisoEnVivo::de_evento(&sobre);

        // Assert
        assert_eq!(
            serde_json::to_value(&aviso).unwrap(),
            json!({ "tipo": "producto_actualizado", "agregado": "producto", "id": id })
        );
    }

    #[test]
    fn should_leave_out_what_a_notice_does_not_carry() {
        let aviso = AvisoEnVivo {
            tipo: "mantenimiento".into(),
            agregado: None,
            id: None,
            mensaje: None,
            para: None,
        };

        assert_eq!(
            serde_json::to_string(&aviso).unwrap(),
            r#"{"tipo":"mantenimiento"}"#
        );
    }

    #[test]
    fn should_tell_one_person_what_the_web_shows_them() {
        // Arrange
        let ana = Uuid::now_v7();

        // Act
        let aviso = AvisoEnVivo::para(ana, "exportacion_lista", "Tu exportación está lista");

        // Assert
        assert_eq!(
            serde_json::to_value(&aviso).unwrap(),
            json!({
                "tipo": "exportacion_lista",
                "mensaje": "Tu exportación está lista",
                "para": ana,
            })
        );
    }
}
