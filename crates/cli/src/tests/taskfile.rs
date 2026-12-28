// Fase 34: the generated project's tasks are a `Taskfile.yml` (no Makefile) and its tools come
// from devenv.
use super::*;
use crate::commands::new::{NewOptions, new_project};

pub(super) fn project(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(Some(name.replace('_', "-")), options, Some(dir.clone())).unwrap();
    (dir, output)
}

pub(super) fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn task(output: &Path, args: &[&str]) -> (bool, String) {
    let mut command = task_command(output);
    command.args(args);
    output_of(command)
}

/// A task's block in a Taskfile: its `  <name>:` line and the lines indented under it.
fn task_block(taskfile: &str, name: &str) -> String {
    let header = format!("  {name}:");
    let mut lines = taskfile.lines().skip_while(|l| *l != header);
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no task {name} in:\n{taskfile}"));
    let body = lines.take_while(|l| l.starts_with("   "));
    std::iter::once(first)
        .chain(body)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `PATH` with `tools` first, each a shell `script`, under `dir/bin`.
fn path_with(dir: &Path, tools: &[(&str, &str)]) -> String {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for (tool, script) in tools {
        let path = bin.join(tool);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        fs::set_permissions(&path, perms).unwrap();
    }
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap())
}

fn base(options: NewOptions) -> NewOptions {
    NewOptions {
        no_portada: true,
        ..options
    }
}

/// Every combination whose generators add tasks.
pub(super) fn flavours() -> Vec<(&'static str, NewOptions)> {
    vec![
        (
            "tf_web",
            base(NewOptions {
                no_db: true,
                ..Default::default()
            }),
        ),
        (
            "tf_sin_web",
            base(NewOptions {
                no_db: true,
                no_web: true,
                ..Default::default()
            }),
        ),
        (
            "tf_db",
            base(NewOptions {
                db: true,
                no_web: true,
                ..Default::default()
            }),
        ),
        (
            "tf_kafka",
            base(NewOptions {
                db: true,
                no_web: true,
                events: Some("kafka".into()),
                ..Default::default()
            }),
        ),
        (
            "tf_oidc",
            base(NewOptions {
                no_db: true,
                no_web: true,
                auth: Some("oidc".into()),
                ..Default::default()
            }),
        ),
        (
            "tf_oidc_eventos",
            base(NewOptions {
                db: true,
                no_web: true,
                events: Some("db".into()),
                auth: Some("oidc".into()),
                ..Default::default()
            }),
        ),
        (
            "tf_local",
            base(NewOptions {
                db: true,
                auth: Some("local".into()),
                ..Default::default()
            }),
        ),
    ]
}

#[test]
fn every_project_lists_its_tasks_and_has_no_makefile() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_list"), options);
        // The first mail adds its tasks too: alone, or next to the database's.
        if matches!(name, "tf_sin_web" | "tf_db") {
            scaffold::run_generate_mail("bienvenida", &[], &output).unwrap();
        }

        let (ok, text) = task(&output, &["--list-all"]);

        assert!(ok, "{name}: {text}\n{}", read(&output, "Taskfile.yml"));
        assert!(text.contains("* test:dominio:"), "{name}: {text}");
        assert!(!output.join("Makefile").exists(), "{name}");
        cleanup(&dir);
    }
}

#[test]
fn no_generated_file_tells_you_to_run_make() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_textos"), options);
        if name == "tf_db" {
            scaffold::run_generate_mail("bienvenida", &[], &output).unwrap();
        }
        let mut stack = vec![output.clone()];
        while let Some(path) = stack.pop() {
            if path.ends_with(".git") {
                continue;
            }
            if path.is_dir() {
                stack.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            for (n, line) in text.lines().enumerate() {
                // `make` as a word: not `cmake`.
                let says_make = line.match_indices("make ").any(|(at, _)| {
                    !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
                });
                assert!(
                    !says_make && !line.contains("Makefile"),
                    "{name}: {}:{}: {line}",
                    path.display(),
                    n + 1
                );
            }
        }
        cleanup(&dir);
    }
}

