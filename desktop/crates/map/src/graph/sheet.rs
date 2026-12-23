//! One level of the map: the cards on it and the lines between them. Everything deeper is folded into
//! its card, and the relations of what is folded are the card's.

use std::collections::{HashMap, HashSet};

use gpui::SharedString;
use sdi_client::models::NodeKind;

use super::hierarchy::Hierarchy;
use super::words;

/// So many parts of one kind that touch nothing become one card.
const FOLD: usize = 4;

/// What the map shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    Overview,
    /// The inside of a node and what it touches, by the node's id.
    Inside(SharedString),
    Search(SharedString),
}

impl Scope {
    /// What the scope is called where unfolded groups are remembered.
    pub fn key(&self) -> SharedString {
        match self {
            Self::Overview => "overview".into(),
            Self::Inside(id) => id.clone(),
            Self::Search(_) => "search".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Part,
    /// The node whose inside is shown, for the relations that are its own.
    Itself,
    UsedBy,
    Uses,
    /// Many parts of a kind, folded.
    Group,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// The same when the sheet is made again.
    pub id: SharedString,
    pub role: Role,
    /// `None` for a group.
    pub node: Option<usize>,
    pub kind: NodeKind,
    pub name: String,
    /// The small words under the name.
    pub detail: String,
    /// How many nodes are folded in it.
    pub inside: usize,
    /// Every node it stands for.
    pub members: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    /// No relation in it holds any more.
    pub ended: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub cards: Vec<Card>,
    pub lines: Vec<Line>,
    /// The node whose inside is shown.
    pub focus: Option<usize>,
}

fn card(tree: &Hierarchy, ix: usize, role: Role) -> Card {
    let node = tree.node(ix);
    let prefix = match role {
        Role::Itself => "self",
        Role::UsedBy => "used-by",
        Role::Uses => "uses",
        Role::Part | Role::Group => "part",
    };
    let beside = matches!(role, Role::UsedBy | Role::Uses);
    let mut detail = vec![words::label(node.kind)];
    match tree.home(ix).filter(|_| beside) {
        Some(home) => detail.push(format!("in {}", tree.node(home).label)),
        None => detail.extend(
            words::made_with(node)
                .map(str::to_owned)
                .or_else(|| words::how_much(node)),
        ),
    }
    Card {
        id: format!("{prefix}:{}", node.id).into(),
        role,
        node: Some(ix),
        kind: node.kind,
        name: node.label.clone(),
        detail: detail.join(" · "),
        inside: if role == Role::Itself { 0 } else { tree.count_inside(ix) },
        members: if role == Role::Part { tree.whole(ix) } else { vec![ix] },
    }
}

/// Which card stands for each node.
fn owners(cards: &[Card]) -> HashMap<usize, usize> {
    let mut owner = HashMap::new();
    for (ix, card) in cards.iter().enumerate() {
        for node in &card.members {
            owner.entry(*node).or_insert(ix);
        }
    }
    owner
}

/// Draws the relations of nodes as lines between the cards that stand for them, one per pair.
fn lines(tree: &Hierarchy, card_of: impl Fn(usize, usize, bool) -> Option<usize>) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut at: HashMap<(usize, usize), usize> = HashMap::new();
    for (from, to, edge) in &tree.wires {
        let (Some(a), Some(b)) = (card_of(*from, *to, true), card_of(*to, *from, false)) else {
            continue;
        };
        if a == b {
            continue;
        }
        let ended = tree.edge(*edge).valid_to.is_some();
        match at.get(&(a, b)) {
            Some(known) => lines[*known].ended &= ended,
            None => {
                at.insert((a, b), lines.len());
                lines.push(Line { from: a, to: b, ended });
            }
        }
    }
    lines
}

/// Folds what touches nothing into one card for each kind.
fn fold(cards: Vec<Card>, touched: &HashSet<usize>, open: &HashSet<NodeKind>) -> Vec<Card> {
    let loose =
        |ix: usize, card: &Card| card.role == Role::Part && !touched.contains(&ix) && !open.contains(&card.kind);
    let mut kinds: Vec<(NodeKind, Vec<usize>)> = Vec::new();
    for (ix, card) in cards.iter().enumerate().filter(|(ix, card)| loose(*ix, card)) {
        match kinds.iter_mut().find(|(kind, _)| *kind == card.kind) {
            Some((_, list)) => list.push(ix),
            None => kinds.push((card.kind, vec![ix])),
        }
    }
    kinds.retain(|(_, list)| list.len() >= FOLD);
    let groups: Vec<Card> = kinds
        .iter()
        .map(|(kind, list)| {
            let all = cards.iter().filter(|c| c.role == Role::Part && c.kind == *kind).count() == list.len();
            let names: Vec<&str> = list.iter().take(3).map(|ix| cards[*ix].name.as_str()).collect();
            let name = if all { String::new() } else { "other ".to_owned() } + words::plural(*kind);
            Card {
                id: format!("group:{}", kind.as_str()).into(),
                role: Role::Group,
                node: None,
                kind: *kind,
                name: words::upper_first(&name),
                detail: names.join(", "),
                inside: list.len(),
                members: list.iter().flat_map(|ix| cards[*ix].members.clone()).collect(),
            }
        })
        .collect();
    let folded: HashSet<usize> = kinds.into_iter().flat_map(|(_, list)| list).collect();
    let kept = cards.into_iter().enumerate().filter(|(ix, _)| !folded.contains(ix));
    kept.map(|(_, card)| card).chain(groups).collect()
}

fn touched(lines: &[Line]) -> HashSet<usize> {
    lines.iter().flat_map(|l| [l.from, l.to]).collect()
}

fn overview(tree: &Hierarchy, open: &HashSet<NodeKind>) -> Sheet {
    let cards: Vec<Card> = tree.top().into_iter().map(|ix| card(tree, ix, Role::Part)).collect();
    let join = |cards: &[Card]| {
        let owner = owners(cards);
        lines(tree, |node, _, _| owner.get(&node).copied())
    };
    let cards = fold(cards.clone(), &touched(&join(&cards)), open);
    Sheet {
        lines: join(&cards),
        cards,
        focus: None,
    }
}

fn inside(tree: &Hierarchy, focus: usize, open: &HashSet<NodeKind>) -> Sheet {
    let whole: HashSet<usize> = tree.whole(focus).into_iter().collect();
    let own = tree.wires.iter().any(|(from, to, _)| *from == focus || *to == focus);
    let itself = (own || tree.children(focus).is_empty()).then(|| card(tree, focus, Role::Itself));
    let parts: Vec<Card> = tree
        .children(focus)
        .iter()
        .map(|ix| card(tree, *ix, Role::Part))
        .collect();
    let first: Vec<Card> = itself.iter().cloned().chain(parts).collect();

    // Before it is known which cards there are outside, any place behind the last card says that
    // there is one: that is enough to see which parts are touched.
    let within = |cards: &[Card]| {
        let owner = owners(cards);
        lines(tree, |node, other, _| match whole.contains(&node) {
            true => owner.get(&node).copied(),
            false => whole.contains(&other).then_some(cards.len()),
        })
    };
    let mut cards = fold(first.clone(), &touched(&within(&first)), open);
    let mut beside: Vec<(usize, Role)> = Vec::new();
    for (from, to, _) in &tree.wires {
        let next = match (whole.contains(from), whole.contains(to)) {
            (false, true) => (*from, Role::UsedBy),
            (true, false) => (*to, Role::Uses),
            _ => continue,
        };
        if !beside.contains(&next) {
            beside.push(next);
        }
    }
    let owner = owners(&cards);
    let start = cards.len();
    cards.extend(beside.iter().map(|(ix, role)| card(tree, *ix, *role)));
    let lines = lines(tree, |node, other, begins| {
        if whole.contains(&node) {
            return owner.get(&node).copied();
        }
        let role = if begins { Role::UsedBy } else { Role::Uses };
        let at = beside.iter().position(|b| *b == (node, role));
        at.filter(|_| whole.contains(&other)).map(|at| start + at)
    });
    Sheet {
        cards,
        lines,
        focus: Some(focus),
    }
}

/// Nodes whose name or key has the words, whatever they are in.
fn search(tree: &Hierarchy, words: &str) -> Sheet {
    let wanted = words.trim().to_lowercase();
    let mut found: Vec<usize> = tree
        .all_shown()
        .filter(|ix| {
            let node = tree.node(*ix);
            node.label.to_lowercase().contains(&wanted) || node.key.to_lowercase().contains(&wanted)
        })
        .collect();
    found.sort_by_key(|ix| (words::rank(tree.node(*ix).kind), tree.node(*ix).label.to_lowercase()));
    let cards: Vec<Card> = found
        .into_iter()
        .map(|ix| Card {
            members: vec![ix],
            ..card(tree, ix, Role::Part)
        })
        .collect();
    let owner = owners(&cards);
    Sheet {
        lines: lines(tree, |node, _, _| owner.get(&node).copied()),
        cards,
        focus: None,
    }
}

/// The sheet of a scope. A node that is not there any more, and the codebase itself, are the overview.
pub fn sheet(tree: &Hierarchy, scope: &Scope, open: &HashSet<NodeKind>) -> Sheet {
    match scope {
        Scope::Search(words) if !words.trim().is_empty() => search(tree, words),
        Scope::Inside(id) => match tree.find_shown(id).filter(|ix| Some(*ix) != tree.codebase) {
            Some(focus) => inside(tree, focus, open),
            None => overview(tree, open),
        },
        _ => overview(tree, open),
    }
}

#[cfg(test)]
mod tests {
    use super::super::hierarchy::sample::{graph, shop};
    use super::*;

