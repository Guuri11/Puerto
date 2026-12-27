use super::*;

// ── puerto.toml fields ────────────────────────────────────────────────────

#[test]
fn parse_puerto_toml_with_fields() {
    let dir = temp_dir("toml_fields_parse");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "my-app"

[[entidad]]
nombre = "Producto"
casos_de_uso = ["crear_producto"]

[[entidad.campos]]
nombre = "name"
tipo = "String"

[[entidad.campos]]
nombre = "price"
tipo = "i64"

[[entidad.campos]]
nombre = "sku"
tipo = "String"
unico = true

[[entidad.campos]]
nombre = "description"
tipo = "Option<String>"
"#,
    )
    .unwrap();

    let config = puerto_toml::read(&dir).unwrap();
    assert_eq!(config.entity.len(), 1);
    let producto = &config.entity[0];
    assert_eq!(producto.name, "Producto");
    assert_eq!(producto.fields.len(), 4);
    assert_eq!(producto.fields[0].name, "name");
    assert_eq!(producto.fields[0].field_type, "String");
    assert!(!producto.fields[0].unique);
    assert_eq!(producto.fields[1].name, "price");
    assert_eq!(producto.fields[1].field_type, "i64");
    assert_eq!(producto.fields[2].name, "sku");
    assert!(producto.fields[2].unique);
    assert_eq!(producto.fields[3].name, "description");
    assert_eq!(producto.fields[3].field_type, "Option<String>");

    cleanup(&dir);
}

#[test]
fn parse_puerto_toml_without_fields_backwards_compat() {
    let dir = temp_dir("toml_no_fields");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "my-app"

[[entidad]]
nombre = "Saludo"
casos_de_uso = ["obtener_saludo"]
"#,
    )
    .unwrap();

    let config = puerto_toml::read(&dir).unwrap();
    assert_eq!(config.entity.len(), 1);
    let saludo = &config.entity[0];
    assert_eq!(saludo.name, "Saludo");
    assert!(saludo.fields.is_empty());

    cleanup(&dir);
}

#[test]
fn add_entity_with_fields() {
    let dir = temp_dir("toml_add_entity_fields");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(
        dir.join("puerto.toml"),
        r#"[proyecto]
nombre = "my-app"
"#,
    )
    .unwrap();

    let fields = vec![
        puerto_toml::Field {
            name: "title".into(),
            field_type: "String".into(),
            unique: false,
            ..Default::default()
        },
        puerto_toml::Field {
            name: "quantity".into(),
            field_type: "i64".into(),
            unique: false,
            ..Default::default()
        },
    ];
    puerto_toml::add_entity(
        &dir,
        "Producto",
        vec!["crear_producto".into()],
        false,
        fields,
    )
    .unwrap();

    let config = puerto_toml::read(&dir).unwrap();
    assert_eq!(config.entity.len(), 1);
    assert_eq!(config.entity[0].fields.len(), 2);
    assert_eq!(config.entity[0].fields[0].name, "title");
    assert_eq!(config.entity[0].fields[0].field_type, "String");

    cleanup(&dir);
}

#[test]
fn type_registry_resolve_all_types() {
    use crate::generators::types::resolve_type;

    let valid_types = [
        "String",
        "i64",
        "bool",
        "f64",
        "Option<String>",
        "Option<i64>",
        "Option<bool>",
        "Option<f64>",
        "Uuid",
        "DateTime<Utc>",
        "Option<DateTime<Utc>>",
        "Vec<String>",
        "Vec<i64>",
        "HashMap<String, String>",
    ];
    for t in &valid_types {
        assert!(resolve_type(t).is_ok(), "expected '{t}' to resolve");
    }
}

#[test]
fn type_registry_rejects_unknown() {
    use crate::generators::types::resolve_type;
    let err = resolve_type("FooBar").unwrap_err();
    assert!(err.contains("tipo de campo no admitido 'FooBar'"));
}

/// Every matrix scenario types its fields: only this one falls back to `nombre`.
#[test]
fn scaffold_without_fields_gives_the_entity_a_nombre() {
    let dir = temp_dir("scaffold_crud_empty_fields");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    setup_puerto_stubs(&dir);
    scaffold::run("Producto", &dir, false, &[], &[]).unwrap();

    let content = fs::read_to_string(dir.join("contextos/producto/dominio/src/modelo.rs")).unwrap();
    assert!(content.contains("pub nombre: String,"));

    cleanup(&dir);
}
