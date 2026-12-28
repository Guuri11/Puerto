//! The crates of a context (ADR-0023): their `Cargo.toml`, their flat `lib.rs` and their entry in
//! the root `[workspace.dependencies]`.

use std::{fs, path::Path};

use crate::generators::layout::{self, Layer, Place};
use crate::generators::naming::{pascal_to_snake, write_file};
use crate::generators::render::render;
use crate::puerto_toml::{Field, ValueObjectDefinition};

/// What a context's crates depend on besides their own layers.
#[derive(Debug, Default, Clone)]
pub struct ContextDeps {
    /// The other contexts its fields reference (ADR-0022): `dominio_<r>`, and `infra_<r>` for the
    /// seeds.
    pub refs: Vec<String>,
    /// It uses a shared value object: `nucleo`.
    pub shared: bool,
    /// Its writes go through a unit of work and record events (ADR-0018).
    pub events: bool,
    pub db: bool,
    /// An auth project: the tests' callers come from `puerto-nucleo`'s doubles.
    pub auth: bool,
    /// It has a `fichero` field (Fase 38): the use cases' tests take the in-memory file store from
    /// `puerto-nucleo`'s doubles.
    pub files: bool,
}

impl ContextDeps {
    pub fn of(
        place: &Place,
        fields: &[Field],
        shared_vos: &[ValueObjectDefinition],
        db: bool,
        events: bool,
    ) -> Self {
        let mut refs: Vec<String> = fields
            .iter()
            .filter_map(|f| f.references.as_deref())
            .map(|target| place.of(&pascal_to_snake(target)).context().to_string())
            // Its own (a self reference, Fase 29, or another entity of the context) is this crate.
            .filter(|context| context != place.context())
            .collect();
        refs.sort();
        refs.dedup();
        Self {
            refs,
            shared: fields
                .iter()
                .any(|f| crate::generators::types::is_shared_vo(f, shared_vos)),
            events,
            db,
            auth: false,
            files: fields.iter().any(crate::generators::types::is_file),
        }
    }

    /// The dependencies of a CRUD context with these `fields`, in the project of `base`.
    pub fn read(base: &Path, place: &Place, fields: &[Field]) -> Self {
        let config = crate::puerto_toml::read(base).ok();
        let project = config
            .as_ref()
            .map(|c| c.project.clone())
            .unwrap_or_default();
        let shared_vos = config.map(|c| c.value_object).unwrap_or_default();
        Self {
            auth: project.has_auth(),
            ..Self::of(place, fields, &shared_vos, project.db, project.has_events())
        }
    }
}

/// Writes the crate's `Cargo.toml` and `lib.rs` (the entity's module, for one with a module) and
/// declares it in the workspace: what a layer generator does once its files are on disk.
pub fn finish(
    base: &Path,
    c: &Place,
    layer: Layer,
    deps: &ContextDeps,
) -> Result<(), Box<dyn std::error::Error>> {
    write_manifest(base, c, layer, deps)?;
    let modules = layout::modules_file(c, layer);
    write_modules(base, &layout::source_dir(c, layer), &modules, "")?;
    if let Some(module) = c.module() {
        let lib = layout::crate_lib(c, layer);
        if !base.join(&lib).exists() {
            write_file(&base.join(&lib), "")?;
        }
        add_lib_module(base, &lib, module)?;
    }
    add_internal_dependency(
        base,
        &layout::crate_name(c, layer),
        &layout::crate_dir(c, layer),
    )?;
    sync_workspace_dependencies(base)?;
    Ok(())
}

/// The crate's `Cargo.toml`. In a context with more entities (ADR-0043), one that is there only
/// gains what `deps` asks for: the rest is another entity's, or was written by hand.
fn write_manifest(
    base: &Path,
    c: &Place,
    layer: Layer,
    deps: &ContextDeps,
) -> Result<(), Box<dyn std::error::Error>> {
    let template = match layer {
        Layer::Domain => "contexto/dominio_cargo.tera",
        Layer::Application => "contexto/aplicacion_cargo.tera",
        Layer::Infrastructure => "contexto/infra_cargo.tera",
        Layer::Rest => "contexto/rest_cargo.tera",
    };
    let mut ctx = tera::Context::new();
    ctx.insert("c", c.context());
    ctx.insert("refs", &deps.refs);
    ctx.insert("shared", &deps.shared);
    ctx.insert("events", &deps.events);
    ctx.insert("db", &deps.db);
    ctx.insert("auth", &deps.auth);
    ctx.insert("files", &deps.files);
    let manifest = layout::crate_manifest(c, layer);
    let content = render(template, &ctx)?;
    if c.is_shared() && base.join(&manifest).exists() {
        return add_to_manifest(base, &manifest, &content);
    }
    write_file(&base.join(manifest), &content)?;
    Ok(())
}

