//! En vivo (ADR-0037): the notice a browser gets when something changed. It says what changed, not
//! how it looks now — the screen asks the API again, and the API still applies its permissions.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::SobreEvento;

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
}

impl AvisoEnVivo {
    /// The notice of a domain event: its type, its aggregate and that aggregate's id.
    pub fn de_evento(sobre: &SobreEvento) -> Self {
        Self {
            tipo: sobre.tipo_evento.clone(),
            agregado: Some(sobre.tipo_agregado.clone()),
            id: Some(sobre.id_agregado),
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
        };

        assert_eq!(
            serde_json::to_string(&aviso).unwrap(),
            r#"{"tipo":"mantenimiento"}"#
        );
    }
}
