use super::web::fits;
use include_dir::{Dir, include_dir};
use std::collections::HashMap;
use std::sync::OnceLock;
use tera::{Tera, Value};

static TEMPLATES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/src/templates");

/// A template that failed to render. Its message names the template and the whole tera cause
/// chain — `tera::Error`'s own `Display` stops at "Failed to render '…'" and hides the reason.
#[derive(Debug)]
pub struct RenderError {
    template: String,
    cause: String,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "no se puede renderizar la plantilla {}: {}",
            self.template, self.cause
        )
    }
}

impl std::error::Error for RenderError {}

pub fn render(template_name: &str, ctx: &tera::Context) -> Result<String, RenderError> {
    render_tera(template_name, ctx).map_err(|e| {
        let mut cause = e.to_string();
        let mut source = std::error::Error::source(&e);
        while let Some(s) = source {
            cause.push_str(": ");
            cause.push_str(&s.to_string());
            source = s.source();
        }
        RenderError {
            template: template_name.to_string(),
            cause,
        }
    })
}

fn render_tera(template_name: &str, ctx: &tera::Context) -> Result<String, tera::Error> {
    match templates() {
        Ok(tera) => tera.render(template_name, ctx),
        Err(e) => Err(tera::Error::msg(e)),
    }
}

/// Every embedded template, parsed once. One `Tera` instance holds them all so a template can
/// `{% import %}` macros from another (`domain/value_object_macros.tera`).
fn templates() -> &'static Result<Tera, String> {
    static TERA: OnceLock<Result<Tera, String>> = OnceLock::new();
    TERA.get_or_init(|| {
        let mut files = vec![];
        collect(&TEMPLATES, &mut files)?;
        let mut tera = Tera::default();
        tera.register_filter("first_that_fits", first_that_fits);
        tera.add_raw_templates(files).map_err(|e| {
            let mut msg = e.to_string();
            let mut source = std::error::Error::source(&e);
            while let Some(s) = source {
                msg.push_str(&format!(": {s}"));
                source = s.source();
            }
            msg
        })?;
        Ok(tera)
    })
}

/// `{% filter first_that_fits %}`: the same code in each layout Biome may give it, the most compact
/// first, with a line `<or>` between them. Keeps the first whose lines all fit, else the last.
fn first_that_fits(block: &Value, _: &HashMap<String, Value>) -> tera::Result<Value> {
    let block = block.as_str().unwrap_or_default();
    // The newline after the opening tag is the tag's, not the code's.
    let block = block.strip_prefix('\n').unwrap_or(block);
    let layouts = block.split("\n<or>\n");
    let chosen = layouts.clone().find(|layout| layout.lines().all(fits));
    Ok(chosen.or(layouts.last()).into())
}

fn collect(
    dir: &'static Dir<'static>,
    out: &mut Vec<(String, &'static str)>,
) -> Result<(), String> {
    for file in dir.files() {
        let name = file.path().to_string_lossy().into_owned();
        let content = file
            .contents_utf8()
            .ok_or_else(|| format!("la plantilla {name} no es UTF-8"))?;
        out.push((name, content));
    }
    for sub in dir.dirs() {
        collect(sub, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Biome's limit is 100 columns, the 100th included; when no layout fits, the most split one.
    #[test]
    fn first_that_fits_keeps_the_most_compact_layout_within_100_columns() {
        let layout_of = |name_len: usize| {
            let name = "n".repeat(name_len);
            let block = format!("\na({name})\n<or>\na(\n{name})\n<or>\na(\n{name}\n)");
            let chosen = first_that_fits(&block.into(), &HashMap::new()).unwrap();
            chosen.as_str().unwrap().replace(&name, "x")
        };

        assert_eq!(layout_of(97), "a(x)");
        assert_eq!(layout_of(98), "a(\nx)");
        assert_eq!(layout_of(100), "a(\nx\n)");
        assert_eq!(layout_of(101), "a(\nx\n)");
    }
}
