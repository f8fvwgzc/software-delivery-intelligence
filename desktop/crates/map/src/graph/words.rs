//! The words of the map: kinds of nodes and relations between them.

use sdi_client::models::{GraphNode, NodeKind};
use sdi_ui::words::number;

/// The order kinds are listed in: what the code is made of, then how it is shipped, then the rest.
pub const KINDS: [NodeKind; 16] = [
    NodeKind::Repository,
    NodeKind::Service,
    NodeKind::Library,
    NodeKind::Datastore,
    NodeKind::ExternalApi,
    NodeKind::ContainerImage,
    NodeKind::Pipeline,
    NodeKind::Deployment,
    NodeKind::Environment,
    NodeKind::Infrastructure,
    NodeKind::IacModule,
    NodeKind::Migration,
    NodeKind::TestSuite,
    NodeKind::Document,
    NodeKind::Owner,
    NodeKind::Unspecified,
];

pub fn rank(kind: NodeKind) -> usize {
    KINDS.iter().position(|k| *k == kind).unwrap_or(KINDS.len())
}

pub fn label(kind: NodeKind) -> String {
    match kind {
        NodeKind::ExternalApi => "External API".to_owned(),
        NodeKind::IacModule => "IaC module".to_owned(),
        NodeKind::Unspecified | NodeKind::Unrecognized => "Other".to_owned(),
        kind => kind.label(),
    }
}

/// In the middle of a sentence.
pub fn plural(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Repository => "repositories",
        NodeKind::Service => "services",
        NodeKind::Library => "libraries",
        NodeKind::Datastore => "datastores",
        NodeKind::ExternalApi => "external APIs",
        NodeKind::ContainerImage => "container images",
        NodeKind::Pipeline => "pipelines",
        NodeKind::Deployment => "deployments",
        NodeKind::Environment => "environments",
        NodeKind::Infrastructure => "infrastructure parts",
        NodeKind::IacModule => "IaC modules",
        NodeKind::Migration => "migrations",
        NodeKind::TestSuite => "test suites",
        NodeKind::Document => "documents",
        NodeKind::Owner => "owners",
        NodeKind::Unspecified | NodeKind::Unrecognized => "other parts",
    }
}

pub fn upper_first(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// `DEPENDS_ON` is "depends on".
pub fn relation(relation: &str) -> String {
    relation.to_lowercase().replace('_', " ")
}

pub fn hops(distance: i64) -> String {
    match distance {
        1 => "1 step away".to_owned(),
        n => format!("{} steps away", number(n)),
    }
}

/// What a node is built with, in a word: "axum", "postgresql".
pub fn made_with(node: &GraphNode) -> Option<&str> {
    ["frameworks", "framework", "ecosystem", "engine", "tool", "provider"]
        .iter()
        .find_map(|name| node.attributes.get(*name))
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

/// How much of it there is: "4 jobs", "12 files".
pub fn how_much(node: &GraphNode) -> Option<String> {
    let of = |name: &str, one: &str| {
        let value = node.attributes.get(name).filter(|v| !v.is_empty())?;
        let many = if value == "1" { "" } else { "s" };
        Some(format!("{value} {one}{many}"))
    };
    of("jobs", "job")
        .or_else(|| of("count", "file"))
        .or_else(|| of("stages", "stage"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_place_and_words() {
        for kind in NodeKind::ALL {
            assert!(rank(*kind) < KINDS.len(), "{kind} is not listed");
            assert!(!label(*kind).is_empty() && !plural(*kind).is_empty());
        }
        assert_eq!(rank(NodeKind::Unrecognized), KINDS.len());
        assert_eq!(label(NodeKind::ExternalApi), "External API");
    }

    #[test]
    fn relations_and_steps_read_as_words() {
        assert_eq!(relation("DEPENDS_ON"), "depends on");
        assert_eq!((hops(1).as_str(), hops(3).as_str()), ("1 step away", "3 steps away"));
        assert_eq!(upper_first("external APIs"), "External APIs");
    }

    #[test]
    fn a_node_says_what_it_is_made_with() {
        let mut node = GraphNode::default();
        assert_eq!(made_with(&node), None);
        node.attributes.insert("ecosystem".into(), "cargo".into());
        node.attributes.insert("framework".into(), "axum".into());
        node.attributes.insert("jobs".into(), "1".into());
        assert_eq!(made_with(&node), Some("axum"));
        assert_eq!(how_much(&node).as_deref(), Some("1 job"));
    }
}
