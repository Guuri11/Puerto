//! Phase 15.4: the smaller things the 2026-10-12 walkthrough found.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// ── The list's page lives in the URL ───────────────────────────────────────

#[test]
fn list_screen_reads_and_writes_its_page_in_the_url() {
    let dir = temp_dir("walkthrough_list_page");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("walkthrough-list-page", &dir).unwrap();
    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();

    let container = read(
        &output,
        "web/src/contextos/producto/contenedores/lista-producto.tsx",
    );
    assert!(
        container
            .contains("const desplazamiento = desplazamientoDeUrl(useSearch(), TAMANO_PAGINA);")
    );
    assert!(container.contains("navegar(ubicacion + busquedaPagina(siguiente, TAMANO_PAGINA))"));
    assert!(!container.contains("useState"));
    let test = read(
        &output,
        "web/src/contextos/producto/contenedores/lista-producto.test.tsx",
    );
    assert!(test.contains("const ruta = \"/productos?pagina=2\";"));

    cleanup(&dir);
}

// ── `puerto listar` shows the whole manifest ─────────────────────────────────

#[test]
fn list_shows_custom_events_consumers_and_shared_value_objects() {
    let config: puerto_toml::PuertoConfig = toml::from_str(
        r#"
[proyecto]
nombre = "shop"
db = true
eventos = "db"

[[objeto_valor]]
nombre = "Email"
tipo = "String"

[[entidad]]
nombre = "Producto"
casos_de_uso = ["crear_producto", "publish_producto"]
db = true
eventos = ["producto_published"]

[[consumidor]]
nombre = "notify_new_producto"
eventos = ["producto_creado", "producto_published"]
"#,
    )
    .unwrap();

    let report = crate::commands::list::list_report(&config);

    assert!(report.contains("Eventos: db"), "{report}");
    assert!(report.contains("    · publish_producto"), "{report}");
    assert!(
        report.contains("    eventos: producto_published"),
        "{report}"
    );
    assert!(
        report.contains("Objetos valor compartidos:\n  Email (String)"),
        "{report}"
    );
    assert!(
        report
            .contains("Consumidores:\n  notify_new_producto ← producto_creado, producto_published"),
        "{report}"
    );
}

#[test]
fn list_of_a_plain_project_has_no_empty_sections() {
    let config: puerto_toml::PuertoConfig = toml::from_str(
        "[proyecto]\nnombre = \"shop\"\n\n[[entidad]]\nnombre = \"Producto\"\ncasos_de_uso = [\"crear_producto\"]\n",
    )
    .unwrap();

    let report = crate::commands::list::list_report(&config);

    assert!(!report.contains("Consumidores"), "{report}");
    assert!(!report.contains("Objetos valor compartidos"), "{report}");
    assert!(!report.contains("eventos:"), "{report}");
    for line in ["Auth:", "Web:", "Portada:", "Notificaciones:", "ficheros:"] {
        assert!(!report.contains(line), "{line}: {report}");
    }
}

/// 42.4: the auth, the web, the portada, the inbox, and the files of each entity.
#[test]
fn list_shows_the_auth_the_web_the_inbox_and_the_files() {
    let config: puerto_toml::PuertoConfig = toml::from_str(
        r#"
[proyecto]
nombre = "shop"
db = true
web = true
eventos = "db"
auth = "local"
portada = true
ruta_app = "/panel"
notificaciones = true

[[entidad]]
nombre = "Documento"
casos_de_uso = ["crear_documento"]

[[entidad.campos]]
nombre = "titulo"
tipo = "String"

[[entidad.campos]]
nombre = "portada"
tipo = "Option<Fichero>"

[[entidad.campos]]
nombre = "anexos"
tipo = "Vec<Fichero>"
"#,
    )
    .unwrap();

    let report = crate::commands::list::list_report(&config);

    assert!(
        report.contains(
            "Base de datos: sí\nEventos: db\nAuth: local\nWeb: sí\nPortada: /panel\nNotificaciones: sí\n"
        ),
        "{report}"
    );
    assert!(
        report.contains("    ficheros: portada, anexos\n"),
        "{report}"
    );
}

// ── `generate use-case` ─────────────────────────────────────────────────────

#[test]
fn generated_use_case_logs_no_payload_and_its_test_is_marked_to_write() {
    let dir = temp_dir("walkthrough_use_case");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    setup_use_case_stubs(&dir);

    scaffold::run_use_case("Producto", "archive_producto", &dir).unwrap();

    let impl_rs = read(
        &dir,
        "contextos/producto/aplicacion/src/archive_producto.rs",
    );
    // The params are user data (architecture.md): the log names the use case only.
    assert!(!impl_rs.contains("?params"), "{impl_rs}");
    assert!(impl_rs.contains(
        "#[tracing::instrument(name = \"archive_producto\", skip_all, err(level = \"warn\"))]"
    ));
    // An empty test body passed: `cargo test` said the use case was tested.
    assert!(
        impl_rs.contains("#[ignore = \"escribe este test\"]"),
        "{impl_rs}"
    );
    assert!(!impl_rs.contains("TODO: implement test body"));

    cleanup(&dir);
}
