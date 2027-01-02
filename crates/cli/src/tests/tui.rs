// Fase 35: `puerto` alone — the explorer (contexts, relations) and the generator forms.
use crate::puerto_toml::{Consumer, Entity, Field, Mail, PuertoConfig};
use crate::tui::forms::{self, Form, Generator, Kind, split_words};
use crate::tui::map::{EdgeKind, ProjectMap};
use crate::tui::{Action, App, Tab};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn field(name: &str, field_type: &str) -> Field {
    Field {
        name: name.into(),
        field_type: field_type.into(),
        ..Default::default()
    }
}

fn reference(name: &str, field_type: &str, target: &str) -> Field {
    Field {
        references: Some(target.into()),
        ..field(name, field_type)
    }
}

fn entity(name: &str, fields: Vec<Field>) -> Entity {
    let snake = crate::generators::naming::pascal_to_snake(name);
    let plural = crate::generators::naming::pluralize(&snake);
    Entity {
        name: name.into(),
        use_cases: vec![
            format!("crear_{snake}"),
            format!("obtener_{snake}"),
            format!("listar_{plural}"),
            format!("actualizar_{snake}"),
            format!("borrar_{snake}"),
        ],
        fields,
        ..Default::default()
    }
}

fn config(entities: Vec<Entity>) -> PuertoConfig {
    let mut config = PuertoConfig::default();
    config.project.name = "mapa".into();
    config.entity = entities;
    config
}

fn index(map: &ProjectMap, name: &str) -> usize {
    map.nodes
        .iter()
        .position(|n| n.name == name)
        .unwrap_or_else(|| panic!("no {name} in {:?}", map.nodes))
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.handle(key(KeyCode::Char(c)));
    }
}

// ── 35.1: the map ────────────────────────────────────────────────────────────

#[test]
fn the_map_has_an_edge_per_reference_with_its_kind() {
    let config = config(vec![
        entity("Cliente", vec![field("nombre", "String")]),
        entity("Etiqueta", vec![field("nombre", "String")]),
        entity(
            "Pedido",
            vec![
                reference("cliente_id", "Uuid", "Cliente"),
                reference("revisor_id", "Option<Uuid>", "Cliente"),
                reference("etiquetas", "Vec<Uuid>", "Etiqueta"),
                reference("padre_id", "Option<Uuid>", "Pedido"),
                reference("responsable_id", "Uuid", "Usuario"),
            ],
        ),
    ]);

    let map = ProjectMap::new(&config);

    let pedido = index(&map, "Pedido");
    let kinds: Vec<(&str, &str, EdgeKind)> = map
        .outgoing(pedido)
        .map(|e| (e.field.as_str(), map.nodes[e.to].name.as_str(), e.kind))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("cliente_id", "Cliente", EdgeKind::Required),
            ("revisor_id", "Cliente", EdgeKind::Optional),
            ("etiquetas", "Etiqueta", EdgeKind::Set),
            ("padre_id", "Pedido", EdgeKind::Optional),
            ("responsable_id", "Usuario", EdgeKind::Required),
        ]
    );
    // `Usuario` is the auth context: a node because someone references it, not an entity.
    assert!(!map.nodes[index(&map, "Usuario")].declared);
    assert_eq!(map.incoming(index(&map, "Cliente")).count(), 2);
}

#[test]
fn each_context_sits_one_layer_above_the_contexts_it_references() {
    // A chain and a diamond: Linea → Pedido → Cliente, Pedido → Etiqueta → Cliente.
    let config = config(vec![
        entity("Cliente", vec![]),
        entity("Etiqueta", vec![reference("cliente_id", "Uuid", "Cliente")]),
        entity(
            "Pedido",
            vec![
                reference("cliente_id", "Uuid", "Cliente"),
                reference("etiqueta_id", "Uuid", "Etiqueta"),
                reference("padre_id", "Option<Uuid>", "Pedido"),
            ],
        ),
        entity("Linea", vec![reference("pedido_id", "Uuid", "Pedido")]),
        entity("Suelta", vec![]),
    ]);

    let map = ProjectMap::new(&config);

    let layer = |name| map.layer(index(&map, name));
    assert_eq!(layer("Cliente"), 0);
    assert_eq!(layer("Suelta"), 0);
    assert_eq!(layer("Etiqueta"), 1);
    // The self reference does not lift it.
    assert_eq!(layer("Pedido"), 2);
    assert_eq!(layer("Linea"), 3);
}

