use super::*;
use crate::commands::new::{NewOptions, new_project};

// ── Fase 30: references to the user (`responsable_id:ref:Usuario`) ─────────

/// `puerto nuevo --auth oidc --sin-demo`, with or without a database and the frontend.
fn auth_project(name: &str, db: bool, web: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            auth: Some("oidc".into()),
            db,
            no_db: !db,
            no_web: !web,
            no_demo: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

#[test]
fn the_public_escaparate_leaves_a_user_out() {
    // Arrange: a public list, whose cards the portada shows without a session.
    let (dir, output) = auth_project("user_refs_escaparate", false, true);
    let fields = vec![
        puerto_toml::parse_field_arg("titulo:String").unwrap(),
        puerto_toml::parse_field_arg("plazas:i64").unwrap(),
        puerto_toml::parse_field_arg("responsable_id:ref:Usuario").unwrap(),
    ];
    let access = scaffold::ScaffoldAccess::from_args(&["listar_tareas".to_string()], &[]).unwrap();
    scaffold::run_scaffold_with_access("Tarea", &output, &fields, OverwritePolicy::Ask, &access)
        .unwrap();
    let config = puerto_toml::read(&output).unwrap();

    // Act
    let ctx = crate::generators::web::escaparate_ctx(&output, &config, "Tarea").unwrap();

    // Assert: `GET /usuarios` needs a session.
    let shown = ctx.get("shown").unwrap().to_string();
    assert!(shown.contains("plazas"), "{shown}");
    assert!(!shown.contains("responsableId"), "{shown}");
    cleanup(&dir);
}
