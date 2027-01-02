//! `puerto` alone, in a terminal inside a project (Fase 35): the contexts of `puerto.toml`, the
//! map of their references, a form per generator and the manual — those two read from the CLI's own
//! definition (`forms`). It only reads `puerto.toml`; a form runs the CLI itself as a child process,
//! so nothing a generator does, or says about itself, is written twice.
pub mod forms;
pub mod map;
pub mod tasks;
pub mod view;

use crate::puerto_toml::PuertoConfig;
use forms::{Form, Generator, split_words};
use map::ProjectMap;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Contexts,
    Relations,
    Generate,
    Tasks,
    Manual,
}

/// What a key asks of the loop.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Quit,
    /// Run `puerto <args>` in the project, outside the TUI.
    Run(Vec<String>),
    /// Run `task <args>` (37.8), the same way.
    Task(Vec<String>),
}

pub struct App {
    pub config: PuertoConfig,
    pub map: ProjectMap,
    pub tab: Tab,
    /// The selected entity, shared by the contexts and the relations.
    pub entity: usize,
    pub generators: Vec<Generator>,
    pub generator: usize,
    pub form: Option<Form>,
    pub manual: Vec<forms::Page>,
    pub page: usize,
    /// How far down the page the manual is.
    pub scroll: u16,
    /// The last command's result, or what a form is missing.
    pub status: String,
    /// The Taskfile's tasks, or why there are none (37.8).
    pub tasks: Result<tasks::Taskfile, String>,
    /// The selected task, among those the command line leaves.
    pub task: usize,
    /// The command line of the tasks tab, while it is open (`/`).
    pub task_line: Option<String>,
}

impl App {
    pub fn new(config: PuertoConfig) -> Self {
        Self {
            map: ProjectMap::new(&config),
            generators: forms::generators(&config),
            config,
            tab: Tab::Contexts,
            entity: 0,
            generator: 0,
            form: None,
            manual: forms::manual(),
            page: 0,
            scroll: 0,
            status: String::new(),
            tasks: Ok(tasks::Taskfile {
                bin: "task".into(),
                tasks: vec![],
            }),
            task: 0,
            task_line: None,
        }
    }

    pub fn entity_names(&self) -> Vec<String> {
        self.config.entity.iter().map(|e| e.name.clone()).collect()
    }

    pub fn handle(&mut self, key: KeyEvent) -> Action {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        // Read already; what this key leaves, if anything, comes after.
        self.status.clear();
        if self.form.is_some() {
            return self.handle_form(key);
        }
        if self.tab == Tab::Tasks && self.task_line.is_some() {
            return self.handle_task_line(key);
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return Action::Quit,
            KeyCode::Char('1') => self.tab = Tab::Contexts,
            KeyCode::Char('2') => self.tab = Tab::Relations,
            KeyCode::Char('3') => self.tab = Tab::Generate,
            KeyCode::Char('4') => self.tab = Tab::Tasks,
            KeyCode::Char('5') => self.tab = Tab::Manual,
            KeyCode::Tab => {
                self.tab = match self.tab {
                    Tab::Contexts => Tab::Relations,
                    Tab::Relations => Tab::Generate,
                    Tab::Generate => Tab::Tasks,
                    Tab::Tasks => Tab::Manual,
                    Tab::Manual => Tab::Contexts,
                }
            }
            KeyCode::Char('/') if self.tab == Tab::Tasks && self.tasks.is_ok() => {
                self.task_line = Some(String::new());
                self.task = 0;
            }
            KeyCode::Enter if self.tab == Tab::Tasks => return self.run_task(),
            KeyCode::Up | KeyCode::Char('k') => self.step(false),
            KeyCode::Down | KeyCode::Char('j') => self.step(true),
            KeyCode::PageDown if self.tab == Tab::Manual => {
                self.scroll = self.scroll.saturating_add(10)
            }
            KeyCode::PageUp if self.tab == Tab::Manual => {
                self.scroll = self.scroll.saturating_sub(10)
            }
            KeyCode::Enter if self.tab == Tab::Generate => self.open_form(),
            _ => {}
        }
        Action::None
    }

