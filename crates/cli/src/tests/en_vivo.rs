// Fase 41.2 (ADR-0037): a project with events serves `GET /en-vivo`, and its screens reload when
// what they show changes.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A fresh project with `options` and a `Producto` with screens.
fn project_with_producto(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            no_portada: true,
            ..options
        },
        Some(dir.clone()),
    )
    .unwrap();
    let fields = vec![puerto_toml::parse_field_arg("nombre:String").unwrap()];
    scaffold::run_scaffold("Producto", &output, &fields, OverwritePolicy::Ask).unwrap();
    (dir, output)
}

fn events() -> NewOptions {
    NewOptions {
        db: true,
        events: Some("db".into()),
        ..Default::default()
    }
}

const BOOTSTRAP: &str = "presentacion/api/src/generado/bootstrap.rs";
const FUENTE: &str = "web/src/api/en-vivo.ts";
const HOOK: &str = "web/src/compartido/en-vivo.ts";

#[test]
fn should_listen_and_serve_the_live_stream_in_a_project_with_events() {
    let (dir, output) = project_with_producto("en_vivo_api", events());

    let bootstrap = read(&output, BOOTSTRAP);
    assert!(
        bootstrap.contains("let en_vivo = puerto_web::en_vivo::canal();"),
        "{bootstrap}"
    );
    assert!(
        bootstrap.contains("puerto_sqlx::en_vivo::escuchar(&pool, en_vivo.clone())"),
        "{bootstrap}"
    );
    assert!(
        bootstrap.contains("let api_en_vivo = puerto_web::en_vivo::ApiEnVivo::new(en_vivo);"),
        "{bootstrap}"
    );
    // The spec export test mounts it too, on a channel no one publishes to.
    assert!(
        bootstrap.contains("puerto_web::en_vivo::ApiEnVivo::new(puerto_web::en_vivo::canal())"),
        "{bootstrap}"
    );
    // Built and served, by the app and by the spec export test.
    assert_eq!(bootstrap.matches("api_en_vivo").count(), 4, "{bootstrap}");
    cleanup(&dir);
}

#[test]
fn should_ask_for_a_session_on_the_live_stream_of_a_project_with_auth() {
    let (dir, output) = project_with_producto(
        "en_vivo_auth",
        NewOptions {
            auth: Some("oidc".into()),
            ..events()
        },
    );

    let bootstrap = read(&output, BOOTSTRAP);
    assert!(
        bootstrap.contains("puerto_web::en_vivo::ApiEnVivoConSesion::new(en_vivo)"),
        "{bootstrap}"
    );
    assert!(!bootstrap.contains("ApiEnVivo::new"), "{bootstrap}");
    cleanup(&dir);
}

#[test]
fn should_reload_the_screens_of_a_project_with_events_when_what_they_show_changes() {
    let (dir, output) = project_with_producto("en_vivo_web", events());

    let fuente = read(&output, FUENTE);
    assert!(fuente.contains("export function fuenteEnVivo("), "{fuente}");
    assert!(fuente.contains(r#"api.GET("/en-vivo""#), "{fuente}");
    assert!(output.join("web/src/api/en-vivo.test.ts").exists());
    let hook = read(&output, HOOK);
    assert!(hook.contains("export function useEnVivo("), "{hook}");
    assert!(output.join("web/src/compartido/en-vivo.test.tsx").exists());

    let dependencias = read(&output, "web/src/generado/dependencias.ts");
    assert!(
        dependencias.contains("enVivo?: FuenteEnVivo;"),
        "{dependencias}"
    );
    assert!(
        dependencias.contains("enVivo: fuenteEnVivo(api)"),
        "{dependencias}"
    );
    let k = "web/src/contextos/producto/contenedores";
    let lista = read(&output, &format!("{k}/lista-producto.tsx"));
    assert!(
        lista.contains(r#"useEnVivo("producto", productos.refrescar);"#),
        "{lista}"
    );
    let detalle = read(&output, &format!("{k}/detalle-producto.tsx"));
    assert!(
        detalle.contains(r#"useEnVivo("producto", producto.refrescar, id);"#),
        "{detalle}"
    );
    cleanup(&dir);
}

#[test]
fn should_leave_live_screens_out_of_a_project_without_events() {
    let (dir, output) = project_with_producto(
        "en_vivo_none",
        NewOptions {
            db: true,
            ..Default::default()
        },
    );

    assert!(!read(&output, BOOTSTRAP).contains("en_vivo"));
    assert!(!output.join(FUENTE).exists());
    assert!(!output.join(HOOK).exists());
    assert!(!read(&output, "web/src/generado/dependencias.ts").contains("enVivo"));
    assert!(!read(&output, "web/src/generado/rutas.tsx").contains("Avisos"));
    assert!(!output.join("web/src/compartido/ui/avisos.tsx").exists());
    let lista = read(
        &output,
        "web/src/contextos/producto/contenedores/lista-producto.tsx",
    );
    assert!(!lista.contains("useEnVivo"), "{lista}");
    cleanup(&dir);
}

#[test]
fn should_show_the_notices_with_a_message_over_the_app_of_a_project_with_events() {
    let (dir, output) = project_with_producto("en_vivo_avisos", events());

    let avisos = read(&output, "web/src/compartido/ui/avisos.tsx");
    assert!(avisos.contains("export function Avisos("), "{avisos}");
    assert!(
        output
            .join("web/src/compartido/ui/avisos.test.tsx")
            .exists()
    );
    let rutas = read(&output, "web/src/generado/rutas.tsx");
    assert!(
        rutas.contains("      <Rutas />\n      <Avisos />"),
        "{rutas}"
    );
    assert!(rutas.contains("function Rutas() {"), "{rutas}");
    cleanup(&dir);
}