#[test]
fn a_reference_cycle_does_not_hang_the_map() {
    // `validar` rejects it; the explorer still has to open.
    let config = config(vec![
        entity("Uno", vec![reference("dos_id", "Uuid", "Dos")]),
        entity("Dos", vec![reference("uno_id", "Uuid", "Uno")]),
    ]);

    let map = ProjectMap::new(&config);

    assert!(map.layer(index(&map, "Uno")) <= map.nodes.len());
}

#[test]
fn the_listeners_of_an_entity_are_the_consumers_and_mails_after_its_events() {
    let mut config = config(vec![Entity {
        events: vec!["cliente_verificado".into()],
        db: true,
        ..entity("Cliente", vec![field("email", "String")])
    }]);
    config.project.db = true;
    config.project.events = Some("db".into());
    config.consumer = vec![Consumer {
        name: "avisar".into(),
        events: vec!["cliente_creado".into(), "cliente_verificado".into()],
    }];
    config.mail = vec![Mail {
        name: "bienvenida".into(),
        on: vec!["cliente_creado".into()],
    }];

    let listeners = crate::tui::map::listeners(&config, "Cliente");

    assert_eq!(
        listeners,
        vec![
            (
                "cliente_creado".to_string(),
                vec!["avisar".to_string(), "correo bienvenida".to_string()]
            ),
            ("cliente_verificado".to_string(), vec!["avisar".to_string()]),
        ]
    );
}

// ── 35.1: what each tab draws ───────────────────────────────────────────────

#[test]
fn a_composite_value_object_shows_its_parts_not_its_name_twice() {
    // 36.6: `direccion:Direccion` read as `Direccion Direccion`.
    let direccion = Field {
        value_object: Some("Direccion".into()),
        parts: vec![field("calle", "String"), field("cp", "Option<String>")],
        ..field("direccion", "Direccion")
    };
    let app = App::new(config(vec![entity("Cliente", vec![direccion])]));

    let screen = rendered(&app);

    assert!(screen.contains("Direccion (calle, cp)"), "{screen}");
    assert!(!screen.contains("Direccion Direccion"), "{screen}");
}

fn rendered(app: &App) -> String {
    rendered_at(app, 120, 40)
}

fn rendered_at(app: &App, width: u16, height: u16) -> String {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| crate::tui::view::render(frame, app))
        .unwrap();
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn shop() -> PuertoConfig {
    let mut config = config(vec![
        entity("Cliente", vec![field("nombre", "String")]),
        Entity {
            public: vec!["listar_pedidos".into()],
            transitions: vec!["cancelar".into()],
            ..entity(
                "Pedido",
                vec![
                    reference("cliente_id", "Uuid", "Cliente"),
                    Field {
                        unique: true,
                        ..field("codigo", "String")
                    },
                ],
            )
        },
    ]);
    config.project.auth = Some("oidc".into());
    config
}

#[test]
fn the_contexts_tab_lists_the_entities_and_details_the_selected_one() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Down));

    let screen = rendered(&app);

    assert!(screen.contains("Cliente"), "{screen}");
    assert!(screen.contains("cliente_id"), "{screen}");
    assert!(screen.contains("→ Cliente"), "{screen}");
    assert!(screen.contains("codigo"), "{screen}");
    assert!(screen.contains("listar_pedidos"), "{screen}");
    assert!(screen.contains("público"), "{screen}");
    assert!(screen.contains("cancelar"), "{screen}");
}

