//! What contains what. A project has hundreds of nodes; nobody can look at them at once, so the map
//! shows one level of this tree at a time.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use sdi_client::models::{Graph, GraphEdge, GraphNode, NodeKind};

use super::words;

const CONTAINS: &str = "CONTAINS";

/// Nodes are named by their place in the graph's list.
#[derive(Debug, Clone, Default)]
pub struct Hierarchy {
    pub graph: Arc<Graph>,
    /// Whether the node's kind is shown.
    shown: Vec<bool>,
    parent: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
    roots: Vec<usize>,
    /// Relations between shown nodes that do not say what contains what, as from, to and edge.
    pub wires: Vec<(usize, usize, usize)>,
    /// The one repository everything is in: the overview stands for it.
    pub codebase: Option<usize>,
    at: HashMap<String, usize>,
}

fn nests(edge: &GraphEdge) -> bool {
    edge.relation == CONTAINS && edge.valid_to.is_none()
}

impl Hierarchy {
    /// Nodes of a hidden kind are left out, and what is in them moves up to the next one shown. A
    /// second container or a circle is ignored, so the result is always a tree.
    pub fn new(graph: Arc<Graph>, hidden: &HashSet<NodeKind>) -> Self {
        let count = graph.nodes.len();
        let at: HashMap<String, usize> = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(ix, n)| (n.id.clone(), ix))
            .collect();
        let ends = |edge: &GraphEdge| at.get(&edge.source_id).copied().zip(at.get(&edge.target_id).copied());

        let mut holder: Vec<Option<usize>> = vec![None; count];
        for edge in graph.edges.iter().filter(|e| nests(e)) {
            let Some((outer, inner)) = ends(edge) else { continue };
            let circle = std::iter::successors(Some(outer), |n| holder[*n]).any(|n| n == inner);
            if !circle && holder[inner].is_none() {
                holder[inner] = Some(outer);
            }
        }

        let shown: Vec<bool> = graph.nodes.iter().map(|n| !hidden.contains(&n.kind)).collect();
        let parent: Vec<Option<usize>> = (0..count)
            .map(|n| std::iter::successors(holder[n], |up| holder[*up]).find(|up| shown[*up]))
            .collect();
        let mut children = vec![Vec::new(); count];
        let mut roots = Vec::new();
        for n in (0..count).filter(|n| shown[*n]) {
            match parent[n] {
                Some(up) => children[up].push(n),
                None => roots.push(n),
            }
        }
        let place = |n: &usize| (words::rank(graph.nodes[*n].kind), graph.nodes[*n].label.to_lowercase());
        children.iter_mut().for_each(|list| list.sort_by_key(place));
        roots.sort_by_key(place);

