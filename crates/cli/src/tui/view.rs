//! What each tab draws. Reads the `App`, never changes it.
use super::forms::{self, Kind, Suggestions};
use super::map::EdgeKind;
use super::{App, Tab};
use crate::generators::layout;
use crate::puerto_toml::{Entity, Field};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Line as Segment};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Tabs, Wrap};

const SELECTED: Style = Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD);

pub fn render(frame: &mut Frame, app: &App) {
    let [top, body, bottom] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let tab = match app.tab {
        Tab::Contexts => 0,
        Tab::Relations => 1,
        Tab::Generate => 2,
        Tab::Tasks => 3,
        Tab::Manual => 4,
    };
    frame.render_widget(
        Tabs::new([
            "1 Contextos",
            "2 Relaciones",
            "3 Generar",
            "4 Tareas",
            "5 Manual",
        ])
        .select(tab)
        .highlight_style(SELECTED)
        .divider("│"),
        top,
    );
    match app.tab {
        Tab::Contexts => contexts(frame, app, body),
        Tab::Relations => relations(frame, app, body),
        Tab::Generate => generate(frame, app, body),
        Tab::Tasks => tasks(frame, app, body),
        Tab::Manual => manual(frame, app, body),
    }
    let keys = if app.form.is_some() {
        "↑↓ campo · ←→ entidad o valor · Espacio casilla · Intro ejecutar · Esc volver"
    } else if app.tab == Tab::Tasks && app.task_line.is_some() {
        "Tab completar · ↑↓ elegir · Intro ejecutar · Esc cerrar"
    } else if app.tab == Tab::Tasks {
        "1-5 / Tab pestaña · ↑↓ elegir · Intro ejecutar · / escribir · q salir"
    } else if app.tab == Tab::Manual {
        "1-5 / Tab pestaña · ↑↓ comando · RePág AvPág desplazar · q salir"
    } else if app.tab == Tab::Generate {
        "1-5 / Tab pestaña · ↑↓ elegir · Intro abrir · q salir"
    } else {
        "1-5 / Tab pestaña · ↑↓ elegir · q salir"
    };
    let status = if app.status.is_empty() {
        Line::from(keys.dark_gray())
    } else {
        Line::from(vec![
            app.status.clone().bold(),
            "  ·  ".into(),
            keys.dark_gray(),
        ])
    };
    frame.render_widget(Paragraph::new(status), bottom);
}

fn entity_list(app: &App, title: &str) -> (List<'static>, ListState) {
    let items: Vec<ListItem> = app
        .config
        .entity
        .iter()
        .map(|e| ListItem::new(e.name.clone()))
        .collect();
    let state = ListState::default().with_selected((!items.is_empty()).then_some(app.entity));
    let list = List::new(items)
        .block(Block::bordered().title(format!(" {title} ")))
        .highlight_style(SELECTED)
        .highlight_symbol("▸ ");
    (list, state)
}

/// 42.4: what the project has, and its scheduled tasks with their cron.
fn project_box(app: &App) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = crate::commands::list::project_lines(&app.config.project)
        .into_iter()
        .map(Line::from)
        .collect();
    if !app.config.scheduled.is_empty() {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        lines.push(heading("Tareas programadas"));
        for task in &app.config.scheduled {
            lines.push(Line::from(task.name.clone()));
            lines.push(Line::from(
                format!(
                    "  {} ({})",
                    task.cron,
                    task.zone.as_deref().unwrap_or("UTC")
                )
                .dark_gray(),
            ));
        }
    }
    lines
}

