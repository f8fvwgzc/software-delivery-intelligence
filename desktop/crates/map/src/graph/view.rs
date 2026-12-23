//! The map's state: which level of the project is shown, what is selected, and how one gets from
//! one to the other. What it looks like is in `page` and `panel`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AppContext as _, Context, Entity, Focusable as _, Global, SharedString, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};
use sdi_client::GetGraphQuery;
use sdi_client::models::{AnalyzeImpactRequest, Graph, ImpactAnalysis, NodeKind};
use sdi_ui::{Family, Fetch, Query};

use super::drawing::draw;
use super::hierarchy::Hierarchy;
use super::sheet::{Card, Role, Scope, Sheet, sheet};
use crate::board::text::Ruler;
use crate::board::{Board, BoardEvent};

/// Where one was in the map of each project: coming back from the code finds it as it was left.
#[derive(Default)]
struct Places(HashMap<SharedString, (Scope, Option<Chosen>)>);

impl Global for Places {}

/// What is selected.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chosen {
    /// The node the panel tells about; none for a group.
    pub node: Option<String>,
    /// The card that is lit; none for the codebase, which the whole overview stands for.
    pub card: Option<SharedString>,
}

/// Whether the drawing begins anew or only something in it changed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Anew,
    Same,
}

pub struct MapView {
    pub project: SharedString,
    pub graph: Entity<Query<Graph>>,
    /// Relations that ended are shown too.
    pub history: bool,
    pub hidden: HashSet<NodeKind>,
    pub scope: Scope,
    /// Groups that were opened, by the scope they are in.
    unfolded: HashSet<(SharedString, NodeKind)>,
    pub search: Entity<InputState>,
    /// The words whose hits are shown now.
    pub asked: Option<SharedString>,
    /// The graph the tree was made from, to see when another one came.
    drawn: Option<Arc<Graph>>,
    pub tree: Rc<Hierarchy>,
    pub sheet: Sheet,
    pub board: Entity<Board>,
    pub chosen: Option<Chosen>,
    /// Nodes that were not there when the page was opened, by key: a scan makes new ids.
    known: HashSet<String>,
    pub fresh: HashSet<usize>,
    pub impact: Option<(String, Entity<Query<ImpactAnalysis>>)>,
    /// Lists of the panel that are shown to their end.
    pub whole: HashSet<SharedString>,
    ruler: Ruler,
    _subscriptions: Vec<Subscription>,
}

fn fetch(project: &SharedString, history: bool) -> Fetch<Graph> {
    let id = project.clone();
    let query = GetGraphQuery {
        include_history: history.then_some(true),
    };
    Fetch::new(format!("graph/{project}/{history}"), move |api| {
        api.get_graph(&id, &query)
    })
    .on([Family::Scans])
}

