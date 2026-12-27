// Phase 11.1 (T-28): repositories speak one error, `ErrorRepositorio`, whatever the entity.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap()
}

fn scaffold_producto(name: &str, db: bool, _crud: bool, fields: &[puerto_toml::Field]) -> PathBuf {
    let dir = temp_dir(name);
    cleanup(&dir);
    setup_puerto_stubs(&dir);
    if db {
        fs::create_dir_all(dir.join("migraciones")).unwrap();
    }
    scaffold::run("Producto", &dir, db, fields, &[]).unwrap();
    dir
}

#[test]
fn saludo_repository_returns_the_repository_error() {
    let dir = temp_dir("repo_error_saludo");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("repo-error-saludo", &dir).unwrap();

    let port = read(&output, "contextos/saludo/dominio/src/repositorio.rs");
    assert!(port.contains("Result<Option<Saludo>, ErrorRepositorio>"));
    let errors = read(&output, "contextos/saludo/dominio/src/errores.rs");
    assert!(errors.contains("impl From<ErrorRepositorio> for ErrorSaludo"));

    cleanup(&dir);
}

#[test]
fn postgres_test_has_no_duplicate_case_without_a_unique_field() {
    let dir = scaffold_producto("repo_error_pg_no_unique", true, true, &[]);

    let repository = read(
        &dir,
        "contextos/producto/infraestructura/src/repositorio.rs",
    );
    assert!(!repository.contains("should_reject_a_duplicate"));

    cleanup(&dir);
}

#[test]
fn shared_value_objects_are_declared_in_shared_rs_without_mod_rs() {
    let dir = temp_dir("repo_error_shared_vo");
    cleanup(&dir);
    setup_puerto_stubs(&dir);
    let email = puerto_toml::Field {
        name: "email".into(),
        field_type: "String".into(),
        value_object: Some("Email".to_string()),
        ..Default::default()
    };
    let vos = [ValueObjectDefinition {
        name: "Email".to_string(),
        inner_type: "String".to_string(),
        ..Default::default()
    }];
    // Since 12.0 a project ships no `shared.rs`: the first shared VO creates it.
    assert!(!dir.join("nucleo/src/lib.rs").exists());

    scaffold::run("User", &dir, false, std::slice::from_ref(&email), &vos).unwrap();
    scaffold::run("Account", &dir, false, &[email], &vos).unwrap();

    assert!(!dir.join("contextos/shared/dominio/src/mod.rs").exists());
    let shared = read(&dir, "nucleo/src/lib.rs");
    assert!(!shared.contains("repository_error"));
    assert_eq!(shared.matches("pub mod errores;").count(), 1);
    assert_eq!(shared.matches("pub mod valores;").count(), 1);
    assert!(dir.join("nucleo/src/valores.rs").exists());
    let manifest = read(&dir, "contextos/user/dominio/Cargo.toml");
    assert!(
        manifest.contains("nucleo = { workspace = true }"),
        "{manifest}"
    );

    cleanup(&dir);
}

#[test]
fn postgres_writes_log_a_callers_conflict_as_a_warning_and_the_rest_as_an_error() {
    // 27.10: a duplicate or a missing reference ends as a 409 / 422 — the caller's doing, not the
    // server's — and logged as ERROR it would page someone in production.
    // The repository and the unit of work share one closure for every statement of the write.
    for template in [
        include_str!("../templates/infrastructure/repository_pg_crud.tera"),
        include_str!("../templates/infrastructure/unit_of_work_pg.tera"),
    ] {
        let save = &template[template.find("async fn guardar").unwrap()..];
        let save = &save[..save.find("Ok(())").unwrap()];
        assert!(
            save.contains("{% include \"infrastructure/guardar_rechazado.tera\" %}"),
            "{save}"
        );
        assert!(save.contains(".map_err(rechazado)?;"), "{save}");
    }
    for (name, save) in [
        (
            "repository and unit of work",
            include_str!("../templates/infrastructure/guardar_rechazado.tera"),
        ),
        ("user repository", {
            let template = include_str!("../templates/auth/user_repository_pg.tera");
            let save = &template[template.find("async fn guardar").unwrap()..];
            &save[..save.find("Ok(())").unwrap()]
        }),
    ] {
        assert!(
            save.contains(
                "ErrorRepositorio::Duplicado | ErrorRepositorio::ReferenciaInexistente(_) => {\n                    tracing::warn!(error = %e, \"guardar rechazado\")"
            ),
            "{name}:\n{save}"
        );
        assert!(
            save.contains("_ => tracing::error!(error = %e, \"guardar falló\"),"),
            "{name}:\n{save}"
        );
    }
}
