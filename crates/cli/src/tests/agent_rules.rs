// Fase 49: the instructions a generated project gives an agent — short, next to the code they talk
// about, and loaded by the agent that needs them (ADR-0041).
use super::taskfile::{flavours, project, read};
use super::*;
use crate::commands::new::NewOptions;

/// The directories of `base` with a file called `name`, as relative paths.
fn dirs_with(base: &Path, name: &str) -> Vec<String> {
    let mut found = vec![];
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if entry.file_name() == name {
                let rel = dir.strip_prefix(base).unwrap();
                found.push(rel.to_string_lossy().to_string());
            }
        }
    }
    found.sort();
    found
}

/// 49.1: with a `CLAUDE.md` at the root, Claude Code skips every nested `AGENTS.md` that has none
/// beside it: the rules of `contextos/` were there and no agent saw them.
fn assert_claude_code_loads_every_agents_md(output: &Path) {
    let agents = dirs_with(output, "AGENTS.md");
    assert_eq!(agents, dirs_with(output, "CLAUDE.md"));
    for dir in agents {
        let claude = fs::read_to_string(output.join(&dir).join("CLAUDE.md")).unwrap();
        assert_eq!(claude, "@AGENTS.md\n", "{dir}");
    }
}

#[test]
fn every_agents_md_has_a_claude_md_that_imports_it() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_claude"), options);
        assert_claude_code_loads_every_agents_md(&output);

        // The first scheduled task of a project without events writes the worker.
        if name == "tf_db" {
            assert!(!output.join("presentacion/worker").exists());
            scaffold::run_generate_scheduled_task("recordar", "0 9 * * *", None, &[], &output)
                .unwrap();
            assert!(output.join("presentacion/worker/AGENTS.md").exists());
            assert_claude_code_loads_every_agents_md(&output);
        }
        cleanup(&dir);
    }
}

const GENERATORS_SKILL: &str = ".claude/skills/generar-con-puerto/SKILL.md";

/// 49.2: the root is loaded in every session, so it only says when to open the manual — with its
/// path, for an agent that knows nothing of Claude Code's skills.
#[test]
fn the_generators_manual_is_a_skill_the_root_names() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_skill"), options);
        let skill = read(&output, GENERATORS_SKILL);
        assert!(skill.starts_with("---\nname: generar-con-puerto\ndescription: "));
        assert!(skill.lines().count() < 200, "{name}");
        assert!(!skill.contains("<!--"), "{name}: {skill}");
        let web = output.join("web").is_dir();
        assert_eq!(skill.contains("puerto generar web <Nombre>"), web, "{name}");
        assert_eq!(skill.contains("web/"), web, "{name}");

        let root = read(&output, "AGENTS.md");
        assert!(root.contains(GENERATORS_SKILL), "{name}: {root}");
        assert!(!root.contains("| Comando |"), "{name}: {root}");
        cleanup(&dir);
    }
}

/// Every feature that writes agent rules, in one project.
fn everything() -> NewOptions {
    NewOptions {
        db: true,
        events: Some("db".into()),
        auth: Some("local".into()),
        no_portada: true,
        ..Default::default()
    }
}

/// 49.3: auth, events and mail each added their section to the root, loaded in every session: it had
/// grown to 472 lines. What a feature explains goes next to its code.
#[test]
fn no_feature_writes_in_the_root_agents_md() {
    let mut roots: [Option<String>; 2] = [None, None];
    let all = [("tf_todo", everything())];
    for (name, options) in flavours().into_iter().chain(all) {
        let (dir, output) = project(&format!("{name}_raiz"), options);
        let root = read(&output, "AGENTS.md");
        let web = usize::from(output.join("web").is_dir());
        assert_eq!(&root, roots[web].get_or_insert(root.clone()), "{name}");

        if name == "tf_oidc_eventos" {
            scaffold::run_generate_mail("bienvenida", &[], &output).unwrap();
            crate::generators::notifications::run_generate_notifications(&output).unwrap();
            assert_eq!(root, read(&output, "AGENTS.md"));
            assert!(read(&output, "contextos/correo/AGENTS.md").contains("puerto generar correo"));
            assert_claude_code_loads_every_agents_md(&output);
        }
        cleanup(&dir);
    }
}

/// A path the root names and nobody writes sends the agent to look for a file that is not there.
#[test]
fn the_root_names_every_agents_md_and_every_skill() {
    let (dir, output) = project("tf_indice", everything());
    let root = read(&output, "AGENTS.md");

    for named in root
        .split('`')
        .filter(|p| p.ends_with("AGENTS.md") || p.ends_with("SKILL.md"))
    {
        assert!(output.join(named).exists(), "{named} is not in the project");
    }
    for dir in dirs_with(&output, "AGENTS.md")
        .iter()
        .filter(|d| !d.is_empty())
    {
        assert!(
            root.contains(&format!("`{dir}/AGENTS.md`")),
            "the root never names {dir}"
        );
    }
    for dir in dirs_with(&output, "SKILL.md") {
        assert!(
            root.contains(&format!("`{dir}/SKILL.md`")),
            "the root never names {dir}"
        );
    }
    cleanup(&dir);
}

#[test]
fn the_rules_of_a_feature_are_only_in_a_project_that_has_it() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_reglas"), options);
        let config = puerto_toml::read(&output).unwrap();
        let auth = config.project.auth.as_deref();
        let contexts = read(&output, "contextos/AGENTS.md");

        assert_eq!(contexts.contains("## Auth"), auth.is_some(), "{name}");
        assert_eq!(
            contexts.contains("UnitOfWorkFactoryGrabadora"),
            config.project.has_events(),
            "{name}"
        );
        match auth {
            None => assert!(!output.join("contextos/usuario").exists(), "{name}"),
            Some(mode) => {
                let accounts = read(&output, "contextos/usuario/AGENTS.md");
                assert_eq!(accounts.contains("AUTH_ISSUER"), mode == "oidc", "{name}");
                assert_eq!(accounts.contains("argon2id"), mode == "local", "{name}");
            }
        }
        if output.join("web").is_dir() {
            let web = read(&output, "web/AGENTS.md");
            assert_eq!(web.contains("RequiereAuth"), auth.is_some(), "{name}");
        }
        cleanup(&dir);
    }
}

/// Claude Code asks for less than 200 lines a file, and the root is read in every session: past its
/// limit, what a new feature explains belongs next to its code or in a skill.
#[test]
fn agent_rules_stay_short() {
    let all = [("tf_todo", everything())];
    for (name, options) in flavours().into_iter().chain(all) {
        let (dir, output) = project(&format!("{name}_cortas"), options);
        for rules in dirs_with(&output, "AGENTS.md") {
            let lines = fs::read_to_string(output.join(&rules).join("AGENTS.md"))
                .unwrap()
                .lines()
                .count();
            let limit = if rules.is_empty() { 150 } else { 200 };
            assert!(
                lines <= limit,
                "{name}: {rules}/AGENTS.md has {lines} lines"
            );
        }
        cleanup(&dir);
    }
}
