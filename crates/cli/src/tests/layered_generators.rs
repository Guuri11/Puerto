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

// ── Fase 47: an entity whose layers are not all there ─────────────────────

const LAYERS: [(&str, LayerCommand); 4] = [
    ("aplicacion", scaffold::run_generate_application),
    ("repositorio", scaffold::run_generate_repository),
    ("presentacion", scaffold::run_generate_presentation),
    ("web", scaffold::run_generate_web),
];

/// Generates the layers `names` of `entity`, in that order.
fn generate_layers(entity: &str, names: &[&str], output: &Path) {
    for name in names {
        let (_, command) = LAYERS.iter().find(|(layer, _)| layer == name).unwrap();
        command(entity, output, OverwritePolicy::Ask).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// A project with everything the wiring depends on: Postgres, events, auth and `web/`.
fn full_project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let options = crate::commands::new::NewOptions {
        db: true,
        events: Some("db".into()),
        auth: Some("local".into()),
        no_portada: true,
        ..Default::default()
    };
    // The same name in every directory: it is in the files.
    let output =
        crate::commands::new::new_project(Some("capas".into()), options, Some(dir.clone()))
            .unwrap();
    (dir, output)
}

/// Every file of a project, without the timestamp its migrations start with and with the root
/// manifest's lines sorted: each crate is declared there as it is written.
fn files_of(output: &Path) -> crate::tree::Snapshot {
    crate::tree::snapshot(output)
        .unwrap()
        .into_iter()
        .map(|(path, content)| {
            let name = path.file_name().unwrap().to_string_lossy();
            let name = name.trim_start_matches(|c: char| c.is_ascii_digit());
            let mut content = content;
            if path == Path::new("Cargo.toml") {
                let mut lines: Vec<&[u8]> = content.split(|b| *b == b'\n').collect();
                lines.sort();
                content = lines.join(&b'\n');
            }
            (path.with_file_name(name), content)
        })
        .collect()
}

/// Whether anything the compiler reads outside its own context names `snake`.
fn is_named(output: &Path, snake: &str) -> bool {
    [
        "presentacion/cableado/Cargo.toml",
        "presentacion/cableado/src/lib.rs",
        "presentacion/api/Cargo.toml",
        "presentacion/api/src/generado/bootstrap.rs",
        "web/src/generado/dependencias.ts",
        "web/src/generado/rutas.tsx",
    ]
    .iter()
    .any(|file| {
        fs::read_to_string(output.join(file))
            .unwrap()
            .to_lowercase()
            .contains(snake)
    })
}

fn report(output: &Path) -> validate::Report {
    validate::report(output).unwrap()
}

#[test]
fn should_write_what_scaffold_writes_when_the_layers_come_one_by_one_in_any_order() {
    // Repository after presentation: nothing wired the entity, and nothing said so.
    let fields = [
        puerto_toml::parse_field_arg("nombre:String").unwrap(),
        puerto_toml::parse_field_arg("estado:Estado:enum:Activa/Cerrada").unwrap(),
    ];
    let (dir, scaffolded) = full_project("layers_scaffold");
    scaffold::run_scaffold("Lista", &scaffolded, &fields, OverwritePolicy::Ask).unwrap();
    let expected = files_of(&scaffolded);
    cleanup(&dir);

    for (project, order) in [
        (
            "layers_in_order",
            ["aplicacion", "repositorio", "presentacion", "web"],
        ),
        (
            "layers_repository_last",
            ["aplicacion", "presentacion", "web", "repositorio"],
        ),
    ] {
        let (dir, output) = full_project(project);
        scaffold::run_generate_domain("Lista", &output, &fields).unwrap();
        generate_layers("Lista", &order, &output);

        let changes = crate::tree::changes(&expected, &files_of(&output));
        assert!(changes.is_empty(), "{order:?}: {changes:?}");
        assert!(report(&output).valid, "{order:?}");
        cleanup(&dir);
    }
}

#[test]
fn should_not_wire_an_entity_until_its_layers_are_there() {
    // Each of these rewrote the wiring with crates that do not exist: Cargo loaded nothing.
    let (dir, output) = full_project("half_written_not_wired");
    scaffold::run_generate_domain("Factura", &output, &[]).unwrap();

    scaffold::run_scaffold("Producto", &output, &[], OverwritePolicy::Ask).unwrap();
    assert!(!is_named(&output, "factura"), "after scaffolding another");
    assert!(is_named(&output, "producto"));

    generate_layers("Factura", &["aplicacion"], &output);
    scaffold::run_use_case("Factura", "archivar_factura", &output).unwrap();
    assert!(!is_named(&output, "factura"), "after a use case");
    crate::generators::events::run_generate_event("Factura", "archivada", &output).unwrap();
    assert!(!is_named(&output, "factura"), "after an event");
    scaffold::run_bootstrap_command(&output, false).unwrap();
    assert!(!is_named(&output, "factura"), "after generar bootstrap");

    // The use case written meanwhile is wired with the rest.
    generate_layers("Factura", &["repositorio", "presentacion"], &output);
    assert!(wiring(&output).contains("archivar_factura: casos::archivar_factura(&dependencias)"));
    let routes = fs::read_to_string(output.join("web/src/generado/rutas.tsx")).unwrap();
    assert!(!routes.contains("lista-factura"), "its screens are missing");

    cleanup(&dir);
}

#[test]
fn should_keep_an_entity_wired_when_one_of_its_files_is_deleted() {
    // Unwired, its routes would be gone from the API with everything compiling.
    let (dir, output) = full_project("wired_stays_wired");
    scaffold::run_scaffold("Lista", &output, &[], OverwritePolicy::Ask).unwrap();
    let before = wiring(&output);
    fs::remove_dir_all(output.join("contextos/lista/rest")).unwrap();

    crate::generators::bootstrap::regenerate_bootstrap(&output).unwrap();

    assert_eq!(wiring(&output), before);
    let report = report(&output);
    assert!(!report.valid);
    assert!(
        report.errors.join("\n").contains("contextos/lista/rest"),
        "{:?}",
        report.errors
    );

    cleanup(&dir);
}

#[test]
fn should_warn_of_a_half_written_entity_and_name_its_next_layer() {
    let (dir, output) = full_project("half_written_warns");
    scaffold::run_generate_domain("Lista", &output, &[]).unwrap();

    for (layer, missing) in [
        ("aplicacion", "aplicacion, repositorio, presentacion y web"),
        ("presentacion", "repositorio, presentacion y web"),
        ("repositorio", "repositorio y web"),
        ("web", "web"),
    ] {
        let report = report(&output);
        assert!(report.valid, "before {layer}: {:?}", report.errors);
        let warnings = report.warnings.join("\n");
        assert!(
            warnings.contains(&format!("falta generar {missing}.")),
            "before {layer}: {warnings}"
        );
        let next = missing.split([',', ' ']).next().unwrap();
        assert!(
            warnings.contains(&format!("puerto generar {next} Lista")),
            "before {layer}: {warnings}"
        );
        generate_layers("Lista", &[layer], &output);
    }
    let report = report(&output);
    assert!(
        report.valid && report.warnings.is_empty(),
        "{:?}",
        report.warnings
    );

    cleanup(&dir);
}

#[test]
fn should_fail_validation_when_a_whole_entity_is_not_wired() {
    // What 0.35 left behind: every layer written, and an API without its routes.
    let (dir, output) = full_project("whole_not_wired");
    let generated = [
        "presentacion/cableado/src/lib.rs",
        "presentacion/api/src/generado/bootstrap.rs",
        "web/src/generado/rutas.tsx",
    ];
    let before = generated.map(|f| fs::read_to_string(output.join(f)).unwrap());
    scaffold::run_scaffold("Lista", &output, &[], OverwritePolicy::Ask).unwrap();
    for (file, content) in generated.iter().zip(before) {
        fs::write(output.join(file), content).unwrap();
    }

    let errors = report(&output).errors;

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("Lista"), "{errors:?}");
    assert!(errors[0].contains("puerto generar bootstrap"), "{errors:?}");
    scaffold::run_bootstrap_command(&output, false).unwrap();
    assert!(report(&output).valid);

    cleanup(&dir);
}

