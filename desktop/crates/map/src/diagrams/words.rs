//! What the kinds and the sources of diagrams are called.

use sdi_client::models::{Diagram, DiagramKind};
use sdi_ui::words;

/// The kinds one can ask for, the most asked for first.
pub const KINDS: [DiagramKind; 9] = [
    DiagramKind::Architecture,
    DiagramKind::HighLevel,
    DiagramKind::DataFlow,
    DiagramKind::Deployment,
    DiagramKind::Dependency,
    DiagramKind::Sequence,
    DiagramKind::ModuleMap,
    DiagramKind::DbSchema,
    DiagramKind::Custom,
];

pub fn kind(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Architecture => "Architecture",
        DiagramKind::HighLevel => "High level",
        DiagramKind::DataFlow => "Data flow",
        DiagramKind::Deployment => "Deployment",
        DiagramKind::Dependency => "Dependencies",
        DiagramKind::Sequence => "Sequence",
        DiagramKind::ModuleMap => "Module map",
        DiagramKind::DbSchema => "Database schema",
        DiagramKind::Custom => "Custom",
        _ => "Diagram",
    }
}

/// What one gets, for the person who chooses.
pub fn about(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Architecture => "Services, libraries, datastores and external APIs, grouped by folder.",
        DiagramKind::HighLevel => "People, the product and the systems outside of it. At most nine things.",
        DiagramKind::DataFlow => "Datastores, queues and services, and who reads, writes and publishes.",
        DiagramKind::Deployment => "Environments, images and infrastructure, and the pipelines that release to them.",
        DiagramKind::Dependency => "Packages by ecosystem, and how many use each.",
        DiagramKind::Sequence => "The main workflow from a person to the datastore and back.",
        DiagramKind::ModuleMap => "Folders and packages as a tree of the repository.",
        DiagramKind::DbSchema => "Tables and columns from migrations and models found in the scan.",
        DiagramKind::Custom => "From your words, or from Mermaid source you paste.",
        _ => "",
    }
}

/// Where the drawing comes from. Nothing for the usual case: made by a scan, touched by nobody.
pub fn source(diagram: &Diagram) -> Option<&'static str> {
    match diagram.source.as_str() {
        "edited" => Some("Edited"),
        "mermaid" => Some("From Mermaid source"),
        _ => None,
    }
}

pub fn reasoner(diagram: &Diagram) -> &'static str {
    match diagram.reasoner.as_str() {
        "claude" => "Claude, from the facts of the scan",
        _ => "Rules, from the facts of the scan",
    }
}

/// "12 parts, 15 connections"
pub fn size(diagram: &Diagram) -> Option<String> {
    let spec = diagram.spec.as_ref()?;
    let nodes = spec.nodes.as_ref().map_or(0, Vec::len);
    let edges = spec.edges.as_ref().map_or(0, Vec::len);
    (nodes > 0).then(|| {
        format!(
            "{}, {}",
            words::counted(nodes, "part"),
            words::counted(edges, "connection")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_name_and_says_what_it_is() {
        for one in KINDS {
            assert_ne!(kind(one), "Diagram");
            assert!(!about(one).is_empty());
        }
    }
}