/// `manifest` with the dependencies and the features of `wanted` that it lacks.
fn add_to_manifest(
    base: &Path,
    manifest: &str,
    wanted: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join(manifest);
    let mut section = "";
    for line in wanted.lines() {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let Some((name, value)) = line.split_once(" = ")
            && section.ends_with("dependencies")
        {
            crate::generators::bootstrap::add_crate_dependency(
                base, manifest, section, name, value,
            )?;
        }
    }
    let features = |src: &str| -> std::io::Result<Vec<String>> {
        let table = parse_manifest(&path, src)?;
        let list = table.get("features").and_then(|f| f.get("pruebas"));
        let names = list.and_then(toml::Value::as_array).into_iter().flatten();
        Ok(names
            .filter_map(|f| f.as_str().map(str::to_string))
            .collect())
    };
    let mut src = fs::read_to_string(&path)?;
    let there = features(&src)?;
    // Backwards, as each one goes first.
    for feature in features(wanted)?
        .iter()
        .rev()
        .filter(|f| !there.contains(f))
    {
        const OPEN: &str = "\npruebas = [";
        let at = src.find(OPEN).map(|at| at + OPEN.len()).ok_or_else(|| {
            format!("{manifest}: su feature `pruebas` no empieza por `pruebas = [`; añádele \"{feature}\"")
        })?;
        let comma = if src[at..].trim_start().starts_with(']') {
            ""
        } else {
            ", "
        };
        src.insert_str(at, &format!("\"{feature}\"{comma}"));
    }
    fs::write(&path, src)?;
    Ok(())
}

/// The crate's `lib.rs`: see [`write_modules`].
pub fn write_lib(base: &Path, crate_dir: &str, header: &str) -> std::io::Result<()> {
    let src = format!("{crate_dir}/src");
    write_modules(base, &src, &format!("{src}/lib.rs"), header)
}

/// The file that declares the modules of `dir` (a crate's `lib.rs`, or an entity's module), written
/// whole from what is on disk: one `pub mod` per file, sorted, and the files of `pruebas/` behind the
/// `pruebas` feature (ADR-0023 § 5). `header` goes first (a doc comment, or nothing).
fn write_modules(base: &Path, dir: &str, file: &str, header: &str) -> std::io::Result<()> {
    let src = base.join(dir);
    let modules: Vec<String> = modules_in(&src)?
        .into_iter()
        .filter(|m| m != "lib" && m != "main")
        .collect();
    let tests = modules_in(&src.join("pruebas"))?;
    let mut out = header.to_string();
    if !header.is_empty() && !(modules.is_empty() && tests.is_empty()) {
        out.push('\n');
    }
    for module in &modules {
        out.push_str(&format!("pub mod {module};\n"));
    }
    if !tests.is_empty() {
        if !modules.is_empty() {
            out.push('\n');
        }
        out.push_str("#[cfg(any(test, feature = \"pruebas\"))]\npub mod pruebas {\n");
        for module in tests {
            out.push_str(&format!("    pub mod {module};\n"));
        }
        out.push_str("}\n");
    }
    write_file(&base.join(file), &out)
}

/// The `.rs` files directly in `dir`, without extension and sorted; none when it does not exist.
fn modules_in(dir: &Path) -> std::io::Result<Vec<String>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(vec![]);
    };
    let mut modules = vec![];
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "rs")
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            modules.push(stem.to_string());
        }
    }
    modules.sort();
    Ok(modules)
}

/// Adds `pub mod <module>;` to a crate's `lib.rs` when it is not there: `generar caso-de-uso`.
pub fn add_lib_module(
    base: &Path,
    lib: &str,
    module: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = base.join(lib);
    let src = fs::read_to_string(&path)?;
    let line = format!("pub mod {module};");
    if src.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    // After the last top-level `pub mod x;`, so a `pruebas` block stays last.
    let mut lines: Vec<&str> = src.lines().collect();
    let at = lines
        .iter()
        .rposition(|l| l.starts_with("pub mod ") && l.ends_with(';'))
        .map_or(0, |i| i + 1);
    lines.insert(at, &line);
    fs::write(&path, lines.join("\n") + "\n")?;
    Ok(())
}