fn contexts(frame: &mut Frame, app: &App, area: Rect) {
    let [left, right] =
        Layout::horizontal([Constraint::Length(28), Constraint::Min(0)]).areas(area);
    let project = project_box(app);
    let [entities, project_area] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(if project.is_empty() {
            0
        } else {
            project.len() as u16 + 2
        }),
    ])
    .areas(left);
    let (list, mut state) = entity_list(app, &app.config.project.name);
    frame.render_stateful_widget(list, entities, &mut state);
    if !project.is_empty() {
        frame.render_widget(
            Paragraph::new(project).block(Block::bordered().title(" Proyecto ")),
            project_area,
        );
    }
    let (title, lines) = match app.config.entity.get(app.entity) {
        Some(entity) => (format!(" {} ", entity.name), detail(app, entity)),
        None => (
            String::new(),
            vec![Line::from(
                "puerto.toml no declara entidades: pestaña 3, scaffold".dark_gray(),
            )],
        ),
    };
    frame.render_widget(
        Paragraph::new(lines)
            .block(Block::bordered().title(title))
            .wrap(Wrap { trim: false }),
        right,
    );
}

fn heading(text: &str) -> Line<'static> {
    Line::from(text.to_string().bold().cyan())
}

/// `name` padded, then what follows it.
fn row(name: &str, rest: Vec<Span<'static>>) -> Line<'static> {
    let mut spans = vec![format!("  {name:<22}").into()];
    spans.extend(rest);
    Line::from(spans)
}

fn field_type(entity: &Entity, field: &Field) -> Vec<Span<'static>> {
    let optional = field.field_type.starts_with("Option<");
    let mut spans: Vec<Span> = match (&field.references, &field.value_object) {
        (Some(target), _) => {
            let arrow = if field.field_type.starts_with("Vec<") {
                "⇉"
            } else if *target == entity.name {
                "↺"
            } else {
                "→"
            };
            let mut spans = vec![format!("{arrow} {target}").green()];
            if optional {
                spans.push(" (opcional)".dark_gray());
            }
            spans
        }
        (None, Some(vo)) => match &field.enum_variants {
            Some(variants) => vec![
                vo.clone().magenta(),
                format!(" enum {}", variants.join("/")).dark_gray(),
            ],
            // A composite one (Fase 31) is its own type: its parts say what it holds.
            None if !field.parts.is_empty() => {
                let parts: Vec<&str> = field.parts.iter().map(|p| p.name.as_str()).collect();
                vec![
                    vo.clone().magenta(),
                    format!(" ({})", parts.join(", ")).dark_gray(),
                ]
            }
            None => vec![
                vo.clone().magenta(),
                format!(" {}", field.field_type).dark_gray(),
            ],
        },
        (None, None) => vec![field.field_type.clone().into()],
    };
    if field.unique {
        spans.push(" !".yellow());
    }
    for (on, mark) in [
        (field.private, " privado".to_string()),
        (field.generated, " generado".to_string()),
        (
            field.default.is_some(),
            format!(" por defecto {}", field.default.clone().unwrap_or_default()),
        ),
    ] {
        if on {
            spans.push(mark.dark_gray());
        }
    }
    spans
}