    fn tree() -> Hierarchy {
        Hierarchy::new(shop(), &HashSet::new())
    }

    fn pairs(sheet: &Sheet) -> Vec<(&str, &str)> {
        let name = |ix: usize| sheet.cards[ix].id.as_ref();
        sheet.lines.iter().map(|l| (name(l.from), name(l.to))).collect()
    }

    #[test]
    fn the_overview_joins_parts_by_what_is_in_them() {
        let sheet = sheet(&tree(), &Scope::Overview, &HashSet::new());
        assert_eq!(
            pairs(&sheet),
            [
                ("part:web", "part:api"),
                ("part:api", "part:db"),
                ("part:api", "part:stripe")
            ]
        );
        assert_eq!((sheet.cards[0].name.as_str(), sheet.cards[0].inside), ("api", 2));
    }

    #[test]
    fn the_inside_of_a_part_shows_what_it_touches() {
        let sheet = sheet(&tree(), &Scope::Inside("api".into()), &HashSet::new());
        assert_eq!(
            pairs(&sheet),
            [
                ("used-by:web", "part:http"),
                ("part:store", "uses:db"),
                ("self:api", "uses:stripe")
            ]
        );
        assert_eq!(
            sheet.focus.map(|f| tree().node(f).label.clone()).as_deref(),
            Some("api")
        );
    }