/// Declares one of the project's crates in the root `[workspace.dependencies]`, at the end of the
/// table, so every `Cargo.toml` names it with `{ workspace = true }`.
pub fn add_internal_dependency(
    base: &Path,
    name: &str,
    dir: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if dir.starts_with(layout::CONTEXTS_DIR) {
        add_contexts_member(base)?;
    }
    crate::generators::project::insert_workspace_dependency(
        base,
        name,
        &format!("{{ path = \"{dir}\" }}"),
        None,
    )
}

/// The workspace member glob of the contexts. Cargo reads a glob that matches nothing as a path
/// and fails to load it, so a project without contexts (`--sin-demo`) lists none until the first.
pub const CONTEXTS_MEMBER: &str = "\"contextos/*/*\"";

fn add_contexts_member(base: &Path) -> std::io::Result<()> {
    let path = base.join(layout::WORKSPACE_MANIFEST);
    let src = fs::read_to_string(&path)?;
    if src.contains(CONTEXTS_MEMBER) {
        return Ok(());
    }
    fs::write(
        &path,
        src.replacen(
            "\"presentacion/*\"]",
            &format!("{CONTEXTS_MEMBER}, \"presentacion/*\"]"),
            1,
        ),
    )
}

/// Drops the contexts' member glob: `--sin-demo` removes the only context.
pub fn remove_contexts_member(base: &Path) -> std::io::Result<()> {
    let path = base.join(layout::WORKSPACE_MANIFEST);
    let src = fs::read_to_string(&path)?;
    fs::write(&path, src.replacen(&format!("{CONTEXTS_MEMBER}, "), "", 1))
}

/// Removes one of the project's crates from the root `[workspace.dependencies]` (`--sin-demo`).
pub fn remove_internal_dependency(base: &Path, name: &str) -> std::io::Result<()> {
    remove_dependency_line(base, layout::WORKSPACE_MANIFEST, name)
}