    fn open_form(&mut self) {
        let Some(generator) = self.generators.get(self.generator) else {
            return;
        };
        let mut form = Form::new(generator.clone());
        // The entity selected in the contexts, unless the command makes a new one.
        let selected = self.config.entity.get(self.entity).map(|e| e.name.clone());
        if let (Some(name), false) = (
            selected,
            forms::CREATE_AN_ENTITY.contains(&generator.name.as_str()),
        ) {
            for (at, input) in generator.inputs.iter().enumerate() {
                if input.suggestions == forms::Suggestions::Entities {
                    form.set_text(at, &name);
                }
            }
        }
        self.form = Some(form);
    }

    /// The tasks the command line leaves.
    fn shown_tasks(&self) -> Vec<&tasks::Task> {
        match &self.tasks {
            Ok(taskfile) => tasks::filtered(&taskfile.tasks, self.task_line.as_deref()),
            Err(_) => vec![],
        }
    }

    fn handle_task_line(&mut self, key: KeyEvent) -> Action {
        let Some(line) = self.task_line.as_mut() else {
            return Action::None;
        };
        match key.code {
            KeyCode::Esc => self.task_line = None,
            KeyCode::Enter => return self.run_task(),
            KeyCode::Up => self.step(false),
            KeyCode::Down => self.step(true),
            KeyCode::Backspace => {
                line.pop();
                self.task = 0;
            }
            KeyCode::Char(c) => {
                line.push(c);
                self.task = 0;
            }
            KeyCode::Tab => {
                if let Some(name) = self.shown_tasks().get(self.task).map(|t| t.name.clone()) {
                    let line = self.task_line.get_or_insert_default();
                    let rest = line
                        .trim_start()
                        .split_once(' ')
                        .map(|(_, r)| r.to_string());
                    *line = match rest {
                        Some(rest) => format!("{name} {rest}"),
                        None => name,
                    };
                }
            }
            _ => {}
        }
        Action::None
    }

    /// What was written, if it starts with a task (its arguments with it); else the selected one.
    fn run_task(&mut self) -> Action {
        let line = self.task_line.clone().unwrap_or_default();
        let words = match split_words(&line) {
            Ok(words) => words,
            Err(e) => {
                self.status = e;
                return Action::None;
            }
        };
        let named = match (&self.tasks, words.first()) {
            (Ok(taskfile), Some(first)) => taskfile.tasks.iter().any(|t| &t.name == first),
            _ => false,
        };
        let args = if named {
            words
        } else {
            match self.shown_tasks().get(self.task) {
                Some(task) => vec![task.name.clone()],
                None => {
                    if self.tasks.is_ok() {
                        self.status = format!("ninguna tarea casa con «{line}»");
                    }
                    return Action::None;
                }
            }
        };
        self.task_line = None;
        Action::Task(args)
    }

