//! Fase 51: several entities in one context, each in a module of its crates (ADR-0043). What they
//! are and that they compile, in the `contexts*` scenarios of the matrix; here, what each command
//! keeps, and what is refused.
use super::*;
use crate::commands::new::{NewOptions, new_project};
use generated_output::project_tree;
use std::collections::BTreeMap;

fn project(name: &str, db: bool) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            db,
            no_db: !db,
            no_web: true,
            no_portada: true,
            no_demo: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

fn fields(args: &[&str]) -> Vec<puerto_toml::Field> {
    args.iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect()
}

fn context(name: Option<&str>) -> scaffold::EntityShape {
    scaffold::EntityShape::default().with_context(name.map(str::to_string))
}

fn scaffold_in(
    output: &Path,
    entity: &str,
    context_name: Option<&str>,
    args: &[&str],
) -> Result<(), String> {
    scaffold::run_scaffold_with_options(
        entity,
        output,
        &fields(args),
        OverwritePolicy::Force,
        &scaffold::ScaffoldAccess::default(),
        &context(context_name),
    )
    .map_err(|e| e.to_string())?;
    crate::generators::format::format_project(output).map_err(|e| e.to_string())
}

/// `Pedido`, and `LineaPedido` in its context.
fn order_project(name: &str, db: bool) -> (PathBuf, PathBuf) {
    let (dir, output) = project(name, db);
    scaffold_in(
        &output,
        "Pedido",
        None,
        &["titulo:String", "estado:Estado:enum:Abierto/Cerrado"],
    )
    .unwrap();
    scaffold_in(
        &output,
        "LineaPedido",
        Some("pedido"),
        &["pedido_id:ref:Pedido", "cantidad:i64"],
    )
    .unwrap();
    (dir, output)
}

fn edit(output: &Path, path: &str, change: impl FnOnce(String) -> String) {
    let path = output.join(path);
    let src = fs::read_to_string(&path).unwrap();
    fs::write(&path, change(src)).unwrap();
}

/// The crates of the context are of its two entities: the second one cannot take them for its own.
#[test]
fn another_entity_keeps_what_was_written_by_hand_in_the_crates_of_the_context() {
    let (dir, output) = project("contexts_hand_edits", false);
    scaffold_in(&output, "Cliente", None, &["nombre:String"]).unwrap();
    scaffold_in(&output, "Pedido", None, &["titulo:String"]).unwrap();
    for layer in ["dominio", "aplicacion", "infraestructura", "rest"] {
        edit(
            &output,
            &format!("contextos/pedido/{layer}/Cargo.toml"),
            |s| {
                s.replacen(
                    "[dependencies]\n",
                    "[dependencies]\n# a mano\nserde_json = { workspace = true }\n",
                    1,
                )
            },
        );
        edit(
            &output,
            &format!("contextos/pedido/{layer}/src/lib.rs"),
            |s| format!("//! Escrito a mano.\n\n{s}"),
        );
    }

    let args = ["pedido_id:ref:Pedido", "cliente_id:ref:Cliente"];
    scaffold_in(&output, "LineaPedido", Some("pedido"), &args).unwrap();
    // And again, each over its own code.
    scaffold_in(&output, "LineaPedido", None, &args).unwrap();
    scaffold_in(&output, "Pedido", None, &["titulo:String"]).unwrap();

    let read = |path: String| fs::read_to_string(output.join(path)).unwrap();
    for layer in ["dominio", "aplicacion", "infraestructura", "rest"] {
        let manifest = read(format!("contextos/pedido/{layer}/Cargo.toml"));
        assert!(manifest.contains("# a mano\nserde_json"), "{manifest}");
        // What the new entity needs, once; and no crate of its own context.
        let needed = "dominio_cliente = { workspace = true }";
        assert_eq!(manifest.matches(needed).count(), 1, "{manifest}");
        assert!(!manifest.contains("linea_pedido"), "{manifest}");
        manifest.parse::<toml::Table>().unwrap();
        let lib = read(format!("contextos/pedido/{layer}/src/lib.rs"));
        assert_eq!(lib.matches("pub mod linea_pedido;").count(), 1, "{lib}");
    }
    cleanup(&dir);
}