        let wires = graph
            .edges
            .iter()
            .enumerate()
            .filter_map(|(ix, edge)| ends(edge).map(|(from, to)| (from, to, ix)))
            .filter(|(from, to, _)| shown[*from] && shown[*to])
            .filter(|(from, to, ix)| !(nests(&graph.edges[*ix]) && parent[*to] == Some(*from)))
            .collect();
        let mut whole = roots
            .iter()
            .filter(|n| graph.nodes[**n].kind == NodeKind::Repository && !children[**n].is_empty());
        let codebase = whole.next().copied().filter(|_| whole.next().is_none());
        Self {
            graph,
            shown,
            parent,
            children,
            roots,
            wires,
            codebase,
            at,
        }
    }

    pub fn node(&self, ix: usize) -> &GraphNode {
        &self.graph.nodes[ix]
    }

    pub fn edge(&self, ix: usize) -> &GraphEdge {
        &self.graph.edges[ix]
    }

    /// A node of the graph, shown or not.
    pub fn find(&self, id: &str) -> Option<usize> {
        self.at.get(id).copied()
    }

    /// A node whose kind is shown.
    pub fn find_shown(&self, id: &str) -> Option<usize> {
        self.find(id).filter(|ix| self.shown[*ix])
    }

    pub fn all_shown(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.shown.len()).filter(|ix| self.shown[*ix])
    }

    pub fn children(&self, ix: usize) -> &[usize] {
        &self.children[ix]
    }

    /// What the overview shows: the parts of the codebase, and what lies beside it.
    pub fn top(&self) -> Vec<usize> {
        match self.codebase {
            Some(whole) => {
                let beside = self.roots.iter().filter(|n| **n != whole);
                self.children[whole].iter().chain(beside).copied().collect()
            }
            None => self.roots.clone(),
        }
    }

    /// The container, unless it is the codebase itself.
    pub fn home(&self, ix: usize) -> Option<usize> {
        self.parent[ix].filter(|up| Some(*up) != self.codebase)
    }

    /// The node and all containers over it, the nearest first.
    pub fn up_from(&self, ix: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(ix), |n| self.parent[*n])
    }

    /// The node and everything in it.
    pub fn whole(&self, ix: usize) -> Vec<usize> {
        let mut all = vec![ix];
        let mut at = 0;
        while let Some(next) = all.get(at) {
            all.extend_from_slice(&self.children[*next]);
            at += 1;
        }
        all
    }

    pub fn count_inside(&self, ix: usize) -> usize {
        self.whole(ix).len() - 1
    }
}

/// A neighbour of a node, and how they are related.
#[derive(Debug, Clone, PartialEq)]
pub struct Neighbour {
    pub node: usize,
    pub relations: Vec<String>,
    pub count: usize,
}

/// What uses a node and what it uses, for everything in it. The other end is given at the node's own
/// level: a file that a service reads counts as the part of the project it is in. The strongest first.
pub fn neighbours(tree: &Hierarchy, ix: usize) -> (Vec<Neighbour>, Vec<Neighbour>) {
    let inside: HashSet<usize> = tree.whole(ix).into_iter().collect();
    let mut over: HashSet<usize> = tree.up_from(ix).collect();
    over.extend(tree.codebase);
    let peer = |other: usize| {
        let mut last = other;
        for up in tree.up_from(other) {
            if over.contains(&up) {
                break;
            }
            last = up;
        }
        last
    };
    let (mut used_by, mut uses) = (Vec::new(), Vec::new());
    for (from, to, edge) in &tree.wires {
        let (list, other) = match (inside.contains(from), inside.contains(to)) {
            (true, false) => (&mut uses, peer(*to)),
            (false, true) => (&mut used_by, peer(*from)),
            _ => continue,
        };
        note(list, other, words::relation(&tree.edge(*edge).relation));
    }
    let name = |n: &Neighbour| tree.node(n.node).label.to_lowercase();
    for list in [&mut used_by, &mut uses] {
        list.sort_by(|a: &Neighbour, b| b.count.cmp(&a.count).then_with(|| name(a).cmp(&name(b))));
    }
    (used_by, uses)
}

fn note(list: &mut Vec<Neighbour>, node: usize, relation: String) {
    match list.iter_mut().find(|n| n.node == node) {
        Some(known) => {
            known.count += 1;
            if !known.relations.contains(&relation) {
                known.relations.push(relation);
            }
        }
        None => list.push(Neighbour {
            node,
            relations: vec![relation],
            count: 1,
        }),
    }
}

#[cfg(test)]
pub mod sample {
    //! A small project, for the tests of the map.
    use super::*;

    pub fn graph(nodes: &[(&str, NodeKind)], edges: &[(&str, &str, &str)]) -> Arc<Graph> {
        let nodes = nodes
            .iter()
            .map(|(id, kind)| GraphNode {
                id: (*id).into(),
                key: format!("{}:{id}", kind.as_str()),
                label: (*id).into(),
                kind: *kind,
                ..GraphNode::default()
            })
            .collect();
        let edges = edges
            .iter()
            .map(|(from, relation, to)| GraphEdge {
                id: format!("{from}-{relation}-{to}"),
                source_id: (*from).into(),
                target_id: (*to).into(),
                relation: (*relation).into(),
                ..GraphEdge::default()
            })
            .collect();
        Arc::new(Graph { nodes, edges })
    }

