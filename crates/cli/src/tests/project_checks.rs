//! What every generated project goes through in the slow suites, and what makes that quick
//! (Fase 45): the target dirs outlive the scenario, so its dependencies are not built again, and a
//! project that already passed is not checked again.

use super::compile_matrix::output_within;
use super::generated_output::{normalize_path, project_tree};
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

/// A cargo target dir nobody else uses while it is held, with the dependencies of the scenarios
/// before it: most of what a generated project takes to build.
pub(super) struct TargetDir {
    path: PathBuf,
    _lock: fs::File,
}

impl TargetDir {
    /// The first one free, so there are as many as scenarios run at once.
    pub(super) fn take(project: &Path) -> Self {
        let root = scenario_workspace("targets");
        let (path, lock) = (0..)
            .find_map(|slot: u32| {
                let lock = fs::File::create(root.join(format!("{slot}.lock"))).unwrap();
                match lock.try_lock() {
                    Ok(()) => Some((root.join(slot.to_string()), lock)),
                    Err(fs::TryLockError::WouldBlock) => None,
                    Err(fs::TryLockError::Error(e)) => panic!("cannot lock a target dir: {e}"),
                }
            })
            .expect("a free target dir");
        let target = Self { path, _lock: lock };
        // Two projects have the same crates (`nucleo`, `cableado`…) at the same relative paths, and
        // cargo tells them apart only by the files' dates: the ones of the project before go.
        let cleaned = target
            .cargo(project)
            .args(["clean", "--workspace", "--quiet"])
            .status()
            .expect("failed to run cargo");
        assert!(cleaned.success(), "cargo clean --workspace");
        target
    }

    /// `cargo` in `project`, building here. Without debug info nor incremental state: nobody
    /// debugs these binaries nor builds them twice, and they are most of the disk.
    pub(super) fn cargo(&self, project: &Path) -> std::process::Command {
        let mut command = std::process::Command::new("cargo");
        command
            .current_dir(project)
            .env("CARGO_TARGET_DIR", &self.path)
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_INCREMENTAL", "0");
        command
    }

    pub(super) fn executable(&self, name: &str) -> PathBuf {
        self.path.join("debug").join(name)
    }
}

