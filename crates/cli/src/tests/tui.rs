// Fase 35: `puerto` alone — the explorer (contexts, relations) and the generator forms.
use crate::puerto_toml::{Consumer, Entity, Field, Mail, PuertoConfig};
use crate::tui::forms::{self, Form, split_words};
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

fn rendered(app: &App) -> String {
    let backend = ratatui::backend::TestBackend::new(120, 40);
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

// ── 35.2: generating ─────────────────────────────────────────────────────────

#[test]
fn the_generators_on_offer_follow_the_project() {
    let names = |config: &PuertoConfig| -> Vec<&str> {
        forms::available(config).iter().map(|g| g.name).collect()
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
        "bootstrap",
        "validar",
    ] {
        assert!(plain.contains(&always), "{always}: {plain:?}");
    }
    for feature in ["evento", "consumidor", "migracion", "web-bloque"] {
        assert!(!plain.contains(&feature), "{feature}: {plain:?}");
        assert!(full.contains(&feature), "{feature}: {full:?}");
    }
}

#[test]
fn a_form_builds_the_arguments_of_its_command() {
    let config = shop();
    let scaffold = forms::available(&config)
        .into_iter()
        .find(|g| g.name == "scaffold")
        .unwrap();
    let mut form = Form::new(scaffold);
    form.set_text(0, "Producto");
    form.set_text(1, "nombre:String  precio:i64!");
    form.toggle(2);
    form.set_text(
        3,
        "--publico listar_productos --textos 'estado.AlaVenta=A la venta'",
    );

    let args = form.args(&["Cliente".into(), "Pedido".into()]);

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
            "--".into(),
            "nombre:String".into(),
            "precio:i64!".into(),
        ])
    );
}

#[test]
fn a_form_picks_the_entity_and_leaves_empty_options_out() {
    let config = shop();
    let use_case = forms::available(&config)
        .into_iter()
        .find(|g| g.name == "transicion")
        .unwrap();
    let mut form = Form::new(use_case);
    form.step_choice(0, 2, false);
    form.set_text(1, "cancelar");

    let args = form.args(&["Cliente".into(), "Pedido".into()]);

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
    let config = shop();
    let scaffold = forms::available(&config)
        .into_iter()
        .find(|g| g.name == "scaffold")
        .unwrap();

    let args = Form::new(scaffold).args(&[]);

    assert!(args.is_err_and(|e| e.contains("Nombre")));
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
    // `scaffold` is the first generator.
    app.handle(key(KeyCode::Enter));
    type_text(&mut app, "Factura");
    app.handle(key(KeyCode::Down));
    type_text(&mut app, "total:i64");

    let screen = rendered(&app);
    let action = app.handle(key(KeyCode::Enter));

    // The command it runs is always on screen.
    assert!(
        screen.contains("puerto generar scaffold Factura -- total:i64"),
        "{screen}"
    );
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
fn a_form_starts_on_the_entity_selected_in_the_contexts() {
    let mut app = App::new(shop());
    app.handle(key(KeyCode::Down));
    app.handle(key(KeyCode::Char('3')));
    app.handle(key(KeyCode::Down));
    app.handle(key(KeyCode::Down));
    app.handle(key(KeyCode::Enter));
    app.handle(key(KeyCode::Down));
    type_text(&mut app, "pagar_pedido");

    let action = app.handle(key(KeyCode::Enter));

    assert_eq!(
        action,
        Action::Run(vec![
            "generar".into(),
            "caso-de-uso".into(),
            "Pedido".into(),
            "pagar_pedido".into()
        ])
    );
}