    #[test]
    fn a_leaf_is_shown_with_its_neighbours() {
        let sheet = sheet(&tree(), &Scope::Inside("db".into()), &HashSet::new());
        assert_eq!(pairs(&sheet), [("used-by:store", "self:db")]);
        assert_eq!(sheet.cards[1].detail, "Library · in api");
    }

    #[test]
    fn many_parts_that_touch_nothing_fold_until_they_are_opened() {
        let kind = NodeKind::Document;
        let docs = ["a", "b", "c", "d", "e"].map(|id| (id, kind));
        let tree = Hierarchy::new(graph(&docs, &[("d", "MENTIONS", "e")]), &HashSet::new());
        let folded = sheet(&tree, &Scope::Overview, &HashSet::new());
        // Three are not enough to fold.
        assert_eq!(folded.cards.len(), 5);
        let docs = ["a", "b", "c", "d", "e", "f"].map(|id| (id, kind));
        let tree = Hierarchy::new(graph(&docs, &[("e", "MENTIONS", "f")]), &HashSet::new());
        let folded = sheet(&tree, &Scope::Overview, &HashSet::new());
        assert_eq!(folded.cards.len(), 3);
        let group = &folded.cards[2];
        assert_eq!((group.name.as_str(), group.inside), ("Other documents", 4));
        assert_eq!(group.detail, "a, b, c");
        assert_eq!(sheet(&tree, &Scope::Overview, &HashSet::from([kind])).cards.len(), 6);
    }

    #[test]
    fn a_search_finds_nodes_wherever_they_are() {
        let sheet = sheet(&tree(), &Scope::Search(" LIBRARY:".into()), &HashSet::new());
        let names: Vec<&str> = sheet.cards.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["http", "store"]);
        assert!(sheet.lines.is_empty());
    }

    #[test]
    fn a_line_has_ended_only_when_all_in_it_have() {
        let mut graph = (*shop()).clone();
        let ended = Some(chrono::DateTime::UNIX_EPOCH);
        graph
            .edges
            .iter_mut()
            .filter(|e| e.relation == "READS_FROM")
            .for_each(|e| e.valid_to = ended);
        let tree = Hierarchy::new(graph.clone().into(), &HashSet::new());
        assert!(
            sheet(&tree, &Scope::Overview, &HashSet::new())
                .lines
                .iter()
                .all(|l| !l.ended)
        );
        graph
            .edges
            .iter_mut()
            .filter(|e| e.target_id == "db")
            .for_each(|e| e.valid_to = ended);
        let tree = Hierarchy::new(graph.into(), &HashSet::new());
        let sheet = sheet(&tree, &Scope::Overview, &HashSet::new());
        assert_eq!(sheet.lines.iter().filter(|l| l.ended).count(), 1);
    }
}
