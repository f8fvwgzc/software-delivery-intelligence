//! One diagram: what is read of it, what is selected, and what can be done with it. What it looks
//! like is in `page`, `panel`, `source` and `about`.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AppContext as _, ClipboardItem, Context, Entity, Focusable as _, SharedString, Subscription, Window};
use sdi_client::models::{Diagram, GenerateDiagramRequest};
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, Work, Working, go, toast, touch};

use super::chart::Chart;
use super::draw::draw;
use super::source::Source;
use super::{actions, mermaid, rename, words};
use crate::board::svg;
use crate::board::text::Ruler;
use crate::board::{Board, BoardEvent};

pub const REGENERATE: &str = "regenerate";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Drawing,
    Source,
    About,
}

pub struct DiagramView {
    pub project: SharedString,
    id: SharedString,
    pub diagram: Entity<Query<Diagram>>,
    /// The answer the drawing was made from, to see when another one came.
    drawn: Option<Arc<Diagram>>,
    pub tab: Tab,
    pub chart: Chart,
    /// Why the source could not be drawn.
    pub trouble: Option<SharedString>,
    pub board: Entity<Board>,
    /// What is selected, by its id: a new drawing may have it in another place.
    chosen: Option<String>,
    /// Lists that are shown to their end.
    pub whole: HashSet<SharedString>,
    pub source: Entity<Source>,
    ruler: Ruler,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for DiagramView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// What to draw. The Mermaid source counts once somebody wrote it; when it cannot be drawn, the last
/// definition is better than nothing, and the reason is said.
fn chart(diagram: &Diagram) -> (Chart, Option<String>) {
    let stored = || {
        diagram
            .spec
            .as_ref()
            .map(|spec| Chart::of_spec(spec, diagram.kind))
            .unwrap_or_default()
    };
    if diagram.source != "mermaid" {
        return (stored(), None);
    }
    match mermaid::read_kept(diagram.mermaid.as_deref().unwrap_or_default(), diagram.kind) {
        Ok(chart) => (chart, None),
        Err(trouble) => (stored(), Some(trouble.told())),
    }
}

impl DiagramView {
    pub fn new(project: SharedString, id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let of = id.clone();
        let fetch = Fetch::new(format!("diagram/{id}"), move |api| api.get_diagram(&of)).on([Family::Diagrams]);
        let diagram = Query::new(fetch, cx);
        let board = cx.new(Board::new);
        let source = cx.new(|cx| Source::new(id.clone(), diagram.clone(), window, cx));
        let handle = board.focus_handle(cx);
        window.focus(&handle, cx);
        let subscriptions = vec![
            cx.observe(&diagram, |this, _, cx| this.changed(cx)),
            cx.subscribe(&board, |this, _, event, cx| this.on_board(event, cx)),
        ];
        let mut this = Self {
            project,
            id,
            diagram,
            drawn: None,
            tab: Tab::Drawing,
            chart: Chart::default(),
            trouble: None,
            board,
            chosen: None,
            whole: HashSet::new(),
            source,
            ruler: Ruler::new(cx),
            work: Work::default(),
            _subscriptions: subscriptions,
        };
        // It may have been read before.
        this.changed(cx);
        this
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(diagram) = self.diagram.read(cx).value().cloned() else {
            return;
        };
        if self.drawn.as_ref().is_some_and(|drawn| Arc::ptr_eq(drawn, &diagram)) {
            return;
        }
        let (chart, trouble) = chart(&diagram);
        let scene = Rc::new(draw(&chart, &self.ruler));
        // A new name changes nothing in the drawing: one keeps looking at the same place.
        let same = self.drawn.is_some() && chart == self.chart;
        self.board.update(cx, |board, cx| match same {
            true => board.replace(scene, cx),
            false => board.show(scene, cx),
        });
        self.chart = chart;
        self.trouble = trouble.map(Into::into);
        self.drawn = Some(diagram);
        self.choose(self.chosen(), cx);
    }

    /// The number of what is selected in the chart that is shown.
    pub fn chosen(&self) -> Option<usize> {
        let id = self.chosen.as_ref()?;
        self.chart.things.iter().position(|thing| thing.id == *id)
    }

