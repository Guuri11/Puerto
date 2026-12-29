// Phase 20: what canasta (a basketball league built with Puerto 0.20) found missing.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// ── 20.7: a unique over several fields ───────────────────────────────────────

fn linea_fields() -> Vec<puerto_toml::Field> {
    vec![
        puerto_toml::parse_field_arg("jugador:String").unwrap(),
        puerto_toml::parse_field_arg("partido:String").unwrap(),
        puerto_toml::parse_field_arg("faltas:i64").unwrap(),
        puerto_toml::parse_field_arg("nota:opt:String").unwrap(),
        puerto_toml::parse_field_arg("motivos:vec:String").unwrap(),
    ]
}

fn scaffold_linea(name: &str, db: bool, shape: &scaffold::EntityShape) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("liga".into()), db, &dir).unwrap();
    scaffold::run_scaffold_with_options(
        "Linea",
        &output,
        &linea_fields(),
        OverwritePolicy::Ask,
        &scaffold::ScaffoldAccess::default(),
        shape,
    )
    .unwrap();
    (dir, output)
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn unique_shape(groups: &[&str]) -> scaffold::EntityShape {
    scaffold::EntityShape::from_args(&strings(groups), &[], &[])
}

fn order_shape(keys: &[&str]) -> scaffold::EntityShape {
    scaffold::EntityShape::from_args(&[], &strings(keys), &[])
}

#[test]
fn scaffold_records_a_unique_group_in_puerto_toml() {
    let (dir, output) = scaffold_linea(
        "canasta_unique_toml",
        false,
        &unique_shape(&["jugador,partido"]),
    );

    let config = puerto_toml::read(&output).unwrap();
    let linea = config.entity.iter().find(|e| e.name == "Linea").unwrap();
    assert_eq!(
        linea.uniques,
        vec![vec!["jugador".to_string(), "partido".to_string()]]
    );
    let toml = read(&output, "puerto.toml");
    assert!(toml.contains("unicos = [["), "{toml}");

    // A re-scaffold without --unico keeps what the block says.
    scaffold::run_scaffold("Linea", &output, &[], OverwritePolicy::Force).unwrap();
    let config = puerto_toml::read(&output).unwrap();
    let linea = config.entity.iter().find(|e| e.name == "Linea").unwrap();
    assert_eq!(linea.uniques.len(), 1);
    cleanup(&dir);
}

#[test]
fn validation_rejects_unique_groups_that_cannot_be_an_index() {
    let entity = |groups: &[&[&str]]| puerto_toml::Entity {
        name: "Linea".into(),
        fields: linea_fields(),
        uniques: groups
            .iter()
            .map(|g| g.iter().map(|f| f.to_string()).collect())
            .collect(),
        ..Default::default()
    };
    let errors_of = |groups: &[&[&str]]| crate::validation::validate_entity_shape(&entity(groups));

    assert!(errors_of(&[&["jugador", "partido"]]).is_empty());
    for (groups, expected) in [
        (&[&["jugador"][..]][..], "al menos dos"),
        (&[&["jugador", "equipo"][..]][..], "'equipo' no es un campo"),
        (&[&["jugador", "jugador"][..]][..], "'jugador' dos veces"),
        (&[&["jugador", "nota"][..]][..], "'nota'"),
        (
            &[&["jugador", "partido"][..], &["partido", "jugador"][..]][..],
            "dos veces",
        ),
    ] {
        let errors = errors_of(groups);
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{groups:?}: {errors:?}"
        );
    }
}

#[test]
fn scaffold_refuses_a_unique_group_naming_an_unknown_field_and_writes_nothing() {
    let dir = temp_dir("canasta_unique_refused");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("liga".into()), false, &dir).unwrap();

    let err = scaffold::run_scaffold_with_options(
        "Linea",
        &output,
        &linea_fields(),
        OverwritePolicy::Ask,
        &scaffold::ScaffoldAccess::default(),
        &unique_shape(&["jugador,equipo"]),
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("'equipo' no es un campo"), "{err}");
    assert!(!output.join("contextos/linea").exists());
    assert!(!read(&output, "puerto.toml").contains("Linea"));
    cleanup(&dir);
}

// ── 20.8: the order of a list ─────────────────────────────────────────────────

#[test]
fn scaffold_records_the_order_and_keeps_the_uniques_it_was_not_given() {
    let (dir, output) = scaffold_linea(
        "canasta_order_toml",
        false,
        &scaffold::EntityShape::from_args(
            &strings(&["jugador,partido"]),
            &strings(&["-faltas"]),
            &[],
        ),
    );
    let linea = |output: &Path| {
        puerto_toml::read(output)
            .unwrap()
            .entity
            .into_iter()
            .find(|e| e.name == "Linea")
            .unwrap()
    };
    assert_eq!(linea(&output).order, strings(&["-faltas"]));

    // Only --orden: the uniques stay; nothing: both stay.
    scaffold::run_scaffold_with_options(
        "Linea",
        &output,
        &[],
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
        &order_shape(&["jugador", "-faltas"]),
    )
    .unwrap();
    assert_eq!(linea(&output).order, strings(&["jugador", "-faltas"]));
    assert_eq!(linea(&output).uniques.len(), 1);
    scaffold::run_scaffold("Linea", &output, &[], OverwritePolicy::Force).unwrap();
    assert_eq!(linea(&output).order.len(), 2);
    cleanup(&dir);
}