#[test]
fn another_entity_does_not_rewrite_the_lib_of_the_context() {
    let (dir, output) = project("contexts_lib", false);
    scaffold_in(&output, "Pedido", None, &["titulo:String"]).unwrap();
    let lib = "contextos/pedido/dominio/src/lib.rs";
    edit(&output, lib, |s| format!("//! Escrito a mano.\n\n{s}"));

    scaffold_in(&output, "LineaPedido", Some("pedido"), &["cantidad:i64"]).unwrap();

    let lib = fs::read_to_string(output.join(lib)).unwrap();
    assert!(lib.starts_with("//! Escrito a mano.\n"), "{lib}");
    cleanup(&dir);
}

/// The domain-first flow records the context in its first step and finds it in the rest.
#[test]
fn the_layers_one_by_one_write_what_scaffold_writes_in_a_context() {
    let args = ["pedido_id:ref:Pedido", "cantidad:Cantidad:i64"];
    let (dir, scaffolded) = project("contexts_whole", false);
    scaffold_in(&scaffolded, "Pedido", None, &["titulo:String"]).unwrap();
    scaffold_in(&scaffolded, "LineaPedido", Some("pedido"), &args).unwrap();
    let (layered_dir, layered) = project("contexts_layers", false);
    scaffold_in(&layered, "Pedido", None, &["titulo:String"]).unwrap();

    scaffold::run_generate_domain_with(
        "LineaPedido",
        &layered,
        &fields(&args),
        &context(Some("pedido")),
    )
    .unwrap();
    // Pedido's application is there; its own is not.
    let refused =
        scaffold::run_generate_presentation("LineaPedido", &layered, OverwritePolicy::Ask)
            .unwrap_err()
            .to_string();
    assert!(
        refused.contains("puerto generar aplicacion LineaPedido"),
        "{refused}"
    );
    scaffold::run_generate_application("LineaPedido", &layered, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_repository("LineaPedido", &layered, OverwritePolicy::Ask).unwrap();
    scaffold::run_generate_presentation("LineaPedido", &layered, OverwritePolicy::Ask).unwrap();
    crate::generators::format::format_project(&layered).unwrap();

    let source = |root: &Path| -> BTreeMap<String, String> {
        project_tree(root)
            .into_iter()
            .filter(|(path, _)| path.starts_with("contextos/") || path.starts_with("presentacion/"))
            .map(|(path, content)| (path, content.replace("contexts-layers", "contexts-whole")))
            .collect()
    };
    let (whole, layers) = (source(&scaffolded), source(&layered));
    assert_eq!(
        whole.keys().collect::<Vec<_>>(),
        layers.keys().collect::<Vec<_>>()
    );
    for (path, content) in &whole {
        assert_eq!(content, &layers[path], "{path}");
    }
    cleanup(&dir);
    cleanup(&layered_dir);
}

/// The files of the context that are of one of its entities: `linea_pedido`'s, or the root's.
fn files_of(output: &Path, module: bool) -> BTreeMap<String, String> {
    project_tree(output)
        .into_iter()
        .filter(|(path, _)| path.starts_with("contextos/pedido/") && path.contains("/src/"))
        .filter(|(path, _)| !path.ends_with("/lib.rs"))
        .filter(|(path, _)| path.contains("/src/linea_pedido") == module)
        .collect()
}

#[test]
fn a_command_on_one_entity_leaves_the_others_of_its_context_as_they_were() {
    let (dir, output) = order_project("contexts_commands", false);
    type Command = fn(&str, &Path);
    let commands: [(&str, Command); 4] = [
        ("campo", |entity, output| {
            crate::generators::add_field::run_add_fields(
                entity,
                output,
                &fields(&["nota:opt:String"]),
                &scaffold::EntityShape::default(),
            )
            .unwrap();
        }),
        ("caso-de-uso", |entity, output| {
            scaffold::run_use_case(entity, "revisar", output).unwrap();
        }),
        ("transicion", |entity, output| {
            scaffold::run_generate_transition(entity, "cerrar", None, &[], false, false, output)
                .unwrap();
        }),
        ("scaffold --forzar", |entity, output| {
            scaffold_in(output, entity, None, &[]).unwrap();
        }),
    ];
    for (entity, is_module) in [("LineaPedido", true), ("Pedido", false)] {
        for (name, run) in &commands {
            let (own, others) = (files_of(&output, is_module), files_of(&output, !is_module));

            run(entity, &output);
            crate::generators::format::format_project(&output).unwrap();

            assert_eq!(
                files_of(&output, !is_module),
                others,
                "{name} on {entity} touched the other one"
            );
            // A re-scaffold writes the same again; the rest have to land somewhere.
            assert!(
                *name == "scaffold --forzar" || files_of(&output, is_module) != own,
                "{name} on {entity} wrote nothing in it"
            );
        }
    }
    let report = validate::report(&output).unwrap();
    assert!(report.valid, "{:?}", report.errors);
    assert!(!output.join("contextos/linea_pedido").exists());
    cleanup(&dir);
}

/// `infra_pedido` is there, but it holds no repository of `LineaPedido`: its `CREATE TABLE` will
/// have every field.
#[test]
fn a_field_before_the_repository_writes_no_migration_when_the_context_has_another_entity() {
    let (dir, output) = project("contexts_field_early", true);
    scaffold_in(&output, "Pedido", None, &["titulo:String"]).unwrap();
    scaffold::run_generate_domain_with(
        "LineaPedido",
        &output,
        &fields(&["cantidad:i64"]),
        &context(Some("pedido")),
    )
    .unwrap();
    let migrations = || fs::read_dir(output.join("migraciones")).unwrap().count();
    let before = migrations();

    crate::generators::add_field::run_add_fields(
        "LineaPedido",
        &output,
        &fields(&["precio:i64"]),
        &scaffold::EntityShape::default(),
    )
    .unwrap();

    assert_eq!(migrations(), before);
    cleanup(&dir);
}

#[test]
fn a_context_the_project_could_not_have_is_refused_before_writing_anything() {
    let (dir, output) = order_project("contexts_refused", false);
    scaffold_in(&output, "Cliente", None, &["pedido_id:ref:Pedido"]).unwrap();
    let before = project_tree(&output);
    for (entity, context_name, args, reason) in [
        ("Nota", "Ventas", &[][..], "snake_case"),
        ("Nota", "mod", &[], "palabra clave"),
        ("Nota", "correo", &[], "'correo'"),
        ("Repositorio", "pedido", &[], "'repositorio'"),
        (
            "CrearPedido",
            "pedido",
            &[],
            "contextos/pedido/aplicacion/src/crear_pedido.rs",
        ),
        (
            "LineaPedido",
            "ventas",
            &[],
            "ya está en el contexto 'pedido'",
        ),
        ("Pedido", "ventas", &[], "ya está en el contexto 'pedido'"),
        // cliente → pedido, and this one would close it: pedido → cliente.
        (
            "Direccion",
            "pedido",
            &["cliente_id:ref:Cliente"],
            "pedido → cliente → pedido",
        ),
    ] {
        let error = scaffold_in(&output, entity, Some(context_name), args).unwrap_err();

        assert!(
            error.contains(reason),
            "{entity} --contexto {context_name}: {error}"
        );
        assert!(project_tree(&output) == before, "{entity}: {error}");
    }
    cleanup(&dir);
}

/// What an entity named as its own context says is what it already is.
#[test]
fn an_entity_in_the_context_of_its_name_is_as_without_the_option() {
    let (dir, output) = project("contexts_own_name", false);

    scaffold_in(&output, "Pedido", Some("pedido"), &["titulo:String"]).unwrap();

    let manifest = fs::read_to_string(output.join("puerto.toml")).unwrap();
    assert!(!manifest.contains("contexto"), "{manifest}");
    assert!(
        output
            .join("contextos/pedido/dominio/src/modelo.rs")
            .exists()
    );
    cleanup(&dir);
}

#[test]
fn validar_refuses_the_contexts_the_command_refuses() {
    let (dir, output) = order_project("contexts_validate", false);
    let manifest = fs::read_to_string(output.join("puerto.toml")).unwrap();
    for (context_name, reason) in [
        ("Ventas", "snake_case"),
        ("correo", "'correo'"),
        // Moved by hand in puerto.toml only.
        ("ventas", "contextos/ventas/dominio/src/linea_pedido"),
    ] {
        fs::write(
            output.join("puerto.toml"),
            manifest.replace(
                "contexto = \"pedido\"",
                &format!("contexto = \"{context_name}\""),
            ),
        )
        .unwrap();

        let report = validate::report(&output).unwrap();

        assert!(!report.valid);
        assert!(
            report.errors.iter().any(|e| e.contains(reason)),
            "{context_name}: {:?}",
            report.errors
        );
    }
    cleanup(&dir);
}

#[test]
fn listar_says_the_context_of_an_entity_that_is_not_its_own() {
    let (dir, output) = order_project("contexts_list", false);

    let report = crate::commands::list::list_report(&puerto_toml::read(&output).unwrap());

    assert!(
        report.contains("  LineaPedido [en memoria] (contexto pedido)\n"),
        "{report}"
    );
    assert!(report.contains("  Pedido [en memoria]\n"), "{report}");
    cleanup(&dir);
}