#[test]
fn the_relations_tab_draws_every_context_and_the_references_of_the_selected_one() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Char('2')));
    app.handle(key(KeyCode::Down));

    let screen = rendered(&app);

    assert_eq!(app.tab, Tab::Relations);
    assert!(screen.contains("Cliente"), "{screen}");
    assert!(screen.contains("Pedido"), "{screen}");
    assert!(screen.contains("cliente_id → Cliente"), "{screen}");
}

// ── 35.2 and 35.3: generating, from the CLI's own definition ─────────────────

fn generator(config: &PuertoConfig, name: &str) -> Generator {
    forms::generators(config)
        .into_iter()
        .find(|g| g.name == name)
        .unwrap_or_else(|| panic!("no generator {name}"))
}

/// Where the input of `flag` (or of the positional `<VALUE>`) is in `generator`'s form.
fn input(generator: &Generator, label: &str) -> usize {
    generator
        .inputs
        .iter()
        .position(|i| i.label == label)
        .unwrap_or_else(|| panic!("no input {label} in {:?}", generator.inputs))
}

#[test]
fn the_generators_on_offer_follow_the_project() {
    let names = |config: &PuertoConfig| -> Vec<String> {
        forms::generators(config)
            .into_iter()
            .map(|g| g.name)
            .collect()
    };
    let plain = config(vec![]);
    let mut full = config(vec![]);
    full.project.db = true;
    full.project.web = true;
    full.project.events = Some("db".into());

    let plain = names(&plain);
    let full = names(&full);

    for always in [
        "scaffold",
        "campo",
        "caso-de-uso",
        "transicion",
        "objeto-valor",
        "bootstrap",
        "deshacer",
        "actualizar",
        "validar",
    ] {
        assert!(plain.iter().any(|n| n == always), "{always}: {plain:?}");
    }
    for feature in [
        "evento",
        "consumidor",
        "tarea-programada",
        "migracion",
        "web-bloque",
    ] {
        assert!(!plain.iter().any(|n| n == feature), "{feature}: {plain:?}");
        assert!(full.iter().any(|n| n == feature), "{feature}: {full:?}");
    }
    // 42: the inbox and its notifications need auth too; the account cycle, local accounts.
    for needs_auth in [
        "notificaciones",
        "notificacion",
        "ciclo-cuenta",
        "herramienta",
    ] {
        assert!(
            !full.iter().any(|n| n == needs_auth),
            "{needs_auth}: {full:?}"
        );
    }
    let mut local = config(vec![]);
    local.project.db = true;
    local.project.events = Some("db".into());
    local.project.auth = Some("local".into());
    let local = names(&local);
    for offered in [
        "notificaciones",
        "notificacion",
        "ciclo-cuenta",
        "herramienta",
    ] {
        assert!(local.iter().any(|n| n == offered), "{offered}: {local:?}");
    }
}

/// 42.4: what the project has, under the entities: its features and its scheduled tasks.
#[test]
fn the_contexts_tab_shows_what_the_project_has_and_its_scheduled_tasks() {
    let mut config = shop();
    config.project.db = true;
    config.project.events = Some("db".into());
    config.project.web = true;
    config.project.notificaciones = true;
    config.scheduled = vec![crate::puerto_toml::ScheduledTask {
        name: "limpiar_registros".into(),
        cron: "0 3 * * *".into(),
        zone: None,
    }];

    let screen = rendered(&App::new(config));

    for line in [
        " Proyecto ",
        "Eventos: db",
        "Auth: oidc",
        "Notificaciones: sí",
        "limpiar_registros",
        "0 3 * * * (UTC)",
    ] {
        assert!(screen.contains(line), "{line}: {screen}");
    }
}