#[test]
fn should_refuse_a_use_case_before_the_application_layer_without_writing_anything() {
    // It failed half way: declared in puerto.toml, in a directory with no Cargo.toml.
    let (dir, output) = full_project("use_case_before_application");
    scaffold::run_generate_domain("Lista", &output, &[]).unwrap();
    let before = files_of(&output);

    let err = scaffold::run_use_case("Lista", "archivar_lista", &output)
        .unwrap_err()
        .to_string();

    assert!(err.contains("puerto generar aplicacion Lista"), "{err}");
    assert!(crate::tree::changes(&before, &files_of(&output)).is_empty());

    cleanup(&dir);
}

#[test]
fn should_leave_a_field_added_before_the_repository_to_its_create_table() {
    // The ALTER TABLE ran before the CREATE TABLE, which has the column already.
    let (dir, output) = full_project("field_before_repository");
    scaffold::run_generate_domain("Lista", &output, &[]).unwrap();
    let field = puerto_toml::parse_field_arg("nota:opt:String").unwrap();

    crate::generators::add_field::run_add_fields(
        "Lista",
        &output,
        &[field],
        &scaffold::EntityShape::default(),
    )
    .unwrap();
    generate_layers("Lista", &["aplicacion", "repositorio"], &output);

    let migrations: Vec<(PathBuf, Vec<u8>)> = files_of(&output)
        .into_iter()
        .filter(|(path, _)| path.to_string_lossy().contains("lista"))
        .filter(|(path, _)| path.starts_with("migraciones"))
        .collect();
    assert_eq!(migrations.len(), 1, "{migrations:?}");
    assert!(String::from_utf8_lossy(&migrations[0].1).contains("nota TEXT"));

    cleanup(&dir);
}

