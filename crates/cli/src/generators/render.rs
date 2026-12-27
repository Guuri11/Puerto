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
        tera.register_filter("cell", cell);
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

/// `{{ f.display | cell(tag="td", indent=14) }}`: `<td>{display}</td>` as Biome prints it, with its
/// `a ? b : c` or its `a ?? b` split when it does not fit on a line of its own.
fn cell(display: &Value, args: &HashMap<String, Value>) -> tera::Result<Value> {
    let display = display.as_str().unwrap_or_default();
    let tag = args.get("tag").and_then(Value::as_str).unwrap_or_default();
    let indent = args.get("indent").and_then(Value::as_u64).unwrap_or(0);
    let pad = " ".repeat(indent as usize);

    let mut inner = vec![display.to_string()];
    if display.contains(" ? ") {
        inner.push(split_ternary(display, &format!("{pad}    ")));
    } else if let Some((known, other)) = display.split_once(" ?? ") {
        inner.push(format!("{known} ??\n{pad}    {other}"));
        // `TEXTOS_…[access] ?? access`, when not even its first half fits.
        if let Some((texts, access)) = known.strip_suffix(']').and_then(|k| k.split_once('[')) {
            inner.push(format!("{texts}[\n{pad}    {access}\n{pad}  ] ?? {other}"));
        }
    }
    let mut layouts = vec![format!("{pad}<{tag}>{{{display}}}</{tag}>")];
    layouts.extend(
        inner
            .iter()
            .map(|i| format!("{pad}<{tag}>\n{pad}  {{{i}}}\n{pad}</{tag}>")),
    );
    let chosen = layouts.iter().find(|layout| layout.lines().all(fits));
    Ok(chosen.or(layouts.last()).cloned().into())
}

/// `cond ? a : b`, a branch per line at `pad`; those of a ternary in `b`, deeper.
fn split_ternary(expr: &str, pad: &str) -> String {
    let branches = expr
        .split_once(" ? ")
        .and_then(|(cond, rest)| Some((cond, rest.split_once(" : ")?)));
    match branches {
        Some((cond, (yes, no))) => format!(
            "{cond}\n{pad}? {yes}\n{pad}: {}",
            split_ternary(no, &format!("{pad}  "))
        ),
        None => expr.to_string(),
    }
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

    /// The splits no scenario's names reach: an enum's index and a ternary inside another.
    #[test]
    fn cell_splits_an_enum_index_and_a_nested_ternary_as_biome_does() {
        let cell_of = |display: &str| {
            let args = HashMap::from([
                ("tag".to_string(), "dd".into()),
                ("indent".to_string(), 0.into()),
            ]);
            let cell = cell(&display.into(), &args).unwrap();
            cell.as_str().unwrap().to_string()
        };
        let texts = format!("TEXTOS_{}", "X".repeat(80));

        assert_eq!(
            cell_of(&format!("{texts}[orden.estado] ?? orden.estado")),
            format!("<dd>\n  {{{texts}[\n    orden.estado\n  ] ?? orden.estado}}\n</dd>")
        );
        let orden = "o".repeat(40);
        assert_eq!(
            cell_of(&format!(
                "{orden}.x == null ? \"—\" : {orden}.x ? \"Sí\" : \"No\""
            )),
            format!(
                "<dd>\n  {{{orden}.x == null\n    ? \"—\"\n    : {orden}.x\n      ? \"Sí\"\n      : \"No\"}}\n</dd>"
            )
        );
    }
}
