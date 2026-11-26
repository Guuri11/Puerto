use super::*;

// ── puerto generar dominio / application / repository / presentation ─────

#[test]
fn generate_domain_creates_domain_files_and_mother() {
    let dir = temp_dir("gen_domain");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    scaffold::run_generate_domain("Artilugio", &output, &[]).unwrap();

    assert!(
        output
            .join("contextos/artilugio/dominio/src/modelo.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/dominio/src/errores.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/dominio/src/repositorio.rs")
            .exists()
    );
    // The use cases — contract and implementation — are the application crate's.
    assert!(!output.join("contextos/artilugio/aplicacion").exists());
    assert!(
        output
            .join("contextos/artilugio/dominio/src/pruebas/madres.rs")
            .exists()
    );

    let lib = fs::read_to_string(output.join("contextos/artilugio/dominio/src/lib.rs")).unwrap();
    assert!(lib.contains("pub mod modelo;"), "{lib}");
    assert!(lib.contains("pub mod madres;"), "{lib}");

    let toml = fs::read_to_string(output.join("puerto.toml")).unwrap();
    assert!(toml.contains("Artilugio"));

    cleanup(&dir);
}

// ── T-06: `generate domain` accepts typed fields ──────────────────────────

#[test]
fn generate_domain_writes_cli_fields_into_model_and_manifest() {
    let dir = temp_dir("gen_domain_fields");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    let fields = vec![
        puerto_toml::parse_field_arg("amount:i64").unwrap(),
        puerto_toml::parse_field_arg("status:Status:enum:Draft/Paid").unwrap(),
    ];
    scaffold::run_generate_domain("Factura", &output, &fields).unwrap();

    let model = fs::read_to_string(output.join("contextos/factura/dominio/src/modelo.rs")).unwrap();
    assert!(model.contains("pub amount: i64"), "got:\n{model}");
    assert!(model.contains("pub status: Status"), "got:\n{model}");

    // The manifest is what makes the *later* layered commands field-aware.
    let config = puerto_toml::read(&output).unwrap();
    let factura = config
        .entity
        .iter()
        .find(|e| e.name == "Factura")
        .expect("Factura in puerto.toml");
    let names: Vec<&str> = factura.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["amount", "status"]);

    cleanup(&dir);
}

