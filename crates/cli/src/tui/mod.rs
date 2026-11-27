//! `puerto` alone, in a terminal inside a project (Fase 35): the contexts of `puerto.toml`, the
//! map of their references, and forms for the generators. It only reads `puerto.toml`; the forms
//! run the CLI itself as a child process (`forms`), so nothing a generator does is duplicated.
pub mod forms;
pub mod map;
pub mod view;

use crate::puerto_toml::PuertoConfig;
use forms::{Form, Generator};
use map::ProjectMap;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Contexts,
    Relations,
    Generate,
}

/// What a key asks of the loop.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Quit,
    /// Run `puerto <args>` in the project, outside the TUI.
    Run(Vec<String>),
}

pub struct App {
    pub config: PuertoConfig,
    pub map: ProjectMap,
    pub tab: Tab,
    /// The selected entity, shared by the contexts and the relations.
    pub entity: usize,
    pub generators: Vec<&'static Generator>,
    pub generator: usize,
    pub form: Option<Form>,
    /// The last command's result, or what a form is missing.
    pub status: String,
}

impl App {
    pub fn new(config: PuertoConfig) -> Self {
        Self {
            map: ProjectMap::new(&config),
            generators: forms::available(&config),
            config,
            tab: Tab::Contexts,
            entity: 0,
            generator: 0,
            form: None,
            status: String::new(),
        }
    }

    pub fn entity_names(&self) -> Vec<String> {
        self.config.entity.iter().map(|e| e.name.clone()).collect()
    }

    pub fn handle(&mut self, key: KeyEvent) -> Action {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        if self.form.is_some() {
            return self.handle_form(key);
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return Action::Quit,
            KeyCode::Char('1') => self.tab = Tab::Contexts,
            KeyCode::Char('2') => self.tab = Tab::Relations,
            KeyCode::Char('3') => self.tab = Tab::Generate,
            KeyCode::Tab => {
                self.tab = match self.tab {
                    Tab::Contexts => Tab::Relations,
                    Tab::Relations => Tab::Generate,
                    Tab::Generate => Tab::Contexts,
                }
            }
            KeyCode::Up | KeyCode::Char('k') => self.step(false),
            KeyCode::Down | KeyCode::Char('j') => self.step(true),
            KeyCode::Enter if self.tab == Tab::Generate => {
                if let Some(generator) = self.generators.get(self.generator) {
                    let mut form = Form::new(generator);
                    // The entity selected in the contexts, not the first one.
                    for value in &mut form.values {
                        if let forms::Value::Choice(chosen) = value {
                            *chosen = self.entity;
                        }
                    }
                    self.form = Some(form);
                    self.status.clear();
                }
            }
            _ => {}
        }
        Action::None
    }

    fn step(&mut self, down: bool) {
        let (selected, count) = match self.tab {
            Tab::Generate => (&mut self.generator, self.generators.len()),
            _ => (&mut self.entity, self.config.entity.len()),
        };
        if count > 0 {
            *selected = if down {
                (*selected + 1) % count
            } else {
                (*selected + count - 1) % count
            };
        }
    }

    fn handle_form(&mut self, key: KeyEvent) -> Action {
        let entities = self.entity_names();
        let Some(form) = self.form.as_mut() else {
            return Action::None;
        };
        let inputs = form.generator.inputs.len();
        let at = form.focus;
        match key.code {
            KeyCode::Esc => self.form = None,
            KeyCode::Up if inputs > 0 => form.focus = (at + inputs - 1) % inputs,
            KeyCode::Down | KeyCode::Tab if inputs > 0 => form.focus = (at + 1) % inputs,
            KeyCode::Left => form.step_choice(at, entities.len(), true),
            KeyCode::Right => form.step_choice(at, entities.len(), false),
            KeyCode::Char(' ') if matches!(form.values.get(at), Some(forms::Value::Check(_))) => {
                form.toggle(at)
            }
            KeyCode::Char(c) => {
                if let Some(forms::Value::Text(text)) = form.values.get_mut(at) {
                    text.push(c);
                }
            }
            KeyCode::Backspace => {
                if let Some(forms::Value::Text(text)) = form.values.get_mut(at) {
                    text.pop();
                }
            }
            KeyCode::Enter => match form.args(&entities) {
                Ok(args) => return Action::Run(args),
                Err(missing) => self.status = missing,
            },
            _ => {}
        }
        Action::None
    }

    /// After a command: `puerto.toml` again (it may have new entities), the selections kept in
    /// range and the form closed.
    fn reload(&mut self, base: &Path, status: String) {
        if let Ok(config) = crate::puerto_toml::read(base) {
            let (tab, entity, generator) = (self.tab, self.entity, self.generator);
            *self = Self::new(config);
            self.tab = tab;
            self.entity = entity.min(self.config.entity.len().saturating_sub(1));
            self.generator = generator.min(self.generators.len().saturating_sub(1));
        }
        self.form = None;
        self.status = status;
    }
}

pub fn run(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new(crate::puerto_toml::read(base)?);
    let mut terminal = ratatui::init();
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        loop {
            terminal.draw(|frame| view::render(frame, &app))?;
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match app.handle(key) {
                Action::None => {}
                Action::Quit => return Ok(()),
                Action::Run(args) => {
                    ratatui::restore();
                    let status = run_command(base, &args);
                    terminal = ratatui::init();
                    app.reload(base, status);
                }
            }
        }
    })();
    ratatui::restore();
    result
}

/// `puerto <args>` in `base` with the terminal to itself (its output and its questions, as
/// always), then back on Enter. The status line it leaves.
fn run_command(base: &Path, args: &[String]) -> String {
    let line = forms::command_line(args);
    println!("$ {line}\n");
    let status = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .args(args)
            .current_dir(base)
            .status()
    });
    println!("\nIntro para volver a puerto");
    let _ = std::io::stdin().read_line(&mut String::new());
    match status {
        Ok(status) if status.success() => format!("✓ {line}"),
        Ok(status) => format!(
            "✗ {line} (salió con {})",
            status.code().map_or("una señal".into(), |c| c.to_string())
        ),
        Err(e) => format!("✗ no se pudo ejecutar puerto: {e}"),
    }
}
