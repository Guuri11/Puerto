//! The generator forms: each one builds the arguments of a `puerto` command, which the TUI runs as
//! a child process. No generator is duplicated here; only its arguments are.
use crate::puerto_toml::PuertoConfig;

/// One input of a form.
#[derive(Debug)]
pub enum Input {
    /// A value: positional without `flag`, `--flag <value>` with one; left out when empty unless
    /// `required`.
    Text {
        label: &'static str,
        flag: Option<&'static str>,
        required: bool,
    },
    /// One of `puerto.toml`'s entities, positional.
    Entity,
    /// `--flag` when ticked.
    Check { flag: &'static str },
    /// The fields after `--`, as on the command line.
    Fields { required: bool },
    /// Anything else, as on the command line (quotes allowed): appended before the fields.
    Options,
}

/// What a generator needs from the project to make sense.
#[derive(Debug, PartialEq)]
pub enum Needs {
    Nothing,
    Events,
    Db,
    Web,
}

#[derive(Debug)]
pub struct Generator {
    pub name: &'static str,
    /// The command before the inputs: `["generar", "scaffold"]`.
    pub command: &'static [&'static str],
    pub help: &'static str,
    pub needs: Needs,
    pub inputs: &'static [Input],
}

const fn text(label: &'static str, required: bool) -> Input {
    Input::Text {
        label,
        flag: None,
        required,
    }
}

const fn option(label: &'static str, flag: &'static str) -> Input {
    Input::Text {
        label,
        flag: Some(flag),
        required: false,
    }
}

pub const GENERATORS: &[Generator] = &[
    Generator {
        name: "scaffold",
        command: &["generar", "scaffold"],
        help: "Una entidad nueva, todas sus capas",
        needs: Needs::Nothing,
        inputs: &[
            text("Nombre", true),
            Input::Fields { required: false },
            Input::Check { flag: "--forzar" },
            Input::Options,
        ],
    },
    Generator {
        name: "campo",
        command: &["generar", "campo"],
        help: "Campos nuevos en una entidad con código, sin pisar lo tuyo",
        needs: Needs::Nothing,
        inputs: &[Input::Entity, Input::Fields { required: true }],
    },
    Generator {
        name: "caso-de-uso",
        command: &["generar", "caso-de-uso"],
        help: "Un caso de uso más en una entidad",
        needs: Needs::Nothing,
        inputs: &[
            Input::Entity,
            text("Acción", true),
            Input::Check { flag: "--interno" },
        ],
    },
    Generator {
        name: "transicion",
        command: &["generar", "transicion"],
        help: "Un cambio de estado de punta a punta",
        needs: Needs::Nothing,
        inputs: &[
            Input::Entity,
            text("Verbo", true),
            option("Evento", "--evento"),
            option("Roles", "--rol"),
            Input::Check { flag: "--interno" },
            Input::Check { flag: "--solo-rol" },
        ],
    },
    Generator {
        name: "objeto-valor",
        command: &["generar", "objeto-valor"],
        help: "Un objeto valor compartido (un tipo, una clase o, con campos, un compuesto)",
        needs: Needs::Nothing,
        inputs: &[
            text("Nombre", true),
            text("Tipo", false),
            option("Ejemplo", "--ejemplo"),
            Input::Fields { required: false },
        ],
    },
    Generator {
        name: "correo",
        command: &["generar", "correo"],
        help: "Un correo: su puerto, sus plantillas y su enviador",
        needs: Needs::Nothing,
        inputs: &[
            text("Nombre", true),
            option("Tras", "--tras"),
            option("Para", "--para"),
            Input::Fields { required: false },
        ],
    },
    Generator {
        name: "evento",
        command: &["generar", "evento"],
        help: "Un evento de dominio propio de una entidad",
        needs: Needs::Events,
        inputs: &[Input::Entity, text("Nombre", true)],
    },
    Generator {
        name: "consumidor",
        command: &["generar", "consumidor"],
        help: "Un consumidor del worker",
        needs: Needs::Events,
        inputs: &[
            text("Nombre", true),
            Input::Text {
                label: "Tras",
                flag: Some("--tras"),
                required: true,
            },
            option("Usa", "--usa"),
        ],
    },
    Generator {
        name: "migracion",
        command: &["generar", "migracion"],
        help: "Una migración SQL vacía",
        needs: Needs::Db,
        inputs: &[text("Nombre", true)],
    },
    Generator {
        name: "web-bloque",
        command: &["generar", "web-bloque"],
        help: "Un bloque de la web (vacío: el catálogo)",
        needs: Needs::Web,
        inputs: &[
            text("Bloque", false),
            Input::Check { flag: "--forzar" },
            Input::Options,
        ],
    },
    Generator {
        name: "bootstrap",
        command: &["generar", "bootstrap"],
        help: "Vuelve a cablear cableado y bootstrap.rs desde puerto.toml",
        needs: Needs::Nothing,
        inputs: &[Input::Check {
            flag: "--permitir-faltantes",
        }],
    },
    Generator {
        name: "validar",
        command: &["validar"],
        help: "Comprueba que puerto.toml y el código están de acuerdo",
        needs: Needs::Nothing,
        inputs: &[],
    },
];