#[test]
fn a_project_without_web_has_no_web_tasks() {
    let (dir, output) = project(
        "tf_no_web_tasks",
        base(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    let (web_dir, web) = project(
        "tf_web_tasks",
        base(NewOptions {
            no_db: true,
            ..Default::default()
        }),
    );

    let taskfile = read(&output, "Taskfile.yml");
    let with_web = read(&web, "Taskfile.yml");

    assert!(!taskfile.contains("web:"), "{taskfile}");
    assert!(!taskfile.contains("<!--"), "{taskfile}");
    for name in ["web:install", "web:dev", "web:test", "web:lint", "web:sync"] {
        assert!(
            with_web.contains(&format!("\n  {name}:\n")),
            "{name}: {with_web}"
        );
    }
    // 44.2: the contract is exported with and without `web/`, in one place.
    for project in [&taskfile, &with_web] {
        assert!(
            task_block(project, "api:openapi")
                .contains("UPDATE_OPENAPI=1 cargo test -p api openapi"),
            "{project}"
        );
        assert_eq!(project.matches("UPDATE_OPENAPI").count(), 1, "{project}");
    }
    assert!(
        task_block(&with_web, "web:sync").contains("task: api:openapi"),
        "{with_web}"
    );
    assert!(
        task_block(&with_web, "test").contains("task: web:test"),
        "{with_web}"
    );
    assert!(
        task_block(&with_web, "lint").contains("task: web:lint"),
        "{with_web}"
    );
    assert!(!with_web.contains("<!--"), "{with_web}");
    cleanup(&dir);
    cleanup(&web_dir);
}

#[test]
fn the_web_tasks_install_the_frontend_first_and_only_when_it_is_missing_or_changed() {
    // 36.6: `task test` stopped at «Falta web/node_modules» instead of installing it.
    let (dir, output) = project(
        "tf_web_install",
        base(NewOptions {
            no_db: true,
            ..Default::default()
        }),
    );
    // A bun that logs each call, and whose `install` makes `node_modules`.
    let log = dir.join("bun.log");
    let bun = format!(
        r#"echo "$1" >> '{}'; [ "$1" = install ] && mkdir -p node_modules; exit 0"#,
        log.display()
    );
    let path = path_with(&dir, &[("bun", &bun), ("cargo", "exit 0")]);
    let run = |name: &str| {
        let mut command = task_command(&output);
        command.arg(name).env("PATH", &path);
        output_of(command)
    };
    let installs = || {
        fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter(|l| *l == "install")
            .count()
    };

    for name in ["web:test", "web:lint", "test", "lint"] {
        let (ok, text) = run(name);
        assert!(ok, "`task {name}`:\n{text}");
    }
    assert_eq!(installs(), 1, "installed once, then up to date");

    let package = output.join("web/package.json");
    fs::write(&package, fs::read_to_string(&package).unwrap() + "\n").unwrap();
    assert!(run("web:test").0);
    assert_eq!(installs(), 2, "package.json changed");

    fs::remove_dir_all(output.join("web/node_modules")).unwrap();
    assert!(run("web:test").0);
    assert_eq!(installs(), 3, "node_modules is gone");
    assert!(read(&output, ".gitignore").contains(".task/"));
    cleanup(&dir);
}

#[test]
fn run_waits_for_the_containers_once_when_the_database_and_auth_both_ask() {
    // `up -d` returns before Postgres accepts connections: the first `sqlx:migrate` of a fresh
    // project failed with "connection reset by peer", and `run` started an API whose database was
    // not up.
    let (dir, output) = project(
        "tf_run_deps",
        base(NewOptions {
            db: true,
            auth: Some("local".into()),
            no_web: true,
            ..Default::default()
        }),
    );
    let taskfile = read(&output, "Taskfile.yml");

    for name in [
        "run",
        "test:infraestructura",
        "sqlx:migrate",
        "auth:conceder",
    ] {
        assert_eq!(
            task_block(&taskfile, name).matches("deps:").count(),
            1,
            "{name}: {taskfile}"
        );
    }
    for name in ["run", "test:infraestructura", "sqlx:migrate"] {
        let (ok, text) = task(&output, &["--dry", name]);

        assert!(ok, "{text}");
        assert!(
            text.contains("docker compose up -d --wait"),
            "`task {name}`:\n{text}"
        );
    }
    assert!(
        !task_block(&taskfile, "run").contains("en memoria"),
        "{taskfile}"
    );
    cleanup(&dir);
}

#[test]
fn an_in_memory_project_says_run_forgets_on_restart() {
    let (dir, output) = project(
        "tf_run_memory",
        base(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );

    let taskfile = read(&output, "Taskfile.yml");

    let run = task_block(&taskfile, "run");
    assert!(
        run.contains("en memoria: los datos se pierden al reiniciar"),
        "{run}"
    );
    assert!(run.contains("SERVICE_PORT"), "{run}");
    assert!(!run.contains("deps:"), "{run}");
    cleanup(&dir);
}

#[test]
fn db_reiniciar_asks_first_and_runs_without_asking_with_yes() {
    // 27.22: scripts and agents had to pipe an answer into the prompt.
    let (dir, output) = project(
        "tf_reiniciar",
        base(NewOptions {
            db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    // No Docker or sqlx here: the steps succeed without doing anything.
    let path = path_with(&dir, &[("docker", "exit 0"), ("sqlx", "exit 0")]);
    let reset = |args: &[&str]| {
        let mut command = task_command(&output);
        command.args(args).env("PATH", &path);
        output_of(command)
    };

    let (asked_ok, asked) = reset(&["db:reiniciar"]);
    let (yes_ok, yes) = reset(&["--yes", "db:reiniciar"]);

    assert!(!asked_ok, "{asked}");
    assert!(asked.contains("--yes"), "{asked}");
    assert!(!asked.contains("sqlx migrate run"), "{asked}");
    assert!(yes_ok, "{yes}");
    assert!(
        yes.contains("sqlx migrate run --source migraciones"),
        "{yes}"
    );
    cleanup(&dir);
}

#[test]
fn auth_token_asks_for_the_admin_unless_given_another_account() {
    let (dir, output) = project(
        "tf_auth_token",
        base(NewOptions {
            no_db: true,
            no_web: true,
            auth: Some("oidc".into()),
            ..Default::default()
        }),
    );
    // Keycloak answers with a token made of what curl was asked.
    let path = path_with(&dir, &[("curl", r#"printf '{"access_token":"%s"}' "$*""#)]);
    let token = |args: &[&str]| {
        let mut command = task_command(&output);
        // An EMAIL in the shell is not the account asked for.
        command
            .args(args)
            .env("PATH", &path)
            .env("EMAIL", "intrusa@ejemplo.es");
        output_of(command)
    };

    let (admin_ok, admin) = token(&["auth:token"]);
    let (user_ok, user) = token(&["auth:token", "--", "user@tf-auth-token.localhost"]);

    assert!(admin_ok && user_ok, "{admin}{user}");
    assert!(
        admin.contains("username=admin@tf-auth-token.localhost"),
        "{admin}"
    );
    assert!(
        user.contains("username=user@tf-auth-token.localhost"),
        "{user}"
    );
    // Only the token: `$(task auth:token)` goes into a header.
    assert_eq!(admin.lines().count(), 1, "{admin}");
    assert!(
        admin.starts_with("-sf http://localhost:8180/realms/tf-auth-token/"),
        "{admin}"
    );
    cleanup(&dir);
}

#[test]
fn the_parametrised_tasks_refuse_to_run_without_their_values() {
    let (dir, output) = project(
        "tf_requires",
        base(NewOptions {
            db: true,
            auth: Some("local".into()),
            no_web: true,
            ..Default::default()
        }),
    );

    for (name, missing) in [
        ("generar:entidad", "NOMBRE"),
        ("generar:caso-de-uso", "ENTIDAD"),
        ("generar:migracion", "NOMBRE"),
        ("auth:conceder", "EMAIL"),
    ] {
        let (ok, text) = task(&output, &[name]);

        assert!(!ok, "{name}: {text}");
        assert!(text.contains(missing), "{name}: {text}");
    }
    cleanup(&dir);
}

// ── 48.2: `task comprobar` ───────────────────────────────────────────────────

/// A project whose tools log their call to `calls.log` and succeed, but for the one whose call
/// starts with what `falla` holds. `run` gives (success, output, the calls it made).
struct Checked {
    dir: PathBuf,
    output: PathBuf,
    path: String,
}

impl Checked {
    fn new(name: &str, options: NewOptions) -> Self {
        let (dir, output) = project(name, options);
        let script = |tool: &str| {
            format!(
                r#"call="{tool} $*"; echo "$call" >> '{0}/calls.log'
fails=$(cat '{0}/falla' 2>/dev/null) && case "$call" in "$fails"*) exit 1;; esac; exit 0"#,
                dir.display()
            )
        };
        let tools = ["puerto", "cargo", "bun", "docker", "sqlx"].map(|t| (t, script(t)));
        let tools: Vec<(&str, &str)> = tools.iter().map(|(t, s)| (*t, s.as_str())).collect();
        let path = path_with(&dir, &tools);
        Checked { dir, output, path }
    }

    fn run(&self, name: &str) -> (bool, String, Vec<String>) {
        let log = self.dir.join("calls.log");
        let _ = fs::remove_file(&log);
        let mut command = task_command(&self.output);
        command.arg(name).env("PATH", &self.path);
        let (ok, text) = output_of(command);
        let calls = fs::read_to_string(log).unwrap_or_default();
        (ok, text, calls.lines().map(String::from).collect())
    }

    /// From now on that call fails; with an empty one, none does.
    fn fail(&self, call: &str) {
        let path = self.dir.join("falla");
        if call.is_empty() {
            fs::remove_file(path).unwrap();
        } else {
            fs::write(path, call).unwrap();
        }
    }
}

const CLIPPY: &str = "cargo clippy --workspace --all-targets -- -D warnings";

#[test]
fn comprobar_runs_every_check_and_names_the_one_that_fails() {
    let checked = Checked::new(
        "tf_comprobar",
        base(NewOptions {
            db: true,
            ..Default::default()
        }),
    );

    let (ok, text, calls) = checked.run("comprobar");

    assert!(ok, "{text}");
    // Each needs the ones before it: the query cache is checked against a migrated database.
    let steps = [
        ("puerto validar", "puerto validar"),
        ("cargo fmt --all -- --check", "format"),
        (CLIPPY, "lint"),
        ("bun run lint", "web:lint"),
        ("docker compose up -d --wait", "docker-compose:up"),
        ("sqlx migrate run", "sqlx:migrate"),
        ("cargo sqlx prepare --workspace --check", "sqlx:check"),
        ("cargo nextest run --workspace", "test"),
        ("bun test", "web:test"),
    ];
    let mut at = 0;
    for (call, _) in steps {
        let found = calls[at..].iter().position(|c| c.starts_with(call));
        at += found.unwrap_or_else(|| panic!("{call} after {at}: {calls:#?}"));
    }
    for (call, name) in steps {
        checked.fail(call);
        let (ok, text, _) = checked.run("comprobar");
        assert!(!ok, "{call}: {text}");
        assert!(text.contains(name), "{call}: {text}");
    }
    cleanup(&checked.dir);
}

#[test]
fn comprobar_rapido_runs_again_only_after_a_change_or_a_failure_and_starts_no_container() {
    let checked = Checked::new(
        "tf_rapido",
        base(NewOptions {
            db: true,
            ..Default::default()
        }),
    );

    let (ok, text, calls) = checked.run("comprobar:rapido");

    assert!(ok, "{text}");
    for call in [
        "puerto validar",
        "cargo fmt --all -- --check",
        CLIPPY,
        "cargo nextest run --workspace -E package(dominio_*)",
        "cargo nextest run --workspace -E package(aplicacion_*)",
    ] {
        assert!(
            calls.iter().any(|c| c.starts_with(call)),
            "{call}: {calls:#?}"
        );
    }
    for tool in ["docker", "sqlx", "bun"] {
        assert!(!calls.iter().any(|c| c.starts_with(tool)), "{calls:#?}");
    }
    let (ok, text, calls) = checked.run("comprobar:rapido");
    assert!(ok && calls.is_empty(), "nothing changed: {text}{calls:#?}");

    for file in [
        "contextos/saludo/dominio/src/modelo.rs",
        "presentacion/api/src/app.rs",
        "nucleo/Cargo.toml",
        "Cargo.toml",
        "puerto.toml",
        "web/src/generado/rutas.tsx",
    ] {
        let path = checked.output.join(file);
        fs::write(&path, fs::read_to_string(&path).unwrap() + "\n").unwrap();
        assert!(!checked.run("comprobar:rapido").2.is_empty(), "{file}");
        assert!(checked.run("comprobar:rapido").2.is_empty(), "{file}");
    }

    // Killed halfway: Task has already noted what it looked at.
    fs::remove_file(checked.output.join(".task/comprobado")).unwrap();
    assert!(!checked.run("comprobar:rapido").2.is_empty());

    // A failure is not remembered as checked.
    fs::write(checked.output.join("nucleo/src/nuevo.rs"), "").unwrap();
    checked.fail(CLIPPY);
    for _ in 0..2 {
        let (ok, text, calls) = checked.run("comprobar:rapido");
        assert!(!ok && calls.iter().any(|c| c == CLIPPY), "{text}{calls:#?}");
    }
    checked.fail("");
    assert!(!checked.run("comprobar:rapido").2.is_empty());
    cleanup(&checked.dir);
}

/// No `contextos/`, `migraciones/` nor `web/` to look at.
#[test]
fn comprobar_rapido_works_in_the_smallest_project() {
    let checked = Checked::new(
        "tf_rapido_minimo",
        base(NewOptions {
            no_db: true,
            no_web: true,
            no_demo: true,
            ..Default::default()
        }),
    );

    let (ok, text, calls) = checked.run("comprobar:rapido");
    let (_, _, again) = checked.run("comprobar:rapido");

    assert!(ok && !calls.is_empty(), "{text}{calls:#?}");
    assert!(again.is_empty(), "{again:#?}");
    let taskfile = read(&checked.output, "Taskfile.yml");
    assert!(!taskfile.contains("web"), "{taskfile}");
    cleanup(&checked.dir);
}

// ── 48.3: the pre-push hook ──────────────────────────────────────────────────

fn git(repo: &Path, path: &str, args: &[&str]) -> (bool, String) {
    let mut command = std::process::Command::new("git");
    command
        .current_dir(repo)
        .args(["-c", "user.name=Ana", "-c", "user.email=ana@ejemplo.es"])
        .args(args)
        .env("PATH", path)
        .env("NO_COLOR", "1");
    output_of(command)
}

/// What entering the devenv shell runs.
fn enter_shell(output: &Path) -> bool {
    let devenv = read(output, "devenv.nix");
    let (_, script) = devenv
        .split_once("enterShell = ''\n")
        .expect("no enterShell");
    let (script, _) = script.split_once("'';").expect("enterShell does not end");
    let mut command = std::process::Command::new("bash");
    command.current_dir(output).args(["-euc", script]);
    // Whoever runs the tests may have hooks of their own.
    command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    output_of(command).0
}

#[test]
fn a_push_checks_first_and_nothing_goes_up_while_it_fails() {
    let checked = Checked::new(
        "tf_pre_push",
        base(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    let (output, path) = (&checked.output, checked.path.as_str());
    let remote = checked.dir.join("remoto.git");
    let remote = remote.to_str().unwrap();
    assert!(enter_shell(output));
    assert!(git(output, path, &["init", "--bare", "-q", remote]).0);
    assert!(git(output, path, &["remote", "add", "origin", remote]).0);
    let commit = |file: &str| {
        fs::write(output.join("nucleo/src").join(file), "").unwrap();
        assert!(git(output, path, &["add", "-A"]).0);
        let (ok, text) = git(output, path, &["commit", "-qm", file]);
        assert!(ok, "{text}");
    };
    let push = |path: &str, more: &[&str]| {
        let args = [&["push", "-q", "origin", "HEAD:main"], more].concat();
        git(output, path, &args)
    };
    let pushed = || {
        let head = git(output, path, &["rev-parse", "HEAD"]).1;
        head == git(output, path, &["--git-dir", remote, "rev-parse", "main"]).1
    };

    commit("uno.rs");
    let (ok, text) = push(path, &[]);
    assert!(ok && pushed(), "{text}");
    assert!(text.contains("puerto validar"), "the hook ran: {text}");

    commit("dos.rs");
    checked.fail(CLIPPY);
    let (ok, text) = push(path, &[]);
    assert!(!ok && !pushed(), "{text}");
    assert!(text.contains("cargo clippy"), "{text}");
    let (ok, text) = push(path, &["--no-verify"]);
    assert!(ok && pushed(), "{text}");

    // Outside `devenv shell`: no `task`. It says so and lets it go.
    commit("tres.rs");
    let bare = checked.dir.join("sin-task");
    fs::create_dir_all(&bare).unwrap();
    for tool in ["git", "sh"] {
        let found = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join(tool))
            .find(|path| path.exists());
        std::os::unix::fs::symlink(found.unwrap(), bare.join(tool)).unwrap();
    }
    let (ok, text) = push(bare.to_str().unwrap(), &[]);
    assert!(ok && pushed(), "{text}");
    assert!(text.contains("devenv shell"), "{text}");
    cleanup(&checked.dir);
}

#[test]
fn devenv_turns_the_hooks_on_unless_the_repository_has_its_own() {
    let (dir, output) = project(
        "tf_hooks",
        base(NewOptions {
            no_db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    let path = std::env::var("PATH").unwrap();
    let hooks = || git(&output, &path, &["config", "--local", "core.hooksPath"]).1;

    assert!(enter_shell(&output));
    assert_eq!(hooks().trim(), ".githooks");

    assert!(git(&output, &path, &["config", "core.hooksPath", "mios"]).0);
    assert!(enter_shell(&output));
    assert_eq!(hooks().trim(), "mios");

    // Not a repository: a downloaded copy still opens its shell.
    fs::remove_dir_all(output.join(".git")).unwrap();
    assert!(enter_shell(&output));
    cleanup(&dir);
}

// ── 48.4: the CI ─────────────────────────────────────────────────────────────

/// cargo-generate reads `${{ … }}` as its own `{{ … }}` in a file it renders, and embedded files
/// lose their names' dots easily: the workflow arrives as it is in the template.
#[test]
fn the_ci_arrives_as_written_and_installs_the_cli_of_the_projects_minor() {
    let checked = Checked::new(
        "tf_ci",
        base(NewOptions {
            db: true,
            no_web: true,
            ..Default::default()
        }),
    );
    let workflow = read(&checked.output, ".github/workflows/comprobar.yml");
    let template = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/template/.github/workflows/comprobar.yml"
    );
    assert_eq!(workflow, fs::read_to_string(template).unwrap());

    // The step that installs the CLI, run with a cargo that logs its call.
    let (_, step) = workflow.split_once("minor=").expect("no minor=");
    let script: Vec<&str> = step
        .lines()
        .take_while(|l| !l.trim_start().starts_with("- "))
        .map(str::trim)
        .collect();
    let mut command = std::process::Command::new("bash");
    command
        .current_dir(&checked.output)
        .args(["-ec", &format!("minor={}", script.join("\n"))])
        .env("PATH", &checked.path);
    let (ok, text) = output_of(command);

    assert!(ok, "{text}");
    let minor = crate::runtime::requirement(env!("CARGO_PKG_VERSION"));
    assert_eq!(
        read(&checked.dir, "calls.log"),
        format!("cargo install puerto --locked --version ~{minor}\n")
    );
    cleanup(&checked.dir);
}

// ── 48.6: Claude Code's files ────────────────────────────────────────────────

/// Claude Code reads the skill right before a commit: a task it names that this project lacks stops
/// it there. And `.env` has the project's secrets.
#[test]
fn the_verify_skill_names_tasks_every_project_has_and_the_env_is_not_read() {
    for (name, options) in flavours() {
        let (dir, output) = project(&format!("{name}_verify"), options);

        let skill = read(&output, ".claude/skills/verify/SKILL.md");
        assert!(skill.starts_with("---\nname: verify\ndescription: "));
        assert!(skill.lines().count() < 40, "{name}");
        assert!(!skill.contains("<!--"), "{name}: {skill}");
        let named: Vec<&str> = skill
            .split("task ")
            .skip(1)
            .map(|rest| {
                let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c == ':' || c == '-'));
                &rest[..end.unwrap_or(rest.len())]
            })
            .filter(|task| !task.starts_with('-'))
            .collect();
        assert!(named.contains(&"run"), "{name}: {named:?}");
        assert_eq!(
            named.contains(&"web:dev"),
            output.join("web").is_dir(),
            "{name}: {named:?}"
        );
        let taskfile = read(&output, "Taskfile.yml");
        for task in named {
            assert!(
                taskfile.contains(&format!("\n  {task}:\n")),
                "{name}: {task}"
            );
        }

        let settings: serde_json::Value =
            serde_json::from_str(&read(&output, ".claude/settings.json")).unwrap();
        assert_eq!(
            settings,
            serde_json::json!({ "permissions": { "deny": ["Read(./.env)"] } })
        );
        cleanup(&dir);
    }
}

// ── 34.2: devenv ─────────────────────────────────────────────────────────────

/// The `packages` of a `devenv.nix`, one per line, comments and markers left out.
fn devenv_packages(devenv: &str) -> Vec<String> {
    let start = devenv
        .find("packages = with pkgs; [\n")
        .expect("no packages")
        + 24;
    let end = start + devenv[start..].find("\n  ]").expect("no end of packages");
    devenv[start..end]
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect()
}

#[test]
fn devenv_gives_each_project_the_tools_its_tasks_use() {
    let tools = ["go-task", "cargo-nextest", "cargo-audit"];
    for (name, options, more, absent) in [
        (
            "tf_devenv_web",
            base(NewOptions {
                no_db: true,
                ..Default::default()
            }),
            &["bun"][..],
            &["sqlx-cli", "cmake"][..],
        ),
        (
            "tf_devenv_sin_web",
            base(NewOptions {
                no_db: true,
                no_web: true,
                ..Default::default()
            }),
            &[][..],
            &["bun", "sqlx-cli"][..],
        ),
        (
            "tf_devenv_db",
            base(NewOptions {
                db: true,
                no_web: true,
                auth: Some("local".into()),
                ..Default::default()
            }),
            &["sqlx-cli"][..],
            &["cmake"][..],
        ),
        (
            "tf_devenv_kafka",
            base(NewOptions {
                db: true,
                no_web: true,
                events: Some("kafka".into()),
                ..Default::default()
            }),
            &["sqlx-cli", "cmake", "curl", "pkg-config"][..],
            &["bun"][..],
        ),
    ] {
        let (dir, output) = project(name, options);

        let devenv = read(&output, "devenv.nix");
        let packages = devenv_packages(&devenv);

        // The pinned toolchain (ADR-0009), read from the one file that pins it.
        assert!(
            devenv.contains("toolchainFile = ./rust-toolchain.toml;"),
            "{name}: {devenv}"
        );
        assert!(!devenv.contains("<!--"), "{name}: {devenv}");
        for tool in tools.iter().chain(more) {
            assert_eq!(
                packages.iter().filter(|p| p == tool).count(),
                1,
                "{name}: {tool} once in {packages:?}"
            );
        }
        for tool in absent {
            assert!(
                !packages.iter().any(|p| p == tool),
                "{name}: {tool} in {packages:?}"
            );
        }
        assert!(
            read(&output, "devenv.yaml").contains("github:oxalica/rust-overlay"),
            "{name}"
        );
        assert!(read(&output, ".envrc").contains("use devenv"), "{name}");
        let gitignore = read(&output, ".gitignore");
        for line in ["/target", ".devenv*", ".direnv/", ".env"] {
            assert!(
                gitignore.lines().any(|l| l == line),
                "{name}: {line} in {gitignore}"
            );
        }
        assert!(
            read(&output, "AGENTS.md").contains("devenv shell"),
            "{name}"
        );
        cleanup(&dir);
    }
}
