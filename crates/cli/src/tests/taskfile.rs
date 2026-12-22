// Fase 34: the generated project's tasks are a `Taskfile.yml` (no Makefile) and its tools come
// from devenv.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn project(name: &str, options: NewOptions) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(Some(name.replace('_', "-")), options, Some(dir.clone())).unwrap();
    (dir, output)
}

fn read(base: &Path, path: &str) -> String {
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
fn flavours() -> Vec<(&'static str, NewOptions)> {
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