/// The generators that make sense in the project `config` describes.
pub fn available(config: &PuertoConfig) -> Vec<&'static Generator> {
    GENERATORS
        .iter()
        .filter(|g| match g.needs {
            Needs::Nothing => true,
            Needs::Events => config.project.has_events(),
            Needs::Db => config.project.db,
            Needs::Web => config.project.web,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Choice(usize),
    Check(bool),
}

/// A generator's form being filled in: one value per input, and the one with the cursor.
#[derive(Debug)]
pub struct Form {
    pub generator: &'static Generator,
    pub values: Vec<Value>,
    pub focus: usize,
}

impl Form {
    pub fn new(generator: &'static Generator) -> Self {
        let values = generator
            .inputs
            .iter()
            .map(|input| match input {
                Input::Entity => Value::Choice(0),
                Input::Check { .. } => Value::Check(false),
                _ => Value::Text(String::new()),
            })
            .collect();
        Self {
            generator,
            values,
            focus: 0,
        }
    }

    #[cfg(test)]
    pub fn set_text(&mut self, at: usize, text: &str) {
        if let Some(Value::Text(value)) = self.values.get_mut(at) {
            *value = text.to_string();
        }
    }

    pub fn toggle(&mut self, at: usize) {
        if let Some(Value::Check(ticked)) = self.values.get_mut(at) {
            *ticked = !*ticked;
        }
    }

    /// The next of `count` entities (wrapping), or the previous one with `back`.
    pub fn step_choice(&mut self, at: usize, count: usize, back: bool) {
        if let (Some(Value::Choice(chosen)), true) = (self.values.get_mut(at), count > 0) {
            *chosen = if back {
                (*chosen + count - 1) % count
            } else {
                (*chosen + 1) % count
            };
        }
    }

    /// The arguments of its command, or what is missing.
    pub fn args(&self, entities: &[String]) -> Result<Vec<String>, String> {
        let mut args: Vec<String> = self
            .generator
            .command
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut fields = Vec::new();
        for (input, value) in self.generator.inputs.iter().zip(&self.values) {
            match (input, value) {
                (
                    Input::Text {
                        label,
                        flag,
                        required,
                    },
                    Value::Text(text),
                ) => {
                    let text = text.trim();
                    if text.is_empty() {
                        if *required {
                            return Err(format!("falta {label}"));
                        }
                        continue;
                    }
                    args.extend(flag.map(String::from));
                    args.push(text.to_string());
                }
                (Input::Entity, Value::Choice(chosen)) => match entities.get(*chosen) {
                    Some(entity) => args.push(entity.clone()),
                    None => return Err("puerto.toml no declara ninguna entidad".into()),
                },
                (Input::Check { flag }, Value::Check(true)) => args.push(flag.to_string()),
                (Input::Fields { required }, Value::Text(text)) => {
                    fields = text.split_whitespace().map(String::from).collect();
                    if *required && fields.is_empty() {
                        return Err("falta algún campo".into());
                    }
                }
                (Input::Options, Value::Text(text)) => args.extend(split_words(text)?),
                _ => {}
            }
        }
        if !fields.is_empty() {
            args.push("--".into());
            args.extend(fields);
        }
        Ok(args)
    }
}

/// `text` split into words as a shell would: on whitespace, with `'…'` and `"…"` keeping theirs.
pub fn split_words(text: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote = None;
    for c in text.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                in_word = true;
            }
            None if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            None => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if quote.is_some() {
        return Err("unas comillas sin cerrar en las opciones".into());
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

/// `args` as a command line to show: `puerto generar scaffold Producto -- nombre:String`.
pub fn command_line(args: &[String]) -> String {
    let quoted = args.iter().map(|arg| {
        if arg.is_empty() || arg.contains(char::is_whitespace) {
            format!("'{arg}'")
        } else {
            arg.clone()
        }
    });
    std::iter::once("puerto".to_string())
        .chain(quoted)
        .collect::<Vec<_>>()
        .join(" ")
}
