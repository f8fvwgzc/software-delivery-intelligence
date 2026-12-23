//! What a diagram says, apart from how it was stored: the service keeps a definition of its own and
//! Mermaid source, and both are drawn by the same code.

use std::collections::HashMap;

use sdi_client::models::{DiagramKind, DiagramNode, DiagramSpec};

use super::columns::{Columns, columns};

/// How a diagram is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    /// Groups under each other, wires going down.
    #[default]
    Down,
    /// From left to right.
    Right,
    /// Tables with their columns.
    Tables,
    /// Who tells whom what, one step under the other.
    Steps,
}

/// What a thing is. The shape shows it where everybody knows the shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    Actor,
    #[default]
    Service,
    Module,
    Screen,
    Store,
    Queue,
    External,
    Infra,
    Job,
    /// A question in a flow; only written by people.
    Choice,
    Table,
    /// The source does not say.
    Part,
}

impl Sort {
    pub fn of(kind: &str) -> Self {
        match kind {
            "actor" => Self::Actor,
            "module" => Self::Module,
            "ui" => Self::Screen,
            "datastore" => Self::Store,
            "queue" => Self::Queue,
            "external" => Self::External,
            "infra" => Self::Infra,
            "job" => Self::Job,
            _ => Self::Service,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Actor => "Actor",
            Self::Service => "Service",
            Self::Module => "Module",
            Self::Screen => "User interface",
            Self::Store => "Datastore",
            Self::Queue => "Queue",
            Self::External => "External system",
            Self::Infra => "Infrastructure",
            Self::Job => "Job",
            Self::Choice => "Decision",
            Self::Table => "Table",
            Self::Part => "Part",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Thing {
    pub id: String,
    pub sort: Sort,
    pub name: String,
    pub caption: String,
    pub about: String,
    /// The file or folder it was read from.
    pub path: String,
    pub group: Option<usize>,
    /// Of a table.
    pub columns: Columns,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    pub id: String,
    pub name: String,
}

/// How many of a table's rows are at an end of a relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Many {
    One,
    Many,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Call,
    Data,
    Async,
    Answer,
    Contains,
    /// Words between two lifelines, nothing is sent.
    Note,
}

impl Role {
    fn of(style: &str) -> Self {
        match style {
            "data" => Self::Data,
            "async" => Self::Async,
            "returns" => Self::Answer,
            "contains" => Self::Contains,
            _ => Self::Call,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Data => "data",
            Self::Async => "async",
            Self::Answer => "answer",
            Self::Contains => "contains",
            Self::Note => "note",
        }
    }
}

/// A wire between two things.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Join {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub role: Role,
    pub dashed: bool,
    /// The file that shows it; without one it was inferred.
    pub evidence: Option<String>,
    /// How many are at its two ends, in a diagram of tables.
    pub ends: Option<(Many, Many)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chart {
    pub way: Way,
    pub things: Vec<Thing>,
    pub groups: Vec<Group>,
    pub joins: Vec<Join>,
    /// The wires say where they were seen, so one that does not was inferred.
    pub proven: bool,
}

fn way(spec: &DiagramSpec, kind: DiagramKind) -> Way {
    match kind {
        DiagramKind::DbSchema => Way::Tables,
        DiagramKind::Sequence => Way::Steps,
        // The service writes a direction into every definition, but it only chooses one for these two.
        DiagramKind::Dependency if spec.direction.as_deref() != Some("TB") => Way::Right,
        DiagramKind::Custom if spec.direction.as_deref() == Some("LR") => Way::Right,
        _ => Way::Down,
    }
}

/// Messages go in the order of the number at the end of their id (m01, m02 …).
fn step(id: &str) -> u64 {
    let digits = id.len() - id.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    id.get(id.len() - digits..)
        .and_then(|n| n.parse().ok())
        .unwrap_or(u64::MAX)
}

impl Chart {
    pub fn of_spec(spec: &DiagramSpec, kind: DiagramKind) -> Self {
        let way = way(spec, kind);
        let groups: Vec<Group> = spec
            .groups
            .iter()
            .flatten()
            .map(|g| Group {
                id: g.id.clone(),
                name: g.label.clone(),
            })
            .collect();
        let in_group = |node: &DiagramNode| {
            let id = node.group_id.as_deref().filter(|id| !id.is_empty())?;
            groups.iter().position(|g| g.id == id)
        };
        let text = |t: &Option<String>| t.as_deref().unwrap_or_default().trim().to_owned();
        let things: Vec<Thing> = spec
            .nodes
            .iter()
            .flatten()
            .map(|node| {
                let table = way == Way::Tables;
                Thing {
                    id: node.id.clone(),
                    sort: if table { Sort::Table } else { Sort::of(&node.kind) },
                    name: if node.label.trim().is_empty() {
                        node.id.clone()
                    } else {
                        node.label.trim().to_owned()
                    },
                    caption: text(&node.caption),
                    about: if table { String::new() } else { text(&node.description) },
                    path: text(&node.path),
                    group: in_group(node),
                    columns: if table {
                        columns(&text(&node.description), &text(&node.caption))
                    } else {
                        Columns::default()
                    },
                }
            })
            .collect();
        let at: HashMap<&str, usize> = things.iter().enumerate().map(|(ix, t)| (t.id.as_str(), ix)).collect();
        let mut edges: Vec<_> = spec.edges.iter().flatten().collect();
        if way == Way::Steps {
            edges.sort_by_key(|e| step(e.id.as_deref().unwrap_or_default()));
        }
        let joins = edges
            .into_iter()
            .filter_map(|edge| {
                let role = Role::of(edge.style.as_deref().unwrap_or_default());
                Some(Join {
                    from: *at.get(edge.source.as_str())?,
                    to: *at.get(edge.target.as_str())?,
                    label: text(&edge.label),
                    role,
                    dashed: edge.dashed.unwrap_or_default() || role == Role::Answer,
                    evidence: Some(text(&edge.evidence_path)).filter(|p| !p.is_empty()),
                    ends: (way == Way::Tables).then_some((Many::Many, Many::One)),
                })
            })
            .collect();
        Self {
            way,
            things,
            groups,
            joins,
            proven: true,
        }
    }

    /// Whether nothing in the code shows a wire. Answers are dashed anyway, and in a diagram that
    /// somebody wrote a dash means what they want.
    pub fn is_inferred(&self, join: &Join) -> bool {
        self.proven && join.evidence.is_none() && !matches!(join.role, Role::Answer | Role::Note)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdi_client::models::{DiagramEdge, DiagramGroup};

    fn node(id: &str, kind: &str, group: &str) -> DiagramNode {
        DiagramNode {
            id: id.into(),
            kind: kind.into(),
            label: id.to_uppercase(),
            group_id: Some(group.into()),
            ..DiagramNode::default()
        }
    }

    fn edge(id: &str, source: &str, target: &str) -> DiagramEdge {
        DiagramEdge {
            id: Some(id.into()),
            source: source.into(),
            target: target.into(),
            ..DiagramEdge::default()
        }
    }

    fn spec() -> DiagramSpec {
        DiagramSpec {
            direction: Some("LR".into()),
            nodes: Some(vec![
                node("a", "actor", ""),
                node("b", "queue", "g"),
                node("c", "", "gone"),
            ]),
            edges: Some(vec![
                edge("m10", "a", "b"),
                edge("m2", "b", "c"),
                edge("m3", "a", "nowhere"),
            ]),
            groups: Some(vec![DiagramGroup {
                id: "g".into(),
                label: "Core".into(),
                ..DiagramGroup::default()
            }]),
        }
    }

    #[test]
    fn a_definition_is_read_and_what_points_nowhere_is_left_out() {
        let chart = Chart::of_spec(&spec(), DiagramKind::Architecture);
        assert_eq!(
            chart.things.iter().map(|t| t.sort).collect::<Vec<_>>(),
            [Sort::Actor, Sort::Queue, Sort::Service]
        );
        assert_eq!(
            chart.things.iter().map(|t| t.group).collect::<Vec<_>>(),
            [None, Some(0), None]
        );
        assert_eq!(
            chart.joins.iter().map(|j| (j.from, j.to)).collect::<Vec<_>>(),
            [(0, 1), (1, 2)]
        );
        assert!(chart.is_inferred(&chart.joins[0]));
    }

    #[test]
    fn messages_go_by_their_number() {
        let chart = Chart::of_spec(&spec(), DiagramKind::Sequence);
        assert_eq!(
            chart.joins.iter().map(|j| (j.from, j.to)).collect::<Vec<_>>(),
            [(1, 2), (0, 1)]
        );
    }

    #[test]
    fn the_kind_says_how_it_is_laid_out() {
        let spec = spec();
        assert_eq!(way(&spec, DiagramKind::Architecture), Way::Down);
        assert_eq!(way(&spec, DiagramKind::Dependency), Way::Right);
        assert_eq!(way(&spec, DiagramKind::Custom), Way::Right);
        assert_eq!(way(&DiagramSpec::default(), DiagramKind::Custom), Way::Down);
        assert_eq!(way(&spec, DiagramKind::DbSchema), Way::Tables);
    }
}