/// Removes the `name = …` lines of the manifest `manifest`, whatever its section.
pub fn remove_dependency_line(base: &Path, manifest: &str, name: &str) -> std::io::Result<()> {
    let path = base.join(manifest);
    let src = fs::read_to_string(&path)?;
    let prefix = format!("{name} = ");
    let out: String = src
        .split_inclusive('\n')
        .filter(|l| !l.starts_with(&prefix))
        .collect();
    fs::write(&path, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("puerto_crates_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("k/src/pruebas")).unwrap();
        dir
    }

    #[test]
    fn should_declare_every_file_and_put_the_test_helpers_behind_the_feature() {
        let dir = temp("lib");
        for f in ["modelo.rs", "errores.rs", "lib.rs", "pruebas/madres.rs"] {
            fs::write(dir.join("k/src").join(f), "").unwrap();
        }

        write_lib(&dir, "k", "").unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("k/src/lib.rs")).unwrap(),
            "pub mod errores;\npub mod modelo;\n\n#[cfg(any(test, feature = \"pruebas\"))]\n\
             pub mod pruebas {\n    pub mod madres;\n}\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_add_a_module_before_the_test_helpers_once() {
        let dir = temp("add");
        let lib = "k/src/lib.rs";
        fs::write(
            dir.join(lib),
            "pub mod a;\n\n#[cfg(test)]\npub mod pruebas {\n    pub mod madres;\n}\n",
        )
        .unwrap();

        add_lib_module(&dir, lib, "b").unwrap();
        add_lib_module(&dir, lib, "b").unwrap();

        assert_eq!(
            fs::read_to_string(dir.join(lib)).unwrap(),
            "pub mod a;\npub mod b;\n\n#[cfg(test)]\npub mod pruebas {\n    pub mod madres;\n}\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

/// The third-party crates Puerto's manifests name, in the order the root `Cargo.toml` lists them,
/// each with the lines it is declared with.
/// A project keeps the line it has: a version that changes here goes in the release's Migration Guide.
const THIRD_PARTY: &[(&str, &str)] = &[
    ("async-trait", "async-trait = \"0.1\"\n"),
    ("thiserror", "thiserror = \"2\"\n"),
    ("tracing", "tracing = \"0.1\"\n"),
    (
        "uuid",
        "uuid = { version = \"1\", features = [\"v4\", \"serde\"] }\n",
    ),
    (
        "chrono",
        "chrono = { version = \"0.4\", features = [\"serde\"] }\n",
    ),
    (
        "serde",
        "serde = { version = \"1\", features = [\"derive\"] }\n",
    ),
    ("serde_json", "serde_json = \"1\"\n"),
    ("mockall", "mockall = \"0.13\"\n"),
    (
        "tokio",
        "tokio = { version = \"1\", features = [\"rt-multi-thread\", \"macros\"] }\n",
    ),
    ("poem", "poem = \"3\"\n"),
    (
        "poem-openapi",
        "# Feature `chrono`: sin ella, poem-openapi no implementa `Type` para DateTime<Utc>.\n\
         poem-openapi = { version = \"5\", features = [\"swagger-ui\", \"uuid\", \"chrono\"] }\n",
    ),
    (
        "sqlx",
        "sqlx = { version = \"0.8\", features = [\"runtime-tokio-rustls\", \"postgres\", \"macros\", \
         \"migrate\", \"uuid\", \"chrono\", \"json\"] }\n",
    ),
];

const THIRD_PARTY_HEADER: &str = "# Crates de terceros: una sola versión para todo el proyecto.\n";

/// The root `[workspace.dependencies]` declares the third-party crates (and `nucleo`) the members
/// name: Cargo warns about every declared one no member uses
/// (`cargo::unused_workspace_dependencies`), in every build. Run after anything writes a
/// manifest. A third-party crate that is declared stays as the user left it, and goes, unused,
/// only if its line is still Puerto's.
pub fn sync_workspace_dependencies(base: &Path) -> std::io::Result<()> {
    let path = base.join(layout::WORKSPACE_MANIFEST);
    let Ok(src) = fs::read_to_string(&path) else {
        return Ok(());
    };
    let used = names_used_by_members(base)?;
    let is_used = |name: &str| used.iter().any(|u| u == name);
    let mut out = src.clone();
    for (i, (name, lines)) in THIRD_PARTY.iter().enumerate() {
        let manifest = parse_manifest(&path, &out)?;
        let declared = manifest
            .get("workspace")
            .and_then(|w| w.get("dependencies"))
            .and_then(toml::Value::as_table);
        let Some(declared) = declared else { break };
        if !is_used(name) {
            if let Some(at) = find_untouched(&out, lines) {
                out.replace_range(at..at + lines.len(), "");
            }
        } else if !declared.contains_key(*name) {
            let before = THIRD_PARTY[..i].iter().map(|(n, _)| *n);
            let at = insertion_point(&out, before.filter(|n| declared.contains_key(*n)).rev());
            let newline = if out[..at].ends_with('\n') { "" } else { "\n" };
            out.insert_str(at, &format!("{newline}{lines}"));
        }
    }
    out = out
        .split_inclusive('\n')
        .filter(|line| {
            let name = line.split(" = ").next().unwrap_or("").trim();
            let managed = name == "nucleo" || crate::runtime::RUNTIME_CRATES.contains(&name);
            !managed || is_used(name)
        })
        .collect();
    if is_used("nucleo") && !out.lines().any(|l| l.starts_with("nucleo = ")) {
        out = out.replacen(
            "cada `Cargo.toml` los nombra con `{ workspace = true }`.\n",
            "cada `Cargo.toml` los nombra con `{ workspace = true }`.\nnucleo = { path = \"nucleo\" }\n",
            1,
        );
    }
    if out != src {
        fs::write(&path, out)?;
    }
    // A runtime crate a member names again (the first context of a `--sin-demo` project).
    for name in crate::runtime::RUNTIME_CRATES {
        if is_used(name) {
            crate::generators::project::add_workspace_dependency(base, name)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
        }
    }
    Ok(())
}

pub(crate) fn parse_manifest(path: &Path, src: &str) -> std::io::Result<toml::Table> {
    src.parse()
        .map_err(|e| std::io::Error::other(format!("{}: {e}", path.display())))
}

/// Where `lines` start in `manifest`, unless a comment of the user's sits on top of them.
fn find_untouched(manifest: &str, lines: &str) -> Option<usize> {
    let at = manifest.find(&format!("\n{lines}"))? + 1;
    let above = manifest[..at].split_inclusive('\n').next_back()?;
    (!above.starts_with('#') || above == THIRD_PARTY_HEADER).then_some(at)
}

/// Where a third-party crate goes: after the first of `before` with an entry of its own, else at
/// the top of the block, or of the table once its header is gone.
fn insertion_point<'a>(manifest: &str, before: impl Iterator<Item = &'a str>) -> usize {
    let after_line = |at: usize| {
        manifest[at..]
            .find('\n')
            .map_or(manifest.len(), |i| at + i + 1)
    };
    let table = manifest
        .find("[workspace.dependencies]")
        .map_or(manifest.len(), after_line);
    for name in before {
        let mut start = table;
        for line in manifest[table..].split_inclusive('\n') {
            let is_entry = line
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with([' ', '=', '.']));
            if is_entry {
                // A value can span lines: the entry ends where it parses.
                let mut end = after_line(start);
                while end < manifest.len() && manifest[start..end].parse::<toml::Table>().is_err() {
                    end = after_line(end);
                }
                return end;
            }
            start += line.len();
        }
    }
    manifest
        .find(THIRD_PARTY_HEADER)
        .map_or(table, |at| at + THIRD_PARTY_HEADER.len())
}

/// Every name a member's manifest takes from the workspace, in any of the forms Cargo reads.
fn names_used_by_members(base: &Path) -> std::io::Result<Vec<String>> {
    let mut manifests = vec![
        base.join(layout::NUCLEO_DIR).join("Cargo.toml"),
        base.join(layout::MIGRADOR_DIR).join("Cargo.toml"),
    ];
    for dir in [layout::CONTEXTS_DIR, "presentacion"] {
        let Ok(entries) = fs::read_dir(base.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.join("Cargo.toml").exists() {
                manifests.push(path.join("Cargo.toml"));
            }
            if let Ok(layers) = fs::read_dir(&path) {
                manifests.extend(layers.flatten().map(|l| l.path().join("Cargo.toml")));
            }
        }
    }
    let mut used = vec![];
    for manifest in manifests {
        let Ok(src) = fs::read_to_string(&manifest) else {
            continue;
        };
        collect_workspace_names(&parse_manifest(&manifest, &src)?, &mut used);
    }
    Ok(used)
}

fn collect_workspace_names(manifest: &toml::Table, used: &mut Vec<String>) {
    let table = |name: &str| manifest.get(name).and_then(toml::Value::as_table);
    for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
        for (name, value) in table(kind).into_iter().flatten() {
            let inherited = value.get("workspace").and_then(toml::Value::as_bool);
            if inherited == Some(true) && !used.contains(name) {
                used.push(name.clone());
            }
        }
    }
    for target in table("target").into_iter().flat_map(toml::Table::values) {
        if let Some(target) = target.as_table() {
            collect_workspace_names(target, used);
        }
    }
}