#[test]
fn generate_domain_fields_reach_the_later_layers() {
    // The whole point of persisting fields in `generate domain`: application, repository and
    // presentation all read them back from puerto.toml. They used to be written as `vec![]`, so
    // the entire domain-first workflow could only ever produce the default `name: String`.
    let dir = temp_dir("gen_domain_fields_layers");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    let fields = vec![puerto_toml::parse_field_arg("amount:i64").unwrap()];
    scaffold::run_generate_domain("Factura", &output, &fields).unwrap();
    scaffold::run_generate_application("Factura", &output, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_repository("Factura", &output, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_presentation("Factura", &output, OverwritePolicy::Ask).unwrap();

    let impl_rs =
        fs::read_to_string(output.join("contextos/factura/aplicacion/src/crear_factura.rs"))
            .unwrap();
    assert!(impl_rs.contains("amount"), "got:\n{impl_rs}");

    let dto = fs::read_to_string(output.join("contextos/factura/rest/src/dto.rs")).unwrap();
    assert!(dto.contains("pub amount: i64"), "got:\n{dto}");

    cleanup(&dir);
}

#[test]
fn generate_domain_rejects_conflicting_value_object_types() {
    let dir = temp_dir("gen_domain_vo_conflict");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    let fields = vec![
        puerto_toml::parse_field_arg("a:Code:String").unwrap(),
        puerto_toml::parse_field_arg("b:Code:i64").unwrap(),
    ];
    let result = scaffold::run_generate_domain("Factura", &output, &fields);

    assert!(result.is_err());
    assert!(
        result.unwrap_err().to_string().contains("Code"),
        "error should name the conflicting value object"
    );

    cleanup(&dir);
}

#[test]
fn generate_application_creates_use_case_impls() {
    let dir = temp_dir("gen_application");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    scaffold::run_generate_domain("Artilugio", &output, &[]).unwrap();
    scaffold::run_generate_application("Artilugio", &output, OverwritePolicy::Ask).unwrap();

    assert!(
        output
            .join("contextos/artilugio/aplicacion/src/crear_artilugio.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/aplicacion/src/obtener_artilugio.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/aplicacion/src/listar_artilugios.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/aplicacion/src/actualizar_artilugio.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/aplicacion/src/borrar_artilugio.rs")
            .exists()
    );

    let lib = fs::read_to_string(output.join("contextos/artilugio/aplicacion/src/lib.rs")).unwrap();
    assert!(lib.contains("pub mod crear_artilugio;"), "{lib}");

    cleanup(&dir);
}

#[test]
fn generate_application_errors_without_prior_domain() {
    let dir = temp_dir("gen_app_no_domain");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    let result = scaffold::run_generate_application("Ghost", &output, OverwritePolicy::Ask);
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("no está en puerto.toml")
    );

    cleanup(&dir);
}

#[test]
fn generate_repository_creates_infra_files() {
    let dir = temp_dir("gen_repository");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    scaffold::run_generate_domain("Artilugio", &output, &[]).unwrap();
    scaffold::run_generate_repository("Artilugio", &output, OverwritePolicy::Ask).unwrap();

    assert!(
        output
            .join("contextos/artilugio/infraestructura/src/repositorio.rs")
            .exists()
    );
    let repo =
        fs::read_to_string(output.join("contextos/artilugio/infraestructura/src/repositorio.rs"))
            .unwrap();
    assert!(repo.contains("RepositorioArtilugioEnMemoria"));

    cleanup(&dir);
}

#[test]
fn generate_presentation_creates_all_files_and_regenerates_bootstrap() {
    let dir = temp_dir("gen_presentation");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    scaffold::run_generate_domain("Artilugio", &output, &[]).unwrap();
    scaffold::run_generate_application("Artilugio", &output, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_repository("Artilugio", &output, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_presentation("Artilugio", &output, OverwritePolicy::Ask).unwrap();

    assert!(output.join("contextos/artilugio/rest/src/lib.rs").exists());
    assert!(
        output
            .join("contextos/artilugio/rest/src/rutas.rs")
            .exists()
    );
    assert!(output.join("contextos/artilugio/rest/src/dto.rs").exists());
    assert!(
        output
            .join("contextos/artilugio/rest/src/respuestas.rs")
            .exists()
    );
    assert!(
        output
            .join("contextos/artilugio/rest/src/errores.rs")
            .exists()
    );

    let bootstrap = wiring(&output);
    assert!(bootstrap.contains("ApiArtilugio"));

    cleanup(&dir);
}

#[test]
fn should_refuse_the_api_until_the_application_crate_exists() {
    // The routes hold the use cases' traits, which live in the application crate (ADR-0023 § 4):
    // written right after `domain`, the REST crate named a crate that does not exist and the
    // workspace stopped loading.
    let dir = temp_dir("gen_presentation_api_first");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();
    scaffold::run_generate_domain("Artilugio", &output, &[]).unwrap();

    // Act
    let err = scaffold::run_generate_presentation("Artilugio", &output, OverwritePolicy::Ask)
        .unwrap_err()
        .to_string();

    // Assert
    assert!(err.contains("puerto generar aplicacion Artilugio"), "{err}");
    assert!(!output.join("contextos/artilugio/rest").exists());

    cleanup(&dir);
}

#[test]
fn should_write_the_api_but_not_the_wiring_before_the_repository() {
    // `bootstrap.rs` and `cableado` also name the repository adapter: rewritten without it, the
    // project stopped compiling while the command printed "All layers wired".
    let dir = temp_dir("gen_presentation_before_repo");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();
    scaffold::run_generate_domain("Artilugio", &output, &[]).unwrap();
    scaffold::run_generate_application("Artilugio", &output, OverwritePolicy::Ask).unwrap();
    let before = wiring(&output);

    // Act
    scaffold::run_generate_presentation("Artilugio", &output, OverwritePolicy::Ask).unwrap();

    // Assert
    assert!(
        output
            .join("contextos/artilugio/rest/src/rutas.rs")
            .exists()
    );
    assert_eq!(
        wiring(&output),
        before,
        "the wiring waits for the repository"
    );

    cleanup(&dir);
}

#[test]
fn generate_presentation_errors_without_prior_domain() {
    let dir = temp_dir("gen_pres_no_domain");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    let result = scaffold::run_generate_presentation("Ghost", &output, OverwritePolicy::Ask);
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("no está en puerto.toml")
    );

    cleanup(&dir);
}

#[test]
fn generate_scaffold_includes_object_mother() {
    let dir = temp_dir("scaffold_with_mother");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();

    scaffold::run("Artilugio", &output, false, &[], &[]).unwrap();

    assert!(
        output
            .join("contextos/artilugio/dominio/src/pruebas/madres.rs")
            .exists()
    );
    let mother =
        fs::read_to_string(output.join("contextos/artilugio/dominio/src/pruebas/madres.rs"))
            .unwrap();
    assert!(mother.contains("MadreArtilugio"));
    assert!(mother.contains("pub fn aleatorio()"));

    cleanup(&dir);
}

// ── Fase 33.1: the per-layer commands do not overwrite without --forzar ──

/// A scaffolded `Artilugio` with `// a mano` appended to one file of each layer.
fn scaffolded_with_hand_edits(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();
    scaffold::run_scaffold("Artilugio", &output, &[], OverwritePolicy::Ask).unwrap();
    for file in [
        "contextos/artilugio/aplicacion/src/crear_artilugio.rs",
        "contextos/artilugio/infraestructura/src/repositorio.rs",
        "contextos/artilugio/rest/src/rutas.rs",
    ] {
        let path = output.join(file);
        let content = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{content}\n// a mano\n")).unwrap();
    }
    (dir, output)
}

type LayerCommand = fn(&str, &Path, OverwritePolicy) -> Result<(), Box<dyn std::error::Error>>;

fn keeps_hand_edit(output: &Path, file: &str) -> bool {
    fs::read_to_string(output.join(file))
        .unwrap()
        .contains("// a mano")
}

#[test]
fn should_refuse_to_overwrite_a_layer_changed_by_hand_without_forzar() {
    // Arrange
    let (dir, output) = scaffolded_with_hand_edits("layer_guard_refuses");
    let cases: [(&str, LayerCommand); 3] = [
        (
            "contextos/artilugio/aplicacion/src/crear_artilugio.rs",
            scaffold::run_generate_application,
        ),
        (
            "contextos/artilugio/infraestructura/src/repositorio.rs",
            scaffold::run_generate_repository,
        ),
        (
            "contextos/artilugio/rest/src/rutas.rs",
            scaffold::run_generate_presentation,
        ),
    ];

    for (file, command) in cases {
        // Act
        let err = command("Artilugio", &output, OverwritePolicy::Ask)
            .unwrap_err()
            .to_string();

        // Assert
        assert!(err.contains("--forzar"), "{file}: {err}");
        assert!(keeps_hand_edit(&output, file), "{file} was overwritten");
    }

    cleanup(&dir);
}

#[test]
fn should_overwrite_a_layer_changed_by_hand_with_forzar() {
    // Arrange
    let (dir, output) = scaffolded_with_hand_edits("layer_guard_forced");

    // Act
    scaffold::run_generate_application("Artilugio", &output, OverwritePolicy::Force).unwrap();
    scaffold::run_generate_repository("Artilugio", &output, OverwritePolicy::Force).unwrap();
    scaffold::run_generate_presentation("Artilugio", &output, OverwritePolicy::Force).unwrap();

    // Assert
    for file in [
        "contextos/artilugio/aplicacion/src/crear_artilugio.rs",
        "contextos/artilugio/infraestructura/src/repositorio.rs",
        "contextos/artilugio/rest/src/rutas.rs",
    ] {
        assert!(!keeps_hand_edit(&output, file), "{file} was not rewritten");
    }

    cleanup(&dir);
}

#[test]
fn should_not_suggest_rewriting_the_layer_when_one_of_its_files_was_deleted() {
    // `validar` used to answer a deleted use case with `generar aplicacion`, which rewrote every
    // other use case of the layer.
    let dir = temp_dir("drift_deleted_use_case");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("myapp", &dir).unwrap();
    scaffold::run_scaffold("Artilugio", &output, &[], OverwritePolicy::Ask).unwrap();
    fs::remove_file(output.join("contextos/artilugio/aplicacion/src/borrar_artilugio.rs")).unwrap();

    // Act
    let config = puerto_toml::read(&output).unwrap();
    let lines = crate::generators::consistency::drift_lines(
        &crate::generators::consistency::missing_entity_files(&output, &config),
    );

    // Assert
    let line = lines.join("\n");
    assert!(!line.contains("generar aplicacion"), "{line}");
    assert!(line.contains("casos_de_uso"), "{line}");
    assert!(line.contains("puerto generar bootstrap"), "{line}");

    cleanup(&dir);
}
