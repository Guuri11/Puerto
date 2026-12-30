pub mod add_field;
pub mod application;
pub mod auth;
pub mod blocks;
pub mod bootstrap;
pub mod conflict;
pub mod consistency;
pub mod crates;
pub mod domain;
pub mod events;
pub mod format;
pub mod infrastructure;
pub mod layout;
pub mod mail;
pub mod merge;
pub mod migration;
pub mod naming;
pub mod notifications;
pub mod ports;
pub mod presentation;
pub mod project;
pub mod render;
pub mod scaffold;
pub mod scheduled;
pub mod tools;
pub mod transition;
pub mod types;
pub mod use_case;
pub mod web;
pub mod worker;

use crate::puerto_toml::Field;

pub fn effective_fields(fields: &[Field]) -> Vec<Field> {
    // A `fichero` (Fase 38) is not one of the props: no form, request or Params carries it. The
    // generators that need it ask for [`file_fields`].
    let fields: Vec<Field> = fields
        .iter()
        .filter(|f| !types::is_file(f))
        .cloned()
        .collect();
    if fields.is_empty() {
        vec![Field {
            name: "nombre".into(),
            field_type: "String".into(),
            unique: false,
            private: false,
            value_object: None,
            value_object_kind: None,
            enum_variants: None,
            references: None,
            label: None,
            texts: None,
            example: None,
            own_example: None,
            default: None,
            generated: false,
            owner: false,
            parts: vec![],
        }]
    } else {
        fields
    }
}

/// Every field the entity has, its files too, in the order of `puerto.toml`: the default `nombre`
/// first when it has no props of its own.
pub fn all_fields(fields: &[Field]) -> Vec<Field> {
    if fields.iter().any(|f| !types::is_file(f)) {
        return fields.to_vec();
    }
    [effective_fields(&[]), fields.to_vec()].concat()
}

/// The entity's `fichero` fields (Fase 38), in their order.
pub fn file_fields(fields: &[Field]) -> Vec<Field> {
    fields
        .iter()
        .filter(|f| types::is_file(f))
        .cloned()
        .collect()
}
