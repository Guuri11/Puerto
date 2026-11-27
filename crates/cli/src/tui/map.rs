//! The map of contexts: one node per entity (and `Usuario` once someone references it), one edge
//! per reference field, and the layer each context sits in. Pure: what `view` draws.
use crate::generators::worker::declared_events;
use crate::puerto_toml::PuertoConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// `cliente_id:ref:Cliente`
    Required,
    /// `revisor_id:ref:opt:Cliente`
    Optional,
    /// `etiquetas:vec:ref:Etiqueta`: a set, in its own table.
    Set,
}

#[derive(Debug)]
pub struct Node {
    pub name: String,
    /// An `[[entidad]]` of `puerto.toml`; `Usuario`, the auth context, is not.
    pub declared: bool,
}

#[derive(Debug)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub field: String,
    pub kind: EdgeKind,
}

#[derive(Debug)]
pub struct ProjectMap {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    layers: Vec<usize>,
}

impl ProjectMap {
    pub fn new(config: &PuertoConfig) -> Self {
        let mut nodes: Vec<Node> = config
            .entity
            .iter()
            .map(|e| Node {
                name: e.name.clone(),
                declared: true,
            })
            .collect();
        let mut edges = Vec::new();
        for (from, entity) in config.entity.iter().enumerate() {
            for field in &entity.fields {
                let Some(target) = &field.references else {
                    continue;
                };
                let to = match nodes.iter().position(|n| &n.name == target) {
                    Some(at) => at,
                    None => {
                        nodes.push(Node {
                            name: target.clone(),
                            declared: false,
                        });
                        nodes.len() - 1
                    }
                };
                let kind = if field.field_type.starts_with("Vec<") {
                    EdgeKind::Set
                } else if field.field_type.starts_with("Option<") {
                    EdgeKind::Optional
                } else {
                    EdgeKind::Required
                };
                edges.push(Edge {
                    from,
                    to,
                    field: field.name.clone(),
                    kind,
                });
            }
        }
        // Longest path down to a context that references nobody. At most one pass per node, so a
        // cycle (which `validar` rejects) stops instead of hanging.
        let mut layers = vec![0; nodes.len()];
        for _ in 0..nodes.len() {
            let mut changed = false;
            for edge in edges.iter().filter(|e| e.from != e.to) {
                let above = (layers[edge.to] + 1).min(nodes.len());
                if layers[edge.from] < above {
                    layers[edge.from] = above;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        Self {
            nodes,
            edges,
            layers,
        }
    }

    pub fn layer(&self, node: usize) -> usize {
        self.layers[node]
    }

    pub fn layer_count(&self) -> usize {
        self.layers.iter().max().map_or(0, |top| top + 1)
    }

    pub fn outgoing(&self, node: usize) -> impl Iterator<Item = &Edge> {
        self.edges.iter().filter(move |e| e.from == node)
    }

    pub fn incoming(&self, node: usize) -> impl Iterator<Item = &Edge> {
        self.edges
            .iter()
            .filter(move |e| e.to == node && e.from != node)
    }
}

/// Who acts on each event of `entity`: `(event type, [consumer, "correo <mail>"…])`, the events
/// nobody listens to left out.
pub fn listeners(config: &PuertoConfig, entity: &str) -> Vec<(String, Vec<String>)> {
    declared_events(config)
        .into_iter()
        .filter(|event| event.entity_pascal == entity)
        .map(|event| {
            let consumers = config
                .consumer
                .iter()
                .filter(|c| c.events.contains(&event.event_type))
                .map(|c| c.name.clone());
            let mails = config
                .mail
                .iter()
                .filter(|m| m.on.contains(&event.event_type))
                .map(|m| format!("correo {}", m.name));
            let who = consumers.chain(mails).collect::<Vec<_>>();
            (event.event_type, who)
        })
        .filter(|(_, who)| !who.is_empty())
        .collect()
}