fn detail(app: &App, entity: &Entity) -> Vec<Line<'static>> {
    let place = app.config.place(&entity.name);
    // With others in its context (ADR-0043), its module of each crate.
    let dir = match place.module() {
        Some(module) => format!("{}/*/src/{module}/", layout::context_dir(&place)),
        None => format!("{}/", layout::context_dir(&place)),
    };
    let mut lines = vec![
        Line::from(dir.dark_gray()),
        Line::default(),
        heading("Campos"),
    ];
    for field in crate::generators::all_fields(&entity.fields) {
        lines.push(row(&field.name, field_type(entity, &field)));
    }
    lines.push(Line::default());
    lines.push(heading("Casos de uso"));
    for use_case in &entity.use_cases {
        let mut marks: Vec<String> = Vec::new();
        if entity.public.contains(use_case) {
            marks.push("público".into());
        }
        if let Some(roles) = entity.roles.get(use_case) {
            marks.push(format!("rol {}", roles.join(", ")));
        }
        if entity.role_only.contains(use_case) {
            marks.push("solo rol".into());
        }
        if entity.internal.contains(use_case) {
            marks.push("interno".into());
        }
        lines.push(row(use_case, vec![marks.join(" · ").dark_gray()]));
    }
    let lists = [
        ("Transiciones", entity.transitions.join(", ")),
        ("Eventos propios", entity.events.join(", ")),
        ("Propietario", entity.owner.clone().unwrap_or_default()),
        (
            "Únicos",
            entity
                .uniques
                .iter()
                .map(|u| u.join(" + "))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        ("Orden", entity.order.join(", ")),
    ];
    for (label, value) in lists.into_iter().filter(|(_, v)| !v.is_empty()) {
        lines.push(Line::default());
        lines.push(Line::from(vec![
            format!("{label:<17}").bold().cyan(),
            value.into(),
        ]));
    }
    let listeners = super::map::listeners(&app.config, &entity.name);
    if !listeners.is_empty() {
        lines.push(Line::default());
        lines.push(heading("Escuchan sus eventos"));
        for (event, who) in listeners {
            lines.push(row(&event, vec![format!("→ {}", who.join(", ")).green()]));
        }
    }
    // A tool calls the use cases of a single entity (ADR-0044).
    let tools: Vec<_> = app
        .config
        .tool
        .iter()
        .filter(|tool| tool.uses.iter().any(|uc| entity.use_cases.contains(uc)))
        .collect();
    if !tools.is_empty() {
        lines.push(Line::default());
        lines.push(heading("Herramientas"));
        for tool in tools {
            let does = format!("{} · {}", tool.effect, tool.uses.join(", "));
            lines.push(row(&tool.name, vec![does.dark_gray()]));
        }
    }
    lines
}

fn relations(frame: &mut Frame, app: &App, area: Rect) {
    let [canvas_area, list_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(7)]).areas(area);
    let map = &app.map;
    let layers = map.layer_count().max(1);
    // Where each node goes: its layer from the bottom, spread evenly along it.
    let positions: Vec<(f64, f64)> = (0..map.nodes.len())
        .map(|node| {
            let layer = map.layer(node);
            let row: Vec<usize> = (0..map.nodes.len())
                .filter(|n| map.layer(*n) == layer)
                .collect();
            let at = row.iter().position(|n| *n == node).unwrap_or(0);
            (
                (at as f64 + 0.5) * 100.0 / row.len() as f64,
                (layer as f64 + 0.5) * 100.0 / layers as f64,
            )
        })
        .collect();
    // A canvas unit per terminal cell, to centre the names.
    let cell = 100.0 / f64::from(canvas_area.width.saturating_sub(2).max(1));
    let selected = app.entity;
    let canvas = Canvas::default()
        .block(Block::bordered().title(" El mapa: cada entidad, sobre las que referencia "))
        .marker(Marker::Braille)
        .x_bounds([0.0, 100.0])
        .y_bounds([0.0, 100.0])
        .paint(|ctx| {
            for edge in map.edges.iter().filter(|e| e.from != e.to) {
                let ((x1, y1), (x2, y2)) = (positions[edge.from], positions[edge.to]);
                let color = if edge.from == selected || edge.to == selected {
                    Color::Yellow
                } else {
                    Color::DarkGray
                };
                ctx.draw(&Segment::new(x1, y1, x2, y2, color));
            }
            ctx.layer();
            // The selected one last: in a crowded row, over its neighbours.
            let last = (0..map.nodes.len()).filter(|n| *n == selected);
            for index in (0..map.nodes.len()).filter(|n| *n != selected).chain(last) {
                let (node, (x, y)) = (&map.nodes[index], positions[index]);
                let self_ref = map.edges.iter().any(|e| e.from == index && e.to == index);
                let label = format!(" {}{} ", node.name, if self_ref { " ↺" } else { "" });
                let style = if index == selected {
                    SELECTED.bg(Color::Black)
                } else if node.declared {
                    Style::new().bg(Color::Black)
                } else {
                    Style::new().fg(Color::DarkGray).bg(Color::Black)
                };
                let width = label.chars().count() as f64 * cell;
                // The canvas drops a label that starts outside it.
                let left = (x - width / 2.0).min(100.0 - width).max(0.0);
                ctx.print(left, y, Line::from(Span::styled(label, style)));
            }
        });
    frame.render_widget(canvas, canvas_area);

    let describe = |kind: EdgeKind| match kind {
        EdgeKind::Required => "",
        EdgeKind::Optional => " (opcional)",
        EdgeKind::Set => " (conjunto)",
    };
    let mut lines = Vec::new();
    if selected < map.nodes.len() {
        for edge in map.outgoing(selected) {
            lines.push(Line::from(format!(
                "{} → {}{}",
                edge.field,
                map.nodes[edge.to].name,
                describe(edge.kind)
            )));
        }
        for edge in map.incoming(selected) {
            lines.push(Line::from(
                format!(
                    "{}.{} → {}{}",
                    map.nodes[edge.from].name,
                    edge.field,
                    map.nodes[selected].name,
                    describe(edge.kind)
                )
                .dark_gray(),
            ));
        }
        if lines.is_empty() {
            lines.push(Line::from("ni referencia ni la referencian".dark_gray()));
        }
    }
    let title = app
        .config
        .entity
        .get(selected)
        .map(|e| format!(" {} (↑↓ otra) ", e.name))
        .unwrap_or_default();
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(title)),
        list_area,
    );
}

