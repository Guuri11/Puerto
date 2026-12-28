// Fase 49: the instructions a generated project gives an agent — short, next to the code they talk
// about, and loaded by the agent that needs them (ADR-0041).
use super::taskfile::{flavours, project, read};
use super::*;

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