    fn step(&mut self, down: bool) {
        let shown = self.shown_tasks().len();
        let (selected, count) = match self.tab {
            Tab::Generate => (&mut self.generator, self.generators.len()),
            Tab::Tasks => (&mut self.task, shown),
            Tab::Manual => {
                self.scroll = 0;
                (&mut self.page, self.manual.len())
            }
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
        let switch = form.kind(at) == Some(&forms::Kind::Switch);
        match key.code {
            KeyCode::Esc => self.form = None,
            KeyCode::Up if inputs > 0 => form.focus = (at + inputs - 1) % inputs,
            KeyCode::Down | KeyCode::Tab if inputs > 0 => form.focus = (at + 1) % inputs,
            KeyCode::Left => form.suggest(at, &entities, true),
            KeyCode::Right => form.suggest(at, &entities, false),
            KeyCode::Char(' ') if switch => form.toggle(at),
            KeyCode::Char(c) if !switch => form.values[at].push(c),
            KeyCode::Backspace if !switch => {
                form.values[at].pop();
            }
            KeyCode::Enter => match form.args() {
                Ok(args) => return Action::Run(args),
                Err(missing) => self.status = missing,
            },
            _ => {}
        }
        Action::None
    }

    /// After a command: `puerto.toml` again (it may have new entities), the selections kept in
    /// range and the form closed — unless it still has work: it failed, or only simulated.
    pub fn reload(&mut self, base: &Path, ok: bool, status: String) {
        let form = self
            .form
            .take()
            .filter(|form| !ok || form.is_ticked(forms::SIMULATE));
        if let Ok(config) = crate::puerto_toml::read(base) {
            let (tab, entity, generator, page) = (self.tab, self.entity, self.generator, self.page);
            *self = Self::new(config);
            self.tab = tab;
            self.entity = entity.min(self.config.entity.len().saturating_sub(1));
            self.generator = generator.min(self.generators.len().saturating_sub(1));
            self.page = page;
        }
        // A generator may add tasks (the database's, the mail's).
        self.tasks = tasks::load(base);
        self.task = self.task.min(self.shown_tasks().len().saturating_sub(1));
        self.form = form;
        self.status = status;
    }
}

/// Ctrl+C while a command runs stops the command, not the TUI (37.8; `task run` is a server):
/// SIGINT gets a handler that does nothing — not `SIG_IGN`, which a child would inherit — so the
/// child stops as always and the TUI waits for it. In raw mode Ctrl+C is a key, as before.
pub fn guard_interrupts() {
    #[cfg(unix)]
    let _ = signal_hook::flag::register(
        signal_hook::consts::SIGINT,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    );
}

pub fn run(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    guard_interrupts();
    let mut app = App::new(crate::puerto_toml::read(base)?);
    app.tasks = tasks::load(base);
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
            let tab = app.tab;
            let action = app.handle(key);
            // Read on opening the tab: the Taskfile may have changed meanwhile.
            if tab != Tab::Tasks && app.tab == Tab::Tasks {
                app.tasks = tasks::load(base);
            }
            match action {
                Action::None => {}
                Action::Quit => return Ok(()),
                Action::Run(args) => {
                    ratatui::restore();
                    let (ok, status) = run_command(base, &args);
                    terminal = ratatui::init();
                    app.reload(base, ok, status);
                }
                Action::Task(args) => {
                    let bin = app.tasks.as_ref().map_or("task".into(), |t| t.bin.clone());
                    ratatui::restore();
                    let line = std::iter::once(bin.clone())
                        .chain(args.iter().cloned())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let (ok, status) = run_in_terminal(base, &bin, &args, &line);
                    terminal = ratatui::init();
                    app.reload(base, ok, status);
                }
            }
        }
    })();
    ratatui::restore();
    result
}

/// `puerto <args>` in `base` with the terminal to itself (its output and its questions, as
/// always), then back on Enter. Whether it went well, and the status line it leaves.
fn run_command(base: &Path, args: &[String]) -> (bool, String) {
    match std::env::current_exe() {
        Ok(exe) => run_in_terminal(base, exe, args, &forms::command_line(args)),
        Err(e) => (false, format!("✗ no se pudo ejecutar puerto: {e}")),
    }
}

/// `program <args>` in `base` with the terminal to itself, `line` being how it reads; then back on
/// Enter. Whether it went well, and the status line it leaves.
fn run_in_terminal(
    base: &Path,
    program: impl AsRef<std::ffi::OsStr>,
    args: &[String],
    line: &str,
) -> (bool, String) {
    println!("$ {line}\n");
    let status = std::process::Command::new(program)
        .args(args)
        .current_dir(base)
        .status();
    println!("\nIntro para volver a puerto");
    let _ = std::io::stdin().read_line(&mut String::new());
    match status {
        Ok(status) if status.success() => (true, format!("✓ {line}")),
        Ok(status) => (
            false,
            format!(
                "✗ {line} (salió con {})",
                status.code().map_or("una señal".into(), |c| c.to_string())
            ),
        ),
        Err(e) => (false, format!("✗ no se pudo ejecutar {line}: {e}")),
    }
}