fn generate(frame: &mut Frame, app: &App, area: Rect) {
    let [left, right] =
        Layout::horizontal([Constraint::Length(28), Constraint::Min(0)]).areas(area);
    let items: Vec<ListItem> = app
        .generators
        .iter()
        .map(|g| ListItem::new(g.name.clone()))
        .collect();
    let mut state = ListState::default().with_selected(Some(app.generator));
    frame.render_stateful_widget(
        List::new(items)
            .block(Block::bordered().title(" Generar "))
            .highlight_style(SELECTED)
            .highlight_symbol("▸ "),
        left,
        &mut state,
    );
    let Some(generator) = app.generators.get(app.generator) else {
        return;
    };
    let title = format!(" {} ", generator.command.join(" "));
    let Some(form) = &app.form else {
        // Before opening it: what it does and what it takes.
        let mut lines = vec![Line::from(generator.about.clone()), Line::default()];
        for input in &generator.inputs {
            lines.push(Line::from(vec![
                format!("{:<24}", input.label).bold(),
                first_line(&input.help).dark_gray(),
            ]));
        }
        lines.push(Line::default());
        lines.push(Line::from("Intro para rellenarlo".yellow()));
        // One line each, cut at the edge: the whole text is in «Qué hace», on the input.
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(title)),
            right,
        );
        return;
    };
    let [inputs_area, command_area, help_area] = Layout::vertical([
        Constraint::Min(4),
        Constraint::Length(5),
        Constraint::Max(8),
    ])
    .areas(right);
    let mut lines = vec![
        Line::from(generator.about.clone().dark_gray()),
        Line::default(),
    ];
    for (at, input) in generator.inputs.iter().enumerate() {
        let focused = at == form.focus;
        let shown = match input.kind {
            Kind::Switch => if form.ticked[at] { "[x]" } else { "[ ]" }.to_string(),
            _ if input.suggestions != Suggestions::None => format!("‹ {} ›", form.values[at]),
            _ => form.values[at].clone(),
        };
        let cursor = if focused && input.kind != Kind::Switch {
            "▏"
        } else {
            ""
        };
        let mark = if input.required { "*" } else { " " };
        let line = Line::from(vec![
            if focused { "▸ " } else { "  " }.into(),
            format!("{:<24}{mark}", input.label).bold(),
            format!(" {shown}{cursor}").into(),
        ]);
        lines.push(if focused {
            line.style(Style::new().fg(Color::Yellow))
        } else {
            line
        });
    }
    let command = match form.args() {
        Ok(args) => forms::command_line(&args).green(),
        Err(missing) => missing.dark_gray(),
    };
    frame.render_widget(
        Paragraph::new(command)
            .block(Block::bordered().title(" Comando "))
            .wrap(Wrap { trim: false }),
        command_area,
    );
    // Keep the focused input on screen: the about line, the blank one, then one per input.
    let visible = inputs_area.height.saturating_sub(2);
    let focus_line = form.focus as u16 + 2;
    let scroll = (focus_line + 1).saturating_sub(visible);
    frame.render_widget(
        Paragraph::new(lines)
            .block(Block::bordered().title(title))
            .scroll((scroll, 0)),
        inputs_area,
    );
    let help = generator
        .inputs
        .get(form.focus)
        .map(|i| format!("{}: {}", i.label, i.help))
        .unwrap_or_default();
    frame.render_widget(
        Paragraph::new(help)
            .block(Block::bordered().title(" Qué hace "))
            .wrap(Wrap { trim: false }),
        help_area,
    );
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_string()
}

