//! Formats a project after a generator wrote Rust into it.
//!
//! Templates and patchers produce valid Rust, not rustfmt's layout: blank-line runs, imports in
//! insertion order, lines past 100 columns once an entity name is long. The generated project's
//! `task format` (`cargo fmt --check`) would fail on code nobody wrote by hand. So every command
//! that writes Rust ends with `cargo fmt --all`, run with the project's own pinned toolchain and
//! `rustfmt.toml`, if any.
//!
//! The whole workspace, not the written files: `rustfmt` follows `mod` declarations, so formatting
//! a patched `lib.rs` already formats its crate.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs `cargo fmt --all` in `root`. `Err` carries what to tell the user.
pub fn format_project(root: &Path) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(["fmt", "--all"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("no se puede ejecutar `cargo fmt`: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let first_line = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    Err(format!("`cargo fmt` falló: {first_line}"))
}

/// [`format_project`] for the CLI: a project that cannot be formatted (no `rustfmt`, a declared
/// module whose file does not exist yet) is still generated — the user is told how to finish.
pub fn format_after_generation(root: &Path) {
    if let Err(e) = format_project(root) {
        eprintln!("⚠ el código generado se queda sin formatear: {e}");
        eprintln!("  Ejecuta `task format:fix` cuando el proyecto compile.");
    }
}

/// Each of `sources` (where it goes in the project, its Rust) as `cargo fmt` would leave it there,
/// without writing it (48.1). One `rustfmt` each, all at once: it reads one source from stdin, and
/// given a path it would follow its `mod` declarations.
pub fn format_sources(root: &Path, sources: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let failed = |e: std::io::Error| format!("no se puede ejecutar `rustfmt`: {e}");
    let mut running = vec![];
    for (path, source) in sources {
        // From its own directory: rustfmt looks for `rustfmt.toml` upwards from there.
        let dir = root.join(path);
        let mut child = Command::new("rustfmt")
            .args(["--edition", "2024"])
            .current_dir(dir.parent().unwrap_or(root))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        // A rustfmt that ends without reading breaks the pipe: its exit status says why.
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(source.as_bytes());
        }
        running.push(child);
    }
    let mut formatted = vec![];
    for child in running {
        let output = child.wait_with_output().map_err(failed)?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let first_line = stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            return Err(format!("`rustfmt` falló: {first_line}"));
        }
        formatted.push(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Ok(formatted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn crate_with(lib: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("Cargo.toml"),
            // Its own workspace root, like a generated project: under a TMPDIR inside another
            // workspace (cargo-mutants) cargo would otherwise attach it to that one.
            "[package]\nname = \"fmt-probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src/lib.rs"), lib).unwrap();
        dir
    }

    #[test]
    fn should_format_generated_rust_when_the_project_parses() {
        // Arrange
        let dir = crate_with("pub mod domain {\n}\n\n\npub fn  greet( ) {}\n");

        // Act
        let result = format_project(dir.path());

        // Assert
        assert_eq!(result, Ok(()));
        let lib = fs::read_to_string(dir.path().join("src/lib.rs")).unwrap();
        assert_eq!(lib, "pub mod domain {}\n\npub fn greet() {}\n");
    }

    #[test]
    fn should_report_instead_of_failing_when_a_declared_module_is_missing() {
        // Arrange
        let dir = crate_with("pub mod missing;\n");

        // Act
        let result = format_project(dir.path());

        // Assert
        let message = result.unwrap_err();
        assert!(message.starts_with("`cargo fmt` falló"), "{message}");
    }
}