    /// repo ⊃ web, api ⊃ (http, store); web → http, store → db, api → stripe.
    pub fn shop() -> Arc<Graph> {
        graph(
            &[
                ("repo", NodeKind::Repository),
                ("web", NodeKind::Service),
                ("api", NodeKind::Service),
                ("http", NodeKind::Library),
                ("store", NodeKind::Library),
                ("db", NodeKind::Datastore),
                ("stripe", NodeKind::ExternalApi),
            ],
            &[
                ("repo", "CONTAINS", "web"),
                ("repo", "CONTAINS", "api"),
                ("api", "CONTAINS", "http"),
                ("api", "CONTAINS", "store"),
                ("web", "CALLS", "http"),
                ("store", "READS_FROM", "db"),
                ("store", "WRITES_TO", "db"),
                ("api", "CALLS", "stripe"),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(tree: &Hierarchy, nodes: &[usize]) -> Vec<String> {
        nodes.iter().map(|n| tree.node(*n).label.clone()).collect()
    }

    #[test]
    fn the_overview_shows_the_parts_of_the_codebase_and_what_is_beside_it() {
        let tree = Hierarchy::new(sample::shop(), &HashSet::new());
        assert_eq!(labels(&tree, &tree.top()), ["api", "web", "db", "stripe"]);
        let api = tree.find("api").unwrap();
        assert_eq!(tree.count_inside(api), 2);
        assert_eq!(tree.home(api), None);
        assert_eq!(tree.home(tree.find("http").unwrap()), Some(api));
        assert_eq!(tree.wires.len(), 4);
    }

    #[test]
    fn what_is_in_a_hidden_node_moves_up() {
        let tree = Hierarchy::new(sample::shop(), &HashSet::from([NodeKind::Service]));
        assert_eq!(labels(&tree, &tree.top()), ["http", "store", "db", "stripe"]);
        assert_eq!(tree.find_shown("api"), None);
        assert!(tree.find("api").is_some());
    }

    #[test]
    fn a_circle_and_a_second_container_are_ignored() {
        let kind = NodeKind::Service;
        let graph = sample::graph(
            &[("a", kind), ("b", kind), ("c", kind)],
            &[("a", "CONTAINS", "b"), ("b", "CONTAINS", "a"), ("c", "CONTAINS", "b")],
        );
        let tree = Hierarchy::new(graph, &HashSet::new());
        assert_eq!(labels(&tree, &tree.top()), ["a", "c"]);
        // What does not nest is a relation like any other.
        assert_eq!(tree.wires.len(), 2);
    }

    #[test]
    fn neighbours_are_told_at_the_nodes_own_level() {
        let tree = Hierarchy::new(sample::shop(), &HashSet::new());
        let (used_by, uses) = neighbours(&tree, tree.find("api").unwrap());
        assert_eq!(labels(&tree, &[used_by[0].node]), ["web"]);
        let names: Vec<usize> = uses.iter().map(|n| n.node).collect();
        assert_eq!(labels(&tree, &names), ["db", "stripe"]);
        assert_eq!(
            (uses[0].count, uses[0].relations.join(", ").as_str()),
            (2, "reads from, writes to")
        );
        // Seen from the web, the library in the api is the api.
        let (_, uses) = neighbours(&tree, tree.find("web").unwrap());
        assert_eq!(labels(&tree, &[uses[0].node]), ["api"]);
        // Inside the api, the store and the web are not on one level: the web stays the web.
        let (used_by, _) = neighbours(&tree, tree.find("http").unwrap());
        assert_eq!(labels(&tree, &[used_by[0].node]), ["web"]);
    }
}