#[test]
fn the_scaffold_form_has_every_option_of_the_command_each_with_what_it_does() {
    let scaffold = generator(&shop(), "scaffold");

    for flag in [
        "--forzar",
        "--publico",
        "--rol",
        "--unico",
        "--orden",
        "--privado",
        "--por-defecto",
        "--generado",
        "--propietario",
        "--solo-rol",
        "--ejemplo",
        "--textos",
    ] {
        let at = input(&scaffold, flag);
        assert!(!scaffold.inputs[at].help.is_empty(), "{flag} says nothing");
    }
    assert_eq!(
        scaffold.inputs[input(&scaffold, "<NOMBRE>")].kind,
        Kind::Positional
    );
    assert_eq!(
        scaffold.inputs[input(&scaffold, "-- <CAMPOS>...")].kind,
        Kind::Fields
    );
    assert_eq!(
        scaffold.inputs[input(&scaffold, "--forzar")].kind,
        Kind::Switch
    );
    assert!(
        scaffold.about.contains("Todas las capas"),
        "{}",
        scaffold.about
    );
}

#[test]
fn a_form_builds_the_arguments_of_its_command() {
    let scaffold = generator(&shop(), "scaffold");
    let mut form = Form::new(scaffold.clone());
    form.set_text(input(&scaffold, "<NOMBRE>"), "Producto");
    form.set_text(
        input(&scaffold, "-- <CAMPOS>..."),
        "nombre:String  precio:i64!",
    );
    form.toggle(input(&scaffold, "--forzar"));
    form.set_text(input(&scaffold, "--publico"), "listar_productos");
    // A value with spaces is one argument: no quotes.
    form.set_text(input(&scaffold, "--textos"), "estado.AlaVenta=A la venta");
    form.set_text(
        input(&scaffold, "Más opciones"),
        "--unico a,b --unico 'c,d'",
    );

    let args = form.args();

    assert_eq!(
        args,
        Ok(vec![
            "generar".into(),
            "scaffold".into(),
            "Producto".into(),
            "--forzar".into(),
            "--publico".into(),
            "listar_productos".into(),
            "--textos".into(),
            "estado.AlaVenta=A la venta".into(),
            "--unico".into(),
            "a,b".into(),
            "--unico".into(),
            "c,d".into(),
            "--".into(),
            "nombre:String".into(),
            "precio:i64!".into(),
        ])
    );
}

#[test]
fn a_form_picks_the_entity_and_leaves_empty_options_out() {
    let config = shop();
    let transition = generator(&config, "transicion");
    let mut form = Form::new(transition.clone());
    let entity = input(&transition, "<ENTIDAD>");
    let entities = vec!["Cliente".to_string(), "Pedido".to_string()];
    form.suggest(entity, &entities, false);
    form.suggest(entity, &entities, false);
    form.set_text(input(&transition, "<VERBO>"), "cancelar");

    let args = form.args();

    assert_eq!(
        args,
        Ok(vec![
            "generar".into(),
            "transicion".into(),
            "Pedido".into(),
            "cancelar".into()
        ])
    );
}

#[test]
fn a_form_with_an_empty_required_value_does_not_run() {
    let consumer = {
        let mut config = shop();
        config.project.db = true;
        config.project.events = Some("db".into());
        generator(&config, "consumidor")
    };
    let mut form = Form::new(consumer.clone());
    form.set_text(input(&consumer, "<NOMBRE>"), "avisar");

    let missing_name = Form::new(generator(&shop(), "scaffold")).args();
    let missing_flag = form.args();

    assert!(missing_name.is_err_and(|e| e.contains("<NOMBRE>")));
    assert!(missing_flag.is_err_and(|e| e.contains("--tras")));
}