#[test]
fn should_write_what_scaffold_writes_when_two_related_entities_grow_at_once() {
    // The screens of Cliente imported a link to create a Pedido that nobody had written yet.
    let pedido = [
        puerto_toml::parse_field_arg("total:i64").unwrap(),
        puerto_toml::parse_field_arg("cliente_id:ref:Cliente").unwrap(),
    ];
    let (dir, scaffolded) = full_project("layers_related_scaffold");
    scaffold::run_scaffold("Cliente", &scaffolded, &[], OverwritePolicy::Ask).unwrap();
    scaffold::run_scaffold("Pedido", &scaffolded, &pedido, OverwritePolicy::Ask).unwrap();
    let expected = files_of(&scaffolded);
    cleanup(&dir);

    let (dir, output) = full_project("layers_related");
    scaffold::run_generate_domain("Cliente", &output, &[]).unwrap();
    let err = scaffold::run_generate_domain("Pedido", &output, &pedido)
        .unwrap_err()
        .to_string();
    assert!(err.contains("puerto generar repositorio Cliente"), "{err}");
    generate_layers("Cliente", &["repositorio"], &output);
    scaffold::run_generate_domain("Pedido", &output, &pedido).unwrap();
    generate_layers("Cliente", &["aplicacion", "presentacion", "web"], &output);
    let link = "web/src/contextos/pedido/contenedores/enlace-crear-pedido.tsx";
    let detail = "web/src/contextos/cliente/contenedores/detalle-cliente.tsx";
    let detail = fs::read_to_string(output.join(detail)).unwrap();
    assert!(!output.join(link).exists() && !detail.contains("enlace-crear-pedido"));
    generate_layers(
        "Pedido",
        &["aplicacion", "repositorio", "presentacion", "web"],
        &output,
    );

    let changes = crate::tree::changes(&expected, &files_of(&output));
    assert!(changes.is_empty(), "{changes:?}");
    cleanup(&dir);
}