impl MapView {
    pub fn new(project: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let graph = Query::new(fetch(&project, false), cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a part"));
        let board = cx.new(Board::new);
        let handle = board.focus_handle(cx);
        window.focus(&handle, cx);
        let subscriptions = vec![
            cx.observe(&graph, |this, _, cx| this.graph_changed(cx)),
            cx.subscribe_in(&board, window, |this, _, event, window, cx| {
                this.on_board(event, window, cx)
            }),
            cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
                InputEvent::Change if this.asked != this.searched(cx) => this.arrange(Look::Anew, cx),
                InputEvent::PressEnter { .. } => this.take_first(window, cx),
                _ => {}
            }),
        ];
        let (scope, chosen) = cx
            .default_global::<Places>()
            .0
            .get(&project)
            .cloned()
            .unwrap_or_default();
        let mut this = Self {
            project,
            graph,
            history: false,
            hidden: HashSet::new(),
            scope,
            unfolded: HashSet::new(),
            search,
            asked: None,
            drawn: None,
            tree: Rc::default(),
            sheet: Sheet::default(),
            board,
            chosen,
            known: HashSet::new(),
            fresh: HashSet::new(),
            impact: None,
            whole: HashSet::new(),
            ruler: Ruler::new(cx),
            _subscriptions: subscriptions,
        };
        // It may have been read before.
        this.graph_changed(cx);
        this
    }

    fn graph_changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(graph) = self.graph.read(cx).value().cloned() else {
            return;
        };
        if self.drawn.as_ref().is_some_and(|drawn| Arc::ptr_eq(drawn, &graph)) {
            return;
        }
        let first = self.drawn.is_none();
        if first {
            self.known = graph.nodes.iter().map(|n| n.key.clone()).collect();
        }
        let is_new = |(_, node): &(usize, &sdi_client::models::GraphNode)| !self.known.contains(&node.key);
        self.fresh = graph
            .nodes
            .iter()
            .enumerate()
            .filter(is_new)
            .map(|(ix, _)| ix)
            .collect();
        self.drawn = Some(graph.clone());
        self.tree = Rc::new(Hierarchy::new(graph, &self.hidden));
        // What was found for a node of the old graph may not hold any more.
        self.impact = None;
        self.arrange(if first { Look::Anew } else { Look::Same }, cx);
    }

    /// The words in the search field, when there are any.
    fn searched(&self, cx: &gpui::App) -> Option<SharedString> {
        let words = self.search.read(cx).value();
        (!words.trim().is_empty()).then(|| words.trim().to_owned().into())
    }

    /// Makes the sheet of the scope and draws it.
    fn arrange(&mut self, look: Look, cx: &mut Context<Self>) {
        self.asked = self.searched(cx);
        let scope = match self.asked.clone() {
            Some(words) => Scope::Search(words),
            None => self.scope.clone(),
        };
        let key = scope.key();
        let open = self
            .unfolded
            .iter()
            .filter(|(at, _)| *at == key)
            .map(|(_, kind)| *kind)
            .collect();
        self.sheet = sheet(&self.tree, &scope, &open);
        let title = self.sheet.focus.map(|ix| self.tree.node(ix).label.clone());
        let about = |ix: usize| self.tree.node(ix).description.trim().to_owned();
        let scene = Rc::new(draw(&self.sheet, title.as_deref(), about, &self.fresh, &self.ruler));
        self.board.update(cx, |board, cx| match look {
            Look::Anew => board.show(scene, cx),
            Look::Same => board.replace(scene, cx),
        });
        self.light(cx);
        let place = (self.scope.clone(), self.chosen.clone());
        cx.default_global::<Places>().0.insert(self.project.clone(), place);
        cx.notify();
    }

    /// Lights the selected card and all that a change to it reaches.
    pub fn light(&mut self, cx: &mut Context<Self>) {
        let card = self.chosen.as_ref().and_then(|c| c.card.clone());
        let at = card.and_then(|id| self.sheet.cards.iter().position(|c| c.id == id));
        let mut kept = Vec::new();
        if let Some((_, impact)) = &self.impact
            && let Some(found) = impact.read(cx).value()
        {
            let ids = found.impacted.iter().filter_map(|i| i.node.as_ref());
            let hit: HashSet<usize> = ids.filter_map(|n| self.tree.find(&n.id)).collect();
            let cards = self.sheet.cards.iter().enumerate();
            kept.extend(
                cards
                    .filter(|(_, c)| c.members.iter().any(|m| hit.contains(m)))
                    .map(|(ix, _)| ix),
            );
        }
        self.board.update(cx, |board, cx| board.choose(at, kept, cx));
    }

    fn choose(&mut self, chosen: Option<Chosen>, cx: &mut Context<Self>) {
        if self.chosen != chosen {
            self.chosen = chosen;
            self.impact = None;
            self.whole.clear();
        }
        self.light(cx);
        let place = (self.scope.clone(), self.chosen.clone());
        cx.default_global::<Places>().0.insert(self.project.clone(), place);
        cx.notify();
    }

    fn choose_card(&mut self, ix: usize, cx: &mut Context<Self>) {
        let chosen = self.sheet.cards.get(ix).map(|card| Chosen {
            node: card.node.map(|n| self.tree.node(n).id.clone()),
            card: Some(card.id.clone()),
        });
        self.choose(chosen, cx);
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.choose(None, cx);
    }

    /// Tells about a node that may have no card here: the repository, or the part one looks into.
    pub fn choose_node(&mut self, ix: usize, cx: &mut Context<Self>) {
        let node = Some(self.tree.node(ix).id.clone());
        let card = self
            .sheet
            .cards
            .iter()
            .find(|c| c.node == Some(ix))
            .map(|c| c.id.clone());
        self.choose(Some(Chosen { node, card }), cx);
    }

    fn on_board(&mut self, event: &BoardEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            BoardEvent::Pressed(Some(ix)) => self.choose_card(*ix, cx),
            BoardEvent::Pressed(None) => self.clear(cx),
            BoardEvent::Opened(ix) => {
                if let Some(card) = self.sheet.cards.get(*ix).cloned() {
                    self.open_card(&card, window, cx);
                }
            }
            BoardEvent::Left => self.up(window, cx),
        }
    }

    /// Goes into a part, unfolds a group, or shows a neighbour where it belongs.
    pub fn open_card(&mut self, card: &Card, window: &mut Window, cx: &mut Context<Self>) {
        let searching = self.asked.is_some();
        match (card.role, card.node) {
            (Role::Group, _) => {
                let key = if searching {
                    Scope::Search("".into()).key()
                } else {
                    self.scope.key()
                };
                self.unfolded.insert((key, card.kind));
                self.chosen = None;
                self.arrange(Look::Anew, cx);
            }
            (Role::Part, Some(node)) if !searching && card.inside > 0 => self.go_inside(node, window, cx),
            (Role::UsedBy | Role::Uses, Some(node)) => self.reveal(node, window, cx),
            (_, Some(node)) if searching => self.reveal(node, window, cx),
            _ => {}
        }
    }

    pub fn go_inside(&mut self, node: usize, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tree.node(node).id.clone();
        self.go(Scope::Inside(id.into()), None, window, cx);
    }

    /// Shows a scope, with one of its nodes selected.
    pub fn go(&mut self, scope: Scope, node: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked.is_some() {
            self.search.update(cx, |search, cx| search.set_value("", window, cx));
        }
        self.scope = scope;
        self.chosen = None;
        self.impact = None;
        self.whole.clear();
        self.arrange(Look::Anew, cx);
        let at = node.and_then(|n| self.sheet.cards.iter().position(|c| c.node == Some(n)));
        if let Some(at) = at {
            self.choose_card(at, cx);
            self.board.update(cx, |board, cx| board.reveal(at, cx));
        }
    }

    /// Empties the search field and shows the scope again.
    pub fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_value("", window, cx));
        self.arrange(Look::Anew, cx);
        let handle = self.board.focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// Enter in the search field: the first hit is selected, and the keys go to the board.
    fn take_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked.is_some() && !self.sheet.cards.is_empty() {
            self.choose_card(0, cx);
            let handle = self.board.focus_handle(cx);
            window.focus(&handle, cx);
        }
    }

    /// Shows a node in its own place: on the level of what contains it. Its kind is shown again when
    /// it was hidden, and the group it is folded in opens.
    pub fn reveal(&mut self, node: usize, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self.tree.node(node).kind;
        if self.hidden.remove(&kind) {
            self.tree = Rc::new(Hierarchy::new(self.tree.graph.clone(), &self.hidden));
        }
        let scope = match self.tree.home(node) {
            Some(home) => Scope::Inside(self.tree.node(home).id.clone().into()),
            None => Scope::Overview,
        };
        let home = sheet(&self.tree, &scope, &HashSet::new());
        if home
            .cards
            .iter()
            .any(|c| c.role == Role::Group && c.members.contains(&node))
        {
            self.unfolded.insert((scope.key(), kind));
        }
        self.go(scope, Some(node), window, cx);
    }

    /// One level out, with the part one comes from selected.
    pub fn up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked.is_some() {
            self.end_search(window, cx);
            return;
        }
        let Scope::Inside(id) = &self.scope else {
            return;
        };
        match self.tree.find_shown(id) {
            Some(node) => self.reveal(node, window, cx),
            None => self.go(Scope::Overview, None, window, cx),
        }
    }

    pub fn show_history(&mut self, history: bool, cx: &mut Context<Self>) {
        self.history = history;
        let fetch = fetch(&self.project, history);
        self.graph.update(cx, |graph, cx| graph.ask(fetch, cx));
    }

    pub fn hide(&mut self, kinds: HashSet<NodeKind>, cx: &mut Context<Self>) {
        self.hidden = kinds;
        self.tree = Rc::new(Hierarchy::new(self.tree.graph.clone(), &self.hidden));
        self.arrange(Look::Anew, cx);
    }

    /// Asks what a change to the node reaches.
    pub fn analyze(&mut self, node: String, cx: &mut Context<Self>) {
        let (project, body) = (
            self.project.clone(),
            AnalyzeImpactRequest {
                node_id: Some(node.clone()),
                ..Default::default()
            },
        );
        let fetch = Fetch::new(format!("impact/{project}/{node}"), move |api| {
            api.analyze_impact(&project, &body)
        });
        let query = Query::new(fetch, cx);
        cx.observe(&query, |this, _, cx| {
            this.light(cx);
            cx.notify();
        })
        .detach();
        self.impact = Some((node, query));
        cx.notify();
    }
}