#[test]
fn the_options_line_splits_like_a_shell_with_quotes() {
    assert_eq!(
        split_words(r#" --rol 'crear=admin'  --textos "a.B=c d" x"#),
        Ok(vec![
            "--rol".into(),
            "crear=admin".into(),
            "--textos".into(),
            "a.B=c d".into(),
            "x".into()
        ])
    );
    assert_eq!(split_words("''"), Ok(vec![String::new()]));
    assert!(split_words("--textos 'sin cerrar").is_err());
}

#[test]
fn typing_in_a_form_and_pressing_enter_runs_the_command() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Char('3')));
    // `scaffold` is the first generator, and its name the first input.
    app.handle(key(KeyCode::Enter));
    type_text(&mut app, "Factura");
    let fields = input(&app.form.as_ref().unwrap().generator, "-- <CAMPOS>...");
    for _ in 0..fields {
        app.handle(key(KeyCode::Down));
    }
    type_text(&mut app, "total:i64");

    let screen = rendered(&app);
    let action = app.handle(key(KeyCode::Enter));

    // The command it runs is always on screen, and so is what the focused input does.
    assert!(
        screen.contains("puerto generar scaffold Factura -- total:i64"),
        "{screen}"
    );
    assert!(screen.contains("Los campos, tras --"), "{screen}");
    assert_eq!(
        action,
        Action::Run(vec![
            "generar".into(),
            "scaffold".into(),
            "Factura".into(),
            "--".into(),
            "total:i64".into()
        ])
    );
}

#[test]
fn q_quits_from_the_lists_but_types_into_a_form() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Char('3')));
    app.handle(key(KeyCode::Enter));

    let typed = app.handle(key(KeyCode::Char('q')));
    app.handle(key(KeyCode::Esc));
    let quit = app.handle(key(KeyCode::Char('q')));

    assert_eq!(typed, Action::None);
    assert_eq!(quit, Action::Quit);
}

#[test]
fn a_form_starts_on_the_entity_selected_in_the_contexts_unless_it_creates_one() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Down));
    app.handle(key(KeyCode::Char('3')));
    let use_case = app
        .generators
        .iter()
        .position(|g| g.name == "caso-de-uso")
        .unwrap();
    for _ in 0..use_case {
        app.handle(key(KeyCode::Down));
    }
    app.handle(key(KeyCode::Enter));
    app.handle(key(KeyCode::Down));
    type_text(&mut app, "pagar_pedido");

    let action = app.handle(key(KeyCode::Enter));
    app.handle(key(KeyCode::Esc));
    app.generator = 0;
    app.handle(key(KeyCode::Enter));

    assert_eq!(
        action,
        Action::Run(vec![
            "generar".into(),
            "caso-de-uso".into(),
            "Pedido".into(),
            "pagar_pedido".into()
        ])
    );
    // `scaffold` makes a new entity: its name starts empty.
    assert!(app.form.unwrap().args().is_err());
}

#[test]
fn the_manual_tab_shows_the_long_help_of_every_command() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Char('5')));
    let scaffold = app
        .manual
        .iter()
        .position(|page| page.command == "puerto generar scaffold")
        .expect("a page for scaffold");
    for _ in 0..scaffold {
        app.handle(key(KeyCode::Down));
    }

    let screen = rendered(&app);

    assert_eq!(app.tab, Tab::Manual);
    assert!(app.manual.iter().any(|p| p.command == "puerto nuevo"));
    assert!(screen.contains("puerto generar scaffold"), "{screen}");
    assert!(screen.contains("Uso:"), "{screen}");
    assert!(screen.contains("--publico"), "{screen}");
    assert!(!screen.contains("Usage:"), "{screen}");
}

// ── 37.8: the tasks of the Taskfile ─────────────────────────────────────────

use crate::tui::tasks;

const TASKS_JSON: &str = r#"{
  "tasks": [
    {"name": "run", "task": "run", "desc": "Arranca el servidor", "summary": "", "aliases": [],
     "up_to_date": false, "location": {"line": 12, "column": 3, "taskfile": "/x/Taskfile.yml"}},
    {"name": "test", "task": "test", "desc": "Ejecuta todos los tests"},
    {"name": "test:dominio", "task": "test:dominio", "desc": "Los tests de cada crate de dominio"}
  ],
  "location": "/x/Taskfile.yml"
}"#;