#[test]
fn validation_rejects_an_order_that_names_no_sortable_field() {
    let mut fields = linea_fields();
    fields.push(puerto_toml::parse_field_arg("acta:fichero").unwrap());
    let entity = |keys: &[&str]| puerto_toml::Entity {
        name: "Linea".into(),
        fields: fields.clone(),
        use_cases: strings(&["obtener_linea", "actualizar_linea"]),
        order: strings(keys),
        ..Default::default()
    };
    let errors_of = |keys: &[&str]| crate::validation::validate_entity_shape(&entity(keys));

    assert!(errors_of(&["-faltas", "jugador"]).is_empty());
    // 52.4: the rows without a value go last.
    assert!(errors_of(&["nota"]).is_empty());
    for (keys, expected) in [
        (&["equipo"][..], "'equipo' no es un campo"),
        (&["faltas", "-faltas"][..], "'faltas' dos veces"),
        (&["motivos"][..], "'motivos' es un"),
        (&["acta"][..], "'acta' es un"),
        (&["-"][..], "'-'"),
    ] {
        let errors = errors_of(keys);
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{keys:?}: {errors:?}"
        );
    }
}

#[test]
fn the_order_reaches_postgres_and_the_in_memory_repository() {
    let shape = order_shape(&["-faltas", "jugador"]);
    let (dir, output) = scaffold_linea("canasta_order_pg", true, &shape);
    let pg = read(
        &output,
        "contextos/linea/infraestructura/src/repositorio.rs",
    );
    assert!(
        pg.contains("ORDER BY faltas DESC, jugador, creado_en DESC, id LIMIT $1 OFFSET $2"),
        "{pg}"
    );
    cleanup(&dir);

    let (dir, output) = scaffold_linea("canasta_order_memory", false, &shape);
    let memory = read(
        &output,
        "contextos/linea/infraestructura/src/repositorio.rs",
    );
    let compact: String = memory.split_whitespace().collect();
    assert!(
        compact.contains(
            "a.faltas.cmp(&b.faltas).reverse().then_with(||a.jugador.cmp(&b.jugador)).then_with(||b.creado_en.cmp(&a.creado_en))"
        ),
        "{memory}"
    );
    cleanup(&dir);
}

// ── 20.9: a private field ─────────────────────────────────────────────────────

/// An OIDC project with `Jugador { nombre, email (private) }`, its reads public.
fn jugador_with_private_email(name: &str, private: &[&str]) -> Result<(PathBuf, PathBuf), String> {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = crate::commands::new::new_project(
        Some("liga".into()),
        crate::commands::new::NewOptions {
            auth: Some("oidc".into()),
            no_web: true,
            no_demo: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    let fields = vec![
        puerto_toml::parse_field_arg("nombre:String").unwrap(),
        puerto_toml::parse_field_arg("email:String").unwrap(),
        puerto_toml::parse_field_arg("dorsal:i64").unwrap(),
    ];
    scaffold::run_scaffold_with_options(
        "Jugador",
        &output,
        &fields,
        OverwritePolicy::Ask,
        &scaffold::ScaffoldAccess::from_args(
            &strings(&["listar_jugadores", "obtener_jugador"]),
            &[],
        )
        .unwrap(),
        &scaffold::EntityShape::from_args(&[], &[], &strings(private)),
    )
    .map_err(|e| e.to_string())?;
    Ok((dir, output))
}

#[test]
fn a_private_field_must_be_text_and_needs_an_auth_project() {
    let err = jugador_with_private_email("canasta_private_number", &["dorsal"]).unwrap_err();
    assert!(err.contains("privado: 'dorsal'"), "{err}");
    let err = jugador_with_private_email("canasta_private_unknown", &["telefono"]).unwrap_err();
    assert!(err.contains("'telefono' no es un campo"), "{err}");

    let dir = temp_dir("canasta_private_no_auth");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project_non_interactive(Some("liga".into()), false, &dir).unwrap();
    let err = scaffold::run_scaffold_with_options(
        "Linea",
        &output,
        &linea_fields(),
        OverwritePolicy::Ask,
        &scaffold::ScaffoldAccess::default(),
        &scaffold::EntityShape::from_args(&[], &[], &strings(&["jugador"])),
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("auth"), "{err}");
    cleanup(&dir);
}

#[test]
fn validation_rejects_a_private_field_that_is_not_free_text() {
    let entity = |arg: &str| puerto_toml::Entity {
        name: "Jugador".into(),
        fields: vec![puerto_toml::Field {
            private: true,
            ..puerto_toml::parse_field_arg(arg).unwrap()
        }],
        ..Default::default()
    };

    assert!(crate::validation::validate_entity_shape(&entity("email:Email:String")).is_empty());
    for arg in [
        "puesto:Puesto:enum:Base/Pivot",
        "equipo_id:ref:Equipo",
        "dorsal:i64",
    ] {
        let errors = crate::validation::validate_entity_shape(&entity(arg));
        assert!(
            errors.iter().any(|e| e.contains("privado:")),
            "{arg}: {errors:?}"
        );
    }
}