/// All that decides whether a project passes its checks: its files (`Cargo.lock` with them), the
/// runtime crates it builds against, the tools and this file.
fn fingerprint(output: &Path) -> String {
    let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut hasher = DefaultHasher::new();
    for (path, content) in project_tree(output) {
        (normalize_path(&path), content).hash(&mut hasher);
    }
    for name in crate::runtime::RUNTIME_CRATES {
        project_tree(
            &checkout
                .join("crates")
                .join(name.trim_start_matches("puerto-")),
        )
        .hash(&mut hasher);
    }
    fs::read(checkout.join("Cargo.toml"))
        .unwrap()
        .hash(&mut hasher);
    include_str!("project_checks.rs").hash(&mut hasher);
    for (tool, arg) in [("rustc", "-vV"), ("bun", "--version")] {
        let version = std::process::Command::new(tool).arg(arg).output();
        version.map(|o| o.stdout).ok().hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

#[test]
fn a_project_is_checked_again_only_when_something_in_it_changes() {
    let dir = temp_dir("fingerprint");
    cleanup(&dir);
    let project = |name: &str, migration: &str, sql: &str| {
        let root = dir.join(name);
        fs::create_dir_all(root.join("migraciones")).unwrap();
        fs::write(root.join("migraciones").join(migration), sql).unwrap();
        fingerprint(&root)
    };

    let first = project(
        "a",
        "20261227100000_crear_productos.sql",
        "CREATE TABLE a();",
    );
    // The same project generated later: only the date of its migrations differs.
    let later = project(
        "b",
        "20261227110000_crear_productos.sql",
        "CREATE TABLE a();",
    );
    let changed = project(
        "c",
        "20261227100000_crear_productos.sql",
        "CREATE TABLE b();",
    );

    assert_eq!(first, later);
    assert_ne!(first, changed);
    cleanup(&dir);
}

/// Runs `cargo clippy --all-targets -D warnings` and `cargo test` inside a generated project.
///
/// Skipped when the same project already passed the same checks here ([`fingerprint`]).
pub(super) fn assert_generated_project_is_clean(output: &Path, name: &str, envs: &[(&str, &str)]) {
    patch_runtime_crates(output);
    // Before the fingerprint: a dependency released since the last run is a different project.
    let resolved = std::process::Command::new("cargo")
        .args(["generate-lockfile", "--quiet"])
        .current_dir(output)
        .status()
        .expect("failed to run cargo");
    assert!(
        resolved.success(),
        "scenario '{name}': cargo generate-lockfile"
    );
    let green = scenario_workspace("green").join(name);
    let fingerprint = fingerprint(output);
    if std::env::var_os("CI").is_none()
        && fs::read_to_string(&green).is_ok_and(|passed| passed == fingerprint)
    {
        eprintln!("scenario '{name}': unchanged since it last passed — skipping");
        return;
    }

    let target = TargetDir::take(output);
    for args in [
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ][..],
        // Built apart, so the turn below only covers running the tests.
        &["test", "--workspace", "--no-run"][..],
        &["test", "--workspace"][..],
        // The project's own `task format`: generated code is formatted as it is written.
        &["fmt", "--all", "--", "--check"][..],
    ] {
        let _turn = (args == ["test", "--workspace"]
            && envs.iter().any(|(key, _)| *key == "DATABASE_URL"))
        .then(sqlx_test_turn);
        let result = target
            .cargo(output)
            .args(args)
            .envs(envs.iter().copied())
            .output()
            .expect("failed to run cargo");

        if !result.status.success() {
            eprintln!("stdout:\n{}", String::from_utf8_lossy(&result.stdout));
            eprintln!("stderr:\n{}", String::from_utf8_lossy(&result.stderr));
            panic!(
                "scenario '{name}': generated project failed `cargo {}`",
                args.join(" ")
            );
        }
    }

    assert_spec_export_is_stable(output, &target, name, envs);
    if output.join("web").is_dir() {
        assert_web_is_clean(output, name);
    }
    if let Some((_, database_url)) = envs.iter().find(|(key, _)| *key == "DATABASE_URL") {
        assert_startup_reports_a_database_that_is_down(output, &target, database_url);
    }
    fs::write(green, fingerprint).unwrap();
}

/// Waits until no other scenario is running its `#[sqlx::test]`s; the turn ends when the file is
/// dropped, or when the process dies. sqlx names each test database after the test's path, and
/// scenarios with the same entity share those paths: two of them at once on one server collide
/// (`pg_database_datname_index`, or one drops the other's database) and pass only on a retry.
fn sqlx_test_turn() -> fs::File {
    let lock = fs::File::create(scenario_workspace("").join("sqlx-test.lock"))
        .expect("failed to open the sqlx test lock");
    lock.lock().expect("failed to take the sqlx test lock");
    lock
}

/// Builds the project against the runtime crates in this checkout, not the ones on crates.io: the
/// templates and an unreleased runtime change are tested together (ADR-0017). Done by the harness
/// only — `puerto nuevo` never writes it, so it is not in the snapshots either.
pub(super) fn patch_runtime_crates(output: &Path) {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let manifest = output.join("Cargo.toml");
    let mut src = fs::read_to_string(&manifest).unwrap();
    let mut patch = String::from("\n[patch.crates-io]\n");
    // `puerto-nucleo` lives in `crates/nucleo`, `puerto-web` in `crates/web`, … Only the crates the
    // project names: an unused patch is a cargo warning in every build.
    for name in crate::runtime::RUNTIME_CRATES {
        if !src.contains(&format!("{name} = ")) {
            continue;
        }
        let dir = name.trim_start_matches("puerto-");
        let path = crates.join(dir).canonicalize().unwrap();
        patch.push_str(&format!("{name} = {{ path = {path:?} }}\n"));
    }
    if !src.contains("[patch.crates-io]") {
        src.push_str(&patch);
        fs::write(&manifest, src).unwrap();
    }
}

/// The first `cargo test` of a project wrote `docs/api/openapi.json` (it was missing). A
/// second run compares against it: the strict path users hit after every scaffold, and proof the
/// export is deterministic.
fn assert_spec_export_is_stable(
    output: &Path,
    target: &TargetDir,
    name: &str,
    envs: &[(&str, &str)],
) {
    assert!(
        output.join("docs/api/openapi.json").exists(),
        "scenario '{name}': `cargo test` did not export docs/api/openapi.json"
    );
    let result = target
        .cargo(output)
        .args(["test", "-p", "api", "openapi"])
        .envs(envs.iter().copied())
        .output()
        .expect("failed to run cargo");
    if !result.status.success() {
        eprintln!("stdout:\n{}", String::from_utf8_lossy(&result.stdout));
        eprintln!("stderr:\n{}", String::from_utf8_lossy(&result.stderr));
        panic!("scenario '{name}': the exported spec differs from the one just written");
    }
}

/// Runs the frontend's own checks inside a generated project: install, wire types from the
/// exported spec, typecheck, Biome, dependency-cruiser, `bun test` and a production build. Needs
/// `bun` on `PATH`, and `docs/api/openapi.json` (`assert_generated_project_is_clean` exports it,
/// then calls this for every web scenario: a few seconds each, against minutes of `cargo`).
///
/// `bun run lint` runs **before** any formatting: the generated TypeScript must come out
/// Biome-clean. (`task web:sync` formats too — the net for names long enough to wrap a line.)
fn assert_web_is_clean(output: &Path, name: &str) {
    let web = output.join("web");
    // 27.3: the messages are the user's; the tests read them from mensajes.ts, so a changed one
    // must not break them.
    if let Ok(contexts) = fs::read_dir(web.join("src/contextos")) {
        for context in contexts.flatten() {
            let path = context.path().join("mensajes.ts");
            if let Ok(messages) = fs::read_to_string(&path) {
                let changed = messages
                    .replace("Estos valores ya están en uso", "Ya hay uno igual")
                    .replace(": campo obligatorio\"", ": rellénalo\"");
                fs::write(&path, changed).unwrap();
            }
        }
    }
    for args in [
        &["install"][..],
        &["run", "openapi:types"][..],
        &["run", "typecheck"][..],
        &["run", "lint"][..],
        &["run", "lint:arch"][..],
        &["test"][..],
        &["run", "build"][..],
    ] {
        let result = std::process::Command::new("bun")
            .args(args)
            .current_dir(&web)
            .output()
            .expect("bun not found — the web scenarios need it on PATH (https://bun.sh)");

        if !result.status.success() {
            eprintln!("stdout:\n{}", String::from_utf8_lossy(&result.stdout));
            eprintln!("stderr:\n{}", String::from_utf8_lossy(&result.stderr));
            panic!(
                "scenario '{name}': generated frontend failed `bun {}`",
                args.join(" ")
            );
        }
    }
    assert!(web.join("src/api/esquema.d.ts").exists(), "{name}");
}

/// Phase 15.2: the server (and the worker) started against a database that is down end with a
/// message and a hint — exit code 1, no panic, no password.
fn assert_startup_reports_a_database_that_is_down(
    output: &Path,
    target: &TargetDir,
    database_url: &str,
) {
    let binaries: Vec<(&str, &str)> = [
        ("api", "presentacion/api"),
        ("worker", "presentacion/worker"),
    ]
    .into_iter()
    .filter(|(_, dir)| output.join(dir).is_dir())
    .collect();
    for (binary, member) in &binaries {
        let built = target
            .cargo(output)
            .args(["build", "-p", binary])
            .env("DATABASE_URL", database_url)
            .env("SQLX_OFFLINE", "false")
            .status()
            .expect("failed to run cargo");
        assert!(built.success(), "cargo build -p {binary}");

        // The executable is the `[[bin]]` name when the member declares one (api's is the
        // project's name), else the package's.
        let manifest = fs::read_to_string(output.join(member).join("Cargo.toml")).unwrap();
        let executable = manifest
            .split_once("[[bin]]")
            .and_then(|(_, bin)| bin.lines().find_map(|l| l.strip_prefix("name = ")))
            .map_or(*binary, |name| name.trim_matches('"'));

        // Nothing listens on port 1.
        let run = output_within(
            std::process::Command::new(target.executable(executable))
                .env("DATABASE_URL", "postgres://devuser:s3cret@127.0.0.1:1/shop")
                .env("PUERTO_BANNER", "false")
                .current_dir(output),
            std::time::Duration::from_secs(60),
        )
        .unwrap_or_else(|| {
            panic!("{binary}: still serving after 60s with its database down — it never opened the pool")
        });
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(1), "{binary}: {stderr}");
        assert!(stderr.contains("127.0.0.1:1/shop"), "{binary}: {stderr}");
        assert!(
            stderr.contains("¿está arrancada la base de datos? `task docker-compose:up`"),
            "{binary}: {stderr}"
        );
        assert!(!stderr.contains("panicked"), "{binary}: {stderr}");
        assert!(!stderr.contains("s3cret"), "{binary}: {stderr}");
    }
}

/// A directory of the matrix: a scenario's project, the target dirs or the green marks.
///
/// Lives under Puerto's own `target/`, not `/tmp`: a full build tree per scenario is gigabytes,
/// and on a tmpfs `/tmp` the matrix hits "Disk quota exceeded" instead of reporting on the code.
/// `cleanup()` on success keeps the total bounded by how many scenarios run concurrently; a
/// failing scenario keeps its tree for inspection.
pub(super) fn scenario_workspace(scenario: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/compile-matrix")
        .join(scenario);
    let _ = fs::create_dir_all(&root);
    root
}