fn on_the_tasks_tab() -> App {
    let mut app = App::new(shop());
    app.tasks = Ok(tasks::Taskfile {
        bin: "task".into(),
        tasks: tasks::parse(TASKS_JSON).unwrap(),
    });
    app.handle(key(KeyCode::Char('4')));
    app
}

#[test]
fn task_list_json_gives_each_task_and_what_it_does() {
    let parsed = tasks::parse(TASKS_JSON).unwrap();

    assert_eq!(parsed.len(), 3);
    assert_eq!(
        parsed[0],
        tasks::Task {
            name: "run".into(),
            desc: "Arranca el servidor".into()
        }
    );
    assert!(tasks::parse("no es json").is_err());
}

#[test]
fn the_tasks_tab_lists_them_and_enter_runs_the_selected_one() {
    let mut app = on_the_tasks_tab();

    assert_eq!(app.tab, Tab::Tasks);
    let screen = rendered(&app);
    assert!(
        screen.contains("4 Tareas") && screen.contains("5 Manual"),
        "{screen}"
    );
    assert!(screen.contains("test:dominio"), "{screen}");
    assert!(screen.contains("Arranca el servidor"), "{screen}");

    app.handle(key(KeyCode::Down));
    assert_eq!(
        app.handle(key(KeyCode::Enter)),
        Action::Task(vec!["test".into()])
    );
}

#[test]
fn the_command_line_filters_completes_and_runs_what_was_typed() {
    let mut app = on_the_tasks_tab();

    app.handle(key(KeyCode::Char('/')));
    type_text(&mut app, "dom");
    assert_eq!(
        app.handle(key(KeyCode::Enter)),
        Action::Task(vec!["test:dominio".into()]),
        "not a task: the selected one of the filtered"
    );
    assert_eq!(app.task_line, None);

    app.handle(key(KeyCode::Char('/')));
    type_text(&mut app, "test:do");
    app.handle(key(KeyCode::Tab));
    type_text(&mut app, " -- --nocapture");
    let screen = rendered(&app);
    assert!(
        screen.contains("task test:dominio -- --nocapture"),
        "{screen}"
    );
    assert_eq!(
        app.handle(key(KeyCode::Enter)),
        Action::Task(vec![
            "test:dominio".into(),
            "--".into(),
            "--nocapture".into()
        ])
    );
}

#[test]
fn while_typing_a_command_the_keys_neither_switch_tabs_nor_quit() {
    let mut app = on_the_tasks_tab();

    app.handle(key(KeyCode::Char('/')));
    type_text(&mut app, "1q");
    assert_eq!(app.tab, Tab::Tasks);
    assert_eq!(app.task_line.as_deref(), Some("1q"));

    app.handle(key(KeyCode::Esc));
    assert_eq!(app.task_line, None);
    assert_eq!(app.handle(key(KeyCode::Char('q'))), Action::Quit);
}

#[test]
fn without_task_on_the_path_the_tab_says_how_to_get_it() {
    let mut app = App::new(shop());
    app.tasks = Err(tasks::NOT_FOUND.into());
    app.handle(key(KeyCode::Char('4')));

    assert!(rendered(&app).contains("devenv shell"));
    assert_eq!(app.handle(key(KeyCode::Enter)), Action::None);
}

/// `task run` is a server: Ctrl+C stops it and the TUI comes back.
#[cfg(unix)]
#[test]
fn ctrl_c_while_a_command_runs_stops_it_and_not_the_tui() {
    use signal_hook::consts::SIGINT;
    use std::os::unix::process::ExitStatusExt;
    crate::tui::guard_interrupts();

    // Without the guard, this ends the test process.
    signal_hook::low_level::raise(SIGINT).unwrap();
    let child = std::process::Command::new("sh")
        .args(["-c", "kill -INT $$; sleep 5"])
        .status()
        .unwrap();

    assert_eq!(child.signal(), Some(SIGINT), "the child stops as always");
}

