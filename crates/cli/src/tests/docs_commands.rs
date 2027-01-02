// Fase 54: the commands a person reads — the READMEs, the template's and the site's recipes — are
// the ones that exist. Nothing compiled them: the READMEs still said `make run` five minors after
// the generated projects moved to Task.
use super::taskfile::{flavours, project, read};
use super::*;
use crate::commands::new::NewOptions;
use crate::tui::forms::split_words;
use clap::Parser;

fn repo(path: &str) -> String {
    read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."), path)
}

/// The command lines of the ```bash blocks of `markdown`, without their comments or redirections.
fn commands(markdown: &str) -> Vec<String> {
    let mut block = false;
    let mut found = vec![];
    for line in markdown.replace("\\\n", " ").lines().map(str::trim) {
        if let Some(language) = line.strip_prefix("```") {
            block = language.starts_with("bash");
        } else if block {
            let code = line.split(" # ").next().unwrap_or_default();
            found.extend(
                code.split(" && ")
                    .filter_map(|c| c.split(" > ").next())
                    .map(|c| c.trim().to_string())
                    .filter(|c| !c.is_empty() && !c.starts_with('#')),
            );
        }
    }
    found
}

/// A line that describes a command instead of running one: `[--forzar]`, `dominio|aplicacion`.
fn is_usage(command: &str) -> bool {
    command.contains(['[', '|', '…'])
}

/// What clap reads in `command`; nothing for `--help` and `--version`, which it answers itself.
fn parse(command: &str, document: &str) -> Option<crate::Cli> {
    let words = split_words(command).unwrap_or_else(|e| panic!("{document}: {command}: {e}"));
    match crate::Cli::try_parse_from(&words) {
        Ok(cli) => Some(cli),
        Err(e) if !e.use_stderr() => None,
        Err(e) => panic!("{document}: {command}\n{e}"),
    }
}

/// A project with everything, its accounts in `auth`: `local` and `oidc` have tasks of their own.
fn full(name: &str, auth: &str) -> (PathBuf, PathBuf) {
    project(
        name,
        NewOptions {
            db: true,
            events: Some("db".into()),
            auth: Some(auth.into()),
            no_portada: true,
            ..Default::default()
        },
    )
}

/// Every `task <name>` of `commands` is in one of `taskfiles`.
fn assert_tasks_exist(taskfiles: &[String], commands: &[String], document: &str) {
    for command in commands.iter().filter(|c| c.starts_with("task ")) {
        let name = command.split_whitespace().nth(1).unwrap();
        let header = format!("\n  {name}:\n");
        assert!(
            taskfiles.iter().any(|t| t.contains(&header)),
            "{document}: no task {name} in a generated project"
        );
    }
}

/// The READMEs and the site's hand-written pages (`landing/`): the generated ones are in its
/// `.gitignore`.
fn documents() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = vec!["README.md".to_string(), "crates/cli/README.md".to_string()];
    for section in ["start", "guides"] {
        let dir = format!("landing/src/content/docs/docs/{section}");
        for entry in fs::read_dir(root.join(&dir)).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            found.push(format!("{dir}/{name}"));
        }
    }
    found
}

#[test]
fn the_docs_only_name_commands_that_exist() {
    let taskfiles = ["local", "oidc"].map(|auth| {
        let (dir, output) = full(&format!("docs_{auth}"), auth);
        let taskfile = read(&output, "Taskfile.yml");
        cleanup(&dir);
        taskfile
    });
    for document in documents() {
        let commands = commands(&repo(&document));
        for command in commands.iter().filter(|c| c.starts_with("puerto ")) {
            if !is_usage(command) {
                parse(command, &document);
            }
        }
        // A generated project has no Makefile; this repository's targets are in a table.
        let make: Vec<_> = commands.iter().filter(|c| c.starts_with("make ")).collect();
        assert!(make.is_empty(), "{document}: {make:?}");
        assert_tasks_exist(&taskfiles, &commands, &document);
    }
}

/// The `code` spans of `markdown`.
fn code_spans(markdown: &str) -> Vec<String> {
    let text = markdown.split("```").step_by(2);
    text.flat_map(|t| t.split('`').skip(1).step_by(2))
        .map(String::from)
        .collect()
}

/// 54.2: whoever clones a project had only `AGENTS.md`. Its README names it, and only what it has: a
/// task of another flavour, or a marker left behind, is the first thing they would trip over.
#[test]
fn every_project_has_a_readme_with_only_what_it_has() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_readme"), options);
        let readme = read(&output, "README.md");
        let config = puerto_toml::read(&output).unwrap();

        assert!(
            readme.starts_with(&format!("# {}\n", config.project.name)),
            "{readme}"
        );
        assert!(
            !readme.contains("<!--") && !readme.contains("{{"),
            "{readme}"
        );
        assert_eq!(readme.contains("task sqlx:"), config.project.db, "{name}");
        assert_eq!(readme.contains("`web/`"), config.project.web, "{name}");

        let mut all = commands(&readme);
        all.extend(code_spans(&readme));
        for command in all.iter().filter(|c| c.starts_with("puerto ")) {
            if !is_usage(command) {
                parse(command, "README.md");
            }
        }
        assert_tasks_exist(&[read(&output, "Taskfile.yml")], &all, name);
        cleanup(&dir);
    }
}