/// 37.8: the command line on top, the tasks it leaves under it.
fn tasks(frame: &mut Frame, app: &App, area: Rect) {
    let taskfile = match &app.tasks {
        Ok(taskfile) => taskfile,
        Err(why) => {
            frame.render_widget(
                Paragraph::new(why.clone())
                    .block(Block::bordered().title(" Tareas "))
                    .wrap(Wrap { trim: false }),
                area,
            );
            return;
        }
    };
    let [line_area, list_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let command = match &app.task_line {
        Some(line) => Line::from(vec![
            format!("$ {} ", taskfile.bin).dark_gray(),
            line.clone().bold(),
            "▏".into(),
        ]),
        None => Line::from(
            format!(
                "/ para escribir: {} <tarea> [argumentos] (p. ej. test:dominio -- --nocapture)",
                taskfile.bin
            )
            .dark_gray(),
        ),
    };
    frame.render_widget(
        Paragraph::new(command).block(Block::bordered().title(" Comando ")),
        line_area,
    );
    let shown = super::tasks::filtered(&taskfile.tasks, app.task_line.as_deref());
    let width = shown
        .iter()
        .map(|t| t.name.len())
        .max()
        .unwrap_or(0)
        .min(28);
    let items: Vec<ListItem> = shown
        .iter()
        .map(|t| {
            ListItem::new(Line::from(vec![
                format!("{:<width$}  ", t.name).into(),
                t.desc.clone().dark_gray(),
            ]))
        })
        .collect();
    let mut state = ListState::default().with_selected((!items.is_empty()).then_some(app.task));
    frame.render_stateful_widget(
        List::new(items)
            .block(Block::bordered().title(" Tareas (Taskfile.yml) "))
            .highlight_style(SELECTED)
            .highlight_symbol("▸ "),
        list_area,
        &mut state,
    );
}

fn manual(frame: &mut Frame, app: &App, area: Rect) {
    let [left, right] =
        Layout::horizontal([Constraint::Length(36), Constraint::Min(0)]).areas(area);
    let items: Vec<ListItem> = app
        .manual
        .iter()
        .map(|page| ListItem::new(page.command.clone()))
        .collect();
    let mut state = ListState::default().with_selected(Some(app.page));
    frame.render_stateful_widget(
        List::new(items)
            .block(Block::bordered().title(" Manual "))
            .highlight_style(SELECTED)
            .highlight_symbol("▸ "),
        left,
        &mut state,
    );
    if let Some(page) = app.manual.get(app.page) {
        // clap wraps it to the pane, with its own indentation; the paragraph does not again.
        let width = usize::from(right.width.saturating_sub(2)).max(20);
        frame.render_widget(
            Paragraph::new(page.help(width))
                .block(Block::bordered().title(format!(" {} --help ", page.command)))
                .scroll((app.scroll, 0)),
            right,
        );
    }
}