// ── 54.4: what a person found using it ──────────────────────────────────────

/// `puerto generar scaffold` open, with `name` written.
fn scaffolding(name: &str) -> App {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Char('3')));
    app.handle(key(KeyCode::Enter));
    type_text(&mut app, name);
    app
}

/// `scaffold` has more options than a terminal has lines: the command was under the edge.
#[test]
fn the_command_a_form_runs_is_on_screen_in_a_small_terminal() {
    let screen = rendered_at(&scaffolding("Factura"), 80, 24);

    assert!(
        screen.contains("puerto generar scaffold Factura"),
        "{screen}"
    );
    assert!(screen.contains("▸ <NOMBRE>"), "{screen}");
    assert!(screen.contains("Qué hace"), "{screen}");
}

#[test]
fn a_command_that_fails_leaves_its_form_as_it_was() {
    let nowhere = std::path::Path::new("/no/existe");
    let mut failed = scaffolding("factura");
    failed.reload(nowhere, false, "✗ puerto generar scaffold factura".into());
    let mut done = scaffolding("Factura");
    done.reload(nowhere, true, "✓ puerto generar scaffold Factura".into());

    assert_eq!(failed.form.unwrap().values[0], "factura");
    assert!(done.form.is_none());
}

/// Simulated, it has not been run yet: untick it and it is.
#[test]
fn a_simulated_command_keeps_its_form_to_run_it_for_real() {
    let mut app = scaffolding("Factura");
    let form = app.form.as_mut().unwrap();
    let simulate = input(&form.generator, "--simular");
    form.toggle(simulate);
    let args = form.args().unwrap();
    app.reload(std::path::Path::new("/no/existe"), true, "✓".into());

    assert_eq!(args, ["generar", "scaffold", "Factura", "--simular"]);
    assert!(app.form.is_some());
}

/// The canvas drops a label that starts outside it: with many contexts in a row, the first one.
#[test]
fn the_map_names_every_context_of_a_crowded_row() {
    let names = [
        "Conversacion",
        "Recordatorio",
        "Ubicacion",
        "Presupuesto",
        "Calendario",
    ];
    let app = {
        let mut app = App::new(config(names.iter().map(|n| entity(n, vec![])).collect()));
        app.handle(key(KeyCode::Char('2')));
        app
    };

    let screen = rendered_at(&app, 60, 24);

    // The selected one, drawn in the map and not only in the box under it.
    let map = screen.split(" Conversacion (").next().unwrap();
    assert!(map.contains("Conversacion"), "{screen}");
}

#[test]
fn the_footer_only_offers_enter_where_it_does_something() {
    let mut app = App::new(shop());
    let contexts = rendered(&app);
    app.handle(key(KeyCode::Char('3')));
    let generate = rendered(&app);

    assert!(!contexts.contains("Intro abrir"), "{contexts}");
    assert!(generate.contains("Intro abrir"), "{generate}");
}

#[test]
fn the_result_of_a_command_goes_with_the_next_key() {
    let mut app = App::new(shop());
    app.status = "✓ puerto validar".into();

    app.handle(key(KeyCode::Down));

    assert_eq!(app.status, "");
}

#[test]
fn the_detail_of_an_entity_shows_the_tools_that_use_it() {
    let mut config = shop();
    config.tool = vec![crate::puerto_toml::Tool {
        name: "buscar_clientes".into(),
        effect: crate::puerto_toml::Effect::Read,
        uses: vec!["listar_clientes".into()],
    }];
    let mut app = App::new(config);

    let client = rendered(&app);
    app.handle(key(KeyCode::Down));
    let order = rendered(&app);

    assert!(client.contains("buscar_clientes"), "{client}");
    assert!(client.contains("leer · listar_clientes"), "{client}");
    assert!(!order.contains("buscar_clientes"), "{order}");
}