    pub fn choose(&mut self, thing: Option<usize>, cx: &mut Context<Self>) {
        let id = thing
            .and_then(|ix| self.chart.things.get(ix))
            .map(|thing| thing.id.clone());
        if self.chosen != id {
            self.whole.clear();
        }
        self.chosen = id;
        self.board.update(cx, |board, cx| board.choose(thing, Vec::new(), cx));
        cx.notify();
    }

    /// Selects something that may be out of view.
    pub fn go_to(&mut self, thing: usize, cx: &mut Context<Self>) {
        self.choose(Some(thing), cx);
        self.board.update(cx, |board, cx| board.reveal(thing, cx));
    }

    fn on_board(&mut self, event: &BoardEvent, cx: &mut Context<Self>) {
        match event {
            BoardEvent::Pressed(thing) => self.choose(*thing, cx),
            BoardEvent::Opened(thing) => {
                let path = self.chart.things.get(*thing).map(|t| t.path.clone());
                if let Some(path) = path.filter(|p| !p.is_empty()) {
                    go(Route::code(self.project.clone(), path), cx);
                }
            }
            BoardEvent::Left => go(ProjectTab::Diagrams.of(self.project.clone()), cx),
        }
    }

    pub fn show(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        let handle = match tab {
            Tab::Source => self.source.focus_handle(cx),
            Tab::Drawing | Tab::About => self.board.focus_handle(cx),
        };
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn is_busy(&self, key: &str) -> bool {
        self.work.is(key)
    }

    /// Draws the same kind again from the last scan. This diagram stays: what was edited is not lost.
    pub fn regenerate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.drawn.as_ref().map(|d| d.kind) else {
            return;
        };
        let (project, body) = (self.project.clone(), GenerateDiagramRequest { kind, prompt: None });
        self.act(
            REGENERATE,
            move |api| api.generate_diagram(&project, &body),
            |this, diagram, window, cx| {
                let size = words::size(&diagram)
                    .map(|size| format!(": {size}"))
                    .unwrap_or_default();
                toast::ok(format!("Drawn again as a new diagram{size}"), window, cx);
                touch([Family::Diagrams], cx);
                go(Route::diagram(this.project.clone(), diagram.id), cx);
            },
            window,
            cx,
        );
    }

    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(diagram) = &self.drawn {
            rename::open(self.id.clone(), &diagram.title, self.diagram.clone(), window, cx);
        }
    }

    pub fn copy_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.drawn.as_ref().and_then(|d| d.mermaid.clone()).unwrap_or_default();
        cx.write_to_clipboard(ClipboardItem::new_string(source));
        toast::ok("The Mermaid source is copied", window, cx);
    }

    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(diagram) = &self.drawn else { return };
        let file = svg::export(self.board.read(cx).scene(), &diagram.title);
        actions::save_svg(svg::file_name(&diagram.title), file, window, cx);
    }

    pub fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(diagram) = self.drawn.clone() else { return };
        let list = ProjectTab::Diagrams.of(self.project.clone());
        actions::delete(&diagram, Some(list), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use sdi_client::models::{DiagramKind, DiagramNode, DiagramSpec};

    use super::*;

    fn diagram(source: &str, mermaid: &str) -> Diagram {
        Diagram {
            kind: DiagramKind::Architecture,
            source: source.into(),
            mermaid: Some(mermaid.into()),
            spec: Some(DiagramSpec {
                nodes: Some(vec![DiagramNode {
                    id: "stored".into(),
                    ..DiagramNode::default()
                }]),
                ..DiagramSpec::default()
            }),
            ..Diagram::default()
        }
    }

    #[test]
    fn the_source_counts_once_somebody_wrote_it() {
        let first = |d: &Diagram| {
            let (chart, trouble) = chart(d);
            (chart.things[0].id.clone(), trouble.is_some())
        };
        assert_eq!(
            first(&diagram("generated", "flowchart LR\n a --> b")),
            ("stored".into(), false)
        );
        assert_eq!(
            first(&diagram("mermaid", "flowchart LR\n a --> b")),
            ("a".into(), false)
        );
        assert_eq!(first(&diagram("mermaid", "gantt")), ("stored".into(), true));
    }
}