#[cfg(test)]
mod sync_tests {
    use super::*;

    #[test]
    fn should_declare_only_the_crates_some_member_names() {
        let dir = std::env::temp_dir().join("puerto_crates_sync");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("contextos/p/dominio")).unwrap();
        fs::create_dir_all(dir.join("nucleo")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[workspace.dependencies]\n# Crates de terceros: una sola versión para todo el proyecto.\n\
             thiserror = \"2\"\nmockall = \"0.13\"\nmine = \"1\"\n\n# The Puerto runtime\n\
             # on the same minor as the `puerto` CLI that generated this project.\n\
             puerto-web = \"0.1\"\n\n# Los crates de este proyecto: cada `Cargo.toml` los nombra con \
             `{ workspace = true }`.\nnucleo = { path = \"nucleo\" }\n",
        )
        .unwrap();
        fs::write(
            dir.join("contextos/p/dominio/Cargo.toml"),
            "[dependencies]\nuuid = { workspace = true }\nthiserror = { workspace = true }\n\
             puerto-nucleo = { workspace = true }\n",
        )
        .unwrap();
        fs::write(dir.join("nucleo/Cargo.toml"), "[dependencies]\n").unwrap();

        sync_workspace_dependencies(&dir).unwrap();

        let root = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(
            root.contains("thiserror = \"2\"\nuuid = { version"),
            "{root}"
        );
        assert!(!root.contains("mockall"), "{root}");
        assert!(
            root.contains("mine = \"1\""),
            "a line Puerto does not know stays: {root}"
        );
        assert!(!root.contains("puerto-web"), "{root}");
        assert!(root.contains("puerto-nucleo = \""), "{root}");
        assert!(!root.contains("nucleo = { path"), "{root}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The root manifest after a sync: `block` under the third-party header, and one member whose
    /// `[dependencies]` are `member`.
    fn synced(name: &str, block: &str, member: &str) -> String {
        let dir = std::env::temp_dir().join(format!("puerto_crates_sync_{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("contextos/p/dominio")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[workspace.dependencies]\n{THIRD_PARTY_HEADER}{block}\n[profile.dev]\ndebug = 1\n"
            ),
        )
        .unwrap();
        fs::write(
            dir.join("contextos/p/dominio/Cargo.toml"),
            format!("[dependencies]\n{member}"),
        )
        .unwrap();
        sync_workspace_dependencies(&dir).unwrap();
        let once = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        sync_workspace_dependencies(&dir).unwrap();
        let twice = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert_eq!(once, twice, "a second sync changes nothing");
        let _ = fs::remove_dir_all(&dir);
        let block = once
            .split_once(THIRD_PARTY_HEADER)
            .and_then(|(_, rest)| rest.split_once("\n[profile.dev]"))
            .unwrap()
            .0;
        block.to_string()
    }

    #[test]
    fn should_keep_a_dependency_as_the_user_left_it() {
        let block = "thiserror = \"2\"\n# preserve_order: el orden de las claves importa.\n\
                     serde_json = { version = \"1\", features = [\"preserve_order\"] }\n\
                     tokio = { version = \"1.40\", features = [\n    \"full\",\n] }\n\
                     # la mía\nmine = \"1\"\n";
        let member = "thiserror = { workspace = true }\nserde_json = { workspace = true }\n\
                      tokio = { workspace = true }\nmine = { workspace = true }\n";

        assert_eq!(synced("kept", block, member), block);
    }

    #[test]
    fn should_add_a_missing_dependency_in_its_place_of_the_list() {
        let block = "thiserror = \"2\"\nserde = { version = \"1\", features = [\n    \"derive\",\n] }\n\
                     # la mía\nmine = \"1\"\n";
        let member = "thiserror = { workspace = true }\nserde = { workspace = true }\n\
                      async-trait = { workspace = true }\nserde_json = { workspace = true }\n";

        assert_eq!(
            synced("added", block, member),
            "async-trait = \"0.1\"\nthiserror = \"2\"\n\
             serde = { version = \"1\", features = [\n    \"derive\",\n] }\nserde_json = \"1\"\n\
             # la mía\nmine = \"1\"\n"
        );
    }

    #[test]
    fn should_drop_an_unused_dependency_only_as_puerto_wrote_it() {
        let block = "thiserror = \"2\"\nuuid = { version = \"1\", features = [\"v7\"] }\n\
                     # la necesito yo\nserde_json = \"1\"\nmockall = \"0.13\"\n";
        let member = "thiserror = { workspace = true }\n";

        assert_eq!(
            synced("dropped", block, member),
            "thiserror = \"2\"\nuuid = { version = \"1\", features = [\"v7\"] }\n\
             # la necesito yo\nserde_json = \"1\"\n"
        );
    }

    #[test]
    fn should_see_a_use_in_every_form_cargo_reads() {
        let block = "thiserror = \"2\"\nserde_json = \"1\"\nmockall = \"0.13\"\npoem = \"3\"\n";
        let member = "thiserror.workspace = true\n\n[dependencies.serde_json]\nworkspace = true\n\n\
                      [dev-dependencies]\nmockall={workspace=true}\n\n\
                      [target.'cfg(unix)'.dependencies]\npoem = { workspace = true }\n";

        assert_eq!(synced("forms", block, member), block);
    }

    #[test]
    fn should_not_declare_twice_a_dependency_moved_out_of_the_block() {
        let block = "thiserror = \"2\"\n\n# JSON\nserde_json = \"1\"\n";
        let member = "thiserror = { workspace = true }\nserde_json = { workspace = true }\n";

        assert_eq!(synced("moved", block, member), block);
    }

    #[test]
    fn should_add_a_missing_dependency_when_the_header_is_gone() {
        let dir = std::env::temp_dir().join("puerto_crates_sync_header");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("contextos/p/dominio")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[workspace.dependencies]\n# Lo de fuera.\nthiserror = \"2\"\n",
        )
        .unwrap();
        fs::write(
            dir.join("contextos/p/dominio/Cargo.toml"),
            "[dependencies]\nthiserror = { workspace = true }\nchrono = { workspace = true }\n",
        )
        .unwrap();

        sync_workspace_dependencies(&dir).unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("Cargo.toml")).unwrap(),
            "[workspace.dependencies]\n# Lo de fuera.\nthiserror = \"2\"\n\
             chrono = { version = \"0.4\", features = [\"serde\"] }\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
